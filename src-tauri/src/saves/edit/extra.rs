//! More of the save editor: where the player loads in, the map, Lucia's and Jason's attributes, the items they
//! carry, armour by value and every stat. Each edit replaces values in place (or appends rows the way the game
//! writes them), and everything still goes through `apply`'s checks, `seal` and the read-back.

use super::fogmap::FOG_MAP;
use super::*;

// ---- position ------------------------------------------------------------------------------------

const PED_MODEL: &str = "$0x4e97df33";
const PED_POS: &str = "$0x0c928991";
const AXES: [&str; 3] = ["$x", "$y", "$z"];
pub const XY_LIMIT: f64 = 12_000.0;
pub const Z_RANGE: (f64, f64) = (-100.0, 1500.0);

fn spawn_pos_path() -> Vec<String> {
    path(&[SCRIPT, &hkey(SEC_SPAWN), "$0x45a134ec", "$0xdee94c27", "$0x2118c848"])
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    /// The character the save was made as: only that one has a position.
    pub character: u32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

fn axis(t: &[u8], base: &[String], a: &str) -> Result<f64, String> {
    let mut p = base.to_vec();
    p.push(a.into());
    num(get(t, &p)?)
}

pub fn position(j: &Jsav) -> Result<Position, String> {
    let ped = &j.secs[j.sec(SEC_PED)?];
    let model = num(get(ped, &code_path(SEC_PED, &[PED_MODEL]))?)? as i64 as u32;
    let character = if model == joaat("player_lucia") {
        1
    } else if model == joaat("player_jason") {
        2
    } else {
        return Err("The save's player isn't Lucia or Jason.".into());
    };
    let base = code_path(SEC_PED, &[PED_POS]);
    let spawn = &j.secs[j.sec(SEC_SPAWN)?];
    for a in AXES {
        axis(spawn, &spawn_pos_path(), a)?;
    }
    Ok(Position { character, x: axis(ped, &base, "$x")?, y: axis(ped, &base, "$y")?, z: axis(ped, &base, "$z")? })
}

fn teleport(j: &mut Jsav, to: [f64; 3], log: &mut Vec<String>) -> Result<(), String> {
    let [x, y, z] = to;
    if !(x.is_finite() && y.is_finite() && z.is_finite()) || x.abs() > XY_LIMIT || y.abs() > XY_LIMIT || !(Z_RANGE.0..=Z_RANGE.1).contains(&z) {
        return Err(format!("A position must be within ±{XY_LIMIT} m east and north, and {} to {} m up.", Z_RANGE.0, Z_RANGE.1));
    }
    let before = position(j)?;
    for (sec, base) in [(SEC_PED, code_path(SEC_PED, &[PED_POS])), (SEC_SPAWN, spawn_pos_path())] {
        let i = j.sec(sec)?;
        let mut t = j.secs[i].clone();
        for (a, v) in AXES.iter().zip([x, y, z]) {
            let mut p = base.clone();
            p.push(a.to_string());
            t = put(&t, &p, &fmt_float(v))?;
        }
        j.secs[i] = t;
    }
    log.push(format!("Load-in position: {:.1}, {:.1}, {:.1} → {x:.1}, {y:.1}, {z:.1}", before.x, before.y, before.z));
    Ok(())
}

// ---- the map's fog of war --------------------------------------------------------------------------

const SEC_FOG: u32 = 0x6ac5_93ca;
const K_FOG_VERSION: &str = "$0x3521b964";
const K_FOG_LIST: &str = "$0x31bfd061";
const K_REGION: &str = "$0xbf2c8a79";
const K_REGION_TYPE: &str = "$0x9e96c714";
const FOG_VERSION: i64 = 9;
/// The 'Region visited' stat (one bool row per named region).
const REGION_VISITED: u32 = 0x0f4a_0603;
const BOOL_STATS: &str = "$0x77096582";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapState {
    pub revealed: usize,
    pub total: usize,
    pub visited: usize,
    pub visited_total: usize,
}

/// (span of the region list, its entries) after the checks the reveal needs.
fn fog_entries(t: &[u8]) -> Result<((usize, usize), Vec<(u32, u8)>), String> {
    if num(get(t, &code_path(SEC_FOG, &[K_FOG_VERSION]))?)? as i64 != FOG_VERSION {
        return Err("The map data is a version FurrVI doesn't know.".into());
    }
    let span = find(t, &code_path(SEC_FOG, &[K_FOG_LIST]))?;
    let v: Value = serde_json::from_slice(&t[span.0..span.1]).map_err(|_| bad())?;
    let mut out = Vec::new();
    for e in v.as_array().ok_or_else(bad)? {
        let o = e.as_object().ok_or_else(bad)?;
        let (Some(id), Some(ty)) = (o.get(K_REGION).and_then(|x| x.as_u64()), o.get(K_REGION_TYPE).and_then(|x| x.as_u64())) else { return Err(bad()) };
        if o.len() != 2 || !(1..=2).contains(&ty) {
            return Err("The map data holds an entry FurrVI doesn't know.".into());
        }
        out.push((id as u32, ty as u8));
    }
    Ok((span, out))
}

/// Rows of a stats group holding `name` (by the names table), with the group's values.
fn named_rows(st: &Value, group: &str, name: u32) -> (Vec<usize>, Vec<Value>) {
    let root = &st[CODE]["$0x0635cbd9"];
    let names: Vec<u32> = ints(root.get("$0x50983a95")).iter().map(|&x| x as u32).collect();
    let Some(base) = names.iter().position(|&x| x == name) else { return (vec![], vec![]) };
    let g = &root[group];
    let ids = ints(g.get("$0x92f37a48"));
    (ids.iter().enumerate().filter(|(_, &x)| x == base as i64).map(|(i, _)| i).collect(), data_of(g.get("$0x450ce2f0")))
}

fn map_state(j: &Jsav) -> Result<MapState, String> {
    let (_, entries) = fog_entries(&j.secs[j.sec(SEC_FOG)?])?;
    let known: HashSet<u32> = FOG_MAP.iter().map(|e| e.0).collect();
    let st: Value = serde_json::from_slice(&j.secs[j.sec(SEC_STAT)?]).map_err(|_| bad())?;
    let (rows, vals) = named_rows(&st, BOOL_STATS, REGION_VISITED);
    Ok(MapState {
        revealed: entries.iter().filter(|e| known.contains(&e.0)).count(),
        total: FOG_MAP.len(),
        visited: rows.iter().filter(|&&r| vals.get(r).and_then(|v| v.as_bool()) == Some(true)).count(),
        visited_total: rows.len(),
    })
}

fn reveal_map(j: &mut Jsav, log: &mut Vec<String>) -> Result<(), String> {
    let i = j.sec(SEC_FOG)?;
    let t = j.secs[i].clone();
    let ((s, e), entries) = fog_entries(&t)?;
    let have: HashMap<u32, u8> = entries.iter().copied().collect();
    if have.len() != entries.len() {
        return Err("The map data lists a region twice; FurrVI leaves it alone.".into());
    }
    if FOG_MAP.iter().any(|(id, ty)| have.get(id).is_some_and(|t| t != ty)) {
        return Err("The map data doesn't match the regions FurrVI knows; FurrVI leaves it alone.".into());
    }
    let add: Vec<String> = FOG_MAP.iter().filter(|(id, _)| !have.contains_key(id)).map(|(id, ty)| format!("{{\"{K_REGION}\":{id},\"{K_REGION_TYPE}\":{ty}}}")).collect();
    if !add.is_empty() {
        let close = t[..e].iter().rposition(|&c| c == b']').ok_or_else(bad)?;
        if close < s {
            return Err(bad());
        }
        let mut out = t[..close].to_vec();
        if !entries.is_empty() {
            out.push(b',');
        }
        out.extend_from_slice(add.join(",").as_bytes());
        out.extend_from_slice(&t[close..]);
        j.secs[i] = out;
        log.push(format!("Map: {} regions uncovered ({} → {})", add.len(), entries.len(), entries.len() + add.len()));
    }
    // every named region visited, as in a game-written save that reveals the whole map
    let k = j.sec(SEC_STAT)?;
    let st: Value = serde_json::from_slice(&j.secs[k]).map_err(|_| bad())?;
    let (rows, vals) = named_rows(&st, BOOL_STATS, REGION_VISITED);
    let mut t = j.secs[k].clone();
    let mut n = 0;
    for r in rows {
        if vals.get(r).and_then(|v| v.as_bool()) == Some(false) {
            t = set_elem(&t, &stat_values_path(BOOL_STATS, &t)?, r, Some(b"false"), b"true")?;
            n += 1;
        }
    }
    j.secs[k] = t;
    if n > 0 {
        log.push(format!("Map: {n} named regions marked visited"));
    }
    Ok(())
}

// ---- arrays, by element ----------------------------------------------------------------------------

/// Path to the contents of a stats group's values (`$data` when the array is typed).
fn stat_values_path(group: &str, t: &[u8]) -> Result<Vec<String>, String> {
    let mut p = path(&[CODE, "$0x0635cbd9", group, "$0x450ce2f0"]);
    let (s, _) = find(t, &p)?;
    if t.get(ws(t, s)) == Some(&b'{') {
        p.push("$data".into());
    }
    Ok(p)
}

/// Replaces element `idx` of the array at `p`, checking its old token first when given.
fn set_elem(t: &[u8], p: &[String], idx: usize, old: Option<&[u8]>, new: &[u8]) -> Result<Vec<u8>, String> {
    let (s, _) = find(t, p)?;
    let (items, _) = members(t, s)?;
    let (_, es, ee) = items.get(idx).ok_or_else(bad)?;
    if let Some(o) = old {
        if &t[*es..*ee] != o {
            return Err("The save changed while it was being edited (value check failed).".into());
        }
    }
    let mut out = t[..*es].to_vec();
    out.extend_from_slice(new);
    out.extend_from_slice(&t[*ee..]);
    Ok(out)
}

// ---- Lucia's and Jason's attributes ---------------------------------------------------------------

const SEC_ATTR: u32 = 0x22a8_7829;
const K_ATTR_LIST: &str = "$0xdad204f6";
const K_ATTR_WHO: &str = "$0xacec22be";
const K_ATTR_VALS: &str = "$0x749dbb9e";
const K_PROFILE: &str = "$0x177caa16";
const ATTR_LEN: usize = 37;
const METER: usize = 24;
/// The skill slots game-written saves raise together.
const SKILLS: [usize; 7] = [9, 10, 13, 15, 19, 20, 35];
/// Health, stamina, melee stamina and focus capacity, each kept twice (slot and slot + 30).
const GROWTH: [usize; 4] = [0, 1, 2, 3];
pub const PROFILE_RANGE: (f64, f64) = (-100.0, 4.0);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterState {
    pub character: u32,
    pub label: String,
    pub meter: i64,
    pub skills: i64,
    pub growth: Vec<i64>,
    pub profile: f64,
}

/// (list index, character 1 Lucia / 2 Jason, values, profile) of each attribute record.
fn attr_records(t: &[u8]) -> Result<Vec<(usize, u32, Vec<i64>, f64)>, String> {
    let v: Value = serde_json::from_slice(t).map_err(|_| bad())?;
    let list = v[CODE][hkey(SEC_ATTR)][K_ATTR_LIST].as_array().ok_or_else(bad)?;
    let mut out = Vec::new();
    for (k, rec) in list.iter().enumerate() {
        let who = rec[K_ATTR_WHO]["$data"].as_str().unwrap_or("");
        let c = match u32::from_str_radix(who.trim_start_matches("0x"), 16) {
            Ok(h) if h == joaat("lucia") => 1,
            Ok(h) if h == joaat("jason") => 2,
            _ => continue,
        };
        let vals = ints(rec.get(K_ATTR_VALS));
        if vals.len() != ATTR_LEN {
            return Err("The character attributes aren't shaped as expected.".into());
        }
        out.push((k, c, vals, rec[K_PROFILE].as_f64().ok_or_else(bad)?));
    }
    Ok(out)
}

fn characters(j: &Jsav) -> Result<Vec<CharacterState>, String> {
    let recs = attr_records(&j.secs[j.sec(SEC_ATTR)?])?;
    Ok(recs
        .into_iter()
        .map(|(_, c, v, p)| CharacterState {
            character: c,
            label: character_name(c as usize - 1).into(),
            meter: v[METER],
            skills: SKILLS.iter().map(|&s| v[s]).min().unwrap_or(0),
            growth: GROWTH.iter().map(|&s| v[s]).collect(),
            profile: p,
        })
        .collect())
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CharacterEdit {
    pub character: u32,
    pub meter: Option<i64>,
    pub skills: Option<i64>,
    /// Health, stamina, melee stamina and focus capacity (0 to 100); None keeps one.
    #[serde(default)]
    pub growth: Vec<Option<i64>>,
    pub profile: Option<f64>,
}

fn edit_character(j: &mut Jsav, e: &CharacterEdit, log: &mut Vec<String>) -> Result<(), String> {
    let i = j.sec(SEC_ATTR)?;
    let recs = attr_records(&j.secs[i])?;
    let (k, c, vals, profile) = recs.into_iter().find(|r| r.1 == e.character).ok_or("That character has no attributes in this save.")?;
    let who = character_name(c as usize - 1);
    let vpath = code_path(SEC_ATTR, &[K_ATTR_LIST, &k.to_string(), K_ATTR_VALS, "$data"]);
    let mut t = j.secs[i].clone();
    let mut vals = vals;
    let mut set = |t: &mut Vec<u8>, slot: usize, v: i64, what: &str, log: &mut Vec<String>| -> Result<(), String> {
        if vals[slot] != v {
            *t = set_elem(t, &vpath, slot, Some(vals[slot].to_string().as_bytes()), v.to_string().as_bytes())?;
            log.push(format!("{who} {what}: {} → {v}", vals[slot]));
            vals[slot] = v;
        }
        Ok(())
    };
    if let Some(m) = e.meter {
        if !(0..=100).contains(&m) {
            return Err("The special meter goes from 0 to 100.".into());
        }
        set(&mut t, METER, m, "special meter", log)?;
    }
    if let Some(s) = e.skills {
        if !(1..=99).contains(&s) {
            return Err("Skills go from 1 to 99.".into());
        }
        for slot in SKILLS {
            set(&mut t, slot, s, &format!("skill {slot}"), log)?;
        }
    }
    const NAMES: [&str; 4] = ["health capacity", "stamina capacity", "melee stamina capacity", "focus capacity"];
    for (g, v) in e.growth.iter().enumerate().take(4) {
        let Some(v) = *v else { continue };
        if !(0..=100).contains(&v) {
            return Err("Capacities go from 0 to 100.".into());
        }
        set(&mut t, GROWTH[g], v, NAMES[g], log)?;
        set(&mut t, GROWTH[g] + 30, v, &format!("{} (copy)", NAMES[g]), log)?;
    }
    if let Some(p) = e.profile {
        if !(PROFILE_RANGE.0..=PROFILE_RANGE.1).contains(&p) {
            return Err(format!("The criminal profile goes from {} to {}.", PROFILE_RANGE.0, PROFILE_RANGE.1));
        }
        if (p - profile).abs() > 1e-6 {
            t = put(&t, &code_path(SEC_ATTR, &[K_ATTR_LIST, &k.to_string(), K_PROFILE]), &fmt_float(p))?;
            log.push(format!("{who} criminal profile: {profile} → {p}"));
        }
    }
    j.secs[i] = t;
    Ok(())
}

// ---- items the characters carry --------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CarriedItem {
    pub character: u32,
    /// Item hash, 8 hex digits.
    pub item: String,
    pub label: String,
    pub kind: &'static str,
    pub value: i64,
    pub max: i64,
}

/// (item, slot, label, most, kind) of every item the editor handles.
fn item_table() -> Vec<(u32, u32, &'static str, i64, &'static str)> {
    let ammo = joaat("slotid_ammo");
    let pocket = joaat("slotid_pocket");
    AMMO_FULL
        .iter()
        .map(|(n, l, m)| (joaat(&format!("ammo_{n}")), ammo, *l, *m, "ammo"))
        .chain(CONSUMABLES.iter().map(|(n, l, m)| (joaat(n), pocket, *l, *m, "consumable")))
        .collect()
}

/// What each character carries, and the items they could be given (one of the same kind is carried already).
fn carried_items(j: &Jsav) -> Result<(Vec<CarriedItem>, Vec<CarriedItem>), String> {
    let t = &j.secs[j.sec(SEC_INV)?];
    let (mut have, mut missing) = (Vec::new(), Vec::new());
    for n in 0..inv_count(t)?.min(2) {
        let inv = inventory(t, n)?;
        for (item, slot, label, max, kind) in item_table() {
            let row = (0..inv.guid.len()).find(|&r| inv.item[r] == item && inv.slot[r] == slot);
            let c = CarriedItem { character: n as u32 + 1, item: format!("{item:08x}"), label: label.into(), kind, value: row.map(|r| inv.qty[r]).unwrap_or(0), max };
            match row {
                Some(_) => have.push(c),
                None if inv.slot.contains(&slot) => missing.push(c),
                None => {}
            }
        }
    }
    Ok((have, missing))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemEdit {
    pub character: u32,
    pub item: String,
    pub value: i64,
}

fn edit_items(j: &mut Jsav, edits: &[ItemEdit], log: &mut Vec<String>) -> Result<(), String> {
    let i = j.sec(SEC_INV)?;
    let table = item_table();
    for e in edits {
        let n = e.character.checked_sub(1).ok_or("Unknown character.")? as usize;
        let item = u32::from_str_radix(e.item.trim_start_matches("0x"), 16).map_err(|_| "Bad item id.")?;
        let (_, slot, label, max, _) = *table.iter().find(|x| x.0 == item).ok_or("FurrVI doesn't edit that item.")?;
        if !(0..=max).contains(&e.value) {
            return Err(format!("{label} goes from 0 to {max}."));
        }
        let mut inv = inventory(&j.secs[i], n)?;
        let who = character_name(n);
        match (0..inv.guid.len()).find(|&r| inv.item[r] == item && inv.slot[r] == slot) {
            Some(r) if inv.qty[r] != e.value => {
                j.secs[i] = set_qty(&j.secs[i], n, r, inv.qty[r], e.value)?;
                log.push(format!("{who} {label}: {} → {}", inv.qty[r], e.value));
            }
            Some(_) => {}
            None if e.value == 0 => {}
            None => {
                // a new row beside one of the same kind: same parent, a Guid of the same family
                let sib = (0..inv.guid.len()).find(|&r| inv.slot[r] == slot).ok_or_else(|| format!("{who} carries nothing of that kind to put {label} beside."))?;
                let (like, parent) = (inv.guid[sib], inv.parent[sib]);
                let (t, _) = add_row(j.secs[i].clone(), n, &mut inv, like, parent, item, slot, e.value)?;
                j.secs[i] = t;
                log.push(format!("{who} {label}: added ({})", e.value));
            }
        }
    }
    Ok(())
}

// ---- armour, by value ------------------------------------------------------------------------------

fn set_armour(j: &mut Jsav, target: f64, log: &mut Vec<String>) -> Result<(), String> {
    let i = j.sec(SEC_LOOKS)?;
    let mut t = j.secs[i].clone();
    let parts = armour_parts(&t)?;
    let mut total_max = 0.0;
    let mut cur = Vec::new();
    for p in &parts {
        let at = |k: &str| {
            let mut q = p.clone();
            q.push(k.into());
            q
        };
        let (a, m) = (num(get(&t, &at(ARMOUR))?)?, num(get(&t, &at(MAX_ARMOUR))?)?);
        total_max += m;
        cur.push((at(ARMOUR), a, m));
    }
    if !(0.0..=total_max).contains(&target) {
        return Err(format!("Armour goes from 0 to {total_max}."));
    }
    let before: f64 = cur.iter().map(|c| c.1).sum();
    let mut left = target;
    for (p, a, m) in cur {
        let v = left.min(m);
        left -= v;
        if (v - a).abs() > 1e-6 {
            t = put(&t, &p, &fmt_float(v))?;
        }
    }
    j.secs[i] = t;
    if (before - target).abs() > 1e-6 {
        log.push(format!("Armour: {before} → {target}"));
    }
    Ok(())
}

// ---- every stat ------------------------------------------------------------------------------------

/// Stat names FurrVI knows, by their hash.
const KNOWN_STATS: [(&str, &str); 5] = [
    ("moneyownednowbank", "Money in the bank"),
    ("moneyownednowpocket", "Cash carried"),
    ("moneyownednow", "Money owned"),
    ("moneyownednowsavings", "Money in Family Savings"),
    ("", "Region visited"),
];

fn known_stat(h: u32) -> Option<&'static str> {
    if h == REGION_VISITED {
        return Some("Region visited");
    }
    KNOWN_STATS.iter().find(|(n, _)| !n.is_empty() && joaat(n) == h).map(|(_, l)| *l)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatRow {
    pub group: String,
    pub kind: String,
    pub row: usize,
    pub name: String,
    pub label: Option<String>,
    pub qualifier: String,
    pub owner: i64,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatPage {
    pub total: usize,
    pub matched: usize,
    pub rows: Vec<StatRow>,
}

fn kind_of(v: &Value) -> String {
    match v {
        Value::Object(o) => o.get("$content").and_then(|c| c.as_str()).unwrap_or("").into(),
        Value::Array(a) if a.first().is_some_and(|x| x.is_boolean()) => "bool".into(),
        _ => "".into(),
    }
}

fn token(v: &Value) -> String {
    match v {
        Value::Number(n) if n.is_f64() => format!("{:.6}", n.as_f64().unwrap_or(0.0)),
        _ => v.to_string(),
    }
}

/// Stats matching `query`: a stat name (hashed), a hash in hex, or empty for every stat that isn't zero.
pub fn stat_rows(jsav: &[u8], query: &str, owner: Option<i64>, limit: usize) -> Result<StatPage, String> {
    let j = Jsav::load(jsav)?;
    let v: Value = serde_json::from_slice(&j.secs[j.sec(SEC_STAT)?]).map_err(|_| bad())?;
    let root = &v[CODE]["$0x0635cbd9"];
    let names: Vec<u32> = ints(root.get("$0x50983a95")).iter().map(|&x| x as u32).collect();
    let q = query.trim().to_lowercase();
    let hex = u32::from_str_radix(q.trim_start_matches("$").trim_start_matches("0x"), 16).ok().filter(|_| q.len() >= 6);
    let hashed = (!q.is_empty()).then(|| joaat(&q));
    let (mut total, mut matched, mut rows) = (0, 0, Vec::new());
    for (group, g) in root.as_object().ok_or_else(bad)? {
        let Some(vals) = g.get("$0x450ce2f0") else { continue };
        let kind = kind_of(vals);
        let vals = data_of(Some(vals));
        let ids = ints(g.get("$0x92f37a48"));
        let quals = ints(g.get("$0x4d20ff5b"));
        let owners = ints(g.get("$0x46be9d78"));
        for (r, val) in vals.iter().enumerate() {
            total += 1;
            let name = ids.get(r).and_then(|&i| names.get(i as usize)).copied().unwrap_or(0);
            let qual = quals.get(r).copied().unwrap_or(0) as u32;
            let label = known_stat(name);
            let hit = if q.is_empty() {
                !(val.as_f64() == Some(0.0) || val.as_bool() == Some(false))
            } else {
                Some(name) == hex || Some(qual) == hex || Some(name) == hashed || Some(qual) == hashed || label.is_some_and(|l| l.to_lowercase().contains(&q))
            };
            if !hit || owner.is_some_and(|o| owners.get(r) != Some(&o)) {
                continue;
            }
            matched += 1;
            if rows.len() < limit {
                rows.push(StatRow {
                    group: group.clone(),
                    kind: kind.clone(),
                    row: r,
                    name: format!("{name:08x}"),
                    label: label.map(Into::into),
                    qualifier: format!("{qual:08x}"),
                    owner: owners.get(r).copied().unwrap_or(0),
                    value: token(val),
                });
            }
        }
    }
    Ok(StatPage { total, matched, rows })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatEdit {
    pub group: String,
    pub row: usize,
    /// The value as the editor read it, checked before writing.
    pub old: String,
    pub value: String,
}

fn edit_stats(j: &mut Jsav, edits: &[StatEdit], log: &mut Vec<String>) -> Result<(), String> {
    let i = j.sec(SEC_STAT)?;
    for e in edits {
        let v: Value = serde_json::from_slice(&j.secs[i]).map_err(|_| bad())?;
        let vals = v[CODE]["$0x0635cbd9"].get(&e.group).and_then(|g| g.get("$0x450ce2f0")).ok_or("No such stats group.")?;
        let kind = kind_of(vals);
        let cur = data_of(Some(vals)).get(e.row).map(token).ok_or("No such stat row.")?;
        if cur != e.old {
            return Err("The save changed while it was being edited (stat check failed).".into());
        }
        let s = e.value.trim();
        let int_in = |lo: i64, hi: i64| s.parse::<i64>().ok().filter(|n| (lo..=hi).contains(n)).map(|n| n.to_string());
        let new = match kind.as_str() {
            "int_array" => int_in(i32::MIN as i64, u32::MAX as i64),
            "int64_array" => int_in(i64::MIN, i64::MAX),
            "short_array" => int_in(i16::MIN as i64, u16::MAX as i64),
            "char_array" => int_in(i8::MIN as i64, u8::MAX as i64),
            "float_array" => s.parse::<f64>().ok().filter(|f| f.is_finite()).map(|f| format!("{f:.6}")),
            "bool" => matches!(s, "true" | "false").then(|| s.to_string()),
            _ => None,
        }
        .ok_or_else(|| format!("{s} isn't a value this stat can hold ({kind})."))?;
        if new == cur {
            continue;
        }
        // the old token as written in the text (floats keep the save's own digits)
        let p = stat_values_path(&e.group, &j.secs[i])?;
        j.secs[i] = set_elem(&j.secs[i], &p, e.row, None, new.as_bytes())?;
        log.push(format!("Stat {}[{}]: {cur} → {new}", e.group, e.row));
    }
    Ok(())
}

// ---- state and edits -------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExtraState {
    pub position: Option<Position>,
    pub map: Option<MapState>,
    pub characters: Vec<CharacterState>,
    pub items: Vec<CarriedItem>,
    pub missing_items: Vec<CarriedItem>,
    pub stat_count: usize,
}

pub fn state(j: &Jsav, jsav: &[u8]) -> ExtraState {
    let (items, missing_items) = carried_items(j).unwrap_or_default();
    ExtraState {
        position: position(j).ok(),
        map: map_state(j).ok(),
        characters: characters(j).unwrap_or_default(),
        items,
        missing_items,
        stat_count: stat_rows(jsav, "", None, 0).map(|p| p.total).unwrap_or(0),
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExtraEdits {
    pub teleport: Option<[f64; 3]>,
    #[serde(default)]
    pub reveal_map: bool,
    #[serde(default)]
    pub characters: Vec<CharacterEdit>,
    pub armour: Option<f64>,
    #[serde(default)]
    pub items: Vec<ItemEdit>,
    #[serde(default)]
    pub stats: Vec<StatEdit>,
}

pub fn apply(j: &mut Jsav, e: &ExtraEdits, log: &mut Vec<String>) -> Result<(), String> {
    if let Some(to) = e.teleport {
        teleport(j, to, log)?;
    }
    if e.reveal_map {
        reveal_map(j, log)?;
    }
    for c in &e.characters {
        edit_character(j, c, log)?;
    }
    if let Some(a) = e.armour {
        set_armour(j, a, log)?;
    }
    edit_items(j, &e.items, log)?;
    edit_stats(j, &e.stats, log)?;
    Ok(())
}

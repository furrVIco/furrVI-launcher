//! The garage: the vehicles a story save holds, and adding, removing and swapping them.
//!
//! A saved vehicle is three things:
//!  * a row of the inventory's vehicle list (19 columns: guid, parent, item, slot, serial, record key, flags, ...);
//!  * rows of the main list parented to it: a trunk, and either the mod parts it was built from or, for a vehicle
//!    the game has not built yet, the kit item that says how to build it, with a registration;
//!  * once the game has built it, a record in the vehicles section (model, part list, plate, damage), found by key.
//!
//! FurrVI adds a vehicle the way the game hands one over before it is first driven: the row, a kit, a registration
//! and a trunk, with no record, so the game builds the car from the kit itself. Swapping puts a vehicle back into
//! that state with another model's kit, keeping its place, its trunk and its serial number. Removing takes the
//! row, its rows in the main list and its record out, and renumbers the item registry and the parent table as if
//! they had never been there. The catalogue (garage.json: models, and the kits the game's own data defines for
//! them) is made by tools/asset-port/garage_catalog.py.

use super::*;
use std::sync::OnceLock;

const SEC_VEH: u32 = 0x7e56_d644;
const K_RECS: &str = "$0x74b31be3";
const K_REC_ID: &str = "$0x1b60404d";
const K_REC_BLOB: &str = "$0x08ccb621";
const K_VEHS: &str = "$0x6ebbccb1";
/// The inventory's other lists (weapons, clothes, characters): their rows can sit in a trunk.
const OTHER_LISTS: [&str; 3] = ["$0xc500ddf4", "$0x9098d12e", "$0x1085013f"];
const MAIN_KEYS: [&str; 6] = [K_GUID, K_PARENT, K_ITEM, K_SLOT, K_QTY, K_FLAG];
/// The vehicle list's columns, in the order the game writes them.
const VEH_KEYS: [&str; 19] = [
    K_GUID,        // 0  Guids (64-bit)
    K_PARENT,      // 1  ParentGuidIndices
    K_ITEM,        // 2  ItemIds (unsigned)
    K_SLOT,        // 3  SlotIds (unsigned)
    K_QTY,         // 4  Quantities (64-bit)
    K_FLAG,        // 5  EquippedFlags (booleans)
    "$0x3ac987de", // 6  ModShops
    "$0xc63eb2eb", // 7  ParkingSpots
    "$0x851442d9", // 8  SerialNumbers (signed)
    "$0xb3d46c50", // 9
    "$0xa5a2cfed", // 10
    "$0xd65b1f97", // 11 SaveKeys (signed): the vehicle's record, 0 for none
    "$0x28ce0fff", // 12 VehicleBitSets
    "$0xfb1eff6a", // 13 Owners (signed)
    "$0xb4ca9f4d", // 14 Properties (signed)
    "$0xa0481ea1", // 15 RepairCosts
    "$0xcba9e511", // 16 OriginalPresets (signed)
    "$0x953769aa", // 17 (booleans, always true)
    "$0x6a775761", // 18 LastRadioStations (signed)
];
const V_PARENT: usize = 1;
const V_ITEM: usize = 2;
const V_SLOT: usize = 3;
const V_EQUIPPED: usize = 5;
const V_SPOT: usize = 7;
const V_SERIAL: usize = 8;
const V_KEY: usize = 11;
const V_BITS: usize = 12;
const V_OWNER: usize = 13;
const V_PROP: usize = 14;
const V_PRESET: usize = 16;
/// The bit a character's personal vehicle carries.
const PERSONAL_BIT: i64 = 0x800;
/// The bit every vehicle the game has built (one with a record) carries.
const BUILT_BIT: i64 = 0x20;
/// The registration a vehicle carries until the game first builds it.
const REGISTRATION: u32 = 0x1b0f_3a0e;
/// The trunk of a vehicle the game has not built yet.
const NEW_TRUNK: &str = "vehicle_trunk_storage_10";

fn odd() -> String {
    "This save's vehicle lists are not written the way FurrVI expects, so the garage is read-only.".into()
}

// ---- the catalogue -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Kit {
    pub preset: String,
    /// The kit item's id, 8 hex digits; empty for a build the game defines no kit for, which FurrVI writes as a
    /// finished car (a vehicle record with the build's parts).
    pub kit: String,
    pub colour: String,
    pub rim: String,
    pub tyre: String,
    /// A build without a kit: its spec group and vehicle item (8 hex digits) and its record's part list.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub spec: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub item: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<String>,
    /// A build of FurrVI's own, made from one of the game's (whose preset it keeps) with other parts: the name a
    /// request picks it by, and what the picker calls it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
}

impl Kit {
    /// Written as a finished car rather than handed over as a kit.
    fn record(&self) -> bool {
        self.kit.is_empty()
    }
    /// What a request names this build by: its own key, else its kit, or its preset when it has none.
    /// A build of FurrVI's own. The game rebuilds a car that names a preset from that preset whenever it loads it
    /// (seen 2026-12-10: a part added to the black Police Montagne's record was gone after one session), so such a
    /// car is written with no preset, as the game writes a car the player has had built.
    fn own(&self) -> bool {
        !self.key.is_empty()
    }
    /// The preset a car of this build names.
    fn preset_id(&self) -> Option<u32> {
        if self.own() { Some(0) } else { hex(&self.preset) }
    }
    fn id(&self) -> &str {
        if !self.key.is_empty() {
            &self.key
        } else if self.record() {
            &self.preset
        } else {
            &self.kit
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Model {
    /// The model name's hash, 8 hex digits.
    pub hash: String,
    pub model: String,
    pub name: String,
    pub make: String,
    pub class: u8,
    pub kits: Vec<Kit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Class {
    pub id: u8,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub classes: Vec<Class>,
    pub models: Vec<Model>,
}

struct Index {
    all: Catalog,
    by_hash: HashMap<u32, usize>,
    by_item: HashMap<u32, usize>,
    by_kit: HashMap<u32, (usize, usize)>,
    by_preset: HashMap<u32, (usize, usize)>,
}

fn hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s.trim_start_matches("0x"), 16).ok()
}

fn item_of(model: &str) -> u32 {
    joaat(&format!("vehiclespec_{model}_base_spec_item"))
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let all: Catalog = serde_json::from_str(include_str!("garage.json")).expect("the garage catalogue");
        let mut ix = Index { by_hash: HashMap::new(), by_item: HashMap::new(), by_kit: HashMap::new(), by_preset: HashMap::new(), all };
        for (n, m) in ix.all.models.iter().enumerate() {
            ix.by_hash.insert(hex(&m.hash).unwrap_or(0), n);
            ix.by_item.insert(item_of(&m.model), n);
            for (k, kit) in m.kits.iter().enumerate() {
                if let Some(h) = hex(&kit.kit).filter(|_| !kit.record()) {
                    ix.by_kit.entry(h).or_insert((n, k));
                }
                if let Some(h) = hex(&kit.item) {
                    ix.by_item.insert(h, n);
                }
                ix.by_preset.entry(hex(&kit.preset).unwrap_or(0)).or_insert((n, k));
            }
        }
        ix
    })
}

/// Boats, aircraft, trains and unclassed models have no place in a car garage.
fn road(class: u8) -> bool {
    !matches!(class, 14 | 15 | 16 | 21 | 255)
}

/// What the garage can add or swap to: road models the game's data defines a kit for.
pub fn choices() -> Catalog {
    let all = &index().all;
    let mut models: Vec<Model> = all.models.iter().filter(|m| road(m.class) && !m.kits.is_empty()).cloned().collect();
    // the picker needs no part lists
    for k in models.iter_mut().flat_map(|m| m.kits.iter_mut()) {
        k.parts.clear();
    }
    let classes = all.classes.iter().filter(|c| models.iter().any(|m| m.class == c.id)).cloned().collect();
    Catalog { classes, models }
}

fn pick(model: &str, kit: &str) -> Result<(&'static Model, &'static Kit), String> {
    let ix = index();
    let m = hex(model).and_then(|h| ix.by_hash.get(&h)).map(|&n| &ix.all.models[n]).ok_or("That vehicle model is not in FurrVI's catalogue.")?;
    if !road(m.class) {
        return Err(format!("{} cannot be kept in a garage.", m.name));
    }
    let k = m.kits.iter().find(|k| k.id().eq_ignore_ascii_case(kit.trim_start_matches("0x"))).ok_or_else(|| format!("{} has no such kit.", m.name))?;
    if k.record() && (hex(&k.spec).is_none() || hex(&k.item).is_none() || k.parts.is_empty() || k.parts.iter().any(|p| hex(p).is_none())) {
        return Err(format!("{}: FurrVI's catalogue entry for this build is incomplete.", m.name));
    }
    Ok((m, k))
}

// ---- the inventory's lists, as text ------------------------------------------------------------

/// One column as the game wrote it: `{"$content":"int_array","$data":[..]}`, the same without `$data` when empty,
/// or a bare `[..]` of booleans. Elements are kept as their text.
#[derive(Debug, Clone)]
struct Col {
    span: (usize, usize),
    content: Option<String>,
    elems: Vec<String>,
}

impl Col {
    fn parse(t: &[u8], span: (usize, usize)) -> Result<Self, String> {
        let tok = &t[span.0..span.1];
        let text = |a: usize, b: usize| String::from_utf8_lossy(&tok[a..b]).into_owned();
        let list = |at: usize| -> Result<Vec<String>, String> { Ok(children(tok, at)?.iter().map(|c| text(c.1, c.2)).collect()) };
        let col = if tok.first() == Some(&b'[') {
            Col { span, content: None, elems: list(0)? }
        } else {
            let m = children(tok, 0)?;
            let content = m.first().filter(|c| c.0 == "$content").ok_or_else(odd)?;
            let elems = match m.get(1) {
                Some(d) if d.0 == "$data" && m.len() == 2 => list(d.1)?,
                None => vec![],
                _ => return Err(odd()),
            };
            Col { span, content: Some(text(content.1, content.2)), elems }
        };
        // FurrVI writes a column back whole, so it must be able to write this one exactly as it stands
        if col.emit().as_bytes() != tok {
            return Err(odd());
        }
        Ok(col)
    }

    fn emit(&self) -> String {
        let body = self.elems.join(",");
        match &self.content {
            None => format!("[{body}]"),
            Some(c) if self.elems.is_empty() => format!("{{\"$content\":{c}}}"),
            Some(c) => format!("{{\"$content\":{c},\"$data\":[{body}]}}"),
        }
    }

    fn ints(&self) -> Result<Vec<i64>, String> {
        self.elems.iter().map(|e| e.parse::<i64>().map_err(|_| odd())).collect()
    }
    fn int(&self, i: usize) -> Result<i64, String> {
        self.elems.get(i).and_then(|e| e.parse::<i64>().ok()).ok_or_else(odd)
    }
    fn hash(&self, i: usize) -> Result<u32, String> {
        self.int(i).map(|v| v as u32)
    }
    fn truth(&self, i: usize) -> bool {
        self.elems.get(i).is_some_and(|e| e == "true")
    }
}

/// Inventory 0's lists: the main list, the vehicle list, the parent columns of the others, the item registry
/// (`index << 4 | list`, in the order the game creates the items: a parent before its children) and the parent
/// table (the guids the parent columns index).
struct Lists {
    main: Vec<Col>,
    veh: Vec<Col>,
    other_guid: Vec<Col>,
    other_parent: Vec<Col>,
    registry: Col,
    parents: Col,
}

impl Lists {
    fn load(t: &[u8]) -> Result<Self, String> {
        let sec = hkey(SEC_INV);
        let (s, _) = find(t, &path(&[CODE, &sec, K_INVS, "0"]))?;
        let top = children(t, s)?;
        let member = |k: &str| top.iter().find(|c| c.0 == k).map(|c| (c.1, c.2)).ok_or_else(odd);
        let cols = |list: &str, keys: &[&str], exactly: bool| -> Result<Vec<Col>, String> {
            let m = children(t, member(list)?.0)?;
            if exactly && !m.iter().map(|c| c.0.as_str()).eq(keys.iter().copied()) {
                return Err(odd());
            }
            keys.iter()
                .map(|k| {
                    let c = m.iter().find(|c| c.0 == *k).ok_or_else(odd)?;
                    Col::parse(t, (c.1, c.2))
                })
                .collect()
        };
        let mut l = Lists {
            main: cols(K_MAIN, &MAIN_KEYS, true)?,
            veh: cols(K_VEHS, &VEH_KEYS, true)?,
            other_guid: Vec::new(),
            other_parent: Vec::new(),
            registry: Col::parse(t, member(K_ITEMS)?)?,
            parents: Col::parse(t, member(K_PARENTS)?)?,
        };
        for o in OTHER_LISTS {
            let mut c = cols(o, &[K_GUID, K_PARENT], false)?;
            l.other_parent.push(c.pop().unwrap());
            l.other_guid.push(c.pop().unwrap());
        }
        let even = |c: &[Col]| c.iter().all(|x| x.elems.len() == c[0].elems.len());
        if !even(&l.main) || !even(&l.veh) || l.other_guid.iter().zip(&l.other_parent).any(|(g, p)| g.elems.len() != p.elems.len()) {
            return Err("The save's inventory columns differ in length.".into());
        }
        Ok(l)
    }

    /// The section text with every column written back.
    fn store(&self, t: &[u8]) -> Vec<u8> {
        let mut cols: Vec<&Col> = self.main.iter().chain(&self.veh).chain(&self.other_parent).chain([&self.registry, &self.parents]).collect();
        cols.sort_by_key(|c| c.span.0);
        let mut out = Vec::with_capacity(t.len() + 1024);
        let mut at = 0;
        for c in cols {
            out.extend_from_slice(&t[at..c.span.0]);
            out.extend_from_slice(c.emit().as_bytes());
            at = c.span.1;
        }
        out.extend_from_slice(&t[at..]);
        out
    }

    fn n_main(&self) -> usize {
        self.main[0].elems.len()
    }
    fn n_veh(&self) -> usize {
        self.veh[0].elems.len()
    }

    /// The parent column of every list: main, vehicles, then the others.
    fn parent_cols(&mut self) -> Vec<&mut Col> {
        let (main, veh) = (&mut self.main[1], &mut self.veh[V_PARENT]);
        [main, veh].into_iter().chain(self.other_parent.iter_mut()).collect()
    }

    /// Index of a guid in the parent table, appended when it is not there yet.
    fn parent_slot(&mut self, guid: i64) -> usize {
        let g = guid.to_string();
        match self.parents.elems.iter().position(|e| *e == g) {
            Some(p) => p,
            None => {
                self.parents.elems.push(g);
                self.parents.elems.len() - 1
            }
        }
    }

    /// A guid no row uses and the save as opened never wrote, in the family (high 32 bits) of `like`, counting up
    /// from that family's highest.
    fn fresh_guid(&self, taken: &HashMap<i64, u32>, like: i64) -> Result<i64, String> {
        let mut used = HashSet::new();
        for c in [&self.main[0], &self.veh[0], &self.parents].into_iter().chain(&self.other_guid) {
            used.extend(c.ints()?);
        }
        let hi = (like as u64) >> 32;
        let mut g = used.iter().filter(|&&x| (x as u64) >> 32 == hi).copied().max().unwrap_or(like) as u64;
        loop {
            g = g.wrapping_add(1);
            if g >> 32 != hi {
                return Err("No free item id is left in the save.".into());
            }
            if !used.contains(&(g as i64)) && !taken.contains_key(&(g as i64)) {
                return Ok(g as i64);
            }
        }
    }

    /// Adds a main-list row, registered after everything that exists; returns its guid.
    fn push_main(&mut self, taken: &HashMap<i64, u32>, like: i64, parent: usize, item: u32, slot: u32) -> Result<i64, String> {
        let g = self.fresh_guid(taken, like)?;
        let row = self.n_main();
        for (c, v) in self.main.iter_mut().zip([g.to_string(), parent.to_string(), item.to_string(), slot.to_string(), "1".into(), "true".into()]) {
            c.elems.push(v);
        }
        self.registry.elems.push(((row << 4) | 1).to_string());
        Ok(g)
    }

    /// Takes main-list rows and at most one vehicle row out: their columns, their registry entries (renumbering
    /// the rest) and their guids in the parent table (renumbering every parent column). Nothing left may be
    /// parented to them.
    fn delete(&mut self, main_rows: &[usize], veh_row: Option<usize>) -> Result<(), String> {
        let mut rows: Vec<usize> = main_rows.to_vec();
        rows.sort_unstable();
        rows.dedup();
        let mut gone: HashSet<String> = rows.iter().map(|&r| self.main[0].elems[r].clone()).collect();
        if let Some(v) = veh_row {
            gone.insert(self.veh[0].elems[v].clone());
        }
        let dead: Vec<usize> = (0..self.parents.elems.len()).filter(|&p| gone.contains(&self.parents.elems[p])).collect();
        for &r in rows.iter().rev() {
            for c in self.main.iter_mut() {
                c.elems.remove(r);
            }
        }
        if let Some(v) = veh_row {
            for c in self.veh.iter_mut() {
                c.elems.remove(v);
            }
        }
        let mut reg = Vec::with_capacity(self.registry.elems.len());
        for e in &self.registry.elems {
            let v: usize = e.parse().map_err(|_| odd())?;
            let (idx, list) = (v >> 4, v & 15);
            let idx = match list {
                1 if rows.binary_search(&idx).is_ok() => continue,
                1 => idx - rows.partition_point(|&r| r < idx),
                2 if veh_row == Some(idx) => continue,
                2 => idx - veh_row.is_some_and(|r| r < idx) as usize,
                _ => idx,
            };
            reg.push(((idx << 4) | list).to_string());
        }
        self.registry.elems = reg;
        for c in self.parent_cols() {
            for e in c.elems.iter_mut() {
                let p: i64 = e.parse().map_err(|_| odd())?;
                if p < 0 {
                    continue;
                }
                if dead.binary_search(&(p as usize)).is_ok() {
                    return Err("Internal error: something is still kept in a vehicle being taken out; nothing was written.".into());
                }
                let shift = dead.partition_point(|&d| d < p as usize);
                if shift > 0 {
                    *e = (p - shift as i64).to_string();
                }
            }
        }
        for &p in dead.iter().rev() {
            self.parents.elems.remove(p);
        }
        Ok(())
    }
}

/// The lists as numbers, for looking things up.
struct View {
    mg: Vec<i64>,
    mp: Vec<i64>,
    mi: Vec<u32>,
    ms: Vec<u32>,
    vg: Vec<i64>,
    vp: Vec<i64>,
    og: Vec<Vec<i64>>,
    op: Vec<Vec<i64>>,
    parents: Vec<i64>,
}

impl View {
    fn of(l: &Lists) -> Result<Self, String> {
        let hashes = |c: &Col| -> Result<Vec<u32>, String> { Ok(c.ints()?.into_iter().map(|v| v as u32).collect()) };
        Ok(View {
            mg: l.main[0].ints()?,
            mp: l.main[1].ints()?,
            mi: hashes(&l.main[2])?,
            ms: hashes(&l.main[3])?,
            vg: l.veh[0].ints()?,
            vp: l.veh[V_PARENT].ints()?,
            og: l.other_guid.iter().map(|c| c.ints()).collect::<Result<_, _>>()?,
            op: l.other_parent.iter().map(|c| c.ints()).collect::<Result<_, _>>()?,
            parents: l.parents.ints()?,
        })
    }
    fn slot(&self, guid: i64) -> Option<i64> {
        self.parents.iter().position(|&g| g == guid).map(|p| p as i64)
    }
    fn main_row(&self, guid: i64) -> Option<usize> {
        self.mg.iter().position(|&g| g == guid)
    }
    /// The main-list row a parent index names.
    fn row_at(&self, parent: i64) -> Option<usize> {
        self.main_row(*self.parents.get(usize::try_from(parent).ok()?)?)
    }
    fn main_parent(&self, row: usize) -> Option<usize> {
        self.row_at(self.mp[row]).filter(|&p| p != row)
    }
    /// Main-list rows parented to `guid`.
    fn main_kids(&self, guid: i64) -> Vec<usize> {
        match self.slot(guid) {
            Some(p) => (0..self.mg.len()).filter(|&r| self.mp[r] == p && self.mg[r] != guid).collect(),
            None => vec![],
        }
    }
    /// Whether any row of any list is parented to `guid`.
    fn holds(&self, guid: i64) -> bool {
        match self.slot(guid) {
            Some(p) => (0..self.mg.len()).any(|r| self.mp[r] == p && self.mg[r] != guid) || self.vp.contains(&p) || self.op.iter().any(|c| c.contains(&p)),
            None => false,
        }
    }
}

// ---- the vehicle records -----------------------------------------------------------------------

struct Rec {
    id: u32,
    span: (usize, usize),
    model: u32,
    plate: String,
    /// The head's 16-bit value after the model, and the plate as written.
    seed: u16,
    plate_raw: Option<[u8; 8]>,
    /// The parts it is built from, as written.
    parts: Vec<u32>,
    blob: Vec<u8>,
}

/// A record with its part list replaced and everything else it holds (paint, state, plate) kept as written.
/// None when the record is not laid out as expected.
fn reparted(old: &[u8], parts: &[u32]) -> Option<Vec<u8>> {
    if old.len() < 38 || u32_at(old, 0) as usize != old.len() {
        return None;
    }
    let mut b = old[..26].to_vec();
    let (mut o, mut done) = (26, false);
    loop {
        if o + 12 > old.len() {
            return None;
        }
        let (ty, size) = (u32_at(old, o), u32_at(old, o + 4) as usize);
        if ty == u32::MAX {
            b.extend_from_slice(&old[o..]);
            break;
        }
        if o + 12 + size > old.len() {
            return None;
        }
        if ty == 1 && !done {
            for w in [1, 4 + 4 * parts.len() as u32, u32_at(old, o + 8), parts.len() as u32] {
                b.extend_from_slice(&w.to_le_bytes());
            }
            parts.iter().for_each(|x| b.extend_from_slice(&x.to_le_bytes()));
            done = true;
        } else {
            b.extend_from_slice(&old[o..o + 12 + size]);
        }
        o += 12 + size;
    }
    if !done || old.len() - o != 12 {
        return None;
    }
    let n = b.len() as u32;
    b[..4].copy_from_slice(&n.to_le_bytes());
    Some(b)
}

/// The part list of a record: chunk 1, a count and that many part ids.
fn blob_parts(b: &[u8]) -> Vec<u32> {
    let mut o = 26;
    while o + 12 <= b.len() {
        let (ty, size) = (u32_at(b, o), u32_at(b, o + 4) as usize);
        if ty == u32::MAX {
            break;
        }
        if ty == 1 && size >= 4 && o + 12 + size <= b.len() {
            let n = u32_at(b, o + 12) as usize;
            if 4 + 4 * n <= size {
                return (0..n).map(|i| u32_at(b, o + 16 + 4 * i)).collect();
            }
        }
        o += 12 + size;
    }
    Vec::new()
}

/// The plate chunk's 8 bytes, as written.
fn blob_plate(b: &[u8]) -> Option<[u8; 8]> {
    let mut o = 26;
    while o + 12 <= b.len() {
        let (ty, size) = (u32_at(b, o), u32_at(b, o + 4) as usize);
        if ty == u32::MAX {
            break;
        }
        if ty == 7 && size == 8 && o + 20 <= b.len() {
            return b[o + 12..o + 20].try_into().ok();
        }
        o += 12 + size;
    }
    None
}

/// A finished car's record, as the game writes one for a car nothing has happened to: the head (length, 0, 10, 1,
/// spec group, model, the 16-bit value), the part list (chunk 1), the plate (chunk 7) and the end mark.
fn build_blob(group: u32, model: u32, seed: u16, parts: &[u32], plate: &[u8; 8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(64 + 4 * parts.len());
    let words = |b: &mut Vec<u8>, w: &[u32]| w.iter().for_each(|x| b.extend_from_slice(&x.to_le_bytes()));
    words(&mut b, &[0, 0, 10, 1, group, model]);
    b.extend_from_slice(&seed.to_le_bytes());
    words(&mut b, &[1, 4 + 4 * parts.len() as u32, 0, parts.len() as u32]);
    words(&mut b, parts);
    words(&mut b, &[7, 8, 0]);
    b.extend_from_slice(plate);
    words(&mut b, &[u32::MAX, 0, 0]);
    let n = b.len() as u32;
    b[..4].copy_from_slice(&n.to_le_bytes());
    b
}

/// A record element as the game writes it: id and checksum (CRC-32 of the blob) unsigned, the blob as bytes.
fn record_text(id: u32, blob: &[u8]) -> String {
    let mut crc = flate2::Crc::new();
    crc.update(blob);
    let data: Vec<String> = blob.iter().map(|b| b.to_string()).collect();
    format!("{{\"{K_REC_ID}\":{id},\"$0x68c27e33\":1,\"$0x5405a4f4\":{},\"{K_REC_BLOB}\":{{\"$content\":\"char_array\",\"$data\":[{}]}}}}", crc.sum(), data.join(","))
}

/// The vehicles section with record `id` written as `blob`: in its place when it exists, else added at the end.
fn put_record(t: &[u8], id: u32, blob: &[u8]) -> Result<Vec<u8>, String> {
    let text = record_text(id, blob);
    let recs = records(t)?;
    let (s, e) = match recs.iter().find(|r| r.id == id) {
        Some(r) => r.span,
        None => {
            let sec = hkey(SEC_VEH);
            let (a, b) = find(t, &path(&[CODE, &sec, K_RECS]))?;
            if t[a] != b'[' || t[b - 1] != b']' {
                return Err(bad());
            }
            let mut out = t[..b - 1].to_vec();
            if !recs.is_empty() {
                out.push(b',');
            }
            out.extend_from_slice(text.as_bytes());
            out.extend_from_slice(&t[b - 1..]);
            return Ok(out);
        }
    };
    let mut out = t[..s].to_vec();
    out.extend_from_slice(text.as_bytes());
    out.extend_from_slice(&t[e..]);
    Ok(out)
}

/// A record id nothing in the save uses.
fn fresh_record_id(veh: &[u8], counts: &HashMap<i64, u32>) -> Result<u32, String> {
    let ids: HashSet<u32> = records(veh)?.iter().map(|r| r.id).collect();
    (0..64).map(|_| random()).find(|&x| x != 0 && !ids.contains(&x) && count32(counts, x) == 0).ok_or_else(|| "No free vehicle record id was found.".into())
}

/// A plate in the game's pattern: two letters and a digit, two spaces, two digits and a letter.
fn new_plate() -> [u8; 8] {
    let r = random();
    let l = |n: u32| b'A' + ((r >> n) % 26) as u8;
    let d = |n: u32| b'0' + ((r >> n) % 10) as u8;
    [l(0), l(5), d(10), b' ', b' ', d(14), d(18), l(22)]
}

/// Model and plate of a record's blob: a 26-byte head (the model at 20), then chunks of `type, size, third` and
/// `size` bytes up to type ffffffff; chunk 7 is the plate.
fn blob_facts(b: &[u8]) -> Option<(u32, String)> {
    if b.len() < 38 || u32_at(b, 0) as usize != b.len() {
        return None;
    }
    let (mut o, mut plate) = (26, String::new());
    while o + 12 <= b.len() {
        let (ty, size) = (u32_at(b, o), u32_at(b, o + 4) as usize);
        if ty == u32::MAX {
            break;
        }
        if ty == 7 && size == 8 && o + 20 <= b.len() {
            plate = b[o + 12..o + 20].iter().map(|&c| if c.is_ascii_graphic() { c as char } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
        }
        o += 12 + size;
    }
    Some((u32_at(b, 20), plate))
}

fn records(t: &[u8]) -> Result<Vec<Rec>, String> {
    let sec = hkey(SEC_VEH);
    let (s, _) = find(t, &path(&[CODE, &sec, K_RECS]))?;
    let mut out = Vec::new();
    for (_, a, b) in children(t, s)? {
        let v: Value = serde_json::from_slice(&t[a..b]).map_err(|_| bad())?;
        let id = v[K_REC_ID].as_i64().ok_or_else(bad)? as u32;
        let blob: Vec<u8> = data_of(v.get(K_REC_BLOB)).iter().map(|x| x.as_u64().unwrap_or(0) as u8).collect();
        let (model, plate) = blob_facts(&blob).unwrap_or((0, String::new()));
        let seed = if blob.len() >= 26 { u16::from_le_bytes([blob[24], blob[25]]) } else { 0 };
        out.push(Rec { id, span: (a, b), model, plate, seed, plate_raw: blob_plate(&blob), parts: blob_parts(&blob), blob });
    }
    Ok(out)
}

/// The vehicles section without the record `id`.
fn drop_record(t: &[u8], id: u32) -> Result<Vec<u8>, String> {
    let recs = records(t)?;
    let k = recs.iter().position(|r| r.id == id).ok_or("Internal error: the vehicle's record is missing; nothing was written.")?;
    let (s, e) = match (k, recs.get(k + 1)) {
        (0, Some(next)) => (recs[0].span.0, next.span.0),
        (0, None) => recs[0].span,
        _ => (recs[k - 1].span.1, recs[k].span.1),
    };
    let mut out = t[..s].to_vec();
    out.extend_from_slice(&t[e..]);
    Ok(out)
}

// ---- reading -----------------------------------------------------------------------------------

/// How often each whole number is written anywhere in the save (outside strings).
fn number_counts<'a>(secs: impl Iterator<Item = &'a [u8]>) -> HashMap<i64, u32> {
    let mut m = HashMap::new();
    for s in secs {
        let mut i = 0;
        while i < s.len() {
            match s[i] {
                b'"' => i = skip_str(s, i).unwrap_or(s.len()),
                b'-' | b'0'..=b'9' => {
                    let st = i;
                    i += 1;
                    while i < s.len() && (s[i].is_ascii_digit() || matches!(s[i], b'.' | b'e' | b'E' | b'+' | b'-')) {
                        i += 1;
                    }
                    if let Some(v) = std::str::from_utf8(&s[st..i]).ok().and_then(|x| x.parse::<i64>().ok()) {
                        *m.entry(v).or_insert(0) += 1;
                    }
                }
                _ => i += 1,
            }
        }
    }
    m
}

/// Times a 32-bit value is written, signed or unsigned.
fn count32(counts: &HashMap<i64, u32>, v: u32) -> u32 {
    let unsigned = counts.get(&(v as i64)).copied().unwrap_or(0);
    let signed = if v >= 0x8000_0000 { counts.get(&(v as i32 as i64)).copied().unwrap_or(0) } else { 0 };
    unsigned + signed
}

fn property_label(h: u32) -> String {
    const KNOWN: [(&str, &str); 8] = [
        ("property_salton_garage", "Salton garage"),
        ("property_starlet_garage", "Starlet garage"),
        ("property_washington_beach_garage", "Washington Beach garage"),
        ("property_stockyard_garage", "Stockyard garage"),
        ("property_bil_penthouse", "Penthouse"),
        ("property_apartment_bayside", "Bayside apartment"),
        ("property_jason_safehouse", "Jason's safehouse"),
        ("property_motel_portgellhorn", "Port Gellhorn motel"),
    ];
    KNOWN.iter().find(|(n, _)| joaat(n) == h).map(|(_, l)| l.to_string()).unwrap_or_else(|| format!("Property {h:08x}"))
}

fn spot_hash(k: usize) -> u32 {
    joaat(&format!("slotid_vehicle_{k}"))
}
fn spot_of(h: u32) -> Option<usize> {
    (0..32).find(|&k| spot_hash(k) == h)
}

/// A garage of a property the save holds: `garage_NN` takes NN vehicles.
struct Spot {
    guid: i64,
    property: u32,
    capacity: usize,
    used: Vec<usize>,
}

impl Spot {
    /// Free spots FurrVI can write: the column that holds a spot is only seen with ids below 2^31.
    fn free(&self) -> Vec<usize> {
        (0..self.capacity).filter(|k| !self.used.contains(k) && spot_hash(*k) < 0x8000_0000).collect()
    }
}

fn garage_capacity(item: u32) -> Option<usize> {
    (1..=10).find(|n| joaat(&format!("garage_{n:02}")) == item)
}

fn spots(l: &Lists, v: &View) -> Result<Vec<Spot>, String> {
    let (container, property, storage) = (joaat("slotid_garage_container"), joaat("slotid_property"), joaat("property_storage"));
    let mut out = Vec::new();
    for r in 0..v.mg.len() {
        let Some(capacity) = garage_capacity(v.mi[r]) else { continue };
        let Some(c) = v.main_parent(r).filter(|&c| v.ms[c] == container) else { continue };
        let Some(p) = v.main_parent(c).filter(|&p| v.ms[p] == property) else { continue };
        if v.main_parent(p).map(|s| v.mi[s]) != Some(storage) {
            continue;
        }
        let (prop, here) = (v.mi[p], v.slot(v.mg[r]));
        let mut used = Vec::new();
        for i in 0..v.vg.len() {
            // parked here, or out with this spot as its home
            let parked = here == Some(v.vp[i]);
            let home = l.veh[V_PROP].hash(i)? == prop;
            for h in [parked.then(|| l.veh[V_SLOT].hash(i)), home.then(|| l.veh[V_SPOT].hash(i))].into_iter().flatten() {
                if let Some(k) = spot_of(h?) {
                    used.push(k);
                }
            }
        }
        out.push(Spot { guid: v.mg[r], property: prop, capacity, used });
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Vehicle {
    /// The vehicle's guid; empty for one that is only parked in the world.
    pub id: String,
    pub name: String,
    pub make: String,
    pub model: String,
    pub plate: String,
    /// personal, garage, delivery, impound, story or world.
    pub kind: String,
    pub place: String,
    /// The garage it is parked in (a garage's id), when it is in one FurrVI can add to.
    pub garage: Option<String>,
    pub colour: Option<String>,
    /// The game has built it (it has a record); else it is still a kit.
    pub built: bool,
    pub can_edit: bool,
    pub remove_blocker: Option<String>,
    pub caution: Option<String>,
    /// What the mod shop can change on it: empty for a vehicle the game has not built yet.
    pub mods: Vec<mods::ModSlot>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Garage {
    pub id: String,
    pub label: String,
    pub capacity: usize,
    pub free: usize,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GarageState {
    pub vehicles: Vec<Vehicle>,
    pub garages: Vec<Garage>,
    /// Why the garage cannot be read or edited, when it cannot.
    pub blocker: Option<String>,
}

fn names(model: Option<&Model>, hash: u32) -> (String, String, String) {
    match model {
        Some(m) => (m.name.clone(), m.make.clone(), m.model.clone()),
        None => (format!("Unknown model {hash:08x}"), String::new(), String::new()),
    }
}

/// Why vehicle row `i` cannot be taken out, if it cannot.
fn remove_blocker(l: &Lists, v: &View, counts: &HashMap<i64, u32>, has_record: bool, i: usize) -> Result<Option<String>, String> {
    if l.veh[V_EQUIPPED].truth(i) {
        return Ok(Some("A character's personal vehicle can be swapped, not removed.".into()));
    }
    let guid = v.vg[i];
    let trunk = joaat("slotid_trunk");
    for r in v.main_kids(guid) {
        if v.holds(v.mg[r]) {
            return Ok(Some(if v.ms[r] == trunk { "Its trunk holds something: empty it in the game first." } else { "One of its parts holds something FurrVI doesn't know." }.into()));
        }
    }
    if v.vp.iter().chain(v.op.iter().flatten()).any(|&p| Some(p) == v.slot(guid)) {
        return Ok(Some("Something FurrVI doesn't know is kept in it.".into()));
    }
    if count32(counts, l.veh[V_SERIAL].hash(i)?) != 1 {
        return Ok(Some("The story or the world tracks this vehicle, so it stays.".into()));
    }
    let key = l.veh[V_KEY].hash(i)?;
    if key != 0 && (!has_record || count32(counts, key) != 2) {
        return Ok(Some("Its record is referenced elsewhere in the save.".into()));
    }
    for g in std::iter::once(guid).chain(v.main_kids(guid).into_iter().map(|r| v.mg[r])) {
        let expected = 1 + v.slot(g).is_some() as u32;
        if counts.get(&g).copied().unwrap_or(0) != expected {
            return Ok(Some("Something else in the save refers to this vehicle.".into()));
        }
    }
    Ok(None)
}

fn read(inv: &[u8], veh: &[u8], counts: &HashMap<i64, u32>) -> Result<GarageState, String> {
    let l = Lists::load(inv)?;
    let v = View::of(&l)?;
    let recs = records(veh)?;
    let ix = index();
    let garages = spots(&l, &v)?;
    let (personal, exclusive, lucia, jason) = (joaat("vehicle_storage_personal"), joaat("vehicle_storage_exclusive"), joaat("player_lucia"), joaat("player_jason"));
    let mut vehicles = Vec::new();
    let mut keys = HashSet::new();
    for i in 0..l.n_veh() {
        let (item, key) = (l.veh[V_ITEM].hash(i)?, l.veh[V_KEY].hash(i)?);
        let rec = recs.iter().find(|r| key != 0 && r.id == key);
        keys.insert(key);
        let by_item = ix.by_item.get(&item).map(|&n| &ix.all.models[n]);
        let model = rec.and_then(|r| ix.by_hash.get(&r.model)).map(|&n| &ix.all.models[n]).or(by_item);
        let (name, make, model_name) = names(model, rec.map(|r| r.model).unwrap_or(item));
        let parent = v.row_at(v.vp[i]);
        let prop = l.veh[V_PROP].hash(i)?;
        let owner = l.veh[V_OWNER].hash(i)?;
        let who = if owner == lucia { Some("Lucia") } else if owner == jason { Some("Jason") } else { None };
        let (kind, place, caution) = match parent.map(|p| v.mi[p]) {
            Some(p) if p == personal => ("personal", who.map(|w| format!("{w}'s personal vehicle")).unwrap_or_else(|| "Personal vehicle".into()), Some("The story may expect this character's own vehicle.".to_string())),
            Some(p) if garage_capacity(p).is_some() => {
                let spot = spot_of(l.veh[V_SLOT].hash(i)?).map(|k| format!(", spot {}", k + 1)).unwrap_or_default();
                ("garage", format!("{}{spot}", property_label(if prop != 0 { prop } else { garages.iter().find(|g| Some(g.guid) == parent.map(|p| v.mg[p])).map(|g| g.property).unwrap_or(0) })), None)
            }
            Some(p) if p == exclusive => ("delivery", if prop != 0 { format!("Special vehicle, kept at {}", property_label(prop)) } else { "Special vehicle".into() }, None),
            Some(p) if p == joaat("garage_impound_01") || p == joaat("garage_impound_02") => ("impound", "Impound".into(), None),
            _ => ("story", "Story vehicle".into(), Some("A mission may expect this exact vehicle.".to_string())),
        };
        // the kit it was built from says its colour
        let preset = l.veh[V_PRESET].hash(i)?;
        let kit = v.main_kids(v.vg[i]).into_iter().find_map(|r| ix.by_kit.get(&v.mi[r])).or_else(|| ix.by_preset.get(&preset).filter(|_| preset != 0));
        vehicles.push(Vehicle {
            id: v.vg[i].to_string(),
            name,
            make,
            model: model_name,
            plate: rec.map(|r| r.plate.clone()).unwrap_or_default(),
            kind: kind.into(),
            place,
            garage: parent.map(|p| v.mg[p]).filter(|g| kind == "garage" && garages.iter().any(|s| s.guid == *g)).map(|g| g.to_string()),
            colour: kit.map(|&(m, k)| ix.all.models[m].kits[k].colour.clone()),
            built: rec.is_some(),
            can_edit: true,
            remove_blocker: remove_blocker(&l, &v, counts, rec.is_some(), i)?,
            caution,
            mods: rec.map(|r| mods::shop(item, &r.parts)).unwrap_or_default(),
        });
    }
    for r in recs.iter().filter(|r| !keys.contains(&r.id)) {
        let (name, make, model) = names(ix.by_hash.get(&r.model).map(|&n| &ix.all.models[n]), r.model);
        vehicles.push(Vehicle { name, make, model, plate: r.plate.clone(), kind: "world".into(), place: "Parked in the world".into(), built: true, ..Default::default() });
    }
    let garages = garages.iter().map(|g| Garage { id: g.guid.to_string(), label: property_label(g.property), capacity: g.capacity, free: g.free().len() }).collect();
    Ok(GarageState { vehicles, garages, blocker: None })
}

pub fn state(j: &Jsav) -> GarageState {
    let got = (|| {
        let counts = number_counts(j.secs.iter().map(|s| s.as_slice()));
        read(&j.secs[j.sec(SEC_INV)?], &j.secs[j.sec(SEC_VEH)?], &counts)
    })();
    got.unwrap_or_else(|e| GarageState { blocker: Some(e), ..Default::default() })
}

// ---- editing -----------------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Swap {
    /// The vehicle's guid.
    pub vehicle: String,
    /// The new model's hash and kit, 8 hex digits each.
    pub model: String,
    pub kit: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Add {
    /// The garage's guid.
    pub garage: String,
    pub model: String,
    pub kit: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GarageEdits {
    #[serde(default)]
    pub swaps: Vec<Swap>,
    #[serde(default)]
    pub removes: Vec<String>,
    #[serde(default)]
    pub adds: Vec<Add>,
    #[serde(default)]
    pub mods: Vec<ModEdit>,
}

/// One mod shop change: an option of a part group fitted on a vehicle.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ModEdit {
    /// The vehicle's guid.
    pub vehicle: String,
    /// The part group, as the vehicle's mod list numbers it.
    pub group: usize,
    /// The option's part id, 8 hex digits; empty to leave the group empty.
    pub part: String,
}

impl GarageEdits {
    pub fn is_empty(&self) -> bool {
        self.swaps.is_empty() && self.removes.is_empty() && self.adds.is_empty() && self.mods.is_empty()
    }
}

/// The two sections the garage edits, and the number counts of the whole save as it was opened.
struct Work {
    inv: Vec<u8>,
    veh: Vec<u8>,
    counts: HashMap<i64, u32>,
}

fn random() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.finish() as u32
}

fn vehicle_row(v: &View, id: &str) -> Result<usize, String> {
    let g: i64 = id.parse().map_err(|_| "Bad vehicle id.")?;
    v.vg.iter().position(|&x| x == g).ok_or_else(|| "That vehicle is no longer in the save.".into())
}

fn label(l: &Lists, recs: &[Rec], i: usize) -> Result<String, String> {
    let ix = index();
    let key = l.veh[V_KEY].hash(i)?;
    let rec = recs.iter().find(|r| key != 0 && r.id == key);
    let model = rec.and_then(|r| ix.by_hash.get(&r.model)).or_else(|| ix.by_item.get(&l.veh[V_ITEM].hash(i).unwrap_or(0))).map(|&n| &ix.all.models[n]);
    let name = model.map(|m| m.name.clone()).unwrap_or_else(|| "vehicle".into());
    Ok(match rec.map(|r| r.plate.as_str()).filter(|p| !p.is_empty()) {
        Some(p) => format!("{name} ({p})"),
        None => name,
    })
}

/// The record of a build without a kit.
fn record_blob(m: &Model, k: &Kit, seed: u16, plate: &[u8; 8]) -> Result<Vec<u8>, String> {
    let parts = k.parts.iter().map(|p| hex(p).ok_or_else(bad)).collect::<Result<Vec<u32>, String>>()?;
    Ok(build_blob(hex(&k.spec).ok_or_else(bad)?, hex(&m.hash).ok_or_else(bad)?, seed, &parts, plate))
}

/// The kit and registration of a vehicle the game is yet to build, parented to it.
fn kit_rows(l: &mut Lists, taken: &HashMap<i64, u32>, vehicle: i64, m: &Model, k: &Kit) -> Result<(), String> {
    let p = l.parent_slot(vehicle);
    l.push_main(taken, vehicle, p, hex(&k.kit).ok_or_else(bad)?, joaat(&format!("slotid_vmod_{}_base_kits", m.model)))?;
    l.push_main(taken, vehicle, p, REGISTRATION, joaat("slotid_registration"))?;
    Ok(())
}

fn swap(w: &mut Work, s: &Swap, log: &mut Vec<String>) -> Result<(), String> {
    let (m, k) = pick(&s.model, &s.kit)?;
    let mut l = Lists::load(&w.inv)?;
    let v = View::of(&l)?;
    let i = vehicle_row(&v, &s.vehicle)?;
    let recs = records(&w.veh)?;
    let was = label(&l, &recs, i)?;
    let (guid, key) = (v.vg[i], l.veh[V_KEY].hash(i)?);
    let trunk = joaat("slotid_trunk");
    // everything it was built from goes; its trunk, and what is in it, stays
    let parts: Vec<usize> = v.main_kids(guid).into_iter().filter(|&r| v.ms[r] != trunk).collect();
    if k.record() {
        // the same model, with exactly this build's parts (two builds can share a preset)
        let want: Vec<u32> = k.parts.iter().filter_map(|p| hex(p)).collect();
        let built = recs.iter().any(|r| key != 0 && r.id == key && Some(r.model) == hex(&m.hash) && r.parts == want);
        if built && parts.is_empty() && Some(l.veh[V_ITEM].hash(i)?) == hex(&k.item) && Some(l.veh[V_PRESET].hash(i)?) == k.preset_id() {
            return Ok(()); // already this build
        }
    } else {
        let (kit, slot) = (hex(&k.kit).ok_or_else(bad)?, joaat(&format!("slotid_vmod_{}_base_kits", m.model)));
        if key == 0 && l.veh[V_ITEM].hash(i)? == item_of(&m.model) && parts.iter().any(|&r| v.mi[r] == kit && v.ms[r] == slot) {
            return Ok(()); // already that kit, not built yet
        }
    }
    for &r in &parts {
        if v.holds(v.mg[r]) {
            return Err(format!("{was}: one of its parts holds something FurrVI doesn't know, so it is left alone."));
        }
        if w.counts.get(&v.mg[r]).copied().unwrap_or(0) != 1 + v.slot(v.mg[r]).is_some() as u32 {
            return Err(format!("{was}: something else in the save refers to one of its parts, so it is left alone."));
        }
    }
    if key != 0 && (!recs.iter().any(|r| r.id == key) || count32(&w.counts, key) != 2) {
        return Err(format!("{was}: its record is referenced elsewhere in the save, so it is left alone."));
    }
    l.delete(&parts, None)?;
    let bits = l.veh[V_BITS].int(i)? & PERSONAL_BIT;
    if k.record() {
        // a finished car: its record (the same one, keeping its plate, when it has one) holds the build's parts
        let old = recs.iter().find(|r| key != 0 && r.id == key);
        let rid = match old {
            Some(r) => r.id,
            None => fresh_record_id(&w.veh, &w.counts)?,
        };
        let seed = old.map(|r| r.seed).unwrap_or(random() as u16 & 0x7fff);
        let plate = old.and_then(|r| r.plate_raw).unwrap_or_else(new_plate);
        // a build of our own on a car of this model keeps what the game wrote about it (its paint among it)
        let want: Vec<u32> = k.parts.iter().map(|p| hex(p).ok_or_else(bad)).collect::<Result<_, String>>()?;
        let kept = old.filter(|r| k.own() && Some(r.model) == hex(&m.hash)).and_then(|r| reparted(&r.blob, &want));
        let blob = match kept {
            Some(b) => b,
            None => record_blob(m, k, seed, &plate)?,
        };
        w.veh = put_record(&w.veh, rid, &blob)?;
        l.veh[V_ITEM].elems[i] = hex(&k.item).ok_or_else(bad)?.to_string();
        l.veh[V_KEY].elems[i] = (rid as i32).to_string();
        l.veh[V_BITS].elems[i] = (bits | BUILT_BIT).to_string();
        l.veh[V_PRESET].elems[i] = (k.preset_id().ok_or_else(bad)? as i32).to_string();
        w.inv = l.store(&w.inv);
    } else {
        kit_rows(&mut l, &w.counts, guid, m, k)?;
        l.veh[V_ITEM].elems[i] = item_of(&m.model).to_string();
        l.veh[V_KEY].elems[i] = "0".into();
        l.veh[V_BITS].elems[i] = bits.to_string();
        l.veh[V_PRESET].elems[i] = "0".into();
        w.inv = l.store(&w.inv);
        if key != 0 {
            w.veh = drop_record(&w.veh, key)?;
        }
    }
    log.push(format!("Garage: {was} → {} {}", m.make, m.name).replace("  ", " "));
    Ok(())
}

/// Fits a mod: the vehicle's record lists the new part in the old one's place, and the inventory row of a bought
/// mod follows it (a part vehicles come with has no row). A vehicle that names a preset is rebuilt from it when
/// the game loads it, so a modded one names none, as a car the player has had built.
fn fit_mod(w: &mut Work, e: &ModEdit, log: &mut Vec<String>) -> Result<(), String> {
    let mut l = Lists::load(&w.inv)?;
    let v = View::of(&l)?;
    let i = vehicle_row(&v, &e.vehicle)?;
    let recs = records(&w.veh)?;
    let was = label(&l, &recs, i)?;
    let (guid, key, item) = (v.vg[i], l.veh[V_KEY].hash(i)?, l.veh[V_ITEM].hash(i)?);
    let rec = recs.iter().find(|r| key != 0 && r.id == key).ok_or_else(|| format!("{was}: the game has not built this vehicle yet, so it has no parts to change. Drive it once in game first."))?;
    let part = if e.part.is_empty() { None } else { Some(hex(&e.part).ok_or_else(bad)?) };
    let mut parts = rec.parts.clone();
    let Some(ch) = mods::fit(item, &mut parts, e.group, part).map_err(|x| format!("{was}: {x}"))? else { return Ok(()) };
    let blob = reparted(&rec.blob, &parts).ok_or_else(|| format!("{was}: its record is not laid out as expected; nothing was changed."))?;
    w.veh = put_record(&w.veh, rec.id, &blob)?;
    let old = v.main_kids(guid).into_iter().find(|&r| ch.old_item != 0 && v.mi[r] == ch.old_item);
    let slot = old.map(|r| v.ms[r]).or(ch.slot);
    if let Some(r) = old {
        if v.holds(v.mg[r]) {
            return Err(format!("{was}: the old part's inventory row holds other rows; nothing was changed."));
        }
        l.delete(&[r], None)?;
    }
    // a bought part's row is replaced by the new part's; with no row to replace, only a part vehicles do not
    // come with gets one
    if let Some(slot) = slot.filter(|_| ch.new_item != 0 && (old.is_some() || !ch.stock)) {
        let p = l.parent_slot(guid);
        l.push_main(&w.counts, guid, p, ch.new_item, slot)?;
    }
    let bits = l.veh[V_BITS].int(i)?;
    l.veh[V_BITS].elems[i] = (bits | BUILT_BIT).to_string();
    l.veh[V_PRESET].elems[i] = "0".into();
    w.inv = l.store(&w.inv);
    log.push(format!("Garage: {was}: {} {} -> {}", ch.label, ch.from, ch.to));
    Ok(())
}

fn remove(w: &mut Work, id: &str, log: &mut Vec<String>) -> Result<(), String> {
    let mut l = Lists::load(&w.inv)?;
    let v = View::of(&l)?;
    let i = vehicle_row(&v, id)?;
    let recs = records(&w.veh)?;
    let was = label(&l, &recs, i)?;
    let key = l.veh[V_KEY].hash(i)?;
    if let Some(why) = remove_blocker(&l, &v, &w.counts, recs.iter().any(|r| r.id == key), i)? {
        return Err(format!("{was}: {why}"));
    }
    l.delete(&v.main_kids(v.vg[i]), Some(i))?;
    w.inv = l.store(&w.inv);
    if key != 0 {
        w.veh = drop_record(&w.veh, key)?;
    }
    log.push(format!("Garage: removed {was}"));
    Ok(())
}

fn add(w: &mut Work, a: &Add, log: &mut Vec<String>) -> Result<(), String> {
    let (m, k) = pick(&a.model, &a.kit)?;
    let mut l = Lists::load(&w.inv)?;
    let v = View::of(&l)?;
    let g: i64 = a.garage.parse().map_err(|_| "Bad garage id.")?;
    let all = spots(&l, &v)?;
    let spot = all.iter().find(|s| s.guid == g).ok_or("That garage is no longer in the save.")?;
    let place = property_label(spot.property);
    let free = *spot.free().first().ok_or_else(|| format!("{place} has no free spot."))?;
    let at = l.parent_slot(g);
    let guid = l.fresh_guid(&w.counts, g)?;
    let serials: HashSet<u32> = l.veh[V_SERIAL].ints()?.into_iter().map(|x| x as u32).collect();
    let serial = (0..64).map(|_| random()).find(|&s| s != 0 && !serials.contains(&s) && count32(&w.counts, s) == 0).ok_or("No free serial number was found.")?;
    let row = l.n_veh();
    // a build without a kit comes as a finished car, with its record
    let (item, key, bits, preset) = if k.record() {
        let rid = fresh_record_id(&w.veh, &w.counts)?;
        w.veh = put_record(&w.veh, rid, &record_blob(m, k, random() as u16 & 0x7fff, &new_plate())?)?;
        (hex(&k.item).ok_or_else(bad)?, rid as i32, BUILT_BIT, k.preset_id().ok_or_else(bad)? as i32)
    } else {
        (item_of(&m.model), 0, 0, 0)
    };
    let values = [
        guid.to_string(),
        at.to_string(),
        item.to_string(),
        spot_hash(free).to_string(),
        "1".into(),
        "false".into(),
        "0".into(),
        spot_hash(free).to_string(),
        (serial as i32).to_string(),
        "0".into(),
        "0".into(),
        key.to_string(),
        bits.to_string(),
        "0".into(),
        (spot.property as i32).to_string(),
        "0".into(),
        preset.to_string(),
        "true".into(),
        "0".into(),
    ];
    for (c, val) in l.veh.iter_mut().zip(values) {
        c.elems.push(val);
    }
    l.registry.elems.push(((row << 4) | 2).to_string());
    if k.record() {
        let p = l.parent_slot(guid);
        l.push_main(&w.counts, guid, p, REGISTRATION, joaat("slotid_registration"))?;
    } else {
        kit_rows(&mut l, &w.counts, guid, m, k)?;
    }
    let p = l.parent_slot(guid);
    l.push_main(&w.counts, guid, p, joaat(NEW_TRUNK), joaat("slotid_trunk"))?;
    w.inv = l.store(&w.inv);
    log.push(format!("Garage: added {} {} to {place}, spot {}", m.make, m.name, free + 1).replace("  ", " "));
    Ok(())
}

/// Every row of every list: guid → (list, parent's guid, item).
fn tree(inv: &[u8]) -> Result<HashMap<i64, (usize, Option<i64>, u32)>, String> {
    let l = Lists::load(inv)?;
    let v = View::of(&l)?;
    let mut out = HashMap::new();
    let up = |p: i64| usize::try_from(p).ok().and_then(|p| v.parents.get(p)).copied();
    for r in 0..v.mg.len() {
        out.insert(v.mg[r], (1, up(v.mp[r]), v.mi[r]));
    }
    for i in 0..v.vg.len() {
        out.insert(v.vg[i], (2, up(v.vp[i]), l.veh[V_ITEM].hash(i)?));
    }
    for (n, (g, p)) in v.og.iter().zip(&v.op).enumerate() {
        for (g, p) in g.iter().zip(p) {
            out.insert(*g, (3 + n, up(*p), 0));
        }
    }
    let rows = v.mg.len() + v.vg.len() + v.og.iter().map(|c| c.len()).sum::<usize>();
    if out.len() != rows {
        return Err("Internal error: two inventory rows share an id; nothing was written.".into());
    }
    // the registry names every row once
    let mut seen: HashMap<(usize, usize), usize> = HashMap::new();
    for (pos, e) in l.registry.ints()?.into_iter().enumerate() {
        if seen.insert(((e & 15) as usize, (e >> 4) as usize), pos).is_some() {
            return Err("Internal error: the item registry names a row twice; nothing was written.".into());
        }
    }
    let lens = [v.mg.len(), v.vg.len(), v.og[0].len(), v.og[1].len(), v.og[2].len()];
    if seen.len() != rows || lens.iter().enumerate().any(|(n, &len)| (0..len).any(|r| !seen.contains_key(&(n + 1, r)))) {
        return Err("Internal error: the item registry and the inventory rows no longer match; nothing was written.".into());
    }
    if v.mp.iter().chain(&v.vp).chain(v.op.iter().flatten()).any(|&p| p >= v.parents.len() as i64) {
        return Err("Internal error: an inventory row lost its parent; nothing was written.".into());
    }
    Ok(out)
}

/// What must hold after the edits: every row that was there and still is hangs where it hung, and every vehicle
/// that names a record has one.
fn verify(before: &HashMap<i64, (usize, Option<i64>, u32)>, w: &Work) -> Result<(), String> {
    let after = tree(&w.inv)?;
    for (g, row) in &after {
        if let Some(old) = before.get(g) {
            if (old.0, old.1) != (row.0, row.1) || (row.0 == 1 && old.2 != row.2) {
                return Err("Internal error: an untouched inventory row moved; nothing was written.".into());
            }
        }
        if row.1.is_some_and(|p| !after.contains_key(&p)) {
            return Err("Internal error: an inventory row's parent is gone; nothing was written.".into());
        }
    }
    let l = Lists::load(&w.inv)?;
    let recs = records(&w.veh)?;
    for i in 0..l.n_veh() {
        let key = l.veh[V_KEY].hash(i)?;
        if key != 0 && !recs.iter().any(|r| r.id == key) {
            return Err("Internal error: a vehicle lost its record; nothing was written.".into());
        }
    }
    Ok(())
}

fn run(w: &mut Work, e: &GarageEdits, log: &mut Vec<String>) -> Result<(), String> {
    let before = tree(&w.inv)?;
    for s in &e.swaps {
        swap(w, s, log)?;
    }
    for m in &e.mods {
        fit_mod(w, m, log)?;
    }
    for r in &e.removes {
        remove(w, r, log)?;
    }
    for a in &e.adds {
        add(w, a, log)?;
    }
    verify(&before, w)
}

pub fn apply(j: &mut Jsav, e: &GarageEdits, log: &mut Vec<String>) -> Result<(), String> {
    if e.is_empty() {
        return Ok(());
    }
    let (i_inv, i_veh) = (j.sec(SEC_INV)?, j.sec(SEC_VEH)?);
    let mut w = Work { inv: j.secs[i_inv].clone(), veh: j.secs[i_veh].clone(), counts: number_counts(j.secs.iter().map(|s| s.as_slice())) };
    run(&mut w, e, log)?;
    j.secs[i_inv] = w.inv;
    j.secs[i_veh] = w.veh;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arr(content: &str, v: &[&str]) -> String {
        if v.is_empty() {
            format!("{{\"$content\":\"{content}\"}}")
        } else {
            format!("{{\"$content\":\"{content}\",\"$data\":[{}]}}", v.join(","))
        }
    }

    /// A small inventory: the player, a property with a two-car garage holding a built Sultan (trunk, two parts),
    /// and a pistol in the weapons list.
    fn sample() -> Work {
        let g = |n: i64| (0x1111_0000_0000_0000_i64 + n).to_string();
        let h = |s: &str| joaat(s).to_string();
        let guids = [g(1), g(2), g(3), g(4), g(5), g(7), g(8), g(9)];
        let main = format!(
            "\"{K_MAIN}\":{{\"{K_GUID}\":{},\"{K_PARENT}\":{},\"{K_ITEM}\":{},\"{K_SLOT}\":{},\"{K_QTY}\":{},\"{K_FLAG}\":[false,false,false,false,false,false,false,false]}}",
            arr("int64_array", &guids.iter().map(|s| s.as_str()).collect::<Vec<_>>()),
            arr("int_array", &["0", "0", "1", "2", "3", "5", "5", "5"]),
            arr("int_array", &[&h("sp_player"), &h("property_storage"), &h("property_salton_garage"), &h("garage_container_salton_garage"), &h("garage_02"), &h("vehicle_trunk_storage_4"), "111", "222"]),
            arr("int_array", &[&h("slotid_none"), &h("slotid_property_storage"), &h("slotid_property"), &h("slotid_garage_container"), &h("slotid_garage"), &h("slotid_trunk"), "333", "444"]),
            arr("int64_array", &["1"; 8]),
        );
        let one = |k: usize| -> String {
            match k {
                0 => arr("int64_array", &[&g(6)]),
                1 => arr("int_array", &["4"]),
                2 => arr("int_array", &[&item_of("sultan").to_string()]),
                3 | 7 => arr("int_array", &[&spot_hash(0).to_string()]),
                4 => arr("int64_array", &["1"]),
                5 => "[false]".into(),
                8 => arr("int_array", &["-123456789"]),
                11 => arr("int_array", &["-1361579053"]),
                12 => arr("int_array", &["32"]),
                14 => arr("int_array", &[&(joaat("property_salton_garage") as i32).to_string()]),
                17 => "[true]".into(),
                _ => arr("int_array", &["0"]),
            }
        };
        let veh = format!("\"{K_VEHS}\":{{{}}}", VEH_KEYS.iter().enumerate().map(|(k, key)| format!("\"{key}\":{}", one(k))).collect::<Vec<_>>().join(","));
        let other = |key: &str, guid: &str, parent: &str| format!("\"{key}\":{{\"{K_GUID}\":{},\"{K_PARENT}\":{},\"$0xbe8e255c\":{}}}", arr("int64_array", &[guid]), arr("int_array", &[parent]), arr("int_array", &["5"]));
        let empty = |key: &str| format!("\"{key}\":{{\"{K_GUID}\":{},\"{K_PARENT}\":{}}}", arr("int64_array", &[]), arr("int_array", &[]));
        let inv = format!(
            "{{\"{CODE}\":{{\"{}\":{{\"{K_INVS}\":[{{\"$0x3e226822\":-1073741822,{main},{veh},{},{},{},\"{K_ITEMS}\":{},\"{K_PARENTS}\":{}}}]}}}}}}",
            hkey(SEC_INV),
            other(OTHER_LISTS[0], &g(20), "0"),
            empty(OTHER_LISTS[1]),
            empty(OTHER_LISTS[2]),
            arr("int_array", &["1", "17", "33", "49", "65", "2", "81", "97", "113", "3"]),
            arr("int64_array", &[&g(1), &g(2), &g(3), &g(4), &g(5), &g(6)]),
        );
        let mut blob = vec![0u8; 26];
        blob[8] = 10;
        blob[12] = 1;
        blob[20..24].copy_from_slice(&joaat("sultan").to_le_bytes());
        for w in [1u32, 8, 0, 1, 0x1234, 7, 8, 0] {
            blob.extend_from_slice(&w.to_le_bytes());
        }
        blob.extend_from_slice(b"EL8  59T");
        for w in [u32::MAX, 0, 0] {
            blob.extend_from_slice(&w.to_le_bytes());
        }
        let n = blob.len() as u32;
        blob[..4].copy_from_slice(&n.to_le_bytes());
        let veh_sec = format!(
            "{{\"{CODE}\":{{\"{}\":{{\"{K_RECS}\":[{{\"{K_REC_ID}\":2933388243,\"$0x68c27e33\":1,\"$0x5405a4f4\":1,\"{K_REC_BLOB}\":{{\"$content\":\"char_array\",\"$data\":[{}]}}}}]}}}}}}",
            hkey(SEC_VEH),
            blob.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(","),
        );
        let counts = number_counts([inv.as_bytes(), veh_sec.as_bytes()].into_iter());
        Work { inv: inv.into_bytes(), veh: veh_sec.into_bytes(), counts }
    }

    fn recount(w: &mut Work) {
        w.counts = number_counts([w.inv.as_slice(), w.veh.as_slice()].into_iter());
    }

    fn a_kit(not: &str) -> (&'static Model, &'static Kit) {
        let m = index().all.models.iter().find(|m| road(m.class) && !m.kits.is_empty() && m.model != not).unwrap();
        (m, &m.kits[0])
    }

    fn police() -> (&'static Model, &'static Kit) {
        let m = index().all.models.iter().find(|m| m.model == "montagne_police").unwrap();
        (m, &m.kits[1])
    }

    #[test]
    fn police_montagne_in_catalogue() {
        let c = choices();
        let m = c.models.iter().find(|m| m.name == "Police Montagne").unwrap();
        assert_eq!((m.hash.as_str(), m.class, m.kits.len()), ("9d45fc69", 18, 4));
        assert!(m.kits.iter().all(|k| k.record() && k.parts.is_empty() && k.item == "5c9a1f3d" && k.spec == "3eb95635"));
        assert!(c.classes.iter().any(|x| x.id == 18));
        let (pm, k) = police();
        assert!(k.parts.len() > 100);
        assert_eq!(item_of("montagne_police"), 0x0523_5686); // not the police item: the spec's own is used
        assert_eq!(joaat("vehiclespec_montagne_police_spec_item"), hex(&k.item).unwrap());
        assert_eq!(joaat("montagne_police_spec"), hex(&k.spec).unwrap());
        assert_eq!(pick(&pm.hash, &k.preset).unwrap().1.preset, k.preset);
        assert!(pick(&pm.hash, "").is_err());
        // the black build with a push bar: the game's own black build plus that one part, picked by its key
        let (plain, bar) = (&pm.kits[0], &pm.kits[3]);
        assert_eq!((bar.preset.as_str(), bar.key.as_str(), bar.label.as_str()), (plain.preset.as_str(), "e446408d-pushbar", "Push bar"));
        // the bar, the part whose keys switch its pieces on, and the body kit the game fits it with
        assert_eq!(bar.parts.len(), plain.parts.len() + 2);
        assert_eq!(bar.parts.iter().filter(|p| !plain.parts.contains(p)).collect::<Vec<_>>(), ["eb30aafb", "4ecdcfa6", "7ce5ed10"]);
        assert_eq!(plain.parts.iter().filter(|p| !bar.parts.contains(p)).collect::<Vec<_>>(), ["6b2d499f"]);
        let grey = &pm.kits[1];
        assert!(["7ce5ed10", "eb30aafb", "4ecdcfa6"].iter().all(|p| grey.parts.iter().any(|x| x == p)));
        assert_eq!(joaat("montagne_bullbar_heavy_02"), 0xeb30_aafb);
        assert_eq!(pick(&pm.hash, &bar.key).unwrap().1.parts, bar.parts);
        assert_eq!(pick(&pm.hash, &plain.preset).unwrap().1.parts, plain.parts);
        assert_eq!(m.kits[3].label, "Push bar");
    }

    #[test]
    fn push_bar_build_replaces_the_plain_one() {
        let mut w = sample();
        let (m, _) = police();
        let (plain, bar) = (&m.kits[0], &m.kits[3]);
        let id = read(&w.inv, &w.veh, &w.counts).unwrap().vehicles[0].id.clone();
        let parts_of = |w: &Work| records(&w.veh).unwrap().into_iter().find(|r| r.model == 0x9d45_fc69).unwrap().parts;
        let go = |w: &mut Work, kit: &str| {
            let mut log = Vec::new();
            run(w, &GarageEdits { swaps: vec![Swap { vehicle: id.clone(), model: m.hash.clone(), kit: kit.into() }], ..Default::default() }, &mut log).unwrap();
            recount(w);
            log
        };
        go(&mut w, &plain.preset);
        let before = parts_of(&w);
        assert_eq!(before.len(), plain.parts.len());
        assert!(!before.contains(&0xeb30_aafb));
        assert_eq!(Lists::load(&w.inv).unwrap().veh[V_PRESET].elems[0], (hex(&plain.preset).unwrap() as i32).to_string());
        // as the game leaves it after a session: more chunks after the parts (paint, state)
        let r = records(&w.veh).unwrap().remove(0);
        let mut game = r.blob[..r.blob.len() - 12].to_vec();
        for w32 in [2u32, 8, 0, 0xdead_beef, 0x1234_5678, 3, 4, 1, 0xcafe_f00d] {
            game.extend_from_slice(&w32.to_le_bytes());
        }
        game.extend_from_slice(&r.blob[r.blob.len() - 12..]);
        let n = game.len() as u32;
        game[..4].copy_from_slice(&n.to_le_bytes());
        w.veh = put_record(&w.veh, r.id, &game).unwrap();
        recount(&mut w);
        assert_eq!(parts_of(&w), before);
        // the same car, same preset: still rewritten, as its parts differ
        go(&mut w, &bar.key);
        let after = parts_of(&w);
        assert_eq!(after, bar.parts.iter().map(|p| hex(p).unwrap()).collect::<Vec<_>>());
        assert_eq!(after.iter().filter(|&&p| p == 0xeb30_aafb).count(), 1);
        assert_eq!(records(&w.veh).unwrap().len(), 1);
        // no preset (the game would rebuild the car from it), and the rest of the record as it was
        let l = Lists::load(&w.inv).unwrap();
        assert_eq!((l.veh[V_PRESET].elems[0].as_str(), l.veh[V_BITS].elems[0].as_str()), ("0", "32"));
        let now = records(&w.veh).unwrap().remove(0);
        assert_eq!(now.blob.len(), game.len() + 8);
        assert_eq!(u32_at(&now.blob, 0) as usize, now.blob.len());
        let tail = &game[game.len() - 12 - 36..];
        assert_eq!(&now.blob[now.blob.len() - tail.len()..], tail);
        assert_eq!((now.plate.as_str(), now.seed), (r.plate.as_str(), r.seed));
        let st = read(&w.inv, &w.veh, &w.counts).unwrap();
        let car = &st.vehicles[0];
        assert_eq!((car.name.as_str(), car.plate.as_str(), car.built, car.place.as_str()), ("Police Montagne", "EL8 59T", true, "Salton garage, spot 1"));
        // and once it is that build, asking again changes nothing
        let (inv, veh) = (w.inv.clone(), w.veh.clone());
        go(&mut w, &bar.key);
        assert!(w.inv == inv && w.veh == veh);
        // back to the plain build: the bar goes
        go(&mut w, &plain.preset);
        assert_eq!(parts_of(&w), before);
        assert_eq!(Lists::load(&w.inv).unwrap().veh[V_PRESET].elems[0], (hex(&plain.preset).unwrap() as i32).to_string());
    }

    #[test]
    fn swap_to_a_police_build_writes_its_record() {
        let mut w = sample();
        let id = read(&w.inv, &w.veh, &w.counts).unwrap().vehicles[0].id.clone();
        let rec0 = records(&w.veh).unwrap().remove(0);
        let (m, k) = police();
        let mut log = Vec::new();
        let edit = GarageEdits { swaps: vec![Swap { vehicle: id.clone(), model: m.hash.clone(), kit: k.preset.clone() }], ..Default::default() };
        run(&mut w, &edit, &mut log).unwrap();
        assert_eq!(log, ["Garage: Sultan (EL8 59T) → Vapid Police Montagne"]);
        recount(&mut w);
        // the same record, rewritten: the police model, its parts, the old plate and 16-bit value
        let recs = records(&w.veh).unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!((recs[0].id, recs[0].model, recs[0].plate.as_str(), recs[0].seed), (rec0.id, 0x9d45_fc69, "EL8 59T", rec0.seed));
        let v: Value = serde_json::from_slice(&w.veh[recs[0].span.0..recs[0].span.1]).unwrap();
        let blob: Vec<u8> = data_of(v.get(K_REC_BLOB)).iter().map(|x| x.as_u64().unwrap() as u8).collect();
        assert_eq!(u32_at(&blob, 0) as usize, blob.len());
        assert_eq!(u32_at(&blob, 16), 0x3eb9_5635);
        assert_eq!(u32_at(&blob, 38) as usize, k.parts.len());
        let mut crc = flate2::Crc::new();
        crc.update(&blob);
        assert_eq!(v["$0x5405a4f4"].as_u64(), Some(crc.sum() as u64));
        let st = read(&w.inv, &w.veh, &w.counts).unwrap();
        let car = &st.vehicles[0];
        assert_eq!((car.name.as_str(), car.plate.as_str(), car.built, car.colour.as_deref(), car.place.as_str()), ("Police Montagne", "EL8 59T", true, Some(k.colour.as_str()), "Salton garage, spot 1"));
        let l = Lists::load(&w.inv).unwrap();
        assert_eq!(l.veh[V_ITEM].elems[0], 0x5c9a_1f3d_u32.to_string());
        assert_eq!(l.veh[V_KEY].elems[0], (rec0.id as i32).to_string());
        assert_eq!(l.veh[V_BITS].elems[0], "32");
        assert_eq!(l.veh[V_PRESET].elems[0], (hex(&k.preset).unwrap() as i32).to_string());
        // only the trunk is left under it
        let vw = View::of(&l).unwrap();
        assert_eq!(vw.main_kids(vw.vg[0]).iter().map(|&r| vw.ms[r]).collect::<Vec<_>>(), [joaat("slotid_trunk")]);
        // again: nothing changes; back to a kit: the record goes
        let (inv, veh) = (w.inv.clone(), w.veh.clone());
        log.clear();
        run(&mut w, &edit, &mut log).unwrap();
        assert!(log.is_empty());
        assert_eq!((&w.inv, &w.veh), (&inv, &veh));
        let (m2, k2) = a_kit("sultan");
        run(&mut w, &GarageEdits { swaps: vec![Swap { vehicle: id, model: m2.hash.clone(), kit: k2.kit.clone() }], ..Default::default() }, &mut log).unwrap();
        assert!(records(&w.veh).unwrap().is_empty());
    }

    #[test]
    fn add_a_police_build_then_remove_it() {
        let mut w = sample();
        let (inv0, veh0) = (w.inv.clone(), w.veh.clone());
        let st = read(&w.inv, &w.veh, &w.counts).unwrap();
        let (m, k) = police();
        let mut log = Vec::new();
        run(&mut w, &GarageEdits { adds: vec![Add { garage: st.garages[0].id.clone(), model: m.hash.clone(), kit: k.preset.clone() }], ..Default::default() }, &mut log).unwrap();
        recount(&mut w);
        let st = read(&w.inv, &w.veh, &w.counts).unwrap();
        let new = &st.vehicles[1];
        assert_eq!((new.name.as_str(), new.built, new.place.as_str(), new.remove_blocker.as_deref()), ("Police Montagne", true, "Salton garage, spot 2", None));
        assert_eq!(new.plate.len(), 7, "{}", new.plate);
        assert_eq!(records(&w.veh).unwrap().len(), 2);
        let l = Lists::load(&w.inv).unwrap();
        let vw = View::of(&l).unwrap();
        assert_eq!(vw.main_kids(vw.vg[1]).iter().map(|&r| vw.ms[r]).collect::<Vec<_>>(), [joaat("slotid_registration"), joaat("slotid_trunk")]);
        run(&mut w, &GarageEdits { removes: vec![new.id.clone()], ..Default::default() }, &mut log).unwrap();
        assert_eq!(w.inv, inv0);
        assert_eq!(w.veh, veh0);
    }

    #[test]
    fn records_write_back_as_the_game_wrote_them() {
        let w = sample();
        let r = records(&w.veh).unwrap().remove(0);
        let v: Value = serde_json::from_slice(&w.veh[r.span.0..r.span.1]).unwrap();
        let blob: Vec<u8> = data_of(v.get(K_REC_BLOB)).iter().map(|x| x.as_u64().unwrap() as u8).collect();
        assert_eq!(put_record(&w.veh, r.id, &blob).unwrap().len(), w.veh.len() - (r.span.1 - r.span.0) + record_text(r.id, &blob).len());
        let plate: [u8; 8] = *b"EL8  59T";
        assert_eq!(build_blob(joaat("sultan_base_spec"), joaat("sultan"), 0, &[0x1234], &plate), {
            let mut b = blob.clone();
            b[16..20].copy_from_slice(&joaat("sultan_base_spec").to_le_bytes());
            b
        });
    }

    #[test]
    fn catalogue_loads() {
        let c = choices();
        assert!(c.models.len() > 100, "{}", c.models.len());
        assert!(c.models.iter().all(|m| road(m.class) && !m.kits.is_empty() && hex(&m.hash) == Some(joaat(&m.model))));
        let sultan = c.models.iter().find(|m| m.model == "sultan").unwrap();
        assert_eq!((sultan.name.as_str(), sultan.kits[0].kit.as_str()), ("Sultan", "94c11633"));
        assert_eq!(item_of("sultan"), 0x2077_09b7);
        assert_eq!(pick(&sultan.hash, "94C11633").unwrap().1.preset, "701f3482");
        assert!(pick(&sultan.hash, "00000001").is_err());
    }

    #[test]
    fn reads_the_sample() {
        let w = sample();
        assert_eq!(Lists::load(&w.inv).unwrap().store(&w.inv), w.inv);
        let st = read(&w.inv, &w.veh, &w.counts).unwrap();
        assert_eq!(st.vehicles.len(), 1);
        let v = &st.vehicles[0];
        assert_eq!((v.name.as_str(), v.plate.as_str(), v.kind.as_str(), v.place.as_str(), v.built), ("Sultan", "EL8 59T", "garage", "Salton garage, spot 1", true));
        assert_eq!(v.remove_blocker, None);
        assert_eq!(st.garages.len(), 1);
        assert_eq!((st.garages[0].label.as_str(), st.garages[0].capacity, st.garages[0].free), ("Salton garage", 2, 1));
    }

    #[test]
    fn add_then_remove_leaves_the_save_as_it_was() {
        let mut w = sample();
        let (inv0, veh0) = (w.inv.clone(), w.veh.clone());
        let st = read(&w.inv, &w.veh, &w.counts).unwrap();
        let (m, k) = a_kit("sultan");
        let mut log = Vec::new();
        run(&mut w, &GarageEdits { adds: vec![Add { garage: st.garages[0].id.clone(), model: m.hash.clone(), kit: k.kit.clone() }], ..Default::default() }, &mut log).unwrap();
        recount(&mut w);
        let st = read(&w.inv, &w.veh, &w.counts).unwrap();
        assert_eq!(st.vehicles.len(), 2);
        let new = &st.vehicles[1];
        assert_eq!((new.name.as_str(), new.place.as_str(), new.built, new.colour.as_deref()), (m.name.as_str(), "Salton garage, spot 2", false, Some(k.colour.as_str())));
        assert_eq!(new.remove_blocker, None);
        assert_eq!(st.garages[0].free, 0);
        // the new vehicle is registered before its kit, registration and trunk
        let l = Lists::load(&w.inv).unwrap();
        assert_eq!(&l.registry.elems[10..], ["18", "129", "145", "161"]);
        assert_eq!(l.parents.elems.len(), 7);
        let v = View::of(&l).unwrap();
        let kids = v.main_kids(v.vg[1]);
        assert_eq!(kids, [8, 9, 10]);
        assert_eq!((v.mi[8], v.ms[9], v.mi[10]), (hex(&k.kit).unwrap(), joaat("slotid_registration"), joaat(NEW_TRUNK)));
        // a full garage takes no more
        let full = run(&mut w, &GarageEdits { adds: vec![Add { garage: st.garages[0].id.clone(), model: m.hash.clone(), kit: k.kit.clone() }], ..Default::default() }, &mut log);
        assert!(full.unwrap_err().contains("no free spot"));
        run(&mut w, &GarageEdits { removes: vec![new.id.clone()], ..Default::default() }, &mut log).unwrap();
        assert_eq!(String::from_utf8_lossy(&w.inv), String::from_utf8_lossy(&inv0));
        assert_eq!(w.veh, veh0);
    }

    #[test]
    fn swap_keeps_the_place_and_the_trunk() {
        let mut w = sample();
        let before = tree(&w.inv).unwrap();
        let st = read(&w.inv, &w.veh, &w.counts).unwrap();
        let (m, k) = a_kit("sultan");
        let mut log = Vec::new();
        let edit = GarageEdits { swaps: vec![Swap { vehicle: st.vehicles[0].id.clone(), model: m.hash.clone(), kit: k.kit.clone() }], ..Default::default() };
        run(&mut w, &edit, &mut log).unwrap();
        assert_eq!(log.len(), 1);
        recount(&mut w);
        let st2 = read(&w.inv, &w.veh, &w.counts).unwrap();
        let v = &st2.vehicles[0];
        assert_eq!((v.id.as_str(), v.name.as_str(), v.place.as_str(), v.built), (st.vehicles[0].id.as_str(), m.name.as_str(), "Salton garage, spot 1", false));
        assert!(records(&w.veh).unwrap().is_empty());
        assert!(String::from_utf8_lossy(&w.veh).ends_with(&format!("\"{K_RECS}\":[]}}}}}}")));
        let after = tree(&w.inv).unwrap();
        // the two parts are gone, the trunk and the pistol are where they were, a kit and a registration came
        assert_eq!(after.len(), before.len());
        let l = Lists::load(&w.inv).unwrap();
        assert_eq!(l.registry.elems, ["1", "17", "33", "49", "65", "2", "81", "3", "97", "113"]);
        assert_eq!((l.veh[V_KEY].elems[0].as_str(), l.veh[V_BITS].elems[0].as_str(), l.veh[V_SERIAL].elems[0].as_str()), ("0", "0", "-123456789"));
        // the same swap again changes nothing
        let inv = w.inv.clone();
        log.clear();
        run(&mut w, &edit, &mut log).unwrap();
        assert!(log.is_empty());
        assert_eq!(w.inv, inv);
    }

    #[test]
    fn what_is_tracked_or_loaded_stays() {
        // a serial written a second time (the story tracks it)
        let mut w = sample();
        let id = read(&w.inv, &w.veh, &w.counts).unwrap().vehicles[0].id.clone();
        w.counts.insert(-123456789, 2);
        let mut log = Vec::new();
        assert!(run(&mut w, &GarageEdits { removes: vec![id.clone()], ..Default::default() }, &mut log).unwrap_err().contains("tracks"));
        // something in the trunk
        let mut w = sample();
        let mut l = Lists::load(&w.inv).unwrap();
        let trunk: i64 = l.main[0].elems[5].parse().unwrap();
        let p = l.parent_slot(trunk);
        l.other_parent[0].elems[0] = p.to_string();
        w.inv = l.store(&w.inv);
        recount(&mut w);
        assert!(run(&mut w, &GarageEdits { removes: vec![id.clone()], ..Default::default() }, &mut log).unwrap_err().contains("trunk"));
        // ...but it can still be swapped, and what is in the trunk stays there
        let (m, k) = a_kit("sultan");
        run(&mut w, &GarageEdits { swaps: vec![Swap { vehicle: id, model: m.hash.clone(), kit: k.kit.clone() }], ..Default::default() }, &mut log).unwrap();
        let t = tree(&w.inv).unwrap();
        assert_eq!(t[&(0x1111_0000_0000_0000 + 20)].1, Some(trunk));
    }

    /// Every decrypted save under FURRVI_GARAGE_DUMPS (<dir>/<save>/<section id>.json, as the dump test writes
    /// them): read the garage, then add, swap and remove on it and check what must hold. Skipped when unset.
    #[test]
    fn real_saves() {
        let Ok(root) = std::env::var("FURRVI_GARAGE_DUMPS") else { return };
        let mut dirs: Vec<_> = std::fs::read_dir(root).unwrap().flatten().map(|e| e.path()).filter(|p| p.join("d3f59a5e.json").exists()).collect();
        dirs.sort();
        assert!(!dirs.is_empty());
        for d in dirs {
            let sec = |id: u32| std::fs::read(d.join(format!("{id:08x}.json"))).unwrap();
            let own = [format!("{SEC_INV:08x}.json"), format!("{SEC_VEH:08x}.json")];
            let others: Vec<Vec<u8>> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json") && !own.contains(&p.file_name().unwrap().to_string_lossy().to_string())).map(|p| std::fs::read(p).unwrap()).collect();
            // the save's number counts with these two sections as they now stand
            let count = |inv: &[u8], veh: &[u8]| number_counts(others.iter().map(|s| s.as_slice()).chain([inv, veh]));
            let fresh = || {
                let (inv, veh) = (sec(SEC_INV), sec(SEC_VEH));
                Work { counts: count(&inv, &veh), inv, veh }
            };
            let w0 = fresh();
            // every record the game wrote is rebuilt exactly: its element text, and (for a car nothing happened
            // to: part list and plate only) its blob from its parts, but for the unused word after the end mark
            for r in records(&w0.veh).unwrap() {
                let text = &w0.veh[r.span.0..r.span.1];
                let v: Value = serde_json::from_slice(text).unwrap();
                let blob: Vec<u8> = data_of(v.get(K_REC_BLOB)).iter().map(|x| x.as_u64().unwrap() as u8).collect();
                assert_eq!(record_text(r.id, &blob).as_bytes(), text, "{d:?} record {}", r.id);
                let n = u32_at(&blob, 30) as usize;
                if blob.len() == 26 + 12 + n + 12 + 8 + 12 {
                    let parts: Vec<u32> = (0..u32_at(&blob, 38) as usize).map(|p| u32_at(&blob, 42 + 4 * p)).collect();
                    let mut b = build_blob(u32_at(&blob, 16), r.model, r.seed, &parts, &r.plate_raw.unwrap());
                    b[blob.len() - 8..blob.len() - 4].copy_from_slice(&blob[blob.len() - 8..blob.len() - 4]);
                    assert_eq!(b, blob, "{d:?} record {}", r.id);
                }
            }
            // every vehicle swapped to a police build reads back as one, keeping its plate
            let (pm, pk) = police();
            for v in read(&w0.inv, &w0.veh, &w0.counts).unwrap().vehicles.iter().filter(|v| v.can_edit) {
                let mut w = fresh();
                run(&mut w, &GarageEdits { swaps: vec![Swap { vehicle: v.id.clone(), model: pm.hash.clone(), kit: pk.preset.clone() }], ..Default::default() }, &mut Vec::new()).unwrap();
                let st2 = read(&w.inv, &w.veh, &count(&w.inv, &w.veh)).unwrap();
                let now = st2.vehicles.iter().find(|x| x.id == v.id).unwrap();
                assert_eq!((now.name.as_str(), now.built, now.place.as_str()), ("Police Montagne", true, v.place.as_str()));
                if !v.plate.is_empty() && v.built {
                    assert_eq!(now.plate, v.plate);
                }
                assert_eq!(records(&w.veh).unwrap().len(), records(&w0.veh).unwrap().len() + !v.built as usize);
            }
            // the mod shop: every part group of every built vehicle takes each of its other options in turn, and
            // reads back with it fitted; nothing else on the vehicle changes
            for v in read(&w0.inv, &w0.veh, &w0.counts).unwrap().vehicles.iter().filter(|v| !v.id.is_empty() && !v.mods.is_empty()) {
                let (mut tried, mut rows) = (0, 0i64);
                // every performance group, and a sample of the rest
                let mut rest = 0;
                for s in v.mods.iter().filter(|s| s.kind == "performance" || { rest += 1; rest % 9 == 1 }) {
                    assert!(s.current.is_empty() || s.options.iter().any(|o| o.part == s.current), "{}: {}", v.name, s.label);
                    let others: Vec<String> = s.options.iter().map(|o| o.part.clone()).filter(|p| *p != s.current).chain(s.can_clear.then(String::new)).collect();
                    for part in others.iter().take(2) {
                        let mut w = Work { inv: w0.inv.clone(), veh: w0.veh.clone(), counts: w0.counts.clone() };
                        let before = tree(&w.inv).unwrap().len() as i64;
                        run(&mut w, &GarageEdits { mods: vec![ModEdit { vehicle: v.id.clone(), group: s.group, part: part.clone() }], ..Default::default() }, &mut Vec::new()).unwrap();
                        let st2 = read(&w.inv, &w.veh, &w0.counts).unwrap();
                        let now = st2.vehicles.iter().find(|x| x.id == v.id).unwrap();
                        let slot = now.mods.iter().find(|x| x.group == s.group);
                        assert_eq!(slot.map(|x| x.current.as_str()).unwrap_or(""), part.as_str(), "{}: {}", v.name, s.label);
                        assert_eq!((now.plate.as_str(), now.name.as_str(), now.place.as_str()), (v.plate.as_str(), v.name.as_str(), v.place.as_str()));
                        for other in v.mods.iter().filter(|x| x.group != s.group) {
                            assert_eq!(now.mods.iter().find(|x| x.group == other.group).map(|x| &x.current), Some(&other.current), "{}: {} changed {}", v.name, s.label, other.label);
                        }
                        rows += tree(&w.inv).unwrap().len() as i64 - before;
                        serde_json::from_slice::<serde::de::IgnoredAny>(&w.inv).unwrap();
                        serde_json::from_slice::<serde::de::IgnoredAny>(&w.veh).unwrap();
                        tried += 1;
                    }
                }
                eprintln!("   mods {:24} {} groups, {} changes tried, rows {:+}: {}", v.name, v.mods.len(), tried, rows, v.mods.iter().filter(|s| s.kind == "performance").map(|s| format!("{} {}/{}", s.label, s.options.iter().position(|o| o.part == s.current).map(|p| p + 1).unwrap_or(0), s.options.len())).collect::<Vec<_>>().join(", "));
            }
            assert_eq!(Lists::load(&w0.inv).unwrap().store(&w0.inv), w0.inv, "{d:?}: unchanged lists write back unchanged");
            let st = read(&w0.inv, &w0.veh, &w0.counts).unwrap();
            eprintln!("== {}", d.file_name().unwrap().to_string_lossy());
            for v in &st.vehicles {
                eprintln!("   {:26} {:9} {:8} {:44} built {:5} colour {:8} remove: {}", v.name, v.plate, v.kind, v.place, v.built, v.colour.clone().unwrap_or_default(), v.remove_blocker.clone().unwrap_or_else(|| "yes".into()));
            }
            for g in &st.garages {
                eprintln!("   garage {:28} capacity {} free {}", g.label, g.capacity, g.free);
            }
            assert!(st.blocker.is_none());
            let (m, k) = a_kit("");
            let mut log = Vec::new();
            // add to every garage with room, then remove again: the save is as it was
            for g in st.garages.iter().filter(|g| g.free > 0) {
                let mut w = fresh();
                let had = Lists::load(&w.inv).unwrap().parents.elems.contains(&g.id);
                run(&mut w, &GarageEdits { adds: vec![Add { garage: g.id.clone(), model: m.hash.clone(), kit: k.kit.clone() }], ..Default::default() }, &mut log).unwrap();
                w.counts = count(&w.inv, &w.veh);
                let st2 = read(&w.inv, &w.veh, &w.counts).unwrap();
                assert_eq!(st2.vehicles.len(), st.vehicles.len() + 1);
                let new = st2.vehicles.iter().find(|v| !v.id.is_empty() && !st.vehicles.iter().any(|o| o.id == v.id)).unwrap();
                assert_eq!((new.name.as_str(), new.kind.as_str(), new.built, new.remove_blocker.as_deref()), (m.name.as_str(), "garage", false, None));
                assert!(new.place.starts_with(&g.label), "{} / {}", new.place, g.label);
                assert_eq!(st2.garages.iter().find(|x| x.id == g.id).unwrap().free, g.free - 1);
                run(&mut w, &GarageEdits { removes: vec![new.id.clone()], ..Default::default() }, &mut log).unwrap();
                if had {
                    assert!(w.inv == w0.inv, "{d:?}: add then remove restores the inventory");
                }
                assert_eq!(w.veh, w0.veh);
            }
            // swap every vehicle in turn; remove every one that may go
            for v in st.vehicles.iter().filter(|v| v.can_edit) {
                let mut w = fresh();
                let before = tree(&w.inv).unwrap();
                run(&mut w, &GarageEdits { swaps: vec![Swap { vehicle: v.id.clone(), model: m.hash.clone(), kit: k.kit.clone() }], ..Default::default() }, &mut log).unwrap();
                let st2 = read(&w.inv, &w.veh, &fresh().counts).unwrap();
                let now = st2.vehicles.iter().find(|x| x.id == v.id).unwrap();
                assert_eq!((now.name.as_str(), now.kind.as_str(), now.place.as_str(), now.built), (m.name.as_str(), v.kind.as_str(), v.place.as_str(), false));
                assert_eq!(st2.vehicles.len(), st.vehicles.len());
                let after = tree(&w.inv).unwrap();
                assert!(after.len() <= before.len() + 2);
                serde_json::from_slice::<serde::de::IgnoredAny>(&w.inv).unwrap();
                serde_json::from_slice::<serde::de::IgnoredAny>(&w.veh).unwrap();
                if v.remove_blocker.is_none() {
                    let mut w = fresh();
                    run(&mut w, &GarageEdits { removes: vec![v.id.clone()], ..Default::default() }, &mut log).unwrap();
                    let st3 = read(&w.inv, &w.veh, &fresh().counts).unwrap();
                    assert!(!st3.vehicles.iter().any(|x| x.id == v.id));
                    assert_eq!(st3.vehicles.len(), st.vehicles.len() - 1);
                    let gone = before.len() - tree(&w.inv).unwrap().len();
                    eprintln!("   removed {} ({} rows)", v.name, gone);
                    serde_json::from_slice::<serde::de::IgnoredAny>(&w.inv).unwrap();
                    serde_json::from_slice::<serde::de::IgnoredAny>(&w.veh).unwrap();
                }
            }
        }
    }
}

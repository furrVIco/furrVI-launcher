//! The mod shop: what a built vehicle can be fitted with, and fitting it.
//!
//! The game's data gives every vehicle spec a list of mod groups (engine, transmission, bumpers, ...). A group is a
//! list of options, of which a vehicle carries at most one: the option's id is one of the parts its record lists.
//! An option may open further groups that only exist while it is fitted (a body kit's own choices). A mod bought in
//! a shop also has an inventory row under the vehicle, at slot `slotid_vmod_<model>_base_<slot name>`; a part a
//! vehicle came with has none. The catalogue (mods.json) is made by tools/asset-port/mods_catalog.py.
//!
//! An option is offered in place of the fitted one only when both open the same further groups, so what hangs
//! under the fitted part still belongs after the change.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Spec {
    model: String,
    base: bool,
    groups: Vec<usize>,
    optional: Vec<usize>,
}

#[derive(Deserialize)]
struct Data {
    /// A slot's hash (8 hex digits) and its name, empty when it is not known.
    slots: Vec<(String, String)>,
    /// Per group, its options: part id, inventory item id (0 when it cannot be bought), slot index, 1 when some
    /// stock build carries it.
    groups: Vec<Vec<(u32, u32, usize, u8)>>,
    /// The groups a part opens while it is fitted.
    sub: HashMap<String, Vec<usize>>,
    names: HashMap<String, String>,
    /// By vehicle item id, 8 hex digits.
    specs: HashMap<String, Spec>,
}

struct Catalog {
    d: Data,
    sub: HashMap<u32, Vec<usize>>,
    names: HashMap<u32, String>,
    specs: HashMap<u32, Spec>,
}

fn catalog() -> &'static Catalog {
    static C: OnceLock<Catalog> = OnceLock::new();
    C.get_or_init(|| {
        let mut d: Data = serde_json::from_str(include_str!("mods.json")).expect("the mod catalogue");
        let sub = std::mem::take(&mut d.sub).into_iter().filter_map(|(k, v)| Some((k.parse().ok()?, v))).collect();
        let names = std::mem::take(&mut d.names).into_iter().filter_map(|(k, v)| Some((k.parse().ok()?, v))).collect();
        let specs = std::mem::take(&mut d.specs).into_iter().filter_map(|(k, v)| Some((u32::from_str_radix(&k, 16).ok()?, v))).collect();
        Catalog { d, sub, names, specs }
    })
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModOption {
    /// The part's id, 8 hex digits.
    pub part: String,
    pub label: String,
    /// Some stock build of a vehicle carries it.
    pub stock: bool,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModSlot {
    /// The group's number in the catalogue.
    pub group: usize,
    pub label: String,
    /// performance, wheels, body, lights, interior or other.
    pub kind: String,
    /// The fitted option's part id; empty when the group is empty.
    pub current: String,
    pub options: Vec<ModOption>,
    /// The group may be left empty.
    pub can_clear: bool,
}

const PERFORMANCE: [&str; 14] = ["engine", "transmission", "induction", "intakes", "boost", "drive", "brakes", "suspension", "exhaust", "body_armour", "fuel_tank", "engine_boat", "tyres", "nitrous"];

fn kind(slot: &str) -> &'static str {
    let has = |w: &[&str]| w.iter().any(|x| slot.contains(x));
    if PERFORMANCE.contains(&slot) {
        "performance"
    } else if has(&["rims", "wheels", "tyres", "caliper", "brakedisc", "spare"]) {
        "wheels"
    } else if has(&["light", "neon"]) {
        "lights"
    } else if has(&["interior", "seat", "steering", "dash", "doorcard", "rollcage"]) {
        "interior"
    } else if slot.is_empty() {
        "other"
    } else {
        "body"
    }
}

fn title(s: &str) -> String {
    s.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| match w {
            "f" => "front".to_string(),
            "r" => "rear".to_string(),
            "m" => "middle".to_string(),
            _ => w.to_string(),
        })
        .enumerate()
        .map(|(i, w)| if i == 0 { w[..1].to_uppercase() + &w[1..] } else { w })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The groups a vehicle has: its spec's, and those its fitted parts open.
fn active(c: &Catalog, spec: &Spec, parts: &HashSet<u32>) -> Vec<usize> {
    let mut out = spec.groups.clone();
    let mut seen: HashSet<usize> = out.iter().copied().collect();
    // a service build (police, taxi) of a model has few performance groups of its own: it takes the rest from the
    // model's shop build, whose parts are made for the same car
    if !spec.base {
        let slot_of = |g: usize| c.d.groups[g].first().map(|o| o.2);
        let have: HashSet<usize> = out.iter().filter_map(|&g| slot_of(g)).collect();
        if let Some(base) = c.specs.values().find(|b| b.base && b.model == spec.model) {
            for &g in &base.groups {
                let perf = !c.d.groups[g].is_empty() && c.d.groups[g].iter().all(|o| PERFORMANCE.contains(&c.d.slots[o.2].1.as_str()));
                if perf && slot_of(g).is_some_and(|s| !have.contains(&s)) && seen.insert(g) {
                    out.push(g);
                }
            }
        }
    }
    let mut n = 0;
    while n < out.len() {
        for o in &c.d.groups[out[n]] {
            if parts.contains(&o.0) {
                for &g in c.sub.get(&o.0).map(|v| v.as_slice()).unwrap_or(&[]) {
                    if seen.insert(g) {
                        out.push(g);
                    }
                }
            }
        }
        n += 1;
    }
    out
}

fn opens(c: &Catalog, part: u32) -> HashSet<usize> {
    c.sub.get(&part).map(|v| v.iter().copied().collect()).unwrap_or_default()
}

/// Whether the catalogue knows this vehicle item.
pub fn known(item: u32) -> bool {
    catalog().specs.contains_key(&item)
}

/// What can be changed on a vehicle with these parts.
pub fn shop(item: u32, parts: &[u32]) -> Vec<ModSlot> {
    let c = catalog();
    let Some(spec) = c.specs.get(&item) else { return vec![] };
    let have: HashSet<u32> = parts.iter().copied().collect();
    let mut out = Vec::new();
    for g in active(c, spec, &have) {
        let opts = &c.d.groups[g];
        let fitted: Vec<&(u32, u32, usize, u8)> = opts.iter().filter(|o| have.contains(&o.0)).collect();
        if fitted.len() > 1 {
            continue;
        }
        let cur = fitted.first().copied();
        let want = cur.map(|o| opens(c, o.0)).unwrap_or_default();
        let fit: Vec<(usize, &(u32, u32, usize, u8))> = opts.iter().enumerate().filter(|(_, o)| Some(o.0) == cur.map(|x| x.0) || opens(c, o.0) == want).collect();
        let can_clear = cur.is_some_and(|_| want.is_empty() && (spec.optional.contains(&g) || !spec.groups.contains(&g) && opts.iter().all(|o| !c.sub.contains_key(&o.0))));
        if fit.len() < 2 && !(can_clear && fit.len() == 1) {
            continue;
        }
        // the slot most of the options sit in names the group
        let mut tally: HashMap<usize, usize> = HashMap::new();
        fit.iter().for_each(|(_, o)| *tally.entry(o.2).or_default() += 1);
        let slot = tally.into_iter().max_by_key(|&(s, n)| (n, usize::MAX - s)).map(|(s, _)| s).unwrap_or(0);
        let (hash, name) = &c.d.slots[slot];
        let label = if name.is_empty() { format!("Part group {hash}") } else { title(name) };
        let levels = kind(name) == "performance";
        let options = fit
            .iter()
            .map(|&(n, o)| ModOption {
                part: format!("{:08x}", o.0),
                label: match c.names.get(&o.0) {
                    Some(nm) => title(nm),
                    None if levels => format!("Level {}", n + 1),
                    None => format!("Option {}", n + 1),
                },
                stock: o.3 != 0,
            })
            .collect();
        out.push(ModSlot { group: g, label, kind: kind(name).into(), current: cur.map(|o| format!("{:08x}", o.0)).unwrap_or_default(), options, can_clear });
    }
    out.sort_by_key(|s| (["performance", "wheels", "body", "lights", "interior", "other"].iter().position(|k| *k == s.kind), s.label.clone(), s.group));
    out
}

/// One change to a part list, worked out and checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub label: String,
    pub from: String,
    pub to: String,
    /// The inventory item of the part taken off and of the part put on (0: none).
    pub old_item: u32,
    pub new_item: u32,
    /// The slot a new inventory row goes to, when the catalogue can name it.
    pub slot: Option<u32>,
    /// The part put on is one vehicles come with: the game keeps no inventory row for those.
    pub stock: bool,
}

/// Fits `part` (None: nothing) in `group`, in place in `parts`.
pub fn fit(item: u32, parts: &mut Vec<u32>, group: usize, part: Option<u32>) -> Result<Option<Change>, String> {
    let c = catalog();
    let spec = c.specs.get(&item).ok_or("FurrVI has no mod list for this vehicle.")?;
    let slots = shop(item, parts);
    let s = slots.iter().find(|s| s.group == group).ok_or("That part group cannot be changed on this vehicle as it is now.")?;
    let cur = u32::from_str_radix(&s.current, 16).ok().filter(|_| !s.current.is_empty());
    if cur == part {
        return Ok(None);
    }
    let name = |p: Option<u32>| p.and_then(|p| s.options.iter().find(|o| o.part == format!("{p:08x}"))).map(|o| o.label.clone()).unwrap_or_else(|| "stock".into());
    let opt = |p: u32| c.d.groups[group].iter().find(|o| o.0 == p);
    match part {
        Some(p) => {
            if !s.options.iter().any(|o| o.part == format!("{p:08x}")) {
                return Err(format!("{} has no such option on this vehicle.", s.label));
            }
            if parts.contains(&p) {
                return Err("That part is already on the vehicle.".into());
            }
            match cur.and_then(|x| parts.iter().position(|&y| y == x)) {
                Some(at) => parts[at] = p,
                None => parts.push(p),
            }
        }
        None => {
            if !s.can_clear {
                return Err(format!("{} cannot be left empty.", s.label));
            }
            parts.retain(|&y| Some(y) != cur);
        }
    }
    let new = part.and_then(opt);
    let slot = new.filter(|_| spec.base).and_then(|o| {
        let n = &c.d.slots[o.2].1;
        (!n.is_empty()).then(|| super::joaat(&format!("slotid_vmod_{}_base_{n}", spec.model)))
    });
    Ok(Some(Change { label: s.label.clone(), from: name(cur), to: name(part), old_item: cur.and_then(opt).map(|o| o.1).unwrap_or(0), new_item: new.map(|o| o.1).unwrap_or(0), slot, stock: new.is_some_and(|o| o.3 != 0) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_loads() {
        let c = catalog();
        assert!(c.specs.len() > 300 && c.d.groups.len() > 5000);
        assert!(c.d.groups.iter().flatten().all(|o| o.2 < c.d.slots.len()));
        assert!(c.specs.values().all(|s| s.groups.iter().chain(&s.optional).all(|&g| g < c.d.groups.len())));
        assert!(c.sub.values().flatten().all(|&g| g < c.d.groups.len()));
    }

    #[test]
    fn engine_levels_swap_in_place() {
        // the Emerus of a test save: its fourth engine option fitted
        let item = super::super::joaat("vehiclespec_emerus_base_spec_item");
        let c = catalog();
        let spec = &c.specs[&item];
        let engine = c.d.slots.iter().position(|s| s.1 == "engine").unwrap();
        let g = *spec.groups.iter().find(|&&g| c.d.groups[g].iter().all(|o| o.2 == engine) && c.d.groups[g].len() == 4).unwrap();
        let opts: Vec<u32> = c.d.groups[g].iter().map(|o| o.0).collect();
        let mut parts = vec![1, opts[3], 2];
        let s = shop(item, &parts);
        let e = s.iter().find(|s| s.group == g).unwrap();
        assert_eq!((e.label.as_str(), e.kind.as_str(), e.options.len(), e.can_clear), ("Engine", "performance", 4, true));
        assert_eq!(e.current, format!("{:08x}", opts[3]));
        let ch = fit(item, &mut parts, g, Some(opts[0])).unwrap().unwrap();
        assert_eq!(parts, vec![1, opts[0], 2]);
        assert_eq!((ch.from.as_str(), ch.to.as_str()), ("Level 4", "Level 1"));
        assert!(ch.old_item != 0 && ch.new_item != 0 && ch.old_item != ch.new_item);
        assert_eq!(ch.slot, Some(super::super::joaat("slotid_vmod_emerus_base_engine")));
        // the police build of the Montagne takes the shop build's engine group
        let police = c.specs.iter().find(|(_, s)| s.model == "montagne" && !s.base).map(|(k, _)| *k).unwrap();
        let ps = shop(police, &[]);
        assert!(ps.iter().any(|s| s.label == "Engine" && s.options.len() == 4), "{:?}", ps.iter().filter(|s| s.kind == "performance").map(|s| &s.label).collect::<Vec<_>>());
        assert!(ps.iter().any(|s| s.label == "Transmission"));
        // the same again changes nothing; a part that is no option is refused
        assert_eq!(fit(item, &mut parts, g, Some(opts[0])).unwrap(), None);
        assert!(fit(item, &mut parts, g, Some(12345)).is_err());
        // stock Emeruses carry no engine part, so the group may be emptied, and filled again
        let ch = fit(item, &mut parts, g, None).unwrap().unwrap();
        assert_eq!((parts.clone(), ch.new_item, ch.to.as_str()), (vec![1, 2], 0, "stock"));
        let s = shop(item, &parts);
        assert_eq!(s.iter().find(|s| s.group == g).map(|s| (s.current.as_str(), s.options.len())), Some(("", 4)));
        fit(item, &mut parts, g, Some(opts[2])).unwrap().unwrap();
        assert_eq!(parts, vec![1, 2, opts[2]]);
    }
}

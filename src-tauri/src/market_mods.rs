//! Marketplace mods (pack format 3, 2026-12-09): script mods, menus and their runtimes, which change no game file.
//!
//! A mod pack's manifest has a `mod` section instead of `files` / `ranges` / `textures`. Installing writes the
//! mod's files into the launcher's config folder (`market\<item>\mod\`), checked by SHA-256, plus what its `fetch`
//! names: a zip downloaded from the mod's own release page (Menyoo's core may not be passed on by anyone but its
//! author, so the player's launcher fetches the official file itself), checked by SHA-256 and unpacked.
//!
//! Nothing goes into the game or the build folders. Each Play stages the mods turned on (and made for that build)
//! into run folders (`mods-run\<folder>\`): items that share a runtime share a folder (Kerosene and its addons share
//! ViceHook's, which loads every `.asi` beside it; the VISE scripts share VISE's), and the launcher passes their
//! entry DLLs to the build in `VICTORY_LOAD_DLLS` (FurrVI's MAX, ASTRA and POTATO load each one at the title's
//! start). A mod turned off is left out of the list and its files out of the run folder, so it's off without being
//! removed; what the mods write there themselves (their settings, saves) stays.
//!
//! An item's `settings` say what the Mods page lets the player change and where each value goes (an ini key, a JSON
//! field, a line of a Luau script's CONFIG table, the helper's environment or arguments, or which of the item's files
//! is staged). The launcher writes them before each Play.

use super::{hex, set, Job, Manifest};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};

pub(super) const MOD_FORMAT: u32 = 3;
const RUN: &str = "mods-run";
const SETTINGS: &str = "market-mods.json";
const STAGED: &str = ".furrvi-staged.json";
const MAX_FETCH: u64 = 300 << 20;

/// A file of the pack: `path` under the item's folder, its bytes at `blob`.
#[derive(Debug, Clone, Deserialize)]
pub(super) struct ModFile {
    pub path: String,
    pub blob: u64,
    pub len: u64,
    pub sha256: String,
}

/// A zip from the mod's own release: `take` maps a path prefix inside the zip to one under the item's folder.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub(super) struct Fetch {
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
    pub take: Vec<[String; 2]>,
}

/// Stages `from` (a file, or a folder ending in `/`) of the item's folder as `to` in the run folder; only `when`
/// (`setting=value`, or `setting!=value`) holds. A `seed` file is put there once and never overwritten or removed:
/// the mod's own settings file, which it rewrites.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub(super) struct Stage {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub when: Option<String>,
    #[serde(default)]
    pub seed: bool,
}

/// Where a setting's value goes.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(tag = "to", rename_all = "lowercase")]
pub(super) enum Write {
    /// `name = value` in an ini file of the run folder (in `[section]` when given)
    Ini {
        file: String,
        #[serde(default)]
        section: Option<String>,
        name: String,
    },
    /// a top-level field of a JSON file of the run folder (a number when `number`)
    Json {
        file: String,
        name: String,
        #[serde(default)]
        number: bool,
    },
    /// `name = "value",` in a Luau script's CONFIG table
    Luau { file: String, name: String },
    /// an environment variable of the helper (keys stay off the command line)
    Env { name: String },
    /// `name value` on the helper's command line (a toggle adds just `name` when on)
    Arg { name: String },
    /// only chooses which files are staged (see `Stage::when`)
    Stage,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// A setting the Mods page shows. `kind`: key (a hotkey), choice, toggle ("on"/"off"), text or secret. `scope`:
/// settings of a shared runtime (VISE's menu key) are kept once for every item that has them.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub hint: String,
    pub kind: String,
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub choices: Vec<Choice>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default, skip_serializing)]
    pub(super) write: Vec<Write>,
}

/// A program that runs beside the game while it runs (AI NPCs' helper): `exe` and `args` under the run folder,
/// `{run}` naming it.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub(super) struct Helper {
    pub exe: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// shown in its own window (the player asked for it) rather than logged
    #[serde(default)]
    pub window_setting: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct ModSpec {
    pub folder: String,
    #[serde(default)]
    pub files: Vec<ModFile>,
    #[serde(default)]
    pub fetch: Option<Fetch>,
    #[serde(default)]
    pub stage: Vec<Stage>,
    #[serde(default)]
    pub load: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub requires: Vec<String>,
    pub builds: Vec<String>,
    #[serde(default)]
    pub settings: Vec<Setting>,
    #[serde(default)]
    pub helper: Option<Helper>,
}

/// What the record keeps of an installed mod (the files are in `market\<item>\mod\`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct InstalledMod {
    pub folder: String,
    /// path under the item's folder → SHA-256
    pub files: BTreeMap<String, String>,
    #[serde(default)]
    pub stage: Vec<Stage>,
    #[serde(default)]
    pub load: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub builds: Vec<String>,
    #[serde(default)]
    pub settings: Vec<StoredSetting>,
    #[serde(default)]
    pub helper: Option<Helper>,
}

/// `Setting` with where it goes (kept in the record; the Mods page gets `Setting` without it).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct StoredSetting {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub hint: String,
    pub kind: String,
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub choices: Vec<Choice>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub write: Vec<Write>,
}

impl From<&Setting> for StoredSetting {
    fn from(s: &Setting) -> Self {
        StoredSetting {
            id: s.id.clone(),
            label: s.label.clone(),
            hint: s.hint.clone(),
            kind: s.kind.clone(),
            default: s.default.clone(),
            choices: s.choices.clone(),
            scope: s.scope.clone(),
            write: s.write.clone(),
        }
    }
}

impl StoredSetting {
    pub fn public(&self) -> Setting {
        Setting {
            id: self.id.clone(),
            label: self.label.clone(),
            hint: self.hint.clone(),
            kind: self.kind.clone(),
            default: self.default.clone(),
            choices: self.choices.clone(),
            scope: self.scope.clone(),
            write: Vec::new(),
        }
    }
    /// The key its value is kept under in `market-mods.json`.
    fn slot(&self, item: &str) -> String {
        match &self.scope {
            Some(s) => format!("@{s}"),
            None => item.to_string(),
        }
    }
}

/// `a/b/c` under `root`; nothing absolute and no `..`.
pub(super) fn under(root: &Path, rel: &str) -> Result<PathBuf, String> {
    super::target(root, rel)
}

pub(super) fn item_dir(store: &Path, item: &str) -> PathBuf {
    store.join(item).join("mod")
}

pub fn run_root(config: &Path) -> PathBuf {
    config.join(RUN)
}

fn check_spec(spec: &ModSpec) -> Result<(), String> {
    let name_ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !name_ok(&spec.folder) {
        return Err("The pack's mod folder name is damaged.".into());
    }
    let probe = Path::new("x");
    for f in &spec.files {
        under(probe, &f.path)?;
    }
    for s in &spec.stage {
        under(probe, s.from.trim_end_matches('/'))?;
        under(probe, s.to.trim_end_matches('/'))?;
    }
    for l in &spec.load {
        under(probe, l)?;
    }
    if let Some(f) = &spec.fetch {
        if !f.url.starts_with("https://github.com/") {
            return Err("The pack fetches from somewhere other than GitHub.".into());
        }
        for [a, b] in &f.take {
            under(probe, a.trim_end_matches('/'))?;
            under(probe, b.trim_end_matches('/'))?;
        }
    }
    Ok(())
}

/// Writes the item's files (the pack's and the fetched zip's) into `market\<item>\mod\`, in a fresh folder that
/// replaces the old one only once everything is there and checked.
pub(super) fn install_mod(store: &Path, item: &str, man: &Manifest, blob: &[u8], job: &Job) -> Result<InstalledMod, String> {
    let spec = man.r#mod.as_ref().ok_or("The pack has no mod in it.")?;
    check_spec(spec)?;
    let dir = item_dir(store, item);
    let fresh = store.join(item).join("mod.new");
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh).map_err(|e| format!("couldn't create {}: {e}", fresh.display()))?;
    let mut files = BTreeMap::new();
    let result = (|| -> Result<(), String> {
        let total: u64 = spec.files.iter().map(|f| f.len).sum();
        set(job, "patch", "Installing", total);
        for f in &spec.files {
            let bytes = usize::try_from(f.blob)
                .ok()
                .and_then(|at| blob.get(at..at.checked_add(f.len as usize)?))
                .ok_or("The pack is cut short.")?;
            if hex(&Sha256::digest(bytes)) != f.sha256 {
                return Err("The pack is damaged (checksum). Try again.".into());
            }
            let out = under(&fresh, &f.path)?;
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p).map_err(|e| format!("couldn't create {}: {e}", p.display()))?;
            }
            std::fs::write(&out, bytes).map_err(|e| format!("couldn't write {}: {e}", out.display()))?;
            files.insert(f.path.replace('\\', "/"), f.sha256.clone());
            job.lock().unwrap().done += f.len;
        }
        if let Some(fetch) = &spec.fetch {
            fetch_into(fetch, &fresh, &mut files, job)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&fresh);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&fresh, &dir).map_err(|e| format!("couldn't put the mod in place ({}): {e}", dir.display()))?;
    Ok(InstalledMod {
        folder: spec.folder.clone(),
        files,
        stage: spec.stage.clone(),
        load: spec.load.clone(),
        env: spec.env.clone(),
        requires: spec.requires.clone(),
        builds: spec.builds.iter().map(|b| b.to_ascii_lowercase()).collect(),
        settings: spec.settings.iter().map(StoredSetting::from).collect(),
        helper: spec.helper.clone(),
    })
}

/// Downloads the zip a pack names from the mod's release page, checks it and copies what `take` names out of it.
fn fetch_into(fetch: &Fetch, dir: &Path, files: &mut BTreeMap<String, String>, job: &Job) -> Result<(), String> {
    set(job, "download", "Downloading from the mod's release page", fetch.size);
    let resp = crate::tierbuild::agent()?
        .get(&fetch.url)
        .timeout(std::time::Duration::from_secs(1800))
        .call()
        .map_err(|e| format!("Download from the mod's release page failed: {e}"))?;
    let zip = dir.join(".fetch.zip");
    let mut out = std::fs::File::create(&zip).map_err(|e| format!("couldn't write {}: {e}", zip.display()))?;
    let mut reader = resp.into_reader().take(MAX_FETCH + 1);
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut got = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        std::io::Write::write_all(&mut out, &buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        job.lock().unwrap().done = got;
    }
    drop(out);
    if got > MAX_FETCH {
        return Err("The mod's download is too big.".into());
    }
    if hex(&h.finalize()) != fetch.sha256.to_ascii_lowercase() {
        let _ = std::fs::remove_file(&zip);
        return Err("The mod's release file isn't the one this item was made for (its author may have replaced it). Nothing was changed.".into());
    }
    set(job, "patch", "Unpacking", 0);
    let unpacked = dir.join(".fetch");
    std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
    let mut tar = std::process::Command::new(crate::tierbuild::tar_exe());
    tar.arg("-xf").arg(&zip).arg("-C").arg(&unpacked).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        tar.creation_flags(0x0800_0000);
    }
    let o = tar.output().map_err(|e| format!("couldn't start tar: {e}"));
    let _ = std::fs::remove_file(&zip);
    let o = o?;
    if !o.status.success() {
        let _ = std::fs::remove_dir_all(&unpacked);
        return Err(format!("Unpacking the mod failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    let result = (|| -> Result<(), String> {
        for [from, to] in &fetch.take {
            let src = under(&unpacked, from.trim_end_matches('/'))?;
            let dst_rel = to.trim_end_matches('/');
            if src.is_dir() {
                for (rel, path) in walk(&src)? {
                    let r = format!("{dst_rel}/{rel}");
                    copy_in(&path, &under(dir, &r)?, &r, files)?;
                }
            } else if src.is_file() {
                copy_in(&src, &under(dir, dst_rel)?, dst_rel, files)?;
            } else {
                return Err(format!("The mod's release file has no {from}."));
            }
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&unpacked);
    result
}

fn copy_in(src: &Path, dst: &Path, rel: &str, files: &mut BTreeMap<String, String>) -> Result<(), String> {
    if let Some(p) = dst.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("couldn't create {}: {e}", p.display()))?;
    }
    let bytes = std::fs::read(src).map_err(|e| format!("couldn't read {}: {e}", src.display()))?;
    std::fs::write(dst, &bytes).map_err(|e| format!("couldn't write {}: {e}", dst.display()))?;
    files.insert(rel.to_string(), hex(&Sha256::digest(&bytes)));
    Ok(())
}

/// Every file under `dir`, as (`a/b/c` relative path, full path).
fn walk(dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let mut out = Vec::new();
    let mut todo = vec![(String::new(), dir.to_path_buf())];
    while let Some((rel, d)) = todo.pop() {
        for e in std::fs::read_dir(&d).map_err(|e| format!("couldn't read {}: {e}", d.display()))?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            let p = e.path();
            if p.is_dir() {
                todo.push((r, p));
            } else {
                out.push((r, p));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Whether the item's files are still in the launcher's folder (as installed: sizes and presence).
pub(super) fn mod_present(store: &Path, item: &str, m: &InstalledMod) -> bool {
    let dir = item_dir(store, item);
    m.files.keys().all(|p| under(&dir, p).is_ok_and(|t| t.is_file()))
}

pub(super) fn remove_mod(store: &Path, item: &str) -> Result<(), String> {
    let dir = store.join(item);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("couldn't remove {}: {e}", dir.display()))?;
    }
    Ok(())
}

// ---- settings --------------------------------------------------------------------------------------------------

pub(super) type Values = BTreeMap<String, BTreeMap<String, String>>;

pub(super) fn read_values(config: &Path) -> Values {
    std::fs::read(config.join(SETTINGS)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub(super) fn write_values(config: &Path, v: &Values) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    std::fs::write(config.join(SETTINGS), json).map_err(|e| format!("couldn't save the mod settings: {e}"))
}

/// The value in effect: what the player set, else the item's default.
pub(super) fn value_of(values: &Values, item: &str, s: &StoredSetting) -> String {
    values.get(&s.slot(item)).and_then(|m| m.get(&s.id)).cloned().unwrap_or_else(|| s.default.clone())
}

pub(super) fn set_value(values: &mut Values, item: &str, s: &StoredSetting, value: &str) -> Result<(), String> {
    match s.kind.as_str() {
        "toggle" if value != "on" && value != "off" => return Err(format!("{}: on or off", s.label)),
        "key" | "choice" if !s.choices.is_empty() && !s.choices.iter().any(|c| c.value == value) => {
            return Err(format!("{}: not one of its choices", s.label))
        }
        _ => {}
    }
    if value.len() > 4096 || value.contains(['\r', '\n']) {
        return Err(format!("{}: one line, please", s.label));
    }
    values.entry(s.slot(item)).or_default().insert(s.id.clone(), value.to_string());
    Ok(())
}

/// Whether `when` (`id=value` or `id!=value`) holds for the item's settings.
fn holds(when: &Option<String>, values: &Values, item: &str, settings: &[StoredSetting]) -> bool {
    let Some(w) = when else { return true };
    let (id, want, neg) = match w.split_once("!=") {
        Some((a, b)) => (a, b, true),
        None => match w.split_once('=') {
            Some((a, b)) => (a, b, false),
            None => return true,
        },
    };
    let now = settings.iter().find(|s| s.id == id.trim()).map(|s| value_of(values, item, s)).unwrap_or_default();
    (now == want.trim()) != neg
}

/// `name = value` in an ini text: replaces the line (in `[section]`, or before any section) or adds it.
pub(super) fn ini_set(text: &str, section: Option<&str>, name: &str, value: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let in_section = |s: &Option<String>| match (section, s) {
        (None, None) => true,
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        _ => false,
    };
    let mut current: Option<String> = None;
    let mut section_end: Option<usize> = if section.is_none() { Some(0) } else { None };
    for i in 0..lines.len() {
        let t = lines[i].trim();
        if t.starts_with('[') && t.ends_with(']') {
            current =Some(t[1..t.len() - 1].trim().to_string());
            if in_section(&current) {
                section_end = Some(i + 1);
            }
            continue;
        }
        if in_section(&current) {
            if !t.is_empty() {
                section_end = Some(i + 1);
            }
            if t.starts_with(';') || t.starts_with('#') {
                continue;
            }
            if let Some((k, _)) = t.split_once('=') {
                if k.trim().eq_ignore_ascii_case(name) {
                    let spaced = lines[i].contains(" = ");
                    lines[i] = if spaced { format!("{name} = {value}") } else { format!("{name}={value}") };
                    return lines.join(nl) + nl;
                }
            }
        }
    }
    match (section, section_end) {
        (_, Some(at)) => lines.insert(at.min(lines.len()), format!("{name} = {value}")),
        (Some(s), None) => {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(format!("[{s}]"));
            lines.push(format!("{name} = {value}"));
        }
        (None, None) => lines.insert(0, format!("{name} = {value}")),
    }
    lines.join(nl) + nl
}

/// `name = "value",` (or a number / true / false as it was) in a Luau CONFIG table: the first line that sets `name`.
pub(super) fn luau_set(text: &str, name: &str, value: &str) -> Option<String> {
    let re = regex::Regex::new(&format!(r#"(?m)^(\s*{}\s*=\s*)("[^"\n]*"|[^,\s\n]+)"#, regex::escape(name))).ok()?;
    let caps = re.captures(text)?;
    let old = caps.get(2)?;
    let quoted = old.as_str().starts_with('"');
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    let new = if quoted { format!("\"{escaped}\"") } else { value.to_string() };
    let mut out = String::with_capacity(text.len() + new.len());
    out.push_str(&text[..old.start()]);
    out.push_str(&new);
    out.push_str(&text[old.end()..]);
    Some(out)
}

fn json_set(text: &str, name: &str, value: &str, number: bool) -> Result<String, String> {
    let mut v: serde_json::Value = if text.trim().is_empty() { serde_json::json!({}) } else { serde_json::from_str(text).map_err(|e| e.to_string())? };
    let obj = v.as_object_mut().ok_or("not a JSON object")?;
    let val = if number {
        serde_json::Value::from(value.trim().parse::<i64>().map_err(|_| format!("{value} isn't a number"))?)
    } else if value == "on" || value == "off" {
        serde_json::Value::from(value == "on")
    } else {
        serde_json::Value::from(value)
    };
    obj.insert(name.to_string(), val);
    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
}

// ---- staging ---------------------------------------------------------------------------------------------------

/// What a Play loads: the DLLs (in order), environment for the build, and the helpers to start beside it.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Prepared {
    pub dlls: Vec<PathBuf>,
    pub env: Vec<(String, String)>,
    pub helpers: Vec<HelperStart>,
    /// item ids loaded
    pub items: Vec<String>,
    /// what didn't load and why, for the launch log
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HelperStart {
    pub item: String,
    pub exe: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: PathBuf,
    pub window: bool,
}

/// One item as staging sees it.
pub(super) struct Active<'a> {
    pub id: &'a str,
    pub m: &'a InstalledMod,
}

/// The run-folder path → item-folder path of what `item` stages for these settings.
fn wanted_files(store: &Path, a: &Active, values: &Values) -> Result<BTreeMap<String, (PathBuf, bool)>, String> {
    let src = item_dir(store, a.id);
    let mut out = BTreeMap::new();
    let rules: Vec<Stage> = if a.m.stage.is_empty() {
        vec![Stage { from: String::new(), to: String::new(), when: None, seed: false }]
    } else {
        a.m.stage.clone()
    };
    for rule in &rules {
        if !holds(&rule.when, values, a.id, &a.m.settings) {
            continue;
        }
        let from = rule.from.trim_end_matches('/');
        let folder = rule.from.is_empty() || rule.from.ends_with('/');
        for rel in a.m.files.keys() {
            let to = if folder {
                if from.is_empty() {
                    rel.clone()
                } else if let Some(rest) = rel.strip_prefix(&format!("{from}/")) {
                    let to = rule.to.trim_end_matches('/');
                    if to.is_empty() { rest.to_string() } else { format!("{to}/{rest}") }
                } else {
                    continue;
                }
            } else if rel == from {
                rule.to.clone()
            } else {
                continue;
            };
            out.insert(to, (under(&src, rel)?, rule.seed));
        }
    }
    Ok(out)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) if x.len() == y.len() => std::fs::read(a).ok() == std::fs::read(b).ok(),
        _ => false,
    }
}

/// Makes each run folder hold exactly what the active items stage (seed files only once), leaving what the mods
/// wrote there themselves. Returns the run folders by name.
pub(super) fn stage(config: &Path, store: &Path, active: &[Active], values: &Values) -> Result<BTreeMap<String, PathBuf>, String> {
    let root = run_root(config);
    let mut by_folder: BTreeMap<String, BTreeMap<String, (PathBuf, bool)>> = BTreeMap::new();
    for a in active {
        let files = wanted_files(store, a, values)?;
        by_folder.entry(a.m.folder.clone()).or_default().extend(files);
    }
    // folders that had staged files before and have no active item now: empty them (their own files stay)
    if let Ok(list) = std::fs::read_dir(&root) {
        for e in list.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.path().is_dir() && !by_folder.contains_key(&name) {
                by_folder.insert(name, BTreeMap::new());
            }
        }
    }
    let mut out = BTreeMap::new();
    for (folder, files) in by_folder {
        let dir = root.join(&folder);
        std::fs::create_dir_all(&dir).map_err(|e| format!("couldn't create {}: {e}", dir.display()))?;
        let record = dir.join(STAGED);
        let before: BTreeSet<String> = std::fs::read(&record).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut now = BTreeSet::new();
        for (rel, (src, seed)) in &files {
            let dst = under(&dir, rel)?;
            if *seed {
                if !dst.exists() {
                    copy_file(src, &dst)?;
                }
                continue;
            }
            if !same_file(src, &dst) {
                copy_file(src, &dst)?;
            }
            now.insert(rel.clone());
        }
        for gone in before.difference(&now) {
            if let Ok(p) = under(&dir, gone) {
                let _ = std::fs::remove_file(&p);
                // an emptied folder of ours goes too
                let mut d = p.parent().map(Path::to_path_buf);
                while let Some(x) = d.filter(|x| x.starts_with(&dir) && x != &dir) {
                    if std::fs::remove_dir(&x).is_err() {
                        break;
                    }
                    d = x.parent().map(Path::to_path_buf);
                }
            }
        }
        std::fs::write(&record, serde_json::to_vec(&now).unwrap_or_default()).map_err(|e| format!("couldn't write {}: {e}", record.display()))?;
        out.insert(folder, dir);
    }
    Ok(out)
}

fn copy_file(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(p) = dst.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("couldn't create {}: {e}", p.display()))?;
    }
    std::fs::copy(src, dst).map(|_| ()).map_err(|e| {
        if e.raw_os_error() == Some(32) {
            format!("{} is in use (is the game still running?)", dst.display())
        } else {
            format!("couldn't write {}: {e}", dst.display())
        }
    })
}

/// Writes the active items' settings into their run folders, and collects their helper's environment and arguments.
fn write_settings(dirs: &BTreeMap<String, PathBuf>, a: &Active, values: &Values) -> Result<(Vec<(String, String)>, Vec<String>), String> {
    let dir = &dirs[&a.m.folder];
    let (mut env, mut args) = (Vec::new(), Vec::new());
    for s in &a.m.settings {
        let v = value_of(values, a.id, s);
        for w in &s.write {
            match w {
                Write::Ini { file, section, name } => {
                    let p = under(dir, file)?;
                    let text = std::fs::read_to_string(&p).unwrap_or_default();
                    let new = ini_set(&text, section.as_deref(), name, &v);
                    if new != text {
                        if let Some(d) = p.parent() {
                            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                        }
                        std::fs::write(&p, new).map_err(|e| format!("couldn't write {}: {e}", p.display()))?;
                    }
                }
                Write::Json { file, name, number } => {
                    let p = under(dir, file)?;
                    let text = std::fs::read_to_string(&p).unwrap_or_default();
                    let new = json_set(&text, name, &v, *number).map_err(|e| format!("{}: {e}", p.display()))?;
                    if new != text {
                        if let Some(d) = p.parent() {
                            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                        }
                        std::fs::write(&p, new).map_err(|e| format!("couldn't write {}: {e}", p.display()))?;
                    }
                }
                Write::Luau { file, name } => {
                    let p = under(dir, file)?;
                    let text = std::fs::read_to_string(&p).map_err(|e| format!("couldn't read {}: {e}", p.display()))?;
                    let new = luau_set(&text, name, &v).ok_or_else(|| format!("{} has no {name} to set", p.display()))?;
                    if new != text {
                        std::fs::write(&p, new).map_err(|e| format!("couldn't write {}: {e}", p.display()))?;
                    }
                }
                Write::Env { name } => {
                    if !v.trim().is_empty() {
                        env.push((name.clone(), v.trim().to_string()));
                    }
                }
                Write::Arg { name } => match s.kind.as_str() {
                    "toggle" => {
                        if v == "on" {
                            args.push(name.clone());
                        }
                    }
                    _ if !v.trim().is_empty() => {
                        args.push(name.clone());
                        args.push(v.trim().to_string());
                    }
                    _ => {}
                },
                Write::Stage => {}
            }
        }
    }
    Ok((env, args))
}

/// The items to load on `build` ("max", "astra", "potato"): installed, on, made for it, with what they need on.
pub(super) fn choose<'a>(items: &'a BTreeMap<String, (bool, InstalledMod)>, build: &str) -> (Vec<Active<'a>>, Vec<String>) {
    let mut notes = Vec::new();
    let on = |id: &str| items.get(id).is_some_and(|(e, _)| *e);
    let mut out = Vec::new();
    for (id, (enabled, m)) in items {
        if !enabled {
            continue;
        }
        if !m.builds.iter().any(|b| b.eq_ignore_ascii_case(build)) {
            notes.push(format!("{id}: not made for {}", build.to_ascii_uppercase()));
            continue;
        }
        if let Some(missing) = m.requires.iter().find(|r| !on(r)) {
            notes.push(format!("{id}: needs {missing} installed and on"));
            continue;
        }
        out.push(Active { id, m });
    }
    // a runtime others need loads first (Kerosene before its addons), then by name
    out.sort_by_key(|a| (items.values().all(|(_, m)| !m.requires.iter().any(|r| r == a.id)), a.id.to_string()));
    (out, notes)
}

/// Stages and configures the mods for a Play of `build`. `title`: the image the build runs (the .viper with the FurrVI
/// menu), for runtimes that check its size.
pub(super) fn prepare_with(config: &Path, store: &Path, items: &BTreeMap<String, (bool, InstalledMod)>, build: &str, title: Option<&Path>) -> Result<Prepared, String> {
    let values = read_values(config);
    let (active, notes) = choose(items, build);
    let dirs = stage(config, store, &active, &values)?;
    let mut p = Prepared { notes, ..Default::default() };
    let mut loaded = BTreeSet::new();
    for a in &active {
        let dir = &dirs[&a.m.folder];
        let (env, args) = write_settings(&dirs, a, &values)?;
        for l in &a.m.load {
            let dll = under(dir, l)?;
            if !dll.is_file() {
                p.notes.push(format!("{}: {l} isn't there", a.id));
                continue;
            }
            if loaded.insert(dll.clone()) {
                p.dlls.push(dll);
            }
        }
        for (k, v) in &a.m.env {
            if !p.env.iter().any(|(x, _)| x == k) {
                p.env.push((k.clone(), v.clone()));
            }
        }
        if let Some(h) = &a.m.helper {
            let fill = |s: &str| s.replace("{run}", &dir.display().to_string());
            let window = h.window_setting.as_ref().is_some_and(|id| {
                a.m.settings.iter().find(|s| &s.id == id).is_some_and(|s| value_of(&values, a.id, s) == "on")
            });
            let mut all_args: Vec<String> = h.args.iter().map(|x| fill(x)).collect();
            all_args.extend(args);
            p.helpers.push(HelperStart { item: a.id.to_string(), exe: under(dir, &h.exe)?, args: all_args, env, cwd: dir.clone(), window });
        }
        p.items.push(a.id.to_string());
    }
    if let Some(t) = title {
        if let Some(dir) = dirs.get("vise").filter(|_| active.iter().any(|a| a.m.folder == "vise")) {
            vise_profile(dir, t);
        }
    }
    Ok(p)
}

/// VISE knows the game by its image size: with the FurrVI menu the game runs from a patched image (the .viper),
/// whose size can differ. Then a copy of VISE's profile with that size (the code VISE hooks is where it was).
fn vise_profile(dir: &Path, title: &Path) {
    let extra = dir.join(r"profiles\1.0.2.1-furrvi.json");
    let Some(size) = image_size(title) else { return };
    let Ok(text) = std::fs::read_to_string(dir.join(r"profiles\1.0.2.1.json")) else { return };
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&text) else { return };
    if v.get("pe_image_size").and_then(|x| x.as_u64()) == Some(size as u64) {
        let _ = std::fs::remove_file(&extra);
        return;
    }
    v["pe_image_size"] = serde_json::Value::from(size);
    if let Ok(s) = serde_json::to_string_pretty(&v) {
        let _ = std::fs::write(&extra, s);
    }
}

/// SizeOfImage from a PE file's optional header.
pub(super) fn image_size(path: &Path) -> Option<u32> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = vec![0u8; 4096];
    let n = f.read(&mut head).ok()?;
    let head = &head[..n];
    let pe = u32::from_le_bytes(head.get(0x3c..0x40)?.try_into().ok()?) as usize;
    if head.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let opt = pe + 24;
    Some(u32::from_le_bytes(head.get(opt + 56..opt + 60)?.try_into().ok()?))
}

// ---- helpers beside the game -----------------------------------------------------------------------------------

static HELPERS: once_cell::sync::Lazy<std::sync::Mutex<Vec<(String, std::process::Child)>>> = once_cell::sync::Lazy::new(Default::default);

/// Starts the helpers (closing any from an earlier Play) and closes them once no game runs.
pub fn start_helpers(config: &Path, helpers: &[HelperStart]) -> Vec<String> {
    stop_helpers();
    let mut notes = Vec::new();
    for h in helpers {
        if !h.exe.is_file() {
            notes.push(format!("{}: its helper isn't there ({})", h.item, h.exe.display()));
            continue;
        }
        let mut cmd = std::process::Command::new(&h.exe);
        cmd.args(&h.args).current_dir(&h.cwd).stdin(std::process::Stdio::null());
        for (k, v) in &h.env {
            cmd.env(k, v);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            if h.window {
                cmd.creation_flags(0x0000_0010); // its own console
            } else {
                cmd.creation_flags(0x0800_0000);
                let logs = config.join("logs");
                let _ = std::fs::create_dir_all(&logs);
                if let Ok(out) = std::fs::File::create(logs.join(format!("{}-helper.log", h.item))) {
                    if let Ok(err) = out.try_clone() {
                        cmd.stdout(out).stderr(err);
                    }
                }
            }
        }
        match cmd.spawn() {
            Ok(child) => HELPERS.lock().unwrap().push((h.item.clone(), child)),
            Err(e) => notes.push(format!("{}: its helper didn't start: {e}", h.item)),
        }
    }
    if !HELPERS.lock().unwrap().is_empty() {
        std::thread::spawn(|| {
            // give the game time to show up, then wait for it to end
            std::thread::sleep(std::time::Duration::from_secs(60));
            while !crate::processes::list_game_processes().is_empty() {
                std::thread::sleep(std::time::Duration::from_secs(3));
            }
            stop_helpers();
        });
    }
    notes
}

pub fn stop_helpers() {
    for (_, mut c) in HELPERS.lock().unwrap().drain(..) {
        let _ = c.kill();
        let _ = c.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_set_replaces_adds_and_keeps_the_rest() {
        let t = "; top\nmenu_key=F6\n[a]\nx = 1\n";
        assert_eq!(ini_set(t, None, "menu_key", "Home"), "; top\nmenu_key=Home\n[a]\nx = 1\n");
        assert_eq!(ini_set(t, None, "ghost_key", "End"), "; top\nmenu_key=F6\nghost_key = End\n[a]\nx = 1\n");
        assert_eq!(ini_set(t, Some("a"), "x", "2"), "; top\nmenu_key=F6\n[a]\nx = 2\n");
        assert_eq!(ini_set(t, Some("b"), "y", "3"), "; top\nmenu_key=F6\n[a]\nx = 1\n\n[b]\ny = 3\n");
        assert_eq!(ini_set("[settings]\nopen_key = 118\nmodern_ui = true\n[x]\n", Some("settings"), "open_key", "33"), "[settings]\nopen_key = 33\nmodern_ui = true\n[x]\n");
        assert_eq!(ini_set("[s]\na = 1\n\n[t]\n", Some("s"), "b", "2"), "[s]\na = 1\nb = 2\n\n[t]\n");
        assert_eq!(ini_set("", None, "k", "v"), "k = v\n");
        assert_eq!(ini_set("a=1\r\n", None, "a", "2"), "a=2\r\n");
    }

    #[test]
    fn luau_set_changes_one_config_value() {
        let t = "local CONFIG = {\n    text = \"TALK\",        -- the prompt\n    talk_key = \"MOUSE4\",  -- hold\n    reach = 2.5,\n}\n";
        let n = luau_set(t, "talk_key", "V").unwrap();
        assert!(n.contains("talk_key = \"V\",  -- hold"));
        assert!(n.contains("text = \"TALK\""));
        assert!(luau_set(t, "reach", "3").unwrap().contains("reach = 3,"));
        assert!(luau_set(t, "nope", "1").is_none());
        assert!(luau_set(t, "talk_key", "a\"b").unwrap().contains(r#"talk_key = "a\"b""#));
    }

    #[test]
    fn json_set_merges() {
        assert_eq!(serde_json::from_str::<serde_json::Value>(&json_set("{\"a\":1}", "toggle_vk", "34", true).unwrap()).unwrap(), serde_json::json!({"a":1,"toggle_vk":34}));
        assert!(json_set("", "x", "on", false).unwrap().contains("true"));
        assert!(json_set("{}", "x", "F", true).is_err());
    }

    fn installed(folder: &str, files: &[&str], load: &[&str], requires: &[&str], builds: &[&str]) -> InstalledMod {
        InstalledMod {
            folder: folder.into(),
            files: files.iter().map(|f| (f.to_string(), String::new())).collect(),
            load: load.iter().map(|s| s.to_string()).collect(),
            requires: requires.iter().map(|s| s.to_string()).collect(),
            builds: builds.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    fn put(store: &Path, item: &str, rel: &str, body: &str) {
        let p = under(&item_dir(store, item), rel).unwrap();
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }

    #[test]
    fn staging_follows_what_is_on_and_keeps_the_mods_own_files() {
        let tmp = std::env::temp_dir().join(format!("furrvi-mods-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let (config, store) = (tmp.join("config"), tmp.join("config").join("market"));
        put(&store, "kerosene", "ViceHook.dll", "vh");
        put(&store, "kerosene", "Kerosene.asi", "k");
        put(&store, "kerosene", "Kerosene/peds.txt", "peds");
        put(&store, "spotify-radio", "SpotifyRadio.asi", "s");
        put(&store, "swap", "protagonist-swap.dll", "p");
        let mut items = BTreeMap::new();
        items.insert("kerosene".to_string(), (true, installed("vicehook", &["ViceHook.dll", "Kerosene.asi", "Kerosene/peds.txt"], &["ViceHook.dll"], &[], &["max", "astra"])));
        items.insert("spotify-radio".to_string(), (true, installed("vicehook", &["SpotifyRadio.asi"], &[], &["kerosene"], &["astra"])));
        items.insert("swap".to_string(), (true, installed("protagonist-swap", &["protagonist-swap.dll"], &["protagonist-swap.dll"], &[], &["max", "astra"])));
        let run = run_root(&config);

        let p = prepare_with(&config, &store, &items, "astra", None).unwrap();
        assert_eq!(p.dlls, vec![run.join(r"vicehook\ViceHook.dll"), run.join(r"protagonist-swap\protagonist-swap.dll")]);
        assert_eq!(p.items, vec!["kerosene", "spotify-radio", "swap"]);
        assert!(run.join(r"vicehook\SpotifyRadio.asi").is_file());
        // the mod's own file (its settings) stays through every staging
        std::fs::write(run.join(r"vicehook\Kerosene\settings.ini"), "menu_key=F5\n").unwrap();

        // on MAX, Spotify Radio isn't made for it: its .asi leaves ViceHook's folder
        let p = prepare_with(&config, &store, &items, "max", None).unwrap();
        assert!(!run.join(r"vicehook\SpotifyRadio.asi").exists());
        assert!(p.notes.iter().any(|n| n.starts_with("spotify-radio")));
        assert!(run.join(r"vicehook\Kerosene\settings.ini").is_file());

        // Kerosene off: Spotify Radio (which needs it) stays out too, and ViceHook's folder empties but for its own file
        items.get_mut("kerosene").unwrap().0 = false;
        let p = prepare_with(&config, &store, &items, "astra", None).unwrap();
        assert_eq!(p.dlls, vec![run.join(r"protagonist-swap\protagonist-swap.dll")]);
        assert!(!run.join(r"vicehook\ViceHook.dll").exists() && !run.join(r"vicehook\Kerosene\peds.txt").exists());
        assert!(run.join(r"vicehook\Kerosene\settings.ini").is_file());

        // everything removed: the swap folder empties too
        items.clear();
        let p = prepare_with(&config, &store, &items, "astra", None).unwrap();
        assert!(p.dlls.is_empty() && !run.join(r"protagonist-swap\protagonist-swap.dll").exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn settings_choose_files_and_write_where_they_go() {
        let tmp = std::env::temp_dir().join(format!("furrvi-mods-test2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let (config, store) = (tmp.join("config"), tmp.join("config").join("market"));
        std::fs::create_dir_all(&config).unwrap();
        put(&store, "menyoo", "bins/trainer/dxgi.dll", "trainer");
        put(&store, "menyoo", "bins/online/dxgi.dll", "online");
        put(&store, "menyoo", "menyooStuff/menyooConfig.ini", "[settings]\nopen_key = 118\n");
        put(&store, "menyoo", "helper.exe", "h");
        let key = StoredSetting {
            id: "open_key".into(),
            label: "Menu key".into(),
            kind: "key".into(),
            default: "33".into(),
            choices: vec![Choice { value: "33".into(), label: "Page Up".into() }, Choice { value: "118".into(), label: "F7".into() }],
            write: vec![Write::Ini { file: "menyooStuff/menyooConfig.ini".into(), section: Some("settings".into()), name: "open_key".into() }],
            ..Default::default()
        };
        let mode = StoredSetting {
            id: "mode".into(),
            label: "Mode".into(),
            kind: "choice".into(),
            default: "trainer".into(),
            choices: vec![Choice { value: "trainer".into(), label: "Trainer".into() }, Choice { value: "online".into(), label: "Online".into() }],
            write: vec![Write::Stage],
            ..Default::default()
        };
        let secret = StoredSetting { id: "k".into(), label: "Key".into(), kind: "secret".into(), write: vec![Write::Env { name: "API_KEY".into() }], ..Default::default() };
        let mut m = installed("menyoo", &["bins/trainer/dxgi.dll", "bins/online/dxgi.dll", "menyooStuff/menyooConfig.ini", "helper.exe"], &["MenyooDX12.dll"], &[], &["astra"]);
        m.stage = vec![
            Stage { from: "bins/trainer/dxgi.dll".into(), to: "MenyooDX12.dll".into(), when: Some("mode=trainer".into()), seed: false },
            Stage { from: "bins/online/dxgi.dll".into(), to: "MenyooDX12.dll".into(), when: Some("mode=online".into()), seed: false },
            Stage { from: "menyooStuff/".into(), to: "menyooStuff/".into(), when: None, seed: true },
            Stage { from: "helper.exe".into(), to: "helper.exe".into(), when: None, seed: false },
        ];
        m.settings = vec![key.clone(), mode.clone(), secret.clone()];
        m.helper = Some(Helper { exe: "helper.exe".into(), args: vec!["--dir".into(), "{run}".into()], window_setting: None });
        let mut items = BTreeMap::new();
        items.insert("menyoo".to_string(), (true, m));
        let run = run_root(&config).join("menyoo");

        let p = prepare_with(&config, &store, &items, "astra", None).unwrap();
        assert_eq!(std::fs::read_to_string(run.join("MenyooDX12.dll")).unwrap(), "trainer");
        assert_eq!(std::fs::read_to_string(run.join(r"menyooStuff\menyooConfig.ini")).unwrap(), "[settings]\nopen_key = 33\n");
        assert_eq!(p.helpers.len(), 1);
        assert_eq!(p.helpers[0].args, vec!["--dir".to_string(), run.display().to_string()]);
        assert!(p.helpers[0].env.is_empty()); // no key set: nothing passed

        let mut v = read_values(&config);
        set_value(&mut v, "menyoo", &mode, "online").unwrap();
        set_value(&mut v, "menyoo", &key, "118").unwrap();
        set_value(&mut v, "menyoo", &secret, "abc").unwrap();
        assert!(set_value(&mut v, "menyoo", &key, "999").is_err());
        write_values(&config, &v).unwrap();
        let p = prepare_with(&config, &store, &items, "astra", None).unwrap();
        assert_eq!(std::fs::read_to_string(run.join("MenyooDX12.dll")).unwrap(), "online");
        assert!(std::fs::read_to_string(run.join(r"menyooStuff\menyooConfig.ini")).unwrap().contains("open_key = 118"));
        assert_eq!(p.helpers[0].env, vec![("API_KEY".to_string(), "abc".to_string())]);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn shared_scope_keeps_one_value() {
        let s = StoredSetting { id: "menu_key".into(), label: "VISE menu key".into(), kind: "text".into(), default: "34".into(), scope: Some("vise".into()), ..Default::default() };
        let mut v = Values::new();
        set_value(&mut v, "open-all-interiors", &s, "33").unwrap();
        assert_eq!(value_of(&v, "ai-npcs", &s), "33");
    }

    /// The real packs (FurrVI-dev\market\packs\mods, make_mod_pack.py; folder in FURRVI_MOD_PACKS) installed and
    /// staged for each build; Menyoo's fetch downloads its official release (83 MB).
    #[test]
    #[ignore]
    fn real_mod_packs_install_and_stage() {
        let Ok(packs) = std::env::var("FURRVI_MOD_PACKS") else { return };
        let packs = Path::new(&packs);
        let tmp = std::env::temp_dir().join(format!("furrvi-mods-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let (config, store) = (tmp.join("config"), tmp.join("config").join("market"));
        std::fs::create_dir_all(&store).unwrap();
        let summary: serde_json::Value = serde_json::from_slice(&std::fs::read(packs.join("mod-packs.json")).unwrap()).unwrap();
        let mut items = BTreeMap::new();
        for (id, info) in summary.as_object().unwrap() {
            let gz = std::fs::read(packs.join(info["file"].as_str().unwrap())).unwrap();
            let (man, blob) = super::super::unpack(&gz).unwrap();
            assert_eq!(&man.id, id);
            let job: Job = Default::default();
            let m = install_mod(&store, id, &man, &blob, &job).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(mod_present(&store, id, &m), "{id}");
            items.insert(id.clone(), (true, m));
        }
        let run = run_root(&config);
        for build in ["max", "astra", "potato"] {
            let p = prepare_with(&config, &store, &items, build, None).unwrap();
            assert!(p.notes.is_empty(), "{build}: {:?}", p.notes);
            let names: Vec<String> = p.dlls.iter().map(|d| d.strip_prefix(&run).unwrap().display().to_string()).collect();
            // Kerosene first (Spotify Radio needs it), then by name; VISE once for its two scripts
            assert_eq!(names, [r"vicehook\ViceHook.dll", r"vise\vise-boot.dll", r"menyoo\MenyooDX12.dll", r"protagonist-swap\protagonist-swap.dll"]);
            assert_eq!(p.helpers.len(), 1);
            assert!(p.env.contains(&("MENYOO_DX12".into(), "1".into())));
        }
        // what each mod's settings wrote
        let read = |r: &str| std::fs::read_to_string(run.join(r)).unwrap();
        assert!(read(r"vicehook\Kerosene\settings.ini").contains("menu_key = Page Up"));
        assert!(run.join(r"vicehook\SpotifyRadio.asi").is_file());
        assert!(read(r"protagonist-swap\protagonist-swap.ini").contains("menu_key = F5"));
        assert!(read(r"menyoo\menyooStuff\menyooConfig.ini").contains("open_key = 34"));
        assert!(read(r"vise\plugins\vise-menu-settings.json").contains("\"toggle_vk\": 36"));
        assert!(read(r"vise\scripts\ai_npcs.luau").contains("talk_key = \"MOUSE4\""));
        assert!(run.join(r"vise\scripts\open_access.luau").is_file() && run.join(r"vise\ai-npcs-helper\ai_npcs_helper.exe").is_file());
        assert!(run.join(r"vise\ai-npcs-helper\_internal\persona.txt").is_file());
        assert!(!run.join(r"menyoo\menyooStuff\plugins\menyoo_chaos_pack.dll").exists());
        // Menyoo online, chaos on, and AI NPCs off: the right core, the addon in, the helper and its script out
        let mut v = read_values(&config);
        let ms = &items["menyoo-dx12"].1.settings;
        set_value(&mut v, "menyoo-dx12", ms.iter().find(|s| s.id == "mode").unwrap(), "online").unwrap();
        set_value(&mut v, "menyoo-dx12", ms.iter().find(|s| s.id == "chaos").unwrap(), "on").unwrap();
        write_values(&config, &v).unwrap();
        items.get_mut("ai-npcs").unwrap().0 = false;
        let p = prepare_with(&config, &store, &items, "max", None).unwrap();
        assert!(p.helpers.is_empty());
        // its files go; the persona the player may have edited stays
        assert!(!run.join(r"vise\scripts\ai_npcs.luau").exists() && !run.join(r"vise\ai-npcs-helper\ai_npcs_helper.exe").exists());
        assert!(run.join(r"vise\ai-npcs-helper\_internal\persona.txt").is_file());
        assert!(run.join(r"vise\vise-boot.dll").is_file(), "Open All Interiors still needs VISE");
        let online = std::fs::read(item_dir(&store, "menyoo-dx12").join(r"bins\online\dxgi.dll")).unwrap();
        assert_eq!(std::fs::read(run.join(r"menyoo\MenyooDX12.dll")).unwrap(), online);
        assert!(run.join(r"menyoo\menyooStuff\plugins\menyoo_chaos_pack.dll").is_file());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn image_size_reads_the_pe_header() {
        let exe = std::env::current_exe().unwrap();
        assert!(image_size(&exe).is_some_and(|s| s > 0));
        assert!(image_size(Path::new(r"C:\nowhere.exe")).is_none());
    }
}

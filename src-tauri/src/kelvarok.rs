//! KELVAROK (Kelvaroq, a third-party console-compat runtime) as its own card beside ASTRA, POTATO, MAX and VODKA.
//! The game runs through the engine itself, from the package's native folder:
//! `<package>\bin\native\kelvaroq-engine.exe run "<game exe>" --console series-x|series-s --execute -- -skipToIIS`
//! (never `bin\Kelvarok.exe`, the GUI launcher).
//!
//! Its settings live in `%APPDATA%\Kelvaroq` (`KELVAROQ_PROFILE_DIR` moves that): the launcher's `settings`, the
//! global `graphics.json` and per game `games\<key>\graphics.json` + `overlay.toml`, where `<key>` is the first 16
//! hex characters of the SHA-256 of the game exe's lowercase file name (`419239bf355abb2d` for
//! game_scarlett_master.exe). A game without its own graphics.json starts from the global one. With Override on,
//! the card's values are merged into that file before a start, under Kelvaroq's own
//! `Local\KelvaroqSettingsWrite` mutex and after backing it up; unknown keys stay as they are.

use crate::commands::AppState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tauri::State;

pub const KEY: &str = "kelvarok";
/// The release repository the install downloads from (a placeholder until the real one exists).
pub const REPO: &str = "furrVIco/furrVI-KEL";
/// The engine the game runs through (in `<package>\bin\native`).
pub const ENGINE: &str = "kelvaroq-engine.exe";
/// The title's executable.
pub const GAME: &str = "game_scarlett_master.exe";
/// What an install writes into the package folder (its version).
const MARKER: &str = "furrvi-build.json";
/// Kelvaroq's own settings mutex: its launcher and in-game menu take it while they write.
const MUTEX: &str = "Local\\KelvaroqSettingsWrite";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    /// kelvaroq-engine.exe (empty: the build folder's `bin\native\kelvaroq-engine.exe`); a package folder works too
    pub exe: String,
    /// the game's game_scarlett_master.exe (empty: the launcher's game package folder)
    pub game_exe: String,
    /// where the launch logs go (empty: the launcher's config folder)
    pub root: String,
    /// the Home page's chosen card
    pub selected: bool,
    /// --console: series-s or series-x
    pub console: String,
    /// `-- -skipToIIS`: the title's intro scenes play at 100×
    pub skip_intro: bool,
    /// stage the FurrVI menu (VIper patch into the game + ScriptHookVI's core as a Kelvarok script hook)
    pub menu: bool,
    /// write `settings` into the game's graphics.json before every start
    pub override_settings: bool,
    /// graphics.json writes (key -> value; an empty value takes the key out, the default), only with override on
    pub settings: BTreeMap<String, String>,
    /// More KELVAROQ_ variables for a start, `KELVAROQ_NAME=value` separated by `;` or new lines; they win.
    pub extra_env: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            exe: String::new(),
            game_exe: String::new(),
            root: String::new(),
            selected: false,
            console: "series-s".into(),
            skip_intro: false,
            menu: false,
            override_settings: true,
            settings: BTreeMap::new(),
            extra_env: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub prefs: Prefs,
    pub exe: String,
    pub game_exe: String,
    pub root: String,
    /// `%APPDATA%\Kelvaroq\games\<key>`: the folder of this game's settings
    pub title_home: String,
    /// this game's graphics.json (the card's settings are merged into it)
    pub graphics_file: String,
    /// Kelvaroq's launcher settings (JSON)
    pub settings_file: String,
    pub exe_ok: bool,
    pub game_ok: bool,
    /// KELVAROK as downloaded: `<builds folder>\kelvarok`, else `%LOCALAPPDATA%\FurrVI\kelvarok`
    pub kelvarok_dir: Option<String>,
    pub kelvarok_version: Option<String>,
    /// a download in progress
    pub kelvarok_job: Option<crate::darner::MaxJob>,
    /// every setting Kelvaroq's own catalogue knows, with this game's values
    pub catalogue: Vec<Setting>,
}

/// Where a setting lives in graphics.json.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// a top-level key of the file (`display.mode` is inside the object `display`)
    Graphics,
    /// inside `title_settings` (the game's own settings)
    Title,
}

/// One row of the settings page.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub key: String,
    pub label: String,
    /// "Picture", "Upscaling", "Ray tracing", "Game quality", "Performance" or "Sound"
    pub group: String,
    /// "select", "number", "bool" or "text"
    pub kind: String,
    /// this game's value (None: absent, the default applies)
    pub value: Option<String>,
    pub default: Option<String>,
    /// a select's choices as (value, label)
    pub values: Option<Vec<(String, String)>>,
    pub hint: Option<String>,
}

/// One setting a catalogue knows, before this game's value is looked up.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    key: String,
    label: String,
    scope: Scope,
    choices: Vec<String>,
    default: Option<String>,
    about: String,
}

// ---- preferences -----------------------------------------------------------------------------------------

fn prefs_path(config_dir: &Path) -> PathBuf {
    config_dir.join("kelvarok.json")
}

pub fn load(config_dir: &Path) -> Prefs {
    std::fs::read_to_string(prefs_path(config_dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn store(config_dir: &Path, p: &Prefs) -> Result<(), String> {
    std::fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
    std::fs::write(prefs_path(config_dir), serde_json::to_string_pretty(p).unwrap_or_default()).map_err(|e| e.to_string())
}

fn one_of(v: &mut String, allowed: &[&str], default: &str) {
    let t = v.trim().to_ascii_lowercase();
    *v = allowed.iter().find(|a| **a == t).map(|a| (*a).to_string()).unwrap_or_else(|| default.to_string());
}

/// The choices the card and the engine know; anything else goes back to the default.
pub fn clamp(p: &mut Prefs) {
    one_of(&mut p.console, &["series-s", "series-x"], "series-s");
}

/// One card selected on Home: choosing `key` ("kelvarok", "max", "astra", "potato", "vodka") lets the others go.
pub fn select(config_dir: &Path, key: &str) -> Result<(), String> {
    let key = key.trim().to_ascii_lowercase();
    // MAX, ASTRA, POTATO and VODKA first (their own store functions), then this card
    crate::vodka::select(config_dir, &key)?;
    let mut k = load(config_dir);
    k.selected = key == KEY;
    store(config_dir, &k)
}

// ---- folders ---------------------------------------------------------------------------------------------

/// `<builds folder>\kelvarok`, else `<base>\FurrVI\kelvarok` (`base`: %LOCALAPPDATA%). None when neither is known.
pub fn dir_from(builds: Option<&str>, base: Option<&Path>) -> Option<PathBuf> {
    if let Some(b) = builds.map(str::trim).filter(|b| !b.is_empty()) {
        return Some(Path::new(b).join(KEY));
    }
    base.map(|b| b.join("FurrVI").join(KEY))
}

/// Where KELVAROK is downloaded: `<builds folder>\kelvarok`, else `%LOCALAPPDATA%\FurrVI\kelvarok`.
pub fn kelvarok_dir(cfg: &crate::config::AppConfig) -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    dir_from(cfg.paths.builds_dir.as_deref(), local.as_deref())
}

/// `root\bin\native\kelvaroq-engine.exe`, else `root\native\...`, else `root\...`: `root` may be the package, its
/// `bin` or its `native` folder.
pub fn engine_in(root: &Path) -> Option<PathBuf> {
    [root.join("bin").join("native").join(ENGINE), root.join("native").join(ENGINE), root.join(ENGINE)].into_iter().find(|p| p.is_file())
}

/// The engine to start: the chosen path (a package folder, a `bin`/`native` folder, the engine itself or another
/// exe of the package - the GUI launcher included, which is never started), else the first folder that has one.
pub fn pick_engine(chosen: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    let chosen = chosen.trim();
    if !chosen.is_empty() {
        let p = Path::new(chosen);
        if p.is_file() {
            if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(ENGINE)) {
                return Some(p.to_path_buf());
            }
            // another exe of the package (bin\Kelvarok.exe, the CLI…): the engine of the same package, never it
            if let Some(e) = p.ancestors().skip(1).take(4).find_map(engine_in) {
                return Some(e);
            }
            return None;
        }
        if let Some(e) = engine_in(p) {
            return Some(e);
        }
    }
    roots.iter().find_map(|d| engine_in(d))
}

/// The package folder of an engine exe (`<package>\bin\native\kelvaroq-engine.exe` -> `<package>`).
pub fn package_root(engine: &Path) -> PathBuf {
    let dir = engine.parent().unwrap_or(Path::new("."));
    let named = |p: &Path, n: &str| p.file_name().is_some_and(|f| f.eq_ignore_ascii_case(n));
    if named(dir, "native") {
        if let Some(bin) = dir.parent() {
            if named(bin, "bin") {
                if let Some(pkg) = bin.parent() {
                    return pkg.to_path_buf();
                }
            }
            return bin.to_path_buf();
        }
    }
    dir.to_path_buf()
}

/// What a start or the card uses.
pub struct Resolved {
    /// kelvaroq-engine.exe
    pub exe: PathBuf,
    pub game: PathBuf,
    /// the log folder
    pub root: PathBuf,
    pub title_home: PathBuf,
    pub graphics: PathBuf,
    pub settings: PathBuf,
}

pub fn resolved(p: &Prefs, cfg: &crate::config::AppConfig, config_dir: &Path) -> Resolved {
    let layout = crate::commands::layout_from(cfg);
    let game = if p.game_exe.trim().is_empty() { layout.package_dir.join(GAME) } else { PathBuf::from(p.game_exe.trim()) };
    let dir = kelvarok_dir(cfg);
    let mut roots: Vec<PathBuf> = dir.iter().cloned().collect();
    roots.extend(cfg.custom_builds.iter().map(|b| PathBuf::from(b.dir.trim())).filter(|d| !d.as_os_str().is_empty()));
    let exe = pick_engine(&p.exe, &roots).unwrap_or_else(|| dir.unwrap_or_default().join("bin").join("native").join(ENGINE));
    let root = if p.root.trim().is_empty() { config_dir.to_path_buf() } else { PathBuf::from(p.root.trim()) };
    let home = title_home(&game);
    Resolved { graphics: home.join("graphics.json"), settings: profile_dir().join("settings"), title_home: home, exe, game, root }
}

// ---- the profile folder: %APPDATA%\Kelvaroq --------------------------------------------------------------

/// Kelvaroq's own folder: `KELVAROQ_PROFILE_DIR` (its launcher's way to keep the profile elsewhere), else
/// `%APPDATA%\Kelvaroq`.
pub fn profile_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("KELVAROQ_PROFILE_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("Kelvaroq")
}

/// The folder name of a game's settings: the first 16 hex characters of the SHA-256 of its exe's lowercase name
/// (`419239bf355abb2d` for game_scarlett_master.exe).
pub fn title_key(game_name: &str) -> String {
    use sha2::{Digest, Sha256};
    let name = game_name.trim().to_ascii_lowercase();
    Sha256::digest(name.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// `%APPDATA%\Kelvaroq\games\<key>` for a game exe.
pub fn title_home(game: &Path) -> PathBuf {
    profile_dir().join("games").join(title_key(&game.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()))
}

/// Copies the global graphics.json into a game's folder that has none yet (Kelvaroq seeds a new game the same
/// way). True when it wrote one; an existing file is never replaced.
pub fn seed_graphics(global: &Path, home: &Path) -> Result<bool, String> {
    let file = home.join("graphics.json");
    if file.exists() {
        return Ok(false);
    }
    let Ok(text) = std::fs::read_to_string(global) else { return Ok(false) };
    if text.trim().is_empty() {
        return Ok(false);
    }
    std::fs::create_dir_all(home).map_err(|e| format!("Cannot create {}: {e}", home.display()))?;
    std::fs::write(&file, text).map_err(|e| format!("Cannot write {}: {e}", file.display()))?;
    Ok(true)
}

// ---- graphics.json: read and merge-write -----------------------------------------------------------------

fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Every setting of a graphics.json as text: its top-level keys (`group.name` inside `display`, `audio`…) and
/// `title_settings`' keys. `format`, `version`, `recommended`, `updated_at` and `updated_by` are not settings.
pub fn values_of(v: &Value) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(obj) = v.as_object() else { return out };
    for (k, x) in obj {
        if matches!(k.as_str(), "format" | "version" | "recommended" | "updated_at" | "updated_by" | "title_settings") {
            continue;
        }
        match x {
            Value::Object(m) => {
                for (k2, x2) in m {
                    if let Some(s) = scalar(x2) {
                        out.insert(format!("{k}.{k2}"), s);
                    }
                }
            }
            _ => {
                if let Some(s) = scalar(x) {
                    out.insert(k.clone(), s);
                }
            }
        }
    }
    if let Some(Value::Object(t)) = obj.get("title_settings") {
        for (k, x) in t {
            if let Some(s) = scalar(x) {
                out.insert(k.clone(), s);
            }
        }
    }
    out
}

/// This game's settings as text (see [`values_of`]): graphics.json over the console's own defaults
/// (console-values.json holds the title's value set for each console); empty when it has neither yet.
pub fn read_merged_graphics(home: &Path, console: &str) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(home.join("console-values.json")) {
        if let Ok(Value::Object(consoles)) = serde_json::from_str::<Value>(&text) {
            let pick = consoles.get(console).or_else(|| consoles.get("series-x")).or_else(|| consoles.get("series-s"));
            if let Some(Value::Object(vals)) = pick {
                for (k, v) in vals {
                    if let Some(s) = scalar(v) {
                        out.insert(k.clone(), s);
                    }
                }
            }
        }
    }
    let file = home.join("graphics.json");
    match std::fs::read_to_string(&file) {
        Ok(text) => {
            let v: Value = serde_json::from_str(&text).map_err(|e| format!("{} is not JSON: {e}", file.display()))?;
            out.extend(values_of(&v));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Could not read {}: {e}", file.display())),
    }
    Ok(out)
}

/// A setting's text as the JSON value the file holds: title settings are text, the top-level ones keep their
/// numbers and booleans (`frame_rate_cap`: 60, `mfg_unlocker`: true, `null`).
fn json_value(v: &str, title: bool) -> Value {
    let t = v.trim();
    if title {
        return json!(t);
    }
    match t {
        "null" => Value::Null,
        "true" => json!(true),
        "false" => json!(false),
        _ => match t.parse::<i64>() {
            Ok(n) => json!(n),
            Err(_) => match t.parse::<f64>() {
                Ok(n) => json!(n),
                Err(_) => json!(t),
            },
        },
    }
}

/// Keys the title reads from `title_settings` even though Kelvaroq's catalogue calls them graphics settings.
const TITLE_ALSO: &[&str] = &["resolution"];

/// Sets (`blank`: removes) one key: true when the file would change.
fn put(map: &mut serde_json::Map<String, Value>, key: &str, blank: bool, value: Value) -> bool {
    if blank {
        return map.remove(key).is_some();
    }
    if map.get(key) == Some(&value) {
        return false;
    }
    map.insert(key.to_string(), value);
    true
}

/// Merges `values` into a graphics.json: each key set once, unknown keys kept, `updated_at` and `updated_by`
/// refreshed. True when something changed.
fn merge_graphics(root: &mut serde_json::Map<String, Value>, values: &BTreeMap<String, String>, scopes: &BTreeMap<String, Scope>) -> bool {
    let mut changed = false;
    if !root.contains_key("format") {
        root.insert("format".into(), json!("kelvaroq-graphics"));
        changed = true;
    }
    if !root.contains_key("version") {
        root.insert("version".into(), json!(1));
        changed = true;
    }
    if !root.get("title_settings").is_some_and(Value::is_object) {
        root.insert("title_settings".into(), json!({}));
        changed = true;
    }
    for (k, v) in values {
        let title = scopes.get(k) == Some(&Scope::Title)
            || TITLE_ALSO.contains(&k.as_str())
            || root.get("title_settings").and_then(Value::as_object).is_some_and(|t| t.contains_key(k));
        let blank = v.trim().is_empty();
        if title {
            let t = root.get_mut("title_settings").and_then(Value::as_object_mut).unwrap();
            changed |= put(t, k, blank, json_value(v, true));
        } else if let Some((group, name)) = k.split_once('.') {
            let g = root.entry(group).or_insert_with(|| json!({}));
            if !g.is_object() {
                *g = json!({});
                changed = true;
            }
            changed |= put(g.as_object_mut().unwrap(), name, blank, json_value(v, false));
        } else {
            changed |= put(root, k, blank, json_value(v, false));
        }
    }
    changed
}

/// [`merge_graphics`] on the file at `home\graphics.json`, under Kelvaroq's settings mutex: its old text backed up
/// as `graphics.json.before-launcher` (once), the new one written beside it and renamed over it. True when written.
pub fn write_settings(home: &Path, values: &BTreeMap<String, String>) -> Result<bool, String> {
    write_settings_with(home, values, &scopes())
}

fn write_settings_with(home: &Path, values: &BTreeMap<String, String>, scopes: &BTreeMap<String, Scope>) -> Result<bool, String> {
    if values.is_empty() {
        return Ok(false);
    }
    let _lock = lock_settings()?;
    let file = home.join("graphics.json");
    let old_text = std::fs::read_to_string(&file).unwrap_or_default();
    let mut root: serde_json::Map<String, Value> = match serde_json::from_str(&old_text) {
        Ok(Value::Object(m)) => m,
        _ => serde_json::Map::new(),
    };
    if !merge_graphics(&mut root, values, scopes) {
        return Ok(false);
    }
    root.insert("updated_at".into(), json!(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    root.insert("updated_by".into(), json!("furrvi"));
    let new_text = serde_json::to_string(&Value::Object(root)).map_err(|e| e.to_string())?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    }
    let backup = file.with_file_name("graphics.json.before-launcher");
    if !backup.exists() && !old_text.trim().is_empty() {
        std::fs::write(&backup, &old_text).map_err(|e| format!("Could not write {}: {e}", backup.display()))?;
    }
    let tmp = file.with_file_name("graphics.json.furrvi-tmp");
    std::fs::write(&tmp, &new_text).map_err(|e| format!("Could not write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &file).map_err(|e| format!("Could not write {}: {e}", file.display()))?;
    Ok(true)
}

/// Kelvaroq's settings mutex, held from the read to the write (released when dropped).
#[cfg(windows)]
struct SettingsLock(windows::Win32::Foundation::HANDLE);
#[cfg(not(windows))]
struct SettingsLock;

fn lock_settings() -> Result<SettingsLock, String> {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        let wide: Vec<u16> = MUTEX.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let h = CreateMutexW(None, false, PCWSTR(wide.as_ptr())).map_err(|e| format!("Could not open Kelvarok's settings lock: {e}"))?;
            let r = WaitForSingleObject(h, 10_000);
            if r == WAIT_OBJECT_0 || r == WAIT_ABANDONED {
                Ok(SettingsLock(h))
            } else {
                let _ = CloseHandle(h);
                Err("Kelvarok's settings are being written by another program. Try again in a moment.".into())
            }
        }
    }
    #[cfg(not(windows))]
    {
        Ok(SettingsLock)
    }
}

#[cfg(windows)]
impl Drop for SettingsLock {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Threading::ReleaseMutex(self.0);
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

// ---- the start: environment and command line --------------------------------------------------------------

/// The extra KELVAROQ_ variables: `KELVAROQ_NAME=value`, a name of capitals, digits and `_`, one line each.
pub fn extra_env(text: &str) -> Vec<(String, String)> {
    text.split([';', '\n', '\r'])
        .filter_map(|part| {
            let (k, v) = part.trim().split_once('=')?;
            let k = k.trim().to_ascii_uppercase();
            let ok = k.len() > 9 && k.starts_with("KELVAROQ_") && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
            ok.then(|| (k, v.trim().to_string()))
        })
        .collect()
}

/// `run <game> --console <console> --execute`, then `-- -skipToIIS` when asked (nothing may come after it).
pub fn run_args(game: &Path, console: &str, skip_intro: bool) -> Vec<String> {
    let mut args = vec!["run".to_string(), game.display().to_string(), "--console".into(), console.to_string(), "--execute".into()];
    if skip_intro {
        args.push("--".into());
        args.push("-skipToIIS".into());
    }
    args
}

/// The package's switches (`bin\native\engine-switches.txt`, `NAME=value` lines) as environment variables.
pub fn engine_switches(package: &Path) -> Vec<(String, String)> {
    let text = std::fs::read_to_string(package.join("bin").join("native").join("engine-switches.txt")).unwrap_or_default();
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with(';'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

// ---- the catalogue --------------------------------------------------------------------------------------

/// One built-in setting: (key, label, scope, choices, default, what it does).
type Builtin = (&'static str, &'static str, Scope, &'static [&'static str], Option<&'static str>, &'static str);

/// Kelvaroq's documented settings (`bin\docs\settings.md` and `kelvaroq-cli settings --json`), for when the CLI
/// is not there to ask.
const BUILTIN: &[Builtin] = &[
    ("resolution", "Resolution (game's)", Scope::Graphics, &["3840x2160", "2560x1440", "1920x1080", "1664x936", "1280x720"], None, "Output size the title renders at: its window, its back buffers and the targets sized from the output (the render size is a part of it)."),
    ("frame_rate", "Displayed FPS limit", Scope::Graphics, &["20", "30", "40", "60", "120", "unlocked"], Some("unlocked"), "Frames a second the title aims for: the frame interval it asks for and the least step of its game clock."),
    ("upscaler", "Upscaling", Scope::Graphics, &["off", "dlss", "fsr", "xess"], Some("dlss"), "What upscales the picture: NVIDIA DLSS, AMD FSR (FSR 4 on the AMD cards that have it, else FSR 3.1) or Intel XeSS, in place of the title's own, which renders..."),
    ("upscaler_mode", "Upscaling mode", Scope::Graphics, &["quality", "balanced", "performance", "ultra performance", "dlaa", "custom"], Some("performance"), "Render size while DLSS or FSR upscales, each side as a part of the output's: quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333, DLAA 1 (..."),
    ("render_scale", "Internal resolution", Scope::Graphics, &["33%", "34%", "35%", "36%", "37%", "38%", "39%", "40%", "41%", "42%", "43%", "44%", "45%", "46%", "47%", "48%", "49%", "50%", "51%", "52%", "53%", "54%", "55%", "56%", "57%", "58%", "59%", "60%", "61%", "62%", "63%", "64%", "65%", "66%", "67%", "68%", "69%", "70%", "71%", "72%", "73%", "74%", "75%", "76%", "77%", "78%", "79%", "80%", "81%", "82%", "83%", "84%", "85%", "86%", "87%", "88%", "89%", "90%", "91%", "92%", "93%", "94%", "95%", "96%", "97%", "98%", "99%", "100%"], None, "Render size of the custom upscaler mode, each side as a part of the output's, from 33 to 100 %, to the nearest multiple of 16 pixels; held at the most part t..."),
    ("upscaler_sharpening", "Sharpening", Scope::Graphics, &["off", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1"], Some("off"), "Sharpening of the upscaled picture: FSR's own under FSR, NVIDIA Image Scaling's under DLSS, none with the title's own upscaler. The title's own sharpening ne..."),
    ("frame_generation", "Frame generation", Scope::Graphics, &["off", "2x", "3x", "4x", "5x", "6x", "8x", "dynamic"], Some("off"), "Pictures generated between the title's frames: one to seven to each (2x to 8x, as far as the generator offers on this card: DLSS what NGX answers, FSR one), ..."),
    ("frame_generator", "Frame generator", Scope::Graphics, &["dlss", "fsr", "xess"], None, "What generates the pictures between the title's frames: NVIDIA DLSS frame generation, AMD FSR's, or Intel XeSS's (taken at the next start, with Xe Low Latenc..."),
    ("reflex", "NVIDIA Reflex", Scope::Graphics, &["off", "on", "boost"], Some("on"), "The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. Boost also holds the card at its highest ..."),
    ("texture_detail", "Texture detail", Scope::Graphics, &["full", "1 level down", "2 levels down"], Some("full"), "Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest textures' ..."),
    ("draw_distance", "Draw distance", Scope::Graphics, &["50%", "60%", "70%", "80%", "90%", "100%"], Some("100%"), "Distance at which the title keeps objects in detail, as a part of its own: its object detail distance (lod_scale) and the world's LOD scale it feeds."),
    ("crowd_density", "Crowd density", Scope::Graphics, &["20%", "30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%"], Some("100%"), "Pedestrians the title spawns around the player, as a part of its own density: the ambient and scenario pedestrian densities."),
    ("traffic_density", "Traffic density", Scope::Graphics, &["20%", "30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%"], Some("100%"), "Vehicles the title spawns around the player, as a part of its own density: the moving and the parked vehicle densities."),
    ("scaling_mode", "Render scale (game's)", Scope::Title, &["1/1", "1/2", "2/3", "3/4", "4/5", "5/6", "7/8", "9/10", "11/12", "14/15", "29/30"], None, "The title's own render size as a part of the output size; while DLSS or FSR upscales its size is used instead."),
    ("taa", "Temporal anti-aliasing", Scope::Title, &["0", "1", "2"], None, "The title's temporal anti-aliasing: 0 turns it off, above 0 on (1 is the title's default)."),
    ("motion_blur", "Motion blur", Scope::Title, &["off", "on"], None, "The title's motion blur."),
    ("motion_blur_limit", "Motion blur limit", Scope::Title, &["4", "8", "12", "16", "24", "32"], None, "Longest blur, the limit of the motion blur's length (the title's default is 16)."),
    ("motion_blur_scale", "Motion blur scale", Scope::Title, &["0.25", "0.5", "0.75", "1", "1.5", "2"], None, "Strength of the motion blur, a factor on its length (the title's default is 1)."),
    ("gamma", "Gamma", Scope::Title, &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30"], None, "The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6)."),
    ("sync_interval", "Sync interval", Scope::Title, &["1", "2", "3", "4"], None, "Display refreshes a frame; it sets the frame rate only while the frame-rate cap is 0."),
    ("desired_fps", "Desired frame rate", Scope::Title, &["30", "40", "60"], None, "A frame rate the title keeps beside the cap; no reader of it was found."),
    ("directional_shadow_quality", "Sun shadow quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of the sun's shadows."),
    ("global_illumination_quality", "Global illumination quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of the global illumination."),
    ("graphics_quality_preset", "Graphics quality preset", Scope::Title, &["0", "1", "2", "3"], None, "The title's graphics preset number; no reader of it was found."),
    ("lighting_quality", "Lighting quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of the lighting."),
    ("local_shadow_quality", "Local shadow quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of the shadows of local lights."),
    ("mirror_quality", "Mirror quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of mirror reflections."),
    ("particle_quality", "Particle quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of particles."),
    ("reflection_quality", "Reflection quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of reflections."),
    ("subsurface_scatter_quality", "Subsurface scattering", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of subsurface scattering (skin and the like)."),
    ("tessellation", "Tessellation", Scope::Title, &["low", "medium", "high", "ultra"], None, "Tessellation level."),
    ("texture_quality", "Texture quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Texture quality; no reader of it was found."),
    ("volumetrics_quality", "Volumetrics quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of volumetric effects (fog, light shafts)."),
    ("water_quality", "Water quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of water."),
    ("async_compute_enabled", "Asynchronous compute", Scope::Title, &["off", "on"], None, "Lets the title run work on its asynchronous compute queue."),
    ("alpha_transmission", "Light through thin surfaces", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of light through thin surfaces (leaves, cloth)."),
    ("bvh_quality", "Ray-tracing structure quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of the ray-tracing structures."),
    ("damage_models_enabled", "Damage models", Scope::Title, &["off", "on"], None, "Damage models of vehicles and objects."),
    ("decal_quality", "Decal quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of decals."),
    ("decoration_resolution_shift", "Decoration texture shift", Scope::Title, &["0", "1", "2", "3"], None, "Resolution of decoration textures, as a power-of-two shift down."),
    ("deepsurface_quality", "Deep surface quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of deep surfaces (snow, mud, sand that deforms)."),
    ("directional_screen_space_shadow_quality", "Sun screen-space shadows", Scope::Title, &["0", "1", "2", "3"], None, "Quality of the sun's screen-space shadows."),
    ("fur_display_quality", "Fur display quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of fur."),
    ("grass_lod", "Grass detail distance", Scope::Title, &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"], None, "Distance scale of grass detail."),
    ("hair_gpu_memory_budget", "Hair memory budget", Scope::Title, &["low", "medium", "high", "ultra"], None, "Memory budget of hair on the card."),
    ("hair_simulation_quality", "Hair simulation quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of the hair simulation."),
    ("lod_scale", "Object detail distance", Scope::Title, &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"], None, "Distance scale of object detail."),
    ("tex_lod_scale_global", "Texture distance, all", Scope::Title, &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"], None, "Texture detail distance scale, all textures."),
    ("tex_lod_scale_mat_high", "Texture distance, high mat.", Scope::Title, &["0.0625", "0.125", "0.1875", "0.25", "0.375", "0.5", "1"], None, "Texture detail distance scale, high-detail materials."),
    ("tex_lod_scale_mat_med", "Texture distance, medium mat.", Scope::Title, &["0.125", "0.25", "0.375", "0.5", "0.75", "1", "2"], None, "Texture detail distance scale, medium-detail materials."),
    ("tex_lod_scale_mat_low", "Texture distance, low mat.", Scope::Title, &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"], None, "Texture detail distance scale, low-detail materials."),
    ("tex_lod_scale_buildings", "Texture distance, buildings", Scope::Title, &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"], None, "Texture detail distance scale, buildings."),
    ("tex_lod_scale_objects", "Texture distance, objects", Scope::Title, &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"], None, "Texture detail distance scale, objects."),
    ("tex_lod_scale_hd", "Texture distance, HD models", Scope::Title, &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"], None, "Texture detail distance scale, high-detail models."),
    ("tex_lod_scale_orphan_hd", "Texture distance, lone HD", Scope::Title, &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"], None, "Texture detail distance scale, high-detail models without a parent."),
    ("tex_lod_scale_lod", "Texture distance, distant", Scope::Title, &["0.5", "1", "1.5", "2", "3", "4", "8"], None, "Texture detail distance scale, distant models."),
    ("tex_lod_scale_slod1", "Texture distance, far 1", Scope::Title, &["1", "2", "3", "4", "6", "8", "16"], None, "Texture detail distance scale, far models, level 1."),
    ("tex_lod_scale_slod2", "Texture distance, far 2", Scope::Title, &["2", "4", "6", "8", "12", "16", "32"], None, "Texture detail distance scale, far models, level 2."),
    ("tex_lod_scale_slod3", "Texture distance, far 3", Scope::Title, &["4", "8", "12", "16", "24", "32", "64"], None, "Texture detail distance scale, far models, level 3."),
    ("tex_lod_scale_slod4", "Texture distance, far 4", Scope::Title, &["8", "16", "24", "32", "48", "64", "128"], None, "Texture detail distance scale, far models, level 4."),
    ("small_cull_threshold", "Small object cull size", Scope::Title, &["0", "0.5", "1", "2", "4"], None, "Size under which small objects are not drawn."),
    ("max_tex_upgrades_per_frame", "Texture upgrades a frame", Scope::Title, &["1", "2", "5", "10", "20", "40"], None, "Texture detail upgrades the streamer makes a frame at most."),
    ("texture_streaming_quality", "Texture streaming quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of texture streaming."),
    ("lens_flares_screen_res_div_exponent", "Lens flare resolution shift", Scope::Title, &["0", "1", "2", "3", "4"], None, "Resolution of lens flares, as a power-of-two division of the screen."),
    ("ped_max_texture_quality", "People texture limit", Scope::Title, &["low", "medium", "high", "ultra"], None, "Highest texture quality of people."),
    ("ped_prop_max_texture_quality", "People props texture limit", Scope::Title, &["low", "medium", "high", "ultra"], None, "Highest texture quality of people's props."),
    ("pom_quality", "Parallax occlusion quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of parallax occlusion mapping."),
    ("rt_directional_shadows", "Ray-traced sun shadows", Scope::Title, &["low", "medium", "high", "ultra"], None, "Ray-traced shadows of the sun."),
    ("rt_local_shadows", "Ray-traced local shadows", Scope::Title, &["low", "medium", "high", "ultra"], None, "Ray-traced shadows of local lights."),
    ("rt_lod_light_shadows", "Ray-traced distant lights", Scope::Title, &["off", "on"], None, "Ray-traced shadows of distant lights."),
    ("rt_dynamic_shadows", "Ray-traced moving shadows", Scope::Title, &["off", "on"], None, "Ray-traced shadows of moving objects."),
    ("shadow_alpha_shadow_quality", "See-through shadow quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of shadows of see-through surfaces."),
    ("shadow_alpha_tinted_shadows", "Tinted see-through shadows", Scope::Title, &["off", "on"], None, "Tinted shadows of see-through surfaces."),
    ("shadow_grass_shadows", "Grass shadows", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of grass shadows."),
    ("shadow_long_shadows", "Long shadows", Scope::Title, &["off", "on"], None, "Long shadows."),
    ("shadow_particle_shadows", "Particle shadows", Scope::Title, &["off", "on"], None, "Shadows of particles."),
    ("shadow_soft_shadows", "Soft shadows", Scope::Title, &["low", "medium", "high", "ultra"], None, "Soft shadows."),
    ("sharpen_intensity", "Sharpening strength (adv.)", Scope::Title, &["0", "0.25", "0.5", "0.75", "1", "1.25", "1.5", "2"], None, "A second sharpening strength, of the advanced part; no reader of it was found."),
    ("ssro_sample_count", "Screen-space samples", Scope::Title, &["1", "2", "4", "8"], None, "Samples of the screen-space reflection and occlusion."),
    ("transfer_queues_enabled", "Transfer queues", Scope::Title, &["off", "on"], None, "Lets the title use its transfer queues."),
    ("tree_quality", "Tree quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of trees."),
    ("tree_tessellation_enabled", "Tree tessellation", Scope::Title, &["off", "on"], None, "Tessellation of trees."),
    ("imposter_quality", "Imposter quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of imposters (flat stand-ins for distant objects)."),
    ("vehicle_lod_bias", "Vehicle detail bias", Scope::Title, &["-1", "-0.5", "0", "0.5", "1"], None, "Detail bias of vehicles."),
    ("vehicle_max_texture_quality", "Vehicle texture limit", Scope::Title, &["low", "medium", "high", "ultra"], None, "Highest texture quality of vehicles."),
    ("vehicle_hd_count", "High-detail vehicles", Scope::Title, &["0", "1", "2", "3", "4", "6", "8"], None, "Vehicles in high detail at once."),
    ("volumetrics_lighting_quality", "Volumetric lighting quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of the lighting of volumetric effects."),
    ("volumetrics_raymarch_resolution_unclamped", "Volumetric full resolution", Scope::Title, &["off", "on"], None, "Ray marching of volumetric effects at an unclamped resolution."),
    ("water_lighting_quality", "Water lighting quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of the lighting of water."),
    ("water_reflection_res_x", "Water reflection width", Scope::Title, &["256", "512", "1024", "2048"], None, "Width of the water reflection."),
    ("water_reflection_res_y", "Water reflection height", Scope::Title, &["128", "256", "512", "1024"], None, "Height of the water reflection."),
    ("water_reflection_ssr", "Water screen-space reflection", Scope::Title, &["off", "on"], None, "Screen-space reflections on water."),
    ("water_simulation_quality", "Water simulation quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of the water simulation."),
    ("water_surface_wave_sim_quality", "Water wave simulation", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of the water surface wave simulation."),
    ("water_tessellation_quality", "Water tessellation", Scope::Title, &["low", "medium", "high", "ultra"], None, "Tessellation of water."),
    ("weapon_max_texture_quality", "Weapon texture limit", Scope::Title, &["low", "medium", "high", "ultra"], None, "Highest texture quality of weapons."),
    ("world_height_shadow_quality", "Height-map shadow quality", Scope::Title, &["0", "1", "2", "3"], None, "Quality of the world height-map shadows."),
    ("map_msaa", "Map multisampling", Scope::Title, &["off", "on"], None, "Multisampling of the map."),
    ("vrs_enabled", "Variable-rate shading", Scope::Title, &["off", "on"], None, "Variable-rate shading."),
    ("timecycle_quality", "Time-of-day quality", Scope::Title, &["low", "medium", "high", "ultra"], None, "Quality of the time-of-day effects."),
    ("manual_mip_bias", "Texture level bias", Scope::Title, &["-2", "-1", "-0.5", "0", "0.5", "1"], None, "Texture level bias added by hand (below 0 sharper, above 0 blurrier)."),
];

fn builtin_entries() -> Vec<Entry> {
    BUILTIN
        .iter()
        .map(|(key, label, scope, choices, default, about)| Entry {
            key: (*key).to_string(),
            label: (*label).to_string(),
            scope: *scope,
            choices: choices.iter().map(|c| (*c).to_string()).collect(),
            default: default.map(str::to_string),
            about: (*about).to_string(),
        })
        .collect()
}

/// Every key's place in graphics.json, from the built-in table.
fn scopes() -> BTreeMap<String, Scope> {
    BUILTIN.iter().map(|(k, _, s, ..)| ((*k).to_string(), *s)).collect()
}

fn entry_of(v: &Value) -> Option<Entry> {
    if v.get("event").and_then(|e| e.as_str()) != Some("setting") {
        return None;
    }
    let key = v.get("key").and_then(|k| k.as_str()).map(str::trim).filter(|k| !k.is_empty())?.to_string();
    let label = v.get("label").and_then(|l| l.as_str()).map(str::trim).filter(|l| !l.is_empty()).unwrap_or(&key).to_string();
    let scope = match v.get("scope").and_then(|s| s.as_str()) {
        Some("title") => Scope::Title,
        _ => Scope::Graphics,
    };
    let choices = v
        .get("choices")
        .and_then(|c| c.as_array())
        .map(|a| a.iter().filter_map(scalar).collect())
        .unwrap_or_default();
    let default = v.get("default").and_then(scalar);
    let about = v.get("about").and_then(|a| a.as_str()).unwrap_or_default().to_string();
    Some(Entry { key, label, scope, choices, default, about })
}

/// `kelvaroq-cli settings --json`'s output: one JSON object per line (also taken as one array, or an object with
/// a `settings` array). Lines it cannot read are skipped.
fn parse_catalogue(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = text.lines().filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok()).filter_map(|v| entry_of(&v)).collect();
    if out.is_empty() {
        if let Ok(v) = serde_json::from_str::<Value>(text.trim()) {
            let items = match &v {
                Value::Array(a) => a.clone(),
                _ => v.get("settings").and_then(|s| s.as_array()).cloned().unwrap_or_default(),
            };
            out = items.iter().filter_map(entry_of).collect();
        }
    }
    out
}

/// The CLI of an engine's package: `<package>\bin\kelvaroq-cli.exe`.
fn cli_for(engine: &Path) -> Option<PathBuf> {
    let beside = engine.parent()?.parent()?.join("kelvaroq-cli.exe");
    [beside, package_root(engine).join("bin").join("kelvaroq-cli.exe")].into_iter().find(|p| p.is_file())
}

fn cli_entries(cli: &Path) -> Vec<Entry> {
    let mut cmd = std::process::Command::new(cli);
    cmd.args(["settings", "--json"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    if let Some(dir) = cli.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    match cmd.output() {
        Ok(o) if o.status.success() => parse_catalogue(&String::from_utf8_lossy(&o.stdout)),
        _ => Vec::new(),
    }
}

/// The catalogue to show: the CLI's when the package has one, else the built-in table.
fn entries_for(engine: &Path) -> Vec<Entry> {
    cli_for(engine).map(|c| cli_entries(&c)).filter(|e| !e.is_empty()).unwrap_or_else(builtin_entries)
}

/// The page a setting shows on.
fn group_of(key: &str, scope: Scope) -> &'static str {
    let k = key.to_ascii_lowercase();
    let rt = k.starts_with("rt_") || k.contains("ray_tracing") || k == "rt_off_light";
    let perf = ["process_priority", "cpu_placement", "efficient_cores", "pipeline_workers", "keep_awake", "vram_limit_mb", "texture_budget", "alias_share"].contains(&k.as_str());
    let sound = k.starts_with("audio") || k == "language";
    let upscaling = k.starts_with("upscal")
        || k.contains("frame_generation")
        || k.contains("mfg")
        || k.contains("reflex")
        || k.contains("sharpen")
        || k.contains("dlss")
        || k.contains("fsr")
        || k.contains("xess")
        || k.contains("frame_warp")
        || k.contains("frame_rate")
        || matches!(k.as_str(), "anti_lag" | "vendor_latency");
    match scope {
        _ if rt => "Ray tracing",
        _ if sound => "Sound",
        _ if perf => "Performance",
        _ if k == "resolution" || k.starts_with("display") => "Picture",
        _ if upscaling => "Upscaling",
        _ if scope == Scope::Title => "Game quality",
        _ if ["texture_detail", "draw_distance", "crowd_density", "traffic_density"].contains(&k.as_str()) => "Game quality",
        _ => "Picture",
    }
}

fn kind_of(choices: &[String], default: Option<&str>) -> &'static str {
    if choices.is_empty() {
        return if default.is_some_and(|d| d.parse::<f64>().is_ok()) { "number" } else { "text" };
    }
    if choices.iter().all(|c| c == "true" || c == "false") {
        "bool"
    } else {
        "select"
    }
}

fn catalogue(entries: &[Entry], values: &BTreeMap<String, String>) -> Vec<Setting> {
    entries
        .iter()
        .map(|e| {
            let bool = kind_of(&e.choices, e.default.as_deref()) == "bool";
            Setting {
                key: e.key.clone(),
                label: e.label.clone(),
                group: group_of(&e.key, e.scope).to_string(),
                kind: kind_of(&e.choices, e.default.as_deref()).to_string(),
                value: values.get(&e.key).cloned(),
                default: e.default.clone(),
                values: (!e.choices.is_empty()).then(|| {
                    e.choices
                        .iter()
                        .map(|c| (c.clone(), match (bool, c.as_str()) {
                            (true, "true") => "On".to_string(),
                            (true, "false") => "Off".to_string(),
                            _ => c.clone(),
                        }))
                        .collect()
                }),
                hint: (!e.about.is_empty()).then(|| e.about.clone()),
            }
        })
        .collect()
}

// ---- download: releases of REPO -------------------------------------------------------------------------

static JOB: std::sync::Mutex<Option<crate::darner::MaxJob>> = std::sync::Mutex::new(None);

fn set_job(f: impl FnOnce(&mut crate::darner::MaxJob)) {
    let mut g = JOB.lock().unwrap();
    f(g.get_or_insert_with(Default::default));
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Marker {
    repo: String,
    tag: String,
    asset: String,
    installed_at: String,
}

fn marker_version(dir: &Path) -> Option<String> {
    let m: Marker = serde_json::from_slice(&std::fs::read(dir.join(MARKER)).ok()?).ok()?;
    Some(m.tag)
}

/// The latest release's package zip: (tag, asset name, url, size).
fn latest_release() -> Result<(String, String, String, u64), String> {
    crate::darner::latest_release_matching(REPO, |n| n.ends_with(".zip") && !n.contains("source"))
}

pub fn latest() -> Result<String, String> {
    latest_release().map(|(tag, ..)| tag)
}

/// The version of the package at `dir`: what an install wrote, else its `bin\RELEASE_NOTES.md`, else the version
/// Kelvaroq's own settings remember.
pub fn version_of(dir: &Path) -> Option<String> {
    marker_version(dir).or_else(|| {
        let notes = std::fs::read_to_string(dir.join("bin").join("RELEASE_NOTES.md")).ok()?;
        let line = notes.lines().next()?.trim().trim_start_matches('\u{feff}');
        let v = line.split_whitespace().last()?;
        v.chars().next()?.is_ascii_digit().then(|| v.to_string())
    }).or_else(|| {
        let text = std::fs::read_to_string(profile_dir().join("settings")).ok()?;
        let v: Value = serde_json::from_str(&text).ok()?;
        v.get("lastVersion").and_then(|x| x.as_str()).map(str::to_string)
    })
}

fn install(target: &Path) -> Result<String, String> {
    use std::io::{Read, Write};
    let (tag, name, url, size) = latest_release()?;
    set_job(|j| {
        j.message = format!("Downloading {name} ({tag})…");
        j.total = size;
    });
    let parent = target.parent().ok_or("The KELVAROK folder has no parent folder.")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    let zip = parent.join(".kelvarok-download.zip");
    let resp = crate::tierbuild::agent()?.get(&url).timeout(std::time::Duration::from_secs(3600)).call().map_err(|e| format!("Download failed: {e}"))?;
    let mut reader = resp.into_reader();
    let mut out = std::fs::File::create(&zip).map_err(|e| format!("Cannot write {}: {e}", zip.display()))?;
    let (mut buf, mut got) = (vec![0u8; 1 << 20], 0u64);
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        set_job(|j| j.received = got);
    }
    drop(out);
    if size > 0 && got != size {
        return Err(format!("The download stopped early ({got} of {size} bytes). Try again."));
    }
    set_job(|j| j.message = "Unpacking…".into());
    let staging = parent.join(".kelvarok.new");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let mut tar = std::process::Command::new(crate::tierbuild::tar_exe());
    tar.arg("-xf").arg(&zip).arg("-C").arg(&staging).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        tar.creation_flags(0x0800_0000);
    }
    let o = tar.output().map_err(|e| format!("Could not start tar: {e}"))?;
    if !o.status.success() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("Unpacking failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    // a zip of one top folder (Kelvaroq-0.3.1\): that folder is the package
    let mut root = staging.clone();
    if engine_in(&root).is_none() {
        if let Some(inner) = std::fs::read_dir(&staging).ok().into_iter().flatten().flatten().map(|e| e.path()).find(|p| engine_in(p).is_some()) {
            root = inner;
        }
    }
    if engine_in(&root).is_none() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("{name} holds no bin\\native\\kelvaroq-engine.exe."));
    }
    if !crate::processes::list_game_processes().is_empty() && target.exists() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err("Close the game before updating KELVAROK.".into());
    }
    crate::darner::copy_over(&root, target)?;
    let m = Marker { repo: REPO.into(), tag: tag.clone(), asset: name, installed_at: chrono::Local::now().to_rfc3339() };
    std::fs::write(target.join(MARKER), serde_json::to_vec_pretty(&m).unwrap_or_default()).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_file(&zip);
    Ok(tag)
}

/// The latest KELVAROK release's tag (None when GitHub can't be reached).
#[tauri::command]
pub async fn kelvarok_latest() -> Option<String> {
    tauri::async_runtime::spawn_blocking(|| latest().ok()).await.ok().flatten()
}

/// Downloads the latest KELVAROK release into its folder, in the background (Info.kelvarokJob shows how it goes).
#[tauri::command]
pub fn kelvarok_install(state: State<AppState>) -> Result<(), String> {
    if JOB.lock().unwrap().as_ref().is_some_and(|j| j.running) {
        return Ok(());
    }
    let target = kelvarok_dir(&state.cfg.lock().unwrap()).ok_or("No folder for KELVAROK (choose a builds folder in Settings → Paths).")?;
    *JOB.lock().unwrap() = Some(crate::darner::MaxJob { running: true, message: "Looking for the latest release…".into(), ..Default::default() });
    std::thread::spawn(move || {
        let r = install(&target);
        set_job(|j| {
            j.running = false;
            match r {
                Ok(tag) => j.message = format!("KELVAROK {tag} installed."),
                Err(e) => {
                    j.failed = true;
                    j.message = e;
                }
            }
        });
    });
    Ok(())
}

// ---- commands -------------------------------------------------------------------------------------------

fn info(state: &AppState) -> Info {
    let prefs = load(&state.config_dir);
    let cfg = state.cfg.lock().unwrap().clone();
    let r = resolved(&prefs, &cfg, &state.config_dir);
    let _ = seed_graphics(&profile_dir().join("graphics.json"), &r.title_home);
    let values = read_merged_graphics(&r.title_home, &prefs.console).unwrap_or_default();
    Info {
        catalogue: catalogue(&entries_for(&r.exe), &values),
        exe_ok: r.exe.is_file(),
        game_ok: r.game.is_file(),
        exe: r.exe.display().to_string(),
        game_exe: r.game.display().to_string(),
        root: r.root.display().to_string(),
        title_home: r.title_home.display().to_string(),
        graphics_file: r.graphics.display().to_string(),
        settings_file: r.settings.display().to_string(),
        kelvarok_dir: kelvarok_dir(&cfg).map(|d| d.display().to_string()),
        kelvarok_version: version_of(&package_root(&r.exe)),
        kelvarok_job: JOB.lock().unwrap().clone(),
        prefs,
    }
}

#[tauri::command]
pub fn kelvarok_get(state: State<AppState>) -> Info {
    info(&state)
}

#[tauri::command]
pub fn kelvarok_save(state: State<AppState>, prefs: Prefs) -> Result<Info, String> {
    let mut p = prefs;
    clamp(&mut p);
    p.settings = p
        .settings
        .into_iter()
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .filter(|(k, v)| !k.is_empty() && !k.contains(['\n', '\r']) && !v.contains(['\n', '\r']))
        .collect();
    p.extra_env = extra_env(&p.extra_env).iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
    store(&state.config_dir, &p)?;
    if p.selected {
        select(&state.config_dir, KEY)?;
    }
    // in sync right away, not only at the next start (Kelvaroq reads the file at a start)
    if p.override_settings && !p.settings.is_empty() && crate::processes::list_game_processes().is_empty() {
        let cfg = state.cfg.lock().unwrap().clone();
        let home = resolved(&p, &cfg, &state.config_dir).title_home;
        let _ = seed_graphics(&profile_dir().join("graphics.json"), &home);
        if let Err(e) = write_settings(&home, &p.settings) {
            eprintln!("FurrVI: Kelvarok settings not written: {e}");
        }
    }
    Ok(info(&state))
}

#[tauri::command]
pub async fn kelvarok_launch(state: State<'_, AppState>) -> Result<String, String> {
    if let Some(p) = crate::processes::list_game_processes().first() {
        return Err(format!("{} is running (pid {}). Close the game first.", p.name, p.pid));
    }
    if state.shader_jobs.lock().unwrap().values().any(|j| j.lock().unwrap().step == crate::shaders::Step::Running) {
        return Err("Shaders are being pre-compiled. Play after that (or stop it in Tools).".into());
    }
    let mut p = load(&state.config_dir);
    clamp(&mut p);
    let cfg = state.cfg.lock().unwrap().clone();
    let r = resolved(&p, &cfg, &state.config_dir);
    if !r.exe.is_file() {
        return Err(format!("kelvaroq-engine.exe not found: {}. Download KELVAROK, or set it in the KELVAROK card's Options.", r.exe.display()));
    }
    if !r.game.is_file() {
        return Err(format!("Game not found: {}. Set it in the KELVAROK card's Options.", r.game.display()));
    }
    // the game's graphics.json first (Override on): a merge under Kelvaroq's own write lock, backed up
    let _ = seed_graphics(&profile_dir().join("graphics.json"), &r.title_home);
    if p.override_settings && !p.settings.is_empty() {
        write_settings(&r.title_home, &p.settings).map_err(|e| format!("Kelvarok settings: {e}"))?;
    }
    // the FurrVI menu: the VIper patch into the game plus ScriptHookVI's core as a Kelvarok script hook
    let mut title = r.game.clone();
    let mut core: Option<PathBuf> = None;
    if p.menu && cfg.trainer.enabled {
        let base = crate::commands::layout_from(&cfg);
        let game_dir = r.game.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
        let layout = crate::paths::InstallLayout::with_overrides(base.gta_root.clone(), Some(base.furrvi_dir.clone()), Some(game_dir));
        let viper = crate::tierbuild::build_viper(&cfg);
        let l = layout.clone();
        let sync = tauri::async_runtime::spawn_blocking(move || crate::trainer::sync(&l, viper)).await.map_err(|e| e.to_string())??;
        if sync.exit_code.is_some_and(|c| c != 0) {
            return Err(format!(
                "The FurrVI menu could not be patched into the game (the patcher stopped with code {}). Close the game and press Play again, or turn the Mod menu off on the Mods page to play KELVAROK without it.\n{}",
                sync.exit_code.unwrap_or_default(),
                sync.output.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("")
            ));
        }
        if !layout.package_viper().is_file() {
            return Err(format!(
                "The FurrVI menu could not be patched into the game ({}). Install MID or HIGH once (FurrVI uses its patcher), or turn the Mod menu off on the Mods page to play KELVAROK without it.",
                sync.output.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("no game_scarlett_master.viper")
            ));
        }
        title = layout.package_viper();
        core = Some(layout.shvi_core()).filter(|c| c.is_file());
    }
    let engine_dir = r.exe.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let mut cmd = std::process::Command::new(&r.exe);
    cmd.args(run_args(&title, &p.console, p.skip_intro)).current_dir(&engine_dir);
    // a clean KELVAROQ_ environment: only what this start sets
    for (k, _) in std::env::vars_os() {
        let k = k.to_string_lossy().to_string();
        if k.starts_with("KELVAROQ_") {
            cmd.env_remove(k);
        }
    }
    let game_dir = r.game.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    cmd.env("KELVAROQ_GAME_DIR", &game_dir)
        .env("KELVAROQ_GRAPHICS_FILE", &r.graphics)
        .env("KELVAROQ_LOG_DIR", profile_dir())
        .env("KELVAROQ_DATA_DIR", local.join("Kelvaroq").join("data"))
        .env("KELVAROQ_CACHE_DIR", local.join("Kelvaroq").join("cache").join(p.console.trim()))
        .env("KELVAROQ_PIPELINE_PRECOMPILE", "0");
    if let Some(core) = &core {
        // ScriptHookVI's core: Kelvarok's script hook list takes it through its compatibility path
        cmd.env("KELVAROQ_LOAD_DLLS", core);
    }
    // the package's own switches (bin\native\engine-switches.txt), then the card's extras (which win)
    for (k, v) in engine_switches(&package_root(&r.exe)) {
        cmd.env(k, v);
    }
    for (k, v) in extra_env(&p.extra_env) {
        cmd.env(k, v);
    }
    std::fs::create_dir_all(&r.root).map_err(|e| format!("Could not make {}: {e}", r.root.display()))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let log = r.root.join(format!("kelvarok-{stamp}.log"));
    let out = std::fs::File::create(&log).map_err(|e| format!("Could not write {}: {e}", log.display()))?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    cmd.stdin(std::process::Stdio::null()).stdout(out).stderr(err);
    // what this start was, for support
    let _ = std::fs::write(
        state.config_dir.join("kelvarok-launch.log"),
        format!(
            "FurrVI {}\nmenu: {}\nsettings written: {}\n{} {}\n{}\nlog: {}\n",
            env!("CARGO_PKG_VERSION"),
            if core.is_some() { "on" } else { "off" },
            if p.override_settings { p.settings.len() } else { 0 },
            r.exe.display(),
            cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" "),
            cmd.get_envs().filter_map(|(k, v)| Some(format!("{}={}", k.to_string_lossy(), v?.to_string_lossy()))).collect::<Vec<_>>().join("\n"),
            log.display()
        ),
    );
    {
        let mut rec = crate::launches::LaunchRecord::of_command(KEY, "KELVAROQ", &cmd);
        rec.add_value("KELVAROK Options (launcher)", &p);
        crate::commands::record_common(&mut rec, &state, &cfg);
        crate::launches::save(&state.config_dir, &rec);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // no console window: everything the engine prints goes to the log
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn().map_err(|e| format!("Could not start Kelvarok: {e}"))?;
    state.set_last_start(crate::commands::LastStart::Kelvarok);
    crate::commands::queue_start_commands(&state);
    Ok(log.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefs_roundtrip_defaults_clamp_and_selection() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(load(t.path()), Prefs::default(), "no file: the defaults");
        std::fs::write(t.path().join("kelvarok.json"), "{ not json").unwrap();
        assert_eq!(load(t.path()), Prefs::default(), "a corrupt file loads the defaults");
        let p = Prefs {
            exe: r"C:\k\bin\native\kelvaroq-engine.exe".into(),
            selected: true,
            console: "series-x".into(),
            skip_intro: true,
            override_settings: true,
            settings: [("upscaler".to_string(), "xess".to_string())].into_iter().collect(),
            extra_env: "KELVAROQ_VRAM_SPILL=1".into(),
            ..Prefs::default()
        };
        store(t.path(), &p).unwrap();
        assert_eq!(load(t.path()), p);
        let raw: Value = serde_json::from_str(&std::fs::read_to_string(t.path().join("kelvarok.json")).unwrap()).unwrap();
        assert_eq!(raw["gameExe"].as_str(), Some(""), "camelCase on disk");
        let old: Prefs = serde_json::from_str(r#"{"console":"series-x","somethingNew":1}"#).unwrap();
        assert_eq!((old.console.as_str(), old.skip_intro), ("series-x", false), "missing fields take defaults, unknown ones are tolerated");
        let mut bad = Prefs { console: "switch".into(), ..Prefs::default() };
        clamp(&mut bad);
        assert_eq!(bad.console, "series-s");
        // one card selected on Home: choosing one clears the other four
        for (file, text) in [("darner.json", r#"{"selected":true}"#), ("astra.json", r#"{"selected":true}"#), ("potato.json", r#"{"selected":true}"#), ("vodka.json", r#"{"selected":true}"#)] {
            std::fs::write(t.path().join(file), text).unwrap();
        }
        select(t.path(), "kelvarok").unwrap();
        assert!(load(t.path()).selected);
        assert!(!crate::darner::load(t.path()).selected);
        assert!(!crate::astra::load(t.path(), crate::astra::Edition::Astra).selected);
        assert!(!crate::astra::load(t.path(), crate::astra::Edition::Potato).selected);
        assert!(!crate::vodka::load(t.path()).selected);
        select(t.path(), "max").unwrap();
        assert!(!load(t.path()).selected, "choosing MAX lets KELVAROK go");
        assert!(crate::darner::load(t.path()).selected);
    }

    #[test]
    fn title_home_key() {
        assert_eq!(title_key("game_scarlett_master.exe"), "419239bf355abb2d", "the folder Kelvaroq made for this game");
        assert_eq!(title_key("GAME_SCARLETT_MASTER.EXE"), "419239bf355abb2d", "the name is lowercased first");
        assert_eq!(title_key(" Game_Scarlett_Master.exe "), "419239bf355abb2d");
        assert_ne!(title_key("game_scarlett_master.viper"), "419239bf355abb2d", "the .viper is another name");
        assert_eq!(title_key("x").len(), 16);
        // seeding: a game with no graphics.json gets the global one's text, once
        let t = tempfile::tempdir().unwrap();
        let (global, home) = (t.path().join("graphics.json"), t.path().join("games").join("419239bf355abb2d"));
        std::fs::write(&global, r#"{"format":"kelvaroq-graphics","version":1,"upscaler":"dlss"}"#).unwrap();
        assert_eq!(seed_graphics(&global, &home), Ok(true));
        assert_eq!(seed_graphics(&global, &home), Ok(false), "its own file is never replaced");
        std::fs::write(home.join("graphics.json"), "{}").unwrap();
        assert_eq!(seed_graphics(&global, &home), Ok(false));
        assert_eq!(std::fs::read_to_string(home.join("graphics.json")).unwrap(), "{}");
    }

    #[test]
    fn engine_discovery() {
        let t = tempfile::tempdir().unwrap();
        let pkg = t.path().join("Kelvarok-0.3.1");
        std::fs::create_dir_all(pkg.join("bin").join("native")).unwrap();
        std::fs::write(pkg.join("bin").join("native").join(ENGINE), b"MZ").unwrap();
        std::fs::write(pkg.join("bin").join("Kelvarok.exe"), b"MZ").unwrap();
        let engine = pkg.join("bin").join("native").join(ENGINE);
        assert_eq!(engine_in(&pkg), Some(engine.clone()));
        assert_eq!(engine_in(&pkg.join("bin")), Some(engine.clone()));
        assert_eq!(engine_in(&pkg.join("bin").join("native")), Some(engine.clone()));
        // the package folder, its bin, the GUI exe and the engine itself all lead to the engine
        for chosen in [pkg.clone(), pkg.join("bin"), pkg.join("bin").join("Kelvarok.exe"), engine.clone()] {
            assert_eq!(pick_engine(&chosen.display().to_string(), &[]), Some(engine.clone()), "{}", chosen.display());
        }
        assert_eq!(pick_engine("", &[pkg.clone()]), Some(engine.clone()));
        assert_eq!(package_root(&engine), pkg);
        let empty = t.path().join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert_eq!(pick_engine(&empty.display().to_string(), &[]), None);
        // a start's command line: -skipToIIS last, nothing after it
        let game = Path::new(r"G:\game\game_scarlett_master.exe");
        assert_eq!(run_args(game, "series-s", false), ["run", r"G:\game\game_scarlett_master.exe", "--console", "series-s", "--execute"]);
        let on = run_args(game, "series-x", true);
        assert_eq!(&on[on.len() - 2..], ["--", "-skipToIIS"]);
        // the extra variables: only KELVAROQ_ names
        assert_eq!(extra_env("kelvaroq_x=1; KELVAROQ_Y = 2; DARNER_Z=3"), [("KELVAROQ_X".into(), "1".into()), ("KELVAROQ_Y".into(), "2".into())]);
    }

    #[test]
    fn settings_merge_keeps_unknown_dedups_and_backs_up() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("games").join("419239bf355abb2d");
        std::fs::create_dir_all(&home).unwrap();
        let file = home.join("graphics.json");
        // a hand-edited file: an unknown key, a duplicated key, title settings, a nested group
        let old = r#"{"format":"kelvaroq-graphics","version":1,"mine_kept":"yes","upscaler":"fsr","upscaler":"dlss","frame_rate_cap":0,"title_settings":{"resolution":"3840x2160","taa":"1"},"display":{"mode":"borderless"}}"#;
        std::fs::write(&file, old).unwrap();
        let values: BTreeMap<String, String> = [
            ("upscaler".into(), "xess".into()),
            ("frame_rate_cap".into(), "60".into()),
            ("taa".into(), "2".into()),
            ("display.mode".into(), "fullscreen".into()),
            ("new_key".into(), "on".into()),
            ("mfg_unlocker".into(), "true".into()),
        ]
        .into_iter()
        .collect();
        assert_eq!(write_settings_with(&home, &values, &scopes()), Ok(true));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(v["mine_kept"], "yes", "unknown keys stay");
        assert_eq!(v["upscaler"], "xess");
        assert_eq!(v["frame_rate_cap"], 60, "numbers stay numbers");
        assert_eq!(v["mfg_unlocker"], true);
        assert_eq!(v["title_settings"]["taa"], "2", "a title setting goes into title_settings");
        assert_eq!(v["title_settings"]["resolution"], "3840x2160", "keys the card has no value for stay");
        assert_eq!(v["display"]["mode"], "fullscreen");
        assert_eq!(v["new_key"], "on");
        assert!(v["updated_at"].is_string() && v["updated_by"] == "furrvi");
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.matches("\"upscaler\"").count(), 1, "a duplicated key is written once");
        assert_eq!(std::fs::read_to_string(home.join("graphics.json.before-launcher")).unwrap(), old, "the old text is backed up");
        // a second write keeps the first backup
        assert_eq!(write_settings_with(&home, &[("upscaler".into(), "dlss".into())].into_iter().collect(), &scopes()), Ok(true));
        assert_eq!(std::fs::read_to_string(home.join("graphics.json.before-launcher")).unwrap(), old);
        // nothing changed: no write
        let before = std::fs::read_to_string(&file).unwrap();
        assert_eq!(write_settings_with(&home, &[("upscaler".into(), "dlss".into())].into_iter().collect(), &scopes()), Ok(false));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
        // an empty value takes the key out (the default applies)
        assert_eq!(write_settings_with(&home, &[("new_key".into(), "".into())].into_iter().collect(), &scopes()), Ok(true));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert!(v.get("new_key").is_none());
        // a game with no file yet gets one, seeded fields included
        let fresh = t.path().join("games").join("fresh");
        assert_eq!(write_settings_with(&fresh, &[("reflex".into(), "boost".into())].into_iter().collect(), &scopes()), Ok(true));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(fresh.join("graphics.json")).unwrap()).unwrap();
        assert_eq!((v["format"].as_str(), v["version"].as_u64(), v["reflex"].as_str()), (Some("kelvaroq-graphics"), Some(1), Some("boost")));
    }

    #[test]
    fn catalogue_parses_and_groups() {
        // JSON lines, as kelvaroq-cli settings --json prints them
        let text = r#"{"event":"setting","key":"upscaler","label":"Upscaling","choices":["off","dlss","fsr","xess"],"scope":"graphics","default":"dlss","about":"What upscales the picture."}
{"event":"setting","key":"taa","label":"Temporal anti-aliasing","choices":["0","1","2"],"scope":"title","default":null,"about":"The title's temporal anti-aliasing."}
{"event":"setting","key":"mfg_unlocker","choices":["true","false"],"default":"true"}
{"event":"result","schema":1,"settings":3}
not json at all
"#;
        let e = parse_catalogue(text);
        assert_eq!(e.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(), ["upscaler", "taa", "mfg_unlocker"], "the result line and junk are skipped");
        assert_eq!((e[1].scope, e[1].label.as_str()), (Scope::Title, "Temporal anti-aliasing"));
        assert_eq!(e[2].label, "mfg_unlocker", "a missing label is the key");
        let values: BTreeMap<String, String> = [("taa".to_string(), "2".to_string())].into_iter().collect();
        let c = catalogue(&e, &values);
        assert_eq!((c[0].group.as_str(), c[0].kind.as_str(), c[0].value.clone()), ("Upscaling", "select", None));
        assert_eq!(c[0].values.as_ref().map(Vec::len), Some(4));
        assert_eq!((c[1].group.as_str(), c[1].value.as_deref()), ("Game quality", Some("2")));
        assert_eq!((c[2].group.as_str(), c[2].kind.as_str()), ("Upscaling", "bool"));
        assert_eq!(c[2].values.as_ref().unwrap()[0], ("true".to_string(), "On".to_string()));
        // the same document as one array
        let arr = format!(r#"[{}]"#, text.lines().next().unwrap());
        assert_eq!(parse_catalogue(&arr).len(), 1);
        // the built-in table covers the documented keys
        let b = builtin_entries();
        assert!(b.len() > 50);
        assert!(b.iter().any(|e| e.key == "upscaler" && e.scope == Scope::Graphics));
        assert!(b.iter().any(|e| e.key == "taa" && e.scope == Scope::Title));
    }
}

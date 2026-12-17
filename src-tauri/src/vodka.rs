//! VODKA (github.com/furrVIco/furrvi-VDK, a larp fork) as its own card beside ASTRA, POTATO and MAX.
//! Started like its own launcher does: `vodka.exe run <game exe> --execute --console <profile>` with the LARP_*
//! settings in the environment (they win over VODKA's `settings.ini`), its console output in `<root>\logs`.
//!
//! VODKA's settings are the title's own `settings.ini` under its data folder (`<data>\7952987A\settings.ini`, the
//! F10 menu's file). With Override on, the launcher writes the card's values into it before a start, after backing
//! it up as `settings.ini.before-launcher`; the launch's environment is still what the game reads first.
//!
//! Download: releases of furrVIco/furrvi-VDK, `vodka-win64.zip` (vodka.exe at its root, never the GUI
//! vodka-launcher.exe), unpacked into `<builds folder>\vodka` (else %LOCALAPPDATA%\FurrVI\vodka).

use crate::commands::AppState;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tauri::State;

pub const KEY: &str = "vodka";
pub const REPO_VODKA: &str = "furrVIco/furrvi-VDK";
const MARKER: &str = "furrvi-build.json";
const TITLE_ID: &str = "7952987A";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    /// vodka.exe (empty: the build folder's, else a local `GTA\vodka\target\release`); never vodka-launcher.exe
    pub exe: String,
    /// the game's game_scarlett_master.exe (empty: the package folder's)
    pub game_exe: String,
    /// logs (empty: `vodka_dir(cfg)\run`)
    pub root: String,
    /// LARP_DATA_DIR, the saves and settings.ini (empty: %LOCALAPPDATA%\larp\data)
    pub data_dir: String,
    /// LARP_CACHE_DIR, the shader cache (empty: %LOCALAPPDATA%\larp\cache)
    pub cache_dir: String,
    /// the Home page's chosen card
    pub selected: bool,
    /// --console: series-s or series-x
    pub console: String,
    /// LARP_RESOLUTION
    pub resolution: String,
    /// LARP_UPSCALER: dlss, fsr or off
    pub upscaler: String,
    /// LARP_UPSCALER_SCALE (DLSS render scale; 0.667 = Quality)
    pub upscaler_scale: String,
    /// LARP_FRAME_GENERATION: off, 2x, 3x or 4x
    pub frame_generation: String,
    /// LARP_FRAME_GENERATOR: dlss or fsr
    pub frame_generator: String,
    /// LARP_REFLEX: off, on or boost
    pub reflex: String,
    /// LARP_RT: host ray tracing
    pub rt: bool,
    /// LARP_HDR=1
    pub hdr: bool,
    /// --stream-budget (MB)
    pub stream_budget: Option<u64>,
    /// --card-budget (MB)
    pub card_budget: Option<u64>,
    /// `-- -skipToIIS`: the title's intro scenes play at 100×
    pub skip_intro: bool,
    /// the FurrVI menu build (`vodka-furrvi.exe`, [`crate::astra::vodka_menu_exe`]) when this version has one
    pub menu: bool,
    /// write `settings` into settings.ini before every start
    pub override_settings: bool,
    /// settings.ini writes (key -> value), only with override on
    pub settings: BTreeMap<String, String>,
    /// More LARP_ settings for a start, `LARP_NAME=value` separated by `;` or new lines; they win over the ones above.
    pub extra_env: String,
    /// The version of FurrVI's untested-setting picks already put into settings.ini
    pub untested_picks: u32,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            exe: String::new(),
            game_exe: String::new(),
            root: String::new(),
            data_dir: String::new(),
            cache_dir: String::new(),
            selected: false,
            console: "series-s".into(),
            resolution: "1920x1080".into(),
            upscaler: "dlss".into(),
            upscaler_scale: "0.667".into(),
            frame_generation: "2x".into(),
            frame_generator: "dlss".into(),
            reflex: "on".into(),
            rt: true,
            hdr: false,
            stream_budget: None,
            card_budget: None,
            skip_intro: false,
            menu: false,
            override_settings: false,
            settings: BTreeMap::new(),
            extra_env: String::new(),
            untested_picks: 0,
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
    pub data_dir: String,
    pub cache_dir: String,
    pub settings_file: String,
    pub exe_ok: bool,
    pub game_ok: bool,
    /// VODKA as downloaded (github.com/furrVIco/furrvi-VDK): its folder, the release there, a download in progress
    pub vodka_dir: Option<String>,
    pub vodka_version: Option<String>,
    pub vodka_job: Option<crate::darner::MaxJob>,
}

fn prefs_path(config_dir: &Path) -> PathBuf {
    config_dir.join("vodka.json")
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

/// The choices the card and VODKA's settings.ini know; anything else goes back to the default.
pub fn clamp(p: &mut Prefs) {
    one_of(&mut p.console, &["series-s", "series-x"], "series-s");
    let res = p.resolution.trim().to_ascii_lowercase();
    p.resolution = if res.split_once('x').is_some_and(|(w, h)| w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok()) { res } else { "1920x1080".into() };
    if p.upscaler_scale.trim().parse::<f64>().map_or(true, |s| !(0.3..=1.0).contains(&s)) {
        p.upscaler_scale = "0.667".into();
    }
    one_of(&mut p.upscaler, &["dlss", "fsr", "off"], "dlss");
    one_of(&mut p.frame_generation, &["off", "2x", "3x", "4x"], "2x");
    one_of(&mut p.frame_generator, &["dlss", "fsr"], "dlss");
    one_of(&mut p.reflex, &["off", "on", "boost"], "on");
}

/// One card selected on Home: choosing `key` ("vodka", "darner", "astra", "potato") lets the other three go.
pub fn select(config_dir: &Path, key: &str) -> Result<(), String> {
    let key = key.trim().to_ascii_lowercase();
    let mut max = crate::darner::load(config_dir);
    max.selected = key == "max" || key == "darner";
    crate::darner::store(config_dir, &max)?;
    for ed in crate::astra::Edition::ALL {
        let mut p = crate::astra::load(config_dir, ed);
        p.selected = key == ed.key();
        crate::astra::store(config_dir, ed, &p)?;
    }
    let mut v = load(config_dir);
    v.selected = key == KEY;
    store(config_dir, &v)
}

// ---- folders ----------------------------------------------------------------------------------------------

/// `<builds folder>\vodka`, else `<base>\FurrVI\vodka` (`base`: %LOCALAPPDATA%). None when neither is known.
pub fn dir_from(builds: Option<&str>, base: Option<&Path>) -> Option<PathBuf> {
    if let Some(b) = builds.map(str::trim).filter(|b| !b.is_empty()) {
        return Some(Path::new(b).join(KEY));
    }
    base.map(|b| b.join("FurrVI").join(KEY))
}

/// Where VODKA is downloaded: `<builds folder>\vodka`, else `%LOCALAPPDATA%\FurrVI\vodka`.
pub fn vodka_dir(cfg: &crate::config::AppConfig) -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    dir_from(cfg.paths.builds_dir.as_deref(), local.as_deref())
}

/// The core program: the chosen exe, else the first folder with a `vodka.exe` in it.
pub fn pick_exe(chosen: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if !chosen.trim().is_empty() {
        return Some(PathBuf::from(chosen.trim()));
    }
    dirs.iter().map(|d| d.join("vodka.exe")).find(|e| e.is_file())
}

/// VODKA's GUI is not the core program (it starts nothing but its own window).
pub fn is_launcher_exe(p: &Path) -> bool {
    p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("vodka-launcher.exe") || n.eq_ignore_ascii_case("larp-launcher.exe"))
}

/// What a start uses.
pub struct Resolved {
    pub exe: PathBuf,
    pub game: PathBuf,
    pub root: PathBuf,
    pub data: PathBuf,
    pub cache: PathBuf,
    /// `<data>\7952987A\settings.ini` (the F10 menu's file)
    pub settings: PathBuf,
}

pub fn resolved(p: &Prefs, cfg: &crate::config::AppConfig) -> Resolved {
    let layout = crate::commands::layout_from(cfg);
    let game = if p.game_exe.trim().is_empty() { layout.package_dir.join("game_scarlett_master.exe") } else { PathBuf::from(p.game_exe.trim()) };
    let dir = vodka_dir(cfg);
    // the downloaded build first, then a local VODKA checkout, then a custom build's folder
    let mut dirs: Vec<PathBuf> = dir.iter().cloned().collect();
    dirs.push(layout.gta_root.join("vodka").join("target").join("release"));
    dirs.extend(cfg.custom_builds.iter().map(|b| PathBuf::from(b.dir.trim())).filter(|d| !d.as_os_str().is_empty()));
    let exe = pick_exe(&p.exe, &dirs).unwrap_or_else(|| dir.clone().unwrap_or_default().join("vodka.exe"));
    let root = if !p.root.trim().is_empty() {
        PathBuf::from(p.root.trim())
    } else {
        dir.map(|d| d.join("run")).unwrap_or_else(|| layout.gta_root.join("vodka-run"))
    };
    let home = crate::custom::vodka_home();
    let data = if p.data_dir.trim().is_empty() { home.join("data") } else { PathBuf::from(p.data_dir.trim()) };
    let cache = if p.cache_dir.trim().is_empty() { home.join("cache") } else { PathBuf::from(p.cache_dir.trim()) };
    let settings = data.join(TITLE_ID).join("settings.ini");
    Resolved { exe, game, root, data, cache, settings }
}

// ---- the version ----------------------------------------------------------------------------------------

/// The first `## <version>` of the CHANGELOG, else what `exe_version` makes of the folder.
pub fn version_with(dir: &Path, exe_version: impl FnOnce(&Path) -> Option<String>) -> Option<String> {
    crate::custom::vodka_version(dir).or_else(|| exe_version(dir))
}

/// The version of `dir`'s vodka.exe: its CHANGELOG first (vodka.exe carries no version of its own), else the
/// file version its executable's metadata has.
pub fn exe_version(dir: &Path) -> Option<String> {
    version_with(dir, |dir| file_version(&dir.join("vodka.exe")))
}

/// "a.b.c.d" from a PE file's version resource.
#[cfg(windows)]
fn file_version(exe: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    let wide: Vec<u16> = exe.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    unsafe {
        let mut handle = 0u32;
        let size = GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), Some(&mut handle));
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(wide.as_ptr()), None, size, buf.as_mut_ptr() as *mut _).ok()?;
        let root: Vec<u16> = "\\".encode_utf16().chain(std::iter::once(0)).collect();
        let mut data: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if !VerQueryValueW(buf.as_ptr() as *const _, PCWSTR(root.as_ptr()), &mut data, &mut len).as_bool() || data.is_null() || len < 13 * 4 {
            return None;
        }
        // VS_FIXEDFILEINFO: signature, structure version, file version MS and LS, ...
        let words = std::slice::from_raw_parts(data as *const u32, len as usize / 4);
        let (ms, ls) = (words[2], words[3]);
        Some(format!("{}.{}.{}.{}", ms >> 16, ms & 0xFFFF, ls >> 16, ls & 0xFFFF))
    }
}

#[cfg(not(windows))]
fn file_version(_exe: &Path) -> Option<String> {
    None
}

// ---- settings.ini -------------------------------------------------------------------------------------

fn is_section(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('[') && t.ends_with(']')
}

fn section_name(line: &str) -> &str {
    line.trim().trim_start_matches('[').trim_end_matches(']').trim()
}

/// `text` with `values` set inside `section`: a key's first line replaced in place, later duplicates dropped,
/// a missing key added at the end of its section. Comments, other sections and the line endings stay. A key not
/// in `known` is refused (the caller's table of what the file has).
pub fn merge_ini(text: &str, section: &str, values: &[(&str, &str)], known: &[&str]) -> Result<String, String> {
    let wanted: BTreeMap<&str, &str> = values.iter().copied().collect();
    if let Some(k) = wanted.keys().find(|k| !known.contains(*k)) {
        return Err(format!("{k}: not a setting of VODKA's settings.ini"));
    }
    if wanted.is_empty() {
        return Ok(text.to_string());
    }
    let nl = if text.contains("\r\n") || text.is_empty() { "\r\n" } else { "\n" };
    let ends_nl = text.ends_with('\n');
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines.iter().position(|l| is_section(l) && section_name(l).eq_ignore_ascii_case(section)) else {
        // no such section yet: at the end, in its own
        let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
        if out.last().is_some_and(|l| !l.is_empty()) {
            out.push(String::new());
        }
        out.push(format!("[{section}]"));
        out.extend(wanted.iter().map(|(k, v)| format!("{k} = {v}")));
        return Ok(out.join(nl) + nl);
    };
    let end = lines[start + 1..].iter().position(|l| is_section(l)).map_or(lines.len(), |i| start + 1 + i);
    let mut out: Vec<String> = lines[..start + 1].iter().map(|l| l.to_string()).collect();
    let mut written: BTreeSet<&str> = BTreeSet::new();
    for line in &lines[start + 1..end] {
        let t = line.trim();
        if !t.starts_with([';', '#']) {
            if let Some((k, _)) = t.split_once('=') {
                let k = k.trim();
                if let Some(v) = wanted.get(k) {
                    if written.insert(k) {
                        let (left, right) = line.split_once('=').unwrap();
                        let val = right.trim_start();
                        let ws = &right[..right.len() - val.len()];
                        out.push(format!("{left}={ws}{v}"));
                    }
                    continue; // a duplicate key: only the first line stays
                }
            }
        }
        out.push((*line).to_string());
    }
    out.extend(wanted.iter().filter(|(k, _)| !written.contains(*k)).map(|(k, v)| format!("{k} = {v}")));
    out.extend(lines[end..].iter().map(|l| l.to_string()));
    let mut new = out.join(nl);
    if ends_nl {
        new.push_str(nl);
    }
    Ok(new)
}

/// Writes the merged file, its old text backed up as `<name>.before-launcher` first; false when nothing changed.
fn write_if_changed(path: &Path, old: &str, new: &str) -> Result<bool, String> {
    if new == old {
        return Ok(false);
    }
    let backup = path.with_file_name(format!("{}.before-launcher", path.file_name().unwrap_or_default().to_string_lossy()));
    if !old.is_empty() {
        std::fs::write(&backup, old).map_err(|e| format!("Could not write {}: {e}", backup.display()))?;
    }
    std::fs::write(path, new).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    Ok(true)
}

/// [`merge_ini`] on the file at `path`: true when it was written.
pub fn apply_ini(path: &Path, section: &str, values: &[(&str, &str)], known: &[&str]) -> Result<bool, String> {
    let old = std::fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let new = merge_ini(&old, section, values, known)?;
    write_if_changed(path, &old, &new)
}

/// The card's settings written into settings.ini, each into the section it is listed in ([picture] or
/// [untested]), a key the file does not list refused. True when the file was written.
pub fn merge_settings(path: &Path, values: &BTreeMap<String, String>) -> Result<bool, String> {
    if values.is_empty() {
        return Ok(false);
    }
    let old = std::fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let items = crate::astra::parse_untested_for(&old, &[]);
    let known: Vec<&str> = items.iter().map(|i| i.key.as_str()).collect();
    if let Some(k) = values.keys().find(|k| !known.contains(&k.as_str())) {
        return Err(format!("{k}: not a setting of VODKA's settings.ini"));
    }
    let mut text = old.clone();
    for section in ["picture", "untested"] {
        let rows: Vec<(&str, &str)> = items
            .iter()
            .filter(|i| i.section == section)
            .filter_map(|i| values.get(&i.key).map(|v| (i.key.as_str(), v.as_str())))
            .collect();
        if !rows.is_empty() {
            text = merge_ini(&text, section, &rows, &known)?;
        }
    }
    write_if_changed(path, &old, &text)
}

// ---- environment and command line -----------------------------------------------------------------------

/// The folders a start hands VODKA.
pub struct Paths {
    pub game_dir: PathBuf,
    pub cache: PathBuf,
    pub data: PathBuf,
    pub shader_replace: Option<PathBuf>,
    pub dlss: Option<PathBuf>,
    pub fsr: Option<PathBuf>,
    pub streamline: Option<PathBuf>,
    pub mnk_bindings: Option<PathBuf>,
}

/// The LARP_* environment of a start, the card's settings then its extra ones (which win).
pub fn larp_env(p: &Prefs, paths: &Paths) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = vec![
        ("LARP_GAME_DIR".into(), paths.game_dir.display().to_string()),
        ("LARP_CACHE_DIR".into(), paths.cache.display().to_string()),
        ("LARP_DATA_DIR".into(), paths.data.display().to_string()),
    ];
    for (k, d) in [
        ("LARP_SHADER_REPLACE", &paths.shader_replace),
        ("LARP_DLSS_PATH", &paths.dlss),
        ("LARP_FSR_PATH", &paths.fsr),
        ("LARP_STREAMLINE_DIR", &paths.streamline),
        ("LARP_MNK_BINDINGS", &paths.mnk_bindings),
    ] {
        if let Some(d) = d {
            env.push((k.into(), d.display().to_string()));
        }
    }
    env.push(("LARP_RESOLUTION".into(), p.resolution.trim().into()));
    env.push(("LARP_UPSCALER".into(), p.upscaler.trim().into()));
    env.push(("LARP_UPSCALER_SCALE".into(), p.upscaler_scale.trim().into()));
    env.push(("LARP_FRAME_GENERATION".into(), p.frame_generation.trim().into()));
    env.push(("LARP_FRAME_GENERATOR".into(), p.frame_generator.trim().into()));
    env.push(("LARP_REFLEX".into(), p.reflex.trim().into()));
    env.push(("LARP_RT".into(), if p.rt { "1" } else { "0" }.into()));
    if p.hdr {
        env.push(("LARP_HDR".into(), "1".into()));
    }
    // VODKA's own `mods` folder (the player's DLL / ASI mods) stays on
    env.push(("LARP_NO_MODS".into(), "0".into()));
    // plain log lines (no colour codes) for the log file
    env.push(("NO_COLOR".into(), "1".into()));
    env.extend(crate::astra::extra_env(&p.extra_env));
    env
}

/// Refuses a start while the game runs or shaders are being pre-compiled.
pub fn guard(procs: &[(String, u32)], shaders_running: bool) -> Result<(), String> {
    if let Some((name, pid)) = procs.first() {
        return Err(format!("{name} is running (pid {pid}). Close the game first."));
    }
    if shaders_running {
        return Err("Shaders are being pre-compiled. Play after that (or stop it in Tools).".into());
    }
    Ok(())
}

/// `vodka.exe run <game> --execute --console <console>`, with `-- -skipToIIS` last when asked (nothing may come
/// after it; the budgets go before it).
pub fn run_args(game: &Path, console: &str, skip_intro: bool) -> Vec<String> {
    let mut args = vec!["run".to_string(), game.display().to_string(), "--execute".into(), "--console".into(), console.to_string()];
    if skip_intro {
        args.push("--".into());
        args.push("-skipToIIS".into());
    }
    args
}

fn budget_args(p: &Prefs) -> Vec<String> {
    let mut args = Vec::new();
    for (flag, value) in [("--stream-budget", p.stream_budget), ("--card-budget", p.card_budget)] {
        if let Some(n) = value {
            args.push(flag.into());
            args.push(n.to_string());
        }
    }
    args
}

// ---- download: releases of furrVIco/furrvi-VDK ------------------------------------------------------------

static VODKA_JOB: std::sync::Mutex<Option<crate::darner::MaxJob>> = std::sync::Mutex::new(None);

fn set_job(f: impl FnOnce(&mut crate::darner::MaxJob)) {
    let mut g = VODKA_JOB.lock().unwrap();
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

/// The latest release's `vodka-win64.zip`: (tag, asset name, url, size).
fn latest_release() -> Result<(String, String, String, u64), String> {
    crate::darner::latest_release_matching(REPO_VODKA, |n| n.ends_with(".zip") && n.contains("vodka-win64"))
}

pub fn latest() -> Result<String, String> {
    latest_release().map(|(tag, ..)| tag)
}

fn install(target: &Path) -> Result<String, String> {
    use std::io::{Read, Write};
    let (tag, name, url, size) = latest_release()?;
    set_job(|j| {
        j.message = format!("Downloading {name} ({tag})…");
        j.total = size;
    });
    let parent = target.parent().ok_or("The VODKA folder has no parent folder.")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    let zip = parent.join(".vodka-download.zip");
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
    let staging = parent.join(".vodka.new");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let mut tar = Command::new(crate::tierbuild::tar_exe());
    tar.arg("-xf").arg(&zip).arg("-C").arg(&staging).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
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
    // a zip of one top folder (vodka-win64\): that folder is the build. The core is vodka.exe, never the GUI.
    let has_exe = |d: &Path| d.join("vodka.exe").is_file();
    let mut root = staging.clone();
    if !has_exe(&root) {
        if let Some(inner) = std::fs::read_dir(&staging).ok().into_iter().flatten().flatten().map(|e| e.path()).find(|p| has_exe(p)) {
            root = inner;
        }
    }
    if !has_exe(&root) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("{name} holds no vodka.exe (the core program)."));
    }
    if !crate::processes::list_game_processes().is_empty() && target.exists() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err("Close the game before updating VODKA.".into());
    }
    crate::darner::copy_over(&root, target)?;
    let m = Marker { repo: REPO_VODKA.into(), tag: tag.clone(), asset: name, installed_at: chrono::Local::now().to_rfc3339() };
    std::fs::write(target.join(MARKER), serde_json::to_vec_pretty(&m).unwrap_or_default()).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_file(&zip);
    Ok(tag)
}

/// The latest VODKA release's tag (None when GitHub can't be reached).
#[tauri::command]
pub async fn vodka_latest() -> Option<String> {
    tauri::async_runtime::spawn_blocking(|| latest().ok()).await.ok().flatten()
}

/// Downloads the latest VODKA release into its folder, in the background (Info.vodkaJob shows how it goes).
#[tauri::command]
pub fn vodka_install(state: State<AppState>) -> Result<(), String> {
    if VODKA_JOB.lock().unwrap().as_ref().is_some_and(|j| j.running) {
        return Ok(());
    }
    let target = vodka_dir(&state.cfg.lock().unwrap()).ok_or("No folder for VODKA (choose a builds folder in Settings → Paths).")?;
    *VODKA_JOB.lock().unwrap() = Some(crate::darner::MaxJob { running: true, message: "Looking for the latest release…".into(), ..Default::default() });
    std::thread::spawn(move || {
        let r = install(&target);
        set_job(|j| {
            j.running = false;
            match r {
                Ok(tag) => j.message = format!("VODKA {tag} installed."),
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
    let r = resolved(&prefs, &cfg);
    Info {
        vodka_version: r.exe.parent().and_then(|d| exe_version(d).or_else(|| marker_version(d))),
        vodka_dir: vodka_dir(&cfg).map(|d| d.display().to_string()),
        vodka_job: VODKA_JOB.lock().unwrap().clone(),
        exe_ok: r.exe.is_file(),
        game_ok: r.game.is_file(),
        exe: r.exe.display().to_string(),
        game_exe: r.game.display().to_string(),
        root: r.root.display().to_string(),
        data_dir: r.data.display().to_string(),
        cache_dir: r.cache.display().to_string(),
        settings_file: r.settings.display().to_string(),
        prefs,
    }
}

#[tauri::command]
pub fn vodka_get(state: State<AppState>) -> Info {
    info(&state)
}

#[tauri::command]
pub fn vodka_save(state: State<AppState>, prefs: Prefs) -> Result<Info, String> {
    let mut p = prefs;
    if !p.exe.trim().is_empty() && is_launcher_exe(Path::new(p.exe.trim())) {
        return Err("That is the VODKA launcher (vodka-launcher.exe), not the core program: choose vodka.exe.".into());
    }
    clamp(&mut p);
    p.settings = p.settings.into_iter().map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).filter(|(k, v)| !k.is_empty() && !v.contains(['\n', '\r'])).collect();
    p.extra_env = crate::astra::extra_env(&p.extra_env).iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
    p.untested_picks = load(&state.config_dir).untested_picks;
    store(&state.config_dir, &p)?;
    if p.selected {
        select(&state.config_dir, KEY)?;
    }
    // in sync right away, not only at the next start (VODKA reads the file at a start)
    if p.override_settings && !p.settings.is_empty() && crate::processes::list_game_processes().is_empty() {
        let cfg = state.cfg.lock().unwrap().clone();
        let settings = resolved(&p, &cfg).settings;
        if settings.is_file() {
            if let Err(e) = merge_settings(&settings, &p.settings) {
                eprintln!("FurrVI: VODKA settings not written: {e}");
            }
        }
    }
    Ok(info(&state))
}

#[tauri::command]
pub fn vodka_untested_get(state: State<AppState>) -> crate::astra::UntestedList {
    let p = load(&state.config_dir);
    let cfg = state.cfg.lock().unwrap().clone();
    let data = resolved(&p, &cfg).data;
    let Some(path) = crate::astra::settings_ini(&data) else {
        return crate::astra::UntestedList { path: None, items: vec![] };
    };
    let items = std::fs::read_to_string(&path).map(|t| crate::astra::parse_untested_for(&t, &[])).unwrap_or_default();
    crate::astra::UntestedList { path: Some(path.display().to_string()), items }
}

/// Writes changed settings into VODKA's settings.ini. VODKA reads the file at a start (and writes it from its F10
/// menu), so not while the game runs.
#[tauri::command]
pub fn vodka_untested_set(state: State<AppState>, values: std::collections::HashMap<String, String>) -> Result<crate::astra::UntestedList, String> {
    if let Some(p) = crate::processes::list_game_processes().first() {
        return Err(format!("{} is running (pid {}). Close the game first: VODKA keeps its own copy of these settings.", p.name, p.pid));
    }
    let p = load(&state.config_dir);
    let cfg = state.cfg.lock().unwrap().clone();
    let data = resolved(&p, &cfg).data;
    let path = crate::astra::settings_ini(&data).ok_or_else(|| "VODKA's settings.ini is not there yet: start VODKA once and it writes it.".to_string())?;
    crate::astra::write_untested(&path, &values)?;
    let items = std::fs::read_to_string(&path).map(|t| crate::astra::parse_untested_for(&t, &[])).unwrap_or_default();
    Ok(crate::astra::UntestedList { path: Some(path.display().to_string()), items })
}

/// The first folder of `dir` (or its parent) that holds `file`.
fn beside(dir: &Path, name: &str, file: &str) -> Option<PathBuf> {
    [dir.join(name), dir.parent().map(|d| d.join(name)).unwrap_or_default()].into_iter().find(|d| d.join(file).is_file())
}

#[tauri::command]
pub async fn vodka_launch(state: State<'_, AppState>) -> Result<String, String> {
    let procs: Vec<(String, u32)> = crate::processes::list_game_processes().into_iter().map(|p| (p.name, p.pid)).collect();
    let shaders_running = state.shader_jobs.lock().unwrap().values().any(|j| j.lock().unwrap().step == crate::shaders::Step::Running);
    guard(&procs, shaders_running)?;
    let p = load(&state.config_dir);
    let cfg = state.cfg.lock().unwrap().clone();
    let r = resolved(&p, &cfg);
    if is_launcher_exe(&r.exe) {
        return Err(format!("{} is VODKA's launcher (vodka-launcher.exe), not the core program. Set vodka.exe in the VODKA card's ⋯ → Options.", r.exe.display()));
    }
    if !r.exe.is_file() {
        return Err(format!("vodka.exe not found: {}. Download VODKA (Play), or set it in the VODKA card's ⋯ → Options.", r.exe.display()));
    }
    if !r.game.is_file() {
        return Err(format!("Game not found: {}. Set it in the VODKA card's ⋯ → Options.", r.game.display()));
    }
    // settings.ini: backed up first, only the card's own keys, never while the game runs (guarded above)
    if p.override_settings && !p.settings.is_empty() && r.settings.is_file() {
        if let Err(e) = merge_settings(&r.settings, &p.settings) {
            eprintln!("FurrVI: VODKA settings not written: {e}");
        }
    }
    // the FurrVI menu: FurrVI's build of this VODKA version (vodka-furrvi.exe) beside vodka.exe, when there is one
    let mut exe = r.exe.clone();
    let mut title = r.game.clone();
    let mut menu_core: Option<PathBuf> = None;
    if p.menu && cfg.trainer.enabled {
        let root = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        let swap = tauri::async_runtime::spawn_blocking(move || crate::astra::vodka_menu_exe(&root)).await.map_err(|e| e.to_string()).and_then(|r| r);
        match swap {
            Ok(menu_exe) => {
                let menu = crate::astra::prepare_menu(&cfg, &r.game).await?;
                exe = menu_exe;
                title = menu.title;
                menu_core = Some(menu.core);
            }
            // offline, or a version FurrVI hasn't built: the plain game rather than no game
            Err(e) => eprintln!("FurrVI: VODKA's menu build not available ({e}); starting without the menu"),
        }
    }
    let exe_dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let game_dir = r.game.parent().map(Path::to_path_buf).unwrap_or_default();
    let paths = Paths {
        shader_replace: [exe_dir.join("shader-replace"), exe_dir.parent().map(|d| d.join("shader-replace")).unwrap_or_default()].into_iter().find(|d| d.is_dir()),
        dlss: beside(&exe_dir, "streamline", "nvngx_dlss.dll").or_else(|| beside(&exe_dir, "dlss", "nvngx_dlss.dll")),
        fsr: beside(&exe_dir, "fsr", "amd_fidelityfx_loader_dx12.dll"),
        streamline: beside(&exe_dir, "streamline", "sl.interposer.dll"),
        mnk_bindings: [game_dir.join("bindings.ini"), r.data.join("bindings.ini")].into_iter().find(|f| f.is_file()),
        game_dir,
        cache: r.cache.clone(),
        data: r.data.clone(),
    };
    let mut cmd = Command::new(&exe);
    let mut args = run_args(&title, &p.console, p.skip_intro);
    let budgets = budget_args(&p);
    if !budgets.is_empty() {
        // before `--`: -skipToIIS must stay last
        let at = args.iter().position(|a| a == "--").unwrap_or(args.len());
        args.splice(at..at, budgets);
    }
    cmd.args(&args).current_dir(&exe_dir);
    // a clean LARP_ environment: only what this start sets
    for (k, _) in std::env::vars_os() {
        let k = k.to_string_lossy().to_string();
        if k.starts_with("LARP_") {
            cmd.env_remove(k);
        }
    }
    for (k, v) in larp_env(&p, &paths) {
        cmd.env(k, v);
    }
    if let Some(core) = &menu_core {
        // FurrVI's menu: the original the .viper was patched from (its hooks are per build), and SHVI's hosted start
        cmd.env("LARP_BUILD_OF", &r.game).env("VICTORY_SHVI_CORE", core);
    }
    // Marketplace mods turned on, loaded by the menu's list (a VODKA without FurrVI's loader can't load them)
    let mods = if menu_core.is_some() {
        crate::market::refresh_extras(&crate::commands::layout_from(&cfg).package_dir);
        crate::market::prepare_mods(&state.config_dir, KEY, Some(&title))
            .map_err(|e| format!("Marketplace mods: {e}\nTurn the mod off on the Mods page to play without it."))?
    } else {
        Default::default()
    };
    if let Some(list) = crate::market::load_list(menu_core.as_deref(), &mods) {
        cmd.env("VICTORY_LOAD_DLLS", list);
    }
    for (k, v) in &mods.env {
        cmd.env(k, v);
    }
    let logs = r.root.join("logs");
    std::fs::create_dir_all(&logs).map_err(|e| format!("Could not make {}: {e}", logs.display()))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let log = logs.join(format!("vodka-{stamp}-rt{}.log", if p.rt { 1 } else { 0 }));
    let out = std::fs::File::create(&log).map_err(|e| format!("Could not write {}: {e}", log.display()))?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    cmd.stdin(Stdio::null()).stdout(out).stderr(err);
    // what this start was, for support
    let _ = std::fs::write(
        state.config_dir.join("vodka-launch.log"),
        format!(
            "FurrVI {}\nmarketplace mods: {}{}\n{} {}\n{}\nlog: {}\n",
            env!("CARGO_PKG_VERSION"),
            if mods.items.is_empty() { "none".to_string() } else { mods.items.join(", ") },
            mods.notes.iter().map(|n| format!("\n  not loaded: {n}")).collect::<String>(),
            exe.display(),
            cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" "),
            cmd.get_envs().filter_map(|(k, v)| Some(format!("{}={}", k.to_string_lossy(), v?.to_string_lossy()))).collect::<Vec<_>>().join("\n"),
            log.display()
        ),
    );
    {
        let mut rec = crate::launches::LaunchRecord::of_command(KEY, "VODKA", &cmd);
        rec.add_value("VODKA Options (launcher)", &p);
        crate::commands::record_common(&mut rec, &state, &cfg);
        crate::launches::save(&state.config_dir, &rec);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // no console window: everything VODKA prints goes to the log
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn().map_err(|e| format!("Could not start VODKA: {e}"))?;
    state.set_last_start(crate::commands::LastStart::Vodka);
    for n in crate::market::start_mod_helpers(&state.config_dir, &mods) {
        eprintln!("FurrVI: {n}");
    }
    crate::commands::queue_start_commands(&state);
    Ok(log.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn prefs_roundtrip_defaults_clamp_and_selection() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(load(t.path()), Prefs::default(), "no file: the defaults");
        std::fs::write(t.path().join("vodka.json"), "{ not json").unwrap();
        assert_eq!(load(t.path()), Prefs::default(), "a corrupt file loads the defaults");
        let p = Prefs { exe: r"C:\v\vodka.exe".into(), selected: true, console: "series-x".into(), resolution: "2560x1440".into(), hdr: true, extra_env: "LARP_RT=1".into(), ..Prefs::default() };
        store(t.path(), &p).unwrap();
        assert_eq!(load(t.path()), p);
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(t.path().join("vodka.json")).unwrap()).unwrap();
        assert_eq!(raw["gameExe"].as_str(), Some(""), "camelCase on disk");
        let old: Prefs = serde_json::from_str(r#"{"console":"series-x","somethingNew":1}"#).unwrap();
        assert_eq!((old.console.as_str(), old.resolution.as_str()), ("series-x", "1920x1080"), "missing fields take defaults, unknown ones are tolerated");
        let mut bad = Prefs { console: "switch".into(), resolution: "garbage".into(), upscaler: "MAGIC".into(), upscaler_scale: "1.5".into(), frame_generation: "8x".into(), reflex: "ultra".into(), ..Prefs::default() };
        clamp(&mut bad);
        assert_eq!((bad.console.as_str(), bad.resolution.as_str(), bad.upscaler.as_str(), bad.upscaler_scale.as_str(), bad.frame_generation.as_str(), bad.reflex.as_str()), ("series-s", "1920x1080", "dlss", "0.667", "2x", "on"));
        // one card selected on Home: choosing one clears the other three
        for (file, text) in [("darner.json", r#"{"selected":true}"#), ("astra.json", r#"{"selected":true}"#), ("potato.json", r#"{"selected":true}"#)] {
            std::fs::write(t.path().join(file), text).unwrap();
        }
        select(t.path(), "vodka").unwrap();
        assert!(load(t.path()).selected);
        assert!(!crate::darner::load(t.path()).selected);
        assert!(!crate::astra::load(t.path(), crate::astra::Edition::Astra).selected);
        assert!(!crate::astra::load(t.path(), crate::astra::Edition::Potato).selected);
        select(t.path(), "darner").unwrap();
        assert!(!load(t.path()).selected, "choosing MAX lets VODKA go");
    }

    #[test]
    fn build_detection_and_folder_precedence() {
        let t = tempfile::tempdir().unwrap();
        let rel = t.path().join("release");
        std::fs::create_dir_all(rel.join("shader-replace")).unwrap();
        assert_eq!(crate::custom::vodka_release(&rel), None, "no vodka.exe yet");
        std::fs::write(rel.join("vodka-launcher.exe"), b"MZ").unwrap();
        assert_eq!(crate::custom::vodka_release(&rel), None, "the GUI is not the core exe");
        std::fs::write(rel.join("vodka.exe"), b"MZ").unwrap();
        assert_eq!(crate::custom::vodka_release(&rel), Some(rel.join("vodka.exe")));
        std::fs::write(rel.join("Cargo.toml"), "[workspace]").unwrap();
        assert_eq!(crate::custom::vodka_release(&rel), None, "source is built, not played");
        std::fs::remove_file(rel.join("Cargo.toml")).unwrap();
        std::fs::write(rel.join("CHANGELOG.md"), "# Changelog\n\n## 0.7.6 - Faster\n").unwrap();
        assert_eq!(version_with(&rel, |_| Some("0.7.5.0".into())).as_deref(), Some("0.7.6"), "the CHANGELOG wins");
        std::fs::write(rel.join("CHANGELOG.md"), "## Unreleased\n").unwrap();
        assert_eq!(version_with(&rel, |_| Some("0.7.6.0".into())).as_deref(), Some("0.7.6.0"), "else the exe's metadata");
        // builds folder > %LOCALAPPDATA%\FurrVI > a local GTA checkout
        assert_eq!(dir_from(Some(r"D:\builds"), Some(Path::new(r"C:\L"))), Some(PathBuf::from(r"D:\builds").join("vodka")));
        assert_eq!(dir_from(Some("  "), Some(Path::new(r"C:\L"))), Some(Path::new(r"C:\L").join("FurrVI").join("vodka")));
        assert_eq!(dir_from(None, None), None);
        let (b, g) = (t.path().join("b"), t.path().join("g"));
        std::fs::create_dir_all(b.join("vodka")).unwrap();
        std::fs::create_dir_all(g.join(r"vodka\target\release")).unwrap();
        std::fs::write(b.join(r"vodka\vodka.exe"), b"MZ").unwrap();
        std::fs::write(g.join(r"vodka\target\release\vodka.exe"), b"MZ").unwrap();
        let dirs = [b.join("vodka"), g.join(r"vodka\target\release")];
        assert_eq!(pick_exe("", &dirs), Some(b.join("vodka").join("vodka.exe")));
        assert_eq!(pick_exe(r"C:\x\vodka.exe", &dirs), Some(PathBuf::from(r"C:\x\vodka.exe")), "a chosen exe wins");
    }

    #[test]
    fn settings_merge_backs_up_and_keeps_the_rest() {
        let t = tempfile::tempdir().unwrap();
        let ini = t.path().join("settings.ini");
        let old = "[picture]\r\n; Frame rate.\r\nframe_rate = default\r\nupscaler = fsr\r\nupscaler = dlss\r\n\r\n[untested]\r\nlod_scale = 0.75\r\n";
        std::fs::write(&ini, old).unwrap();
        let known = ["frame_rate", "upscaler", "hdr"];
        assert!(apply_ini(&ini, "picture", &[("frame_rate", "60"), ("upscaler", "dlss"), ("hdr", "1")], &known).unwrap());
        let new = std::fs::read_to_string(&ini).unwrap();
        assert!(new.contains("frame_rate = 60\r\n"), "replaced in place");
        assert_eq!(new.matches("upscaler =").count(), 1, "a duplicate key replaced once");
        assert!(new.contains("; Frame rate.\r\n") && new.contains("[untested]\r\nlod_scale = 0.75\r\n"), "comments and other sections kept");
        assert!(new.find("hdr = 1").unwrap() < new.find("[untested]").unwrap(), "a missing key added to its own section");
        assert!(!new.replace("\r\n", "").contains('\n'), "line endings kept");
        assert_eq!(std::fs::read_to_string(t.path().join("settings.ini.before-launcher")).unwrap(), old, "backed up first");
        assert!(!apply_ini(&ini, "picture", &[("frame_rate", "60")], &known).unwrap(), "nothing changed: no write");
        assert!(apply_ini(&ini, "picture", &[("unknown_key", "1")], &known).is_err());
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), new, "a refused key writes nothing");
    }

    #[test]
    fn env_guard_and_args() {
        let p = Prefs { resolution: "2560x1440".into(), upscaler: "fsr".into(), frame_generation: "off".into(), frame_generator: "fsr".into(), reflex: "boost".into(), rt: true, extra_env: "LARP_RT=0; LARP_TEST=on; PATH=C:\\x".into(), ..Prefs::default() };
        let paths = Paths { game_dir: r"G:\game".into(), cache: r"C:\c".into(), data: r"C:\d".into(), shader_replace: Some(r"V:\shader-replace".into()), dlss: None, fsr: None, streamline: None, mnk_bindings: None };
        let env: std::collections::BTreeMap<String, String> = larp_env(&p, &paths).into_iter().collect();
        assert_eq!((env["LARP_GAME_DIR"].as_str(), env["LARP_CACHE_DIR"].as_str(), env["LARP_DATA_DIR"].as_str()), (r"G:\game", r"C:\c", r"C:\d"));
        assert_eq!((env["LARP_SHADER_REPLACE"].as_str(), env["LARP_NO_MODS"].as_str(), env["NO_COLOR"].as_str()), (r"V:\shader-replace", "0", "1"));
        assert_eq!(env["LARP_RT"], "0", "the extra field wins");
        assert!(env.contains_key("LARP_TEST") && !env.contains_key("PATH"), "only LARP_ names from the extra field");
        assert!(!env.contains_key("LARP_DLSS_PATH"), "not set without a folder");
        assert_eq!(crate::astra::extra_env("larp_x=1; LARP_Y = 2; DARNER_Z=3"), [("LARP_X".into(), "1".into()), ("LARP_Y".into(), "2".into())]);
        assert_eq!(guard(&[], false), Ok(()));
        let err = guard(&[("vodka.exe".into(), 4242)], false).unwrap_err();
        assert!(err.contains("vodka.exe") && err.contains("4242"), "{err}");
        assert!(guard(&[], true).unwrap_err().contains("Shaders"));
        let game = Path::new(r"G:\game\game_scarlett_master.exe");
        assert_eq!(run_args(game, "series-s", false), ["run", r"G:\game\game_scarlett_master.exe", "--execute", "--console", "series-s"]);
        let on = run_args(game, "series-x", true);
        assert_eq!(&on[on.len() - 2..], ["--", "-skipToIIS"], "nothing may come after -skipToIIS");
    }

    #[test]
    fn vodka_is_registered_in_the_tables() {
        assert_eq!(crate::nvidia_drs::BUILD_EXES.iter().filter(|(k, _)| *k == "vodka").count(), 1);
        assert_eq!(crate::nvidia_drs::build_exe("VODKA"), Some("vodka.exe"));
        assert_eq!(crate::nip::EXECUTABLES.iter().filter(|(e, _)| e.eq_ignore_ascii_case("vodka.exe")).count(), 1);
        assert!(crate::processes::is_game_name("vodka.exe") && crate::processes::is_game_name("VODKA.EXE"));
        assert!(!crate::processes::is_game_name("vodka-launcher.exe"), "the GUI is not the game");
        assert!(!crate::astra::Edition::ALL.iter().any(|e| e.key() == "vodka"), "VODKA is not an ASTRA edition");
        for table in [&crate::nvidia_drs::BUILD_EXES[..], &crate::nip::EXECUTABLES[..]] {
            let mut names: Vec<_> = table.iter().map(|(k, _)| k.to_ascii_lowercase()).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), table.len(), "a name twice");
        }
        let nip = "<ArrayOfProfile><Profile><ProfileName>mine</ProfileName><Executeables><string>vodka.exe</string></Executeables><Settings><ProfileSetting><SettingID>2954595074</SettingID><SettingValue>1</SettingValue><ValueType>Dword</ValueType></ProfileSetting></Settings></Profile></ArrayOfProfile>";
        let p = crate::nip::parse(nip, &[]).unwrap().profiles;
        assert_eq!((p[0].executable.as_str(), p[0].tier.as_str()), ("vodka.exe", "VODKA"));
        assert_eq!(crate::nip::parse(&crate::nip::decode(&crate::nip::render(&p)).unwrap(), &[]).unwrap().profiles, p);
    }
}

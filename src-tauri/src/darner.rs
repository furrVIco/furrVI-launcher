//! Darner (TrustNo1's VIctory fork) as its own card beside HIGH: started exactly like
//! `$env:DARNER_CACHE_DIR = <cache>; & darner.exe play <game exe>`, nothing else set.
//!
//! `darner play` clears every DARNER_ variable but a short list, so settings can't go in through the environment.
//! They go where Darner itself keeps them: `%LOCALAPPDATA%\darner\darner-settings.txt` (the F1 menu's file, applied
//! over play's defaults at every start, and read by `darner preload` for the shader cache key). With "override" on,
//! the launcher writes its values into that file before each start and pre-compile (the file is backed up first);
//! lines it has no value for are left as Darner / F1 saved them. Off: the file is not touched.

use crate::commands::AppState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tauri::State;

pub const ENV_SCRIPT: &str = include_str!("../resources/Darner-Env.ps1");
pub const SHADER_KEY: &str = "darner";

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    /// darner.exe
    pub exe: String,
    /// the game's game_scarlett_master.exe (empty: the package folder's)
    pub game_exe: String,
    /// DARNER_CACHE_DIR (empty: %LOCALAPPDATA%\darner\cache)
    pub cache_dir: String,
    /// the Home page's chosen card
    pub selected: bool,
    /// write `settings` into darner-settings.txt before every start
    pub override_settings: bool,
    /// DARNER_* = value; an empty value writes `KEY=` (Darner: unset)
    pub settings: BTreeMap<String, String>,
    /// frames a second shown with frame generation (0: no cap of ours); the real frames are capped at this
    /// divided by frame generation's multiplier
    pub fg_cap: u32,
    /// Skip the title's intro movies: DARNER_SKIP_TO_IIS=1 (the scenes marked to play at the start run at 100×)
    pub skip_intro: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub prefs: Prefs,
    pub exe: String,
    pub game_exe: String,
    pub cache_dir: String,
    pub exe_ok: bool,
    pub game_ok: bool,
    pub settings_file: String,
    /// darner-settings.txt as it is now, in order
    pub file: Vec<(String, String)>,
    /// MAX (github.com/furrVIco/furrVI-max): its folder, the release installed there, a download in progress
    pub max_dir: Option<String>,
    pub max_version: Option<String>,
    pub max_job: Option<MaxJob>,
}

fn prefs_path(config_dir: &Path) -> PathBuf {
    config_dir.join("darner.json")
}

pub fn load(config_dir: &Path) -> Prefs {
    std::fs::read_to_string(prefs_path(config_dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub(crate) fn store(config_dir: &Path, p: &Prefs) -> Result<(), String> {
    std::fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
    std::fs::write(prefs_path(config_dir), serde_json::to_string_pretty(p).unwrap_or_default()).map_err(|e| e.to_string())
}

/// Darner's home (the F1 file, logs, default cache): DARNER_HOME or %LOCALAPPDATA%\darner.
pub fn home() -> PathBuf {
    if let Some(h) = std::env::var_os("DARNER_HOME").filter(|h| !h.is_empty()) {
        return PathBuf::from(h);
    }
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("darner")
}

pub fn settings_file() -> PathBuf {
    home().join("darner-settings.txt")
}

/// The paths a start uses: the chosen ones, else the defaults.
/// Where the launcher finds things by itself: (a darner.exe it knows of, the game package folder).
pub struct Found {
    pub exe: Option<PathBuf>,
    pub package_dir: Option<PathBuf>,
}

/// darner.exe: MAX as downloaded (`<max>\bin\darner.exe`), else a custom build whose host is darner.exe (target\release).
pub fn found(cfg: &crate::config::AppConfig) -> Found {
    let mut dirs: Vec<PathBuf> = max_dir(cfg).into_iter().collect();
    dirs.extend(cfg.custom_builds.iter().map(|b| PathBuf::from(&b.dir)));
    let exe = dirs.iter().flat_map(|d| [d.join("bin").join("darner.exe"), d.join("target").join("release").join("darner.exe"), d.join("darner.exe")]).find(|p| p.is_file());
    Found { exe, package_dir: Some(crate::commands::layout_from(cfg).package_dir) }
}

// ---- MAX: the Darner build published as releases of furrVIco/furrVI-max ------------------------------------

pub const REPO_MAX: &str = "furrVIco/furrVI-max";
const MAX_MARKER: &str = "furrvi-build.json";

/// `<builds folder>\max`, else `%LOCALAPPDATA%\FurrVI\max`.
pub fn max_dir(cfg: &crate::config::AppConfig) -> Option<PathBuf> {
    cfg.paths
        .builds_dir
        .as_deref()
        .filter(|b| !b.trim().is_empty())
        .map(|b| Path::new(b).join("max"))
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("FurrVI").join("max")))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MaxMarker {
    repo: String,
    tag: String,
    asset: String,
    installed_at: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MaxJob {
    pub running: bool,
    pub failed: bool,
    pub message: String,
    pub received: u64,
    pub total: u64,
}

static MAX_JOB: std::sync::Mutex<Option<MaxJob>> = std::sync::Mutex::new(None);

fn set_job(f: impl FnOnce(&mut MaxJob)) {
    let mut g = MAX_JOB.lock().unwrap();
    f(g.get_or_insert_with(MaxJob::default));
}

fn max_version(dir: &Path) -> Option<String> {
    let m: MaxMarker = serde_json::from_slice(&std::fs::read(dir.join(MAX_MARKER)).ok()?).ok()?;
    Some(m.tag)
}

/// The latest release's build zip: (tag, asset name, url, size).
fn latest_max() -> Result<(String, String, String, u64), String> {
    latest_release(REPO_MAX)
}

/// The latest release of `repo` (owner/name) and its build zip: (tag, asset name, url, size).
pub(crate) fn latest_release(repo: &str) -> Result<(String, String, String, u64), String> {
    latest_release_matching(repo, |n| n.ends_with(".zip") && !n.contains("source"))
}

/// The latest release of `repo` and its first asset whose lowercased name `want` accepts: (tag, asset name, url, size).
pub(crate) fn latest_release_matching(repo: &str, want: impl Fn(&str) -> bool) -> Result<(String, String, String, u64), String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let resp = match crate::tierbuild::agent()?.get(&url).set("Accept", "application/vnd.github+json").timeout(std::time::Duration::from_secs(30)).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => return Err(format!("No release is published on github.com/{repo} yet.")),
        Err(ureq::Error::Status(403, _)) => return Err("GitHub refused the request (rate limit). Try again in a few minutes.".into()),
        Err(e) => return Err(format!("Could not reach GitHub: {e}")),
    };
    let v: serde_json::Value = serde_json::from_str(&resp.into_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let tag = v.get("tag_name").and_then(|x| x.as_str()).unwrap_or_default().to_string();
    let a = v
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|a| {
            a.iter()
                .find(|x| x.get("name").and_then(|n| n.as_str()).is_some_and(|n| want(&n.to_lowercase())))
                .cloned()
        })
        .ok_or_else(|| format!("The latest release on github.com/{repo} has no build zip."))?;
    let s = |k: &str| a.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    Ok((tag, s("name"), s("browser_download_url"), a.get("size").and_then(|x| x.as_u64()).unwrap_or(0)))
}

fn install_max(target: &Path) -> Result<String, String> {
    use std::io::{Read, Write};
    let (tag, name, url, size) = latest_max()?;
    set_job(|j| {
        j.message = format!("Downloading {name} ({tag})…");
        j.total = size;
    });
    let parent = target.parent().ok_or("The MAX folder has no parent folder.")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    let zip = parent.join(".max-download.zip");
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
    let staging = parent.join(".max.new");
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
        return Err(format!("Unpacking failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    // a zip of one top folder (furrVI-max\): that folder is the build
    let mut root = staging.clone();
    if !root.join("bin").join("darner.exe").is_file() {
        if let Some(inner) = std::fs::read_dir(&staging).ok().into_iter().flatten().flatten().map(|e| e.path()).find(|p| p.join("bin").join("darner.exe").is_file()) {
            root = inner;
        }
    }
    if !root.join("bin").join("darner.exe").is_file() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("{name} holds no bin\\darner.exe."));
    }
    if !crate::processes::list_game_processes().is_empty() && target.exists() {
        return Err("Close the game before updating MAX.".into());
    }
    copy_over(&root, target)?;
    let m = MaxMarker { repo: REPO_MAX.into(), tag: tag.clone(), asset: name, installed_at: chrono::Local::now().to_rfc3339() };
    std::fs::write(target.join(MAX_MARKER), serde_json::to_vec_pretty(&m).unwrap_or_default()).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_file(&zip);
    Ok(tag)
}

/// The release's files over the folder (anything else in it stays).
pub(crate) fn copy_over(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("Cannot create {}: {e}", dst.display()))?;
    for e in std::fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
        let (s, d) = (e.path(), dst.join(e.file_name()));
        if s.is_dir() {
            copy_over(&s, &d)?;
        } else {
            std::fs::copy(&s, &d).map_err(|e| format!("Cannot write {}: {e}", d.display()))?;
        }
    }
    Ok(())
}

/// The latest furrVI-max release's tag (None when GitHub can't be reached).
#[tauri::command]
pub async fn darner_max_latest() -> Option<String> {
    tauri::async_runtime::spawn_blocking(|| latest_max().ok().map(|(tag, ..)| tag)).await.ok().flatten()
}

/// Downloads the latest MAX release into the MAX folder, in the background (Info.maxJob shows how it goes).
#[tauri::command]
pub fn darner_install(state: State<AppState>) -> Result<(), String> {
    if MAX_JOB.lock().unwrap().as_ref().is_some_and(|j| j.running) {
        return Ok(());
    }
    let target = max_dir(&state.cfg.lock().unwrap()).ok_or("No folder for MAX (choose a builds folder in Settings → Paths).")?;
    *MAX_JOB.lock().unwrap() = Some(MaxJob { running: true, message: "Looking for the latest release…".into(), ..Default::default() });
    std::thread::spawn(move || {
        let r = install_max(&target);
        set_job(|j| {
            j.running = false;
            match r {
                Ok(tag) => j.message = format!("MAX {tag} installed."),
                Err(e) => {
                    j.failed = true;
                    j.message = e;
                }
            }
        });
    });
    Ok(())
}

pub fn resolved(p: &Prefs, f: &Found) -> (PathBuf, PathBuf, PathBuf) {
    let exe = if p.exe.trim().is_empty() { f.exe.clone().unwrap_or_default() } else { PathBuf::from(p.exe.trim()) };
    let game = if p.game_exe.trim().is_empty() {
        f.package_dir.as_ref().map(|d| d.join("game_scarlett_master.exe")).unwrap_or_default()
    } else {
        PathBuf::from(p.game_exe.trim())
    };
    let cache = if p.cache_dir.trim().is_empty() { home().join("cache") } else { PathBuf::from(p.cache_dir.trim()) };
    (exe, game, cache)
}

pub fn valid_key(k: &str) -> bool {
    k.len() > 7 && k.starts_with("DARNER_") && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

fn parse(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .filter(|(k, _)| valid_key(k))
        .collect()
}

/// `text` with every key of `settings` set: its first line replaced, later duplicates dropped, missing ones added.
pub fn merge(text: &str, settings: &BTreeMap<String, String>) -> String {
    let mut seen = std::collections::BTreeSet::new();
    let mut out: Vec<String> = Vec::new();
    for line in text.replace('\r', "").lines() {
        let key = line.split_once('=').map(|(k, _)| k.trim().to_owned()).filter(|k| settings.contains_key(k));
        match key {
            Some(k) if seen.contains(&k) => {}
            Some(k) => {
                out.push(format!("{k}={}", settings[&k]));
                seen.insert(k);
            }
            None => out.push(line.to_owned()),
        }
    }
    if out.is_empty() {
        out.push("# Saved by the F1 menu; applied over the play settings at every start (an empty value: unset).".into());
    }
    for (k, v) in settings.iter().filter(|(k, _)| !seen.contains(*k)) {
        out.push(format!("{k}={v}"));
    }
    out.join("\r\n") + "\r\n"
}

/// With override on: the launcher's values into darner-settings.txt (backed up first). How many lines it sets.
pub fn apply(p: &Prefs) -> Result<usize, String> {
    if !p.override_settings || p.settings.is_empty() {
        return Ok(0);
    }
    let file = settings_file();
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    let new = merge(&old, &p.settings);
    if new.replace('\r', "") != old.replace('\r', "") {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        if !old.is_empty() {
            let _ = std::fs::write(file.with_file_name("darner-settings.txt.before-launcher"), &old);
        }
        std::fs::write(&file, new).map_err(|e| format!("Could not write {}: {e}", file.display()))?;
    }
    Ok(p.settings.len())
}

fn find(state: &AppState) -> Found {
    found(&state.cfg.lock().unwrap())
}

fn info(state: &AppState) -> Info {
    let prefs = load(&state.config_dir);
    let (exe, game, cache) = resolved(&prefs, &find(state));
    let file = settings_file();
    let max = max_dir(&state.cfg.lock().unwrap());
    Info {
        max_version: max.as_deref().and_then(max_version),
        max_dir: max.map(|d| d.display().to_string()),
        max_job: MAX_JOB.lock().unwrap().clone(),
        exe_ok: exe.is_file(),
        game_ok: game.is_file(),
        exe: exe.display().to_string(),
        game_exe: game.display().to_string(),
        cache_dir: cache.display().to_string(),
        settings_file: file.display().to_string(),
        file: parse(&std::fs::read_to_string(&file).unwrap_or_default()),
        prefs,
    }
}

#[tauri::command]
pub fn darner_get(state: State<AppState>) -> Info {
    info(&state)
}

#[tauri::command]
pub fn darner_save(state: State<AppState>, prefs: Prefs) -> Result<Info, String> {
    let mut p = prefs;
    p.settings = p.settings.into_iter().map(|(k, v)| (k.trim().to_uppercase(), v.trim().to_owned())).collect();
    if let Some((k, _)) = p.settings.iter().find(|(k, v)| !valid_key(k) || v.contains(['\n', '\r'])) {
        return Err(format!("{k}: names must be DARNER_ followed by capitals, digits or _, values one line."));
    }
    store(&state.config_dir, &p)?;
    // in sync right away, not only at the next start (Darner reads the file when it starts)
    if crate::processes::list_game_processes().is_empty() {
        apply(&p)?;
    }
    Ok(info(&state))
}

/// What the Tools page's pre-compile needs: (darner.exe, game folder, cache), the launcher's settings written first.
pub fn shader_request(state: &AppState) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let p = load(&state.config_dir);
    let (exe, game, cache) = resolved(&p, &find(state));
    if !exe.is_file() {
        return Err("darner.exe not found. Set it in the Darner card's ⋯ → Options.".into());
    }
    let dir = game.parent().map(Path::to_path_buf).filter(|d| d.is_dir()).ok_or("Set the game's exe in the Darner card's ⋯ → Options.")?;
    apply(&p)?;
    Ok((exe, dir, cache))
}

#[tauri::command]
pub async fn darner_launch(state: State<'_, AppState>) -> Result<(), String> {
    if let Some(p) = crate::processes::list_game_processes().first() {
        return Err(format!("{} is running (pid {}). Close the game first.", p.name, p.pid));
    }
    if state.shader_jobs.lock().unwrap().values().any(|j| j.lock().unwrap().step == crate::shaders::Step::Running) {
        return Err("Shaders are being pre-compiled. Play after that (or stop it in Tools).".into());
    }
    state.set_last_start(crate::commands::LastStart::Max);
    let p = load(&state.config_dir);
    let cfg = state.cfg.lock().unwrap().clone();
    let (exe, game, cache) = resolved(&p, &found(&cfg));
    if !exe.is_file() {
        return Err(format!("darner.exe not found: {}. Download MAX, or set it in the MAX card's ⋯ → Options.", exe.display()));
    }
    if !game.is_file() {
        return Err(format!("Game not found: {}. Set it in the MAX card's ⋯ → Options.", game.display()));
    }
    apply(&p)?;
    let game_dir = game.parent().map(Path::to_path_buf).unwrap_or_default();
    // The FurrVI menu, as custom builds get it: the menu staged into the game folder and the game patched to load it
    // (game_scarlett_master.viper), plus ScriptHookVI's core as a host DLL. `play` clears DARNER_ settings only, so
    // VICTORY_LOAD_DLLS reaches the host (FurrVI's change in the MAX build).
    let mut title = game.clone();
    let mut load_dlls = None;
    if cfg.trainer.enabled {
        let base = crate::commands::layout_from(&cfg);
        let layout = crate::paths::InstallLayout::with_overrides(base.gta_root.clone(), Some(base.furrvi_dir.clone()), Some(game_dir.clone()));
        let viper = crate::tierbuild::build_viper(&cfg);
        let l = layout.clone();
        let r = tauri::async_runtime::spawn_blocking(move || crate::trainer::sync(&l, viper)).await.map_err(|e| e.to_string())??;
        // the patcher ran and failed: the .viper there (if any) is not this menu
        if r.exit_code.is_some_and(|c| c != 0) {
            return Err(format!(
                "The FurrVI menu could not be patched into the game (the patcher stopped with code {}). Close the game and press Play again, or turn the Mod menu off on the Mods page to play MAX without it.\n{}",
                r.exit_code.unwrap_or_default(),
                r.output.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("")
            ));
        }
        if !layout.package_viper().is_file() {
            return Err(format!(
                "The FurrVI menu could not be patched into the game ({}). Install MID or HIGH once (FurrVI uses its patcher), or turn the Mod menu off on the Mods page to play MAX without it.",
                r.output.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("no game_scarlett_master.viper")
            ));
        }
        // VIper links mods\viper_trainer.dll into the .viper when it patches: a menu newer than the .viper means the
        // patch did not run, and the game would start with the old menu (seen 2026-12-04 on a player's PC)
        let modified = |p: PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        if let (Some(menu), Some(patched)) = (modified(game_dir.join(r"mods\viper_trainer.dll")), modified(layout.package_viper())) {
            if menu > patched {
                return Err(format!(
                    "The new FurrVI menu could not be patched into the game, so it would start with the old one. Close the game and press Play again.\n{}",
                    r.output.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("")
                ));
            }
        }
        title = layout.package_viper();
        let core = layout.shvi_core();
        if core.is_file() {
            load_dlls = Some(core);
        }
        // the menu starts closed
        let lock = game_dir.join("shvi").join("menulock.bin");
        if lock.is_file() {
            let _ = std::fs::write(&lock, [0u8]);
        }
    }
    // Multiplayer writes the server's address and the join request into the launcher's game folder; MAX may play
    // another one (its Options' game exe): those files and the multiplayer plugin go there too
    if load_dlls.is_some() {
        let package = crate::commands::layout_from(&cfg).package_dir;
        if !same_dir(&package, &game_dir) {
            mirror_mp_files(&package, &game_dir);
        }
    }
    // Marketplace mods turned on (Kerosene, VISE scripts, Protagonist Swap, Menyoo…): staged in the launcher's folder
    // and loaded by the same list as the menu's core
    // the menu's Extra list: only Marketplace items whose files are still in the game
    crate::market::refresh_extras(&crate::commands::layout_from(&cfg).package_dir);
    let mods = crate::market::prepare_mods(&state.config_dir, "max", Some(&title))
        .map_err(|e| format!("Marketplace mods: {e}\nTurn the mod off on the Mods page to play without it."))?;
    let mut cmd = std::process::Command::new(&exe);
    cmd.arg("play").arg(&title);
    // Darner shows the game a pad only unless MOUSE AND KEYBOARD is on (and CONTROLS is AUTO or KEYBOARD), and the
    // FurrVI menu reads F4 from the game's keyboard: with the menu on, both always (a pad choice in F1 kept F4 from
    // the game on a player's PC). `play` clears DARNER_ variables from the environment, so they go as `--set`, which
    // Darner applies after the F1 rows.
    let mut saved = std::fs::read_to_string(settings_file()).unwrap_or_default();
    // Series S with PICTURE SIZE 3840x2160 (F1): Darner stopped 0.2 s into every start (2026-12-04, RTX 4090, eleven in
    // a row, before the game loaded); the game's own 1920x1080 is kept for this console instead
    if let Some(kept) = without_s_4k(&saved) {
        let file = settings_file();
        let _ = std::fs::copy(&file, file.with_file_name("darner-settings.txt.before-s-4k"));
        if std::fs::write(&file, &kept).is_ok() {
            saved = kept;
        }
    }
    if load_dlls.is_some() || !mods.dlls.is_empty() {
        cmd.args(["--set", "DARNER_MNK=1"]);
    }
    if load_dlls.is_some() {
        // the multiplayer chat holds the keys back from the game while it types (Darner's DARNER_INPUT_LOCK, FurrVI's
        // build); a "1" a game left behind when it closed with the chat open would keep every key from the next one
        let lock = game_dir.join(r"mods\viper-trainer\mp_input_lock.bin");
        let _ = std::fs::write(&lock, b"0");
        cmd.arg("--set").arg(format!("DARNER_INPUT_LOCK={}", lock.display()));
        if pads_only_controls(&saved, &p) {
            cmd.args(["--set", "DARNER_CONTROLS="]); // AUTO (F1 writes AUTO as an empty value)
        }
    }
    // FPS cap (with frame gen): frame generation shows `fg_multiplier` frames for each real one, so the real frames
    // are paced at cap / multiplier. Darner takes DARNER_FRAME_INTERVAL_MS before _US, so both are set (an _MS line
    // in a player's settings file otherwise wins over the cap).
    let times = fg_multiplier(&saved);
    if let Some(us) = cap_interval_us(p.fg_cap, times) {
        cmd.args(["--set".to_string(), format!("DARNER_FRAME_INTERVAL_US={us}")]);
        cmd.args(["--set".to_string(), format!("DARNER_FRAME_INTERVAL_MS={:.3}", us as f64 / 1000.0)]);
    } else {
        // no cap: the launcher's Options have no frame rate row of their own (the cap box is it), so a rate saved
        // in F1 earlier does not hold the game back unseen; 1000 us is Darner's "as fast as frames are made"
        cmd.args(["--set", "DARNER_FRAME_INTERVAL_US=1000"]);
        if saved.lines().any(|l| l.trim().to_ascii_uppercase().starts_with("DARNER_FRAME_INTERVAL_MS=")) {
            cmd.args(["--set", "DARNER_FRAME_INTERVAL_MS=0"]); // 0: no wait (it goes before _US)
        }
    }
    // the title's own intro skip (Darner's scene patch): `play` clears DARNER_ variables, so it goes as --set
    if p.skip_intro {
        cmd.args(["--set", "DARNER_SKIP_TO_IIS=1"]);
    }
    // what this start was, for support (the player sends this file)
    let _ = std::fs::write(
        state.config_dir.join("max-launch.log"),
        format!(
            "FurrVI {}\nmod menu: {}\nmarketplace mods: {}{}\nfps cap: {} (frame gen {}x)\n{} {}\n",
            env!("CARGO_PKG_VERSION"),
            if load_dlls.is_some() { "on" } else { "off" },
            if mods.items.is_empty() { "none".to_string() } else { mods.items.join(", ") },
            mods.notes.iter().map(|n| format!("\n  not loaded: {n}")).collect::<String>(),
            if p.fg_cap > 0 { p.fg_cap.to_string() } else { "off".into() },
            times,
            exe.display(),
            cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ")
        ),
    );
    if let Some(d) = exe.parent() {
        cmd.current_dir(d);
    }
    // the command line it was tuned with: no inherited VICTORY_ / DARNER_ settings, only the cache (and the menu)
    for (k, _) in std::env::vars_os() {
        let k = k.to_string_lossy().to_string();
        if k.starts_with("VICTORY_") || k.starts_with("DARNER_") {
            cmd.env_remove(k);
        }
    }
    cmd.env("DARNER_CACHE_DIR", &cache);
    if let Some(core) = &load_dlls {
        cmd.env("VICTORY_SHVI_CORE", core);
    }
    if let Some(list) = crate::market::load_list(load_dlls.as_deref(), &mods) {
        cmd.env("VICTORY_LOAD_DLLS", list);
    }
    for (k, v) in &mods.env {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // its own console (Darner minimises it once the game starts, and shows startup errors there)
        cmd.creation_flags(0x0000_0010);
    }
    {
        // the launch record a run report shows (the settings are the command's --set pairs)
        let mut rec = crate::launches::LaunchRecord::of_command("max", "MAX", &cmd);
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        rec.add(
            "Darner settings (--set)",
            args.windows(2).filter(|w| w[0] == "--set").filter_map(|w| w[1].split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        );
        rec.add_value("MAX Options (launcher)", &p);
        let cfg = state.cfg.lock().unwrap().clone();
        crate::commands::record_common(&mut rec, &state, &cfg);
        crate::launches::save(&state.config_dir, &rec);
    }
    cmd.spawn().map(|_| ()).map_err(|e| format!("Could not start Darner: {e}"))?;
    for n in crate::market::start_mod_helpers(&state.config_dir, &mods) {
        eprintln!("FurrVI: {n}");
    }
    crate::commands::queue_start_commands(&state);
    Ok(())
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a.to_string_lossy().trim_end_matches('\\').eq_ignore_ascii_case(b.to_string_lossy().trim_end_matches('\\')),
    }
}

/// Multiplayer's files from the launcher's game folder into `game`: the server (`mp_server.txt`), the join request
/// (`mp_autoconnect.txt`, taken out there when there is none, so an old one does not join by itself) and the plugin.
fn mirror_mp_files(package: &Path, game: &Path) {
    for rel in [r"mods\viper-trainer\mp_server.txt", r"mods\viper-trainer\mp_autoconnect.txt", r"shvi\plugins\furrvi_mp.asi"] {
        let (src, dst) = (package.join(rel), game.join(rel));
        if src.is_file() {
            if let Some(d) = dst.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::copy(&src, &dst);
        } else if rel.ends_with("mp_autoconnect.txt") {
            let _ = std::fs::remove_file(&dst);
        }
    }
    // ScriptHookVI's native names for the plugin (2026-12-10: the launcher's multiplayer brings them): where the
    // MAX game folder has none, or a shorter table
    let rel = r"shvi\natives\1794606036.json";
    let (src, dst) = (package.join(rel), game.join(rel));
    let len = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    if game.join(r"shvi\plugins\furrvi_mp.asi").is_file() && src.is_file() && len(&dst) < len(&src) {
        if let Some(d) = dst.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::copy(&src, &dst);
    }
    crate::tierbuild::mark_multiplayer(game);
}

/// The settings file without its 4K Series S picture size, when that is on (CONSOLE SERIES S and PICTURE SIZE 4K,
/// the last lines counting, as Darner reads them); `None` when it is not.
fn without_s_4k(saved: &str) -> Option<String> {
    let last = |name: &str| saved.lines().filter_map(|l| l.trim().split_once('=')).filter(|(k, _)| k.trim().eq_ignore_ascii_case(name)).last().map(|(_, v)| v.trim().to_ascii_lowercase());
    if last("DARNER_MENU_CONSOLE").as_deref() != Some("series-s") || last("DARNER_MENU_S_OUT").as_deref() != Some("4k") {
        return None;
    }
    let eol = if saved.contains("
") { "
" } else { "
" };
    let kept: Vec<&str> = saved.lines().filter(|l| !l.trim().split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("DARNER_MENU_S_OUT"))).collect();
    Some(kept.join(eol) + eol)
}

/// Whether CONTROLS is GAMEPAD or DUALSENSE (no keyboard reaches the game) in Darner's settings file (F1, the last
/// line counts), or in the launcher's Options while Override is on.
fn pads_only_controls(saved: &str, p: &Prefs) -> bool {
    let pad = |v: &str| matches!(v.trim().to_ascii_lowercase().as_str(), "gamepad" | "dualsense");
    let file = saved.lines().filter_map(|l| l.trim().split_once('=')).filter(|(k, _)| k.trim().eq_ignore_ascii_case("DARNER_CONTROLS")).last().is_some_and(|(_, v)| pad(v));
    file || (p.override_settings && p.settings.iter().any(|(k, v)| k.eq_ignore_ascii_case("DARNER_CONTROLS") && pad(v)))
}

/// Frames shown for each real one: Darner's `DARNER_MENU_FRAMEGEN` (0 or missing: off, 1: 2x as an older file
/// says it, 2 to 6: that many). Several lines: the last one counts, as Darner reads the file.
pub fn fg_multiplier(saved: &str) -> u32 {
    let last = |name: &str| {
        saved
            .lines()
            .filter_map(|l| l.trim().split_once('='))
            .filter(|(k, _)| k.trim().eq_ignore_ascii_case(name))
            .last()
            .map(|(_, v)| v.trim().to_string())
    };
    let mut times = match last("DARNER_MENU_FRAMEGEN").and_then(|v| v.parse::<u32>().ok()) {
        Some(1) => 2,
        Some(n @ 2..=6) => n,
        _ => 1,
    };
    // a DARNER_FRAMEGEN_X line goes over the row (Darner applies such lines after it); 0: ready, off
    if let Some(x) = last("DARNER_FRAMEGEN_X").and_then(|v| v.parse::<u32>().ok()) {
        times = if (2..=6).contains(&x) { x } else { 1 };
    }
    // FORCE 3X ON RTX 40 turns 2x into 3x
    if times == 2 && last("DARNER_FORCE_MFG_RTX40").as_deref() == Some("1") {
        times = 3;
    }
    times
}

/// The real frames' interval for `cap` frames shown at `times`x, in Darner's range (1 ms to 1 s); `None`: no cap.
fn cap_interval_us(cap: u32, times: u32) -> Option<u64> {
    (cap > 0).then(|| ((1_000_000.0 * f64::from(times.max(1)) / f64::from(cap)).round() as u64).clamp(1000, 1_000_000))
}

#[cfg(test)]
mod tests {
    #[test]
    fn fg_cap() {
        assert_eq!(super::fg_multiplier("DARNER_MENU_FRAMEGEN=2\n"), 2);
        assert_eq!(super::fg_multiplier("DARNER_MENU_FRAMEGEN=1\n"), 2);
        assert_eq!(super::fg_multiplier("DARNER_MENU_FRAMEGEN=0\nDARNER_MENU_FRAMEGEN=4\n"), 4);
        assert_eq!(super::fg_multiplier("DARNER_MENU_FPS=60\n"), 1);
        assert_eq!(super::cap_interval_us(80, 2), Some(25000));
        assert_eq!(super::cap_interval_us(120, 4), Some(33333));
        assert_eq!(super::cap_interval_us(60, 1), Some(16667));
        assert_eq!(super::cap_interval_us(0, 2), None);
    }

    #[test]
    fn controls_choice() {
        let p = super::Prefs::default();
        assert!(!super::pads_only_controls("# saved\nDARNER_MENU_FPS=60\nDARNER_MNK=0\n", &p));
        assert!(super::pads_only_controls("DARNER_CONTROLS=gamepad\n", &p));
        assert!(super::pads_only_controls("DARNER_CONTROLS=dualsense\n", &p));
        assert!(!super::pads_only_controls("DARNER_CONTROLS=dualsense\nDARNER_CONTROLS=keyboard\n", &p));
        assert!(!super::pads_only_controls("DARNER_CONTROLS=\n", &p));
    }

    #[test]
    fn multiplayer_files_follow_max() {
        let t = tempfile::tempdir().unwrap();
        let (pkg, game) = (t.path().join("pkg"), t.path().join("game"));
        std::fs::create_dir_all(pkg.join(r"mods\viper-trainer")).unwrap();
        std::fs::create_dir_all(pkg.join(r"shvi\plugins")).unwrap();
        std::fs::write(pkg.join(r"mods\viper-trainer\mp_server.txt"), "100.1.2.3 7777").unwrap();
        std::fs::write(pkg.join(r"shvi\plugins\furrvi_mp.asi"), "x").unwrap();
        std::fs::create_dir_all(game.join(r"mods\viper-trainer")).unwrap();
        std::fs::write(game.join(r"mods\viper-trainer\mp_autoconnect.txt"), "connect 1").unwrap();
        super::mirror_mp_files(&pkg, &game);
        assert_eq!(std::fs::read_to_string(game.join(r"mods\viper-trainer\mp_server.txt")).unwrap(), "100.1.2.3 7777");
        assert!(game.join(r"shvi\plugins\furrvi_mp.asi").is_file());
        assert!(!game.join(r"mods\viper-trainer\mp_autoconnect.txt").exists(), "an old join request is taken out");
        assert!(game.join(r"mods\viper-trainer\mp_available.txt").is_file(), "the menu shows Multiplayer there");
        assert!(super::same_dir(&pkg, &t.path().join("pkg")));
        assert!(!super::same_dir(&pkg, &game));
    }

    #[test]
    fn series_s_4k_is_left_out() {
        let f = "DARNER_MENU_CONSOLE=series-s
DARNER_MENU_S_OUT=4k
DARNER_MENU_FPS=60
";
        assert_eq!(super::without_s_4k(f).as_deref(), Some("DARNER_MENU_CONSOLE=series-s
DARNER_MENU_FPS=60
"));
        assert_eq!(super::without_s_4k("DARNER_MENU_CONSOLE=series-x
DARNER_MENU_S_OUT=4k
"), None);
        assert_eq!(super::without_s_4k("DARNER_MENU_CONSOLE=series-s
DARNER_MENU_S_OUT=1440
"), None);
    }

    #[test]
    fn fg_multiplier_follows_darner() {
        assert_eq!(super::fg_multiplier("DARNER_MENU_FRAMEGEN=2\nDARNER_FRAMEGEN_X=4\n"), 4);
        assert_eq!(super::fg_multiplier("DARNER_MENU_FRAMEGEN=2\nDARNER_FORCE_MFG_RTX40=1\n"), 3);
        assert_eq!(super::fg_multiplier("DARNER_MENU_FRAMEGEN=4\nDARNER_FORCE_MFG_RTX40=1\n"), 4);
        assert_eq!(super::fg_multiplier("DARNER_MENU_FRAMEGEN=2\nDARNER_FRAMEGEN_X=0\n"), 1);
    }

    use super::*;

    #[test]
    fn merge_replaces_keeps_and_adds() {
        let text = "# head\r\nDARNER_MENU_DLSS=quality\r\nDARNER_FPS_LINE=0\r\nDARNER_MENU_DLSS=off\r\n";
        let s: BTreeMap<String, String> =
            [("DARNER_MENU_DLSS".into(), "dlaa".into()), ("DARNER_SHARPEN".into(), "".into())].into_iter().collect();
        assert_eq!(merge(text, &s), "# head\r\nDARNER_MENU_DLSS=dlaa\r\nDARNER_FPS_LINE=0\r\nDARNER_SHARPEN=\r\n");
    }

    #[test]
    fn keys() {
        assert!(valid_key("DARNER_MENU_FPS"));
        assert!(!valid_key("DARNER_"));
        assert!(!valid_key("VICTORY_X"));
        assert!(!valid_key("DARNER_menu"));
    }
}

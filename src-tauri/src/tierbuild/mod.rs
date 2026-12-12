//! MID and HIGH as downloadable builds (2026-11-29).
//!
//! Each tier's build is published as a GitHub release of its own repository
//! (`github.com/furrVIco/furrVI-mid`, `github.com/furrVIco/furrVI-high`): a `.zip` asset holding
//! the ready-to-run build, with `Launch-FurrVI.ps1` at its top level. The launcher downloads the
//! latest release into `<builds folder>\mid` or `\high`, keeps the version it installed in
//! `furrvi-build.json`, and starts the build by running its script with
//! `-GameDir <game folder> -BuildDir <build folder>`, after staging the FurrVI menu and the emote
//! pack it carries (bundled resources `furrvi\...`) into the game folder.
//!
//! A machine that has the original MID/HIGH launcher scripts (the developer's layout) keeps using
//! them: the tier counts as installed ("local") and plays as before.

use crate::config::{AppConfig, Tier};
use crate::launcher::{self, LaunchPlan, PlanInput, PreflightCheck};
use crate::paths::InstallLayout;
use once_cell::sync::OnceCell;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

pub const REPO_MID: &str = "furrVIco/furrVI-mid";
/// The Windows 10 edition takes HIGH's Agility SDK build (Shader Model 6.6 on Windows 10).
pub const REPO_HIGH: &str = if cfg!(feature = "win10") { "furrVIco/furrVI-high-win10" } else { "furrVIco/furrVI-high" };
/// The script every build ships at its top level.
pub const LAUNCH_SCRIPT: &str = "Launch-FurrVI.ps1";
/// What the launcher writes into a build it installed.
const MARKER: &str = "furrvi-build.json";
/// GitHub asks API clients for a User-Agent; a generic one, nothing about the user.
const USER_AGENT: &str = "FurrVI-launcher";

static RESOURCES: OnceCell<PathBuf> = OnceCell::new();

/// HTTPS through Windows' own TLS (ureq's native-tls feature needs the connector set explicitly).
pub(crate) fn agent() -> Result<ureq::Agent, String> {
    let tls = native_tls::TlsConnector::new().map_err(|e| format!("TLS is not available: {e}"))?;
    Ok(ureq::AgentBuilder::new().tls_connector(Arc::new(tls)).user_agent(USER_AGENT).build())
}

/// The app's resource folder (bundled `furrvi\...` menu and emote pack); set once at start-up.
pub fn set_resource_dir(dir: PathBuf) {
    let _ = RESOURCES.set(dir);
}

pub fn tier_name(t: Tier) -> &'static str {
    match t {
        Tier::Mid => "mid",
        Tier::High => "high",
    }
}

pub fn repo(t: Tier) -> &'static str {
    match t {
        Tier::Mid => REPO_MID,
        Tier::High => REPO_HIGH,
    }
}

pub fn repo_url(t: Tier) -> String {
    format!("https://github.com/{}", repo(t))
}

/// `<builds folder>\mid` or `\high`.
fn default_dir(cfg: &AppConfig, t: Tier) -> Option<PathBuf> {
    cfg.paths.builds_dir.as_deref().filter(|s| !s.trim().is_empty()).map(|b| PathBuf::from(b).join(tier_name(t)))
}

/// The folder the user located for the tier (Locate in the card's menu).
fn located(cfg: &AppConfig, t: Tier) -> Option<PathBuf> {
    match t {
        Tier::Mid => cfg.paths.mid_build.as_deref(),
        Tier::High => cfg.paths.high_build.as_deref(),
    }
    .filter(|s| !s.trim().is_empty())
    .map(PathBuf::from)
}

/// Where the MID / HIGH setup recorded its folder: `HKCU\Software\FurrVI\Builds`, value `mid` / `high`.
pub const REG_KEY: &str = r"Software\FurrVI\Builds";

#[cfg(windows)]
fn registered(t: Tier) -> Option<PathBuf> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (k, v) = (wide(REG_KEY), wide(tier_name(t)));
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) };
    if r.is_err() {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..end]))).filter(|p| !p.as_os_str().is_empty())
}

#[cfg(not(windows))]
fn registered(_: Tier) -> Option<PathBuf> {
    None
}

/// Where a download or update of the tier goes: the build it already has (located, or installed by a
/// setup), else `<builds folder>\<tier>`.
pub fn build_dir(cfg: &AppConfig, t: Tier) -> Option<PathBuf> {
    downloaded(cfg, t).or_else(|| located(cfg, t)).or_else(|| default_dir(cfg, t))
}

/// The tier's executable inside a build folder.
fn tier_exe(t: Tier) -> &'static str {
    match t {
        Tier::Mid => r"bin\furrvi-mid.exe",
        Tier::High => r"bin\furrvi-high.exe",
    }
}

/// MID's host is the frozen build: this exact file.
pub const MID_EXE_SHA256: &str = "005F5C3B64DD662CEF0E2788A94E0E39E998A67B389FDBFC091A53AA8FB3B0D7";

/// Checks that `dir` is a complete MID / HIGH build and returns the folder that holds it (a folder that
/// only contains `furrVI-<tier>` counts: that one is taken) and its version, if it records one.
pub fn validate(t: Tier, dir: &Path) -> Result<(PathBuf, Option<String>), String> {
    let mut d = dir.to_path_buf();
    if !d.join(LAUNCH_SCRIPT).is_file() {
        let inner = d.join(format!("furrVI-{}", tier_name(t)));
        if inner.join(LAUNCH_SCRIPT).is_file() {
            d = inner;
        }
    }
    let name = tier_name(t).to_uppercase();
    if !d.join(LAUNCH_SCRIPT).is_file() {
        return Err(format!("{} has no {LAUNCH_SCRIPT}: that isn't a FurrVI {name} build folder.", dir.display()));
    }
    let exe = d.join(tier_exe(t));
    if !exe.is_file() {
        return Err(format!("{} has no {}: is this the {name} build (not the other one)?", d.display(), tier_exe(t)));
    }
    match t {
        Tier::Mid => {
            let hash = crate::launcher::facts::sha256_file(&exe).map_err(|e| format!("Could not read {}: {e}", exe.display()))?;
            if !hash.eq_ignore_ascii_case(MID_EXE_SHA256) {
                return Err(format!("{} isn't the frozen MID build (its checksum differs). Download or install MID again.", exe.display()));
            }
        }
        Tier::High => {
            if !d.join(r"bin\streamline\sl.interposer.dll").is_file() {
                return Err(format!("{} is missing NVIDIA Streamline (bin\\streamline). Download or install HIGH again.", d.display()));
            }
        }
    }
    let version = read_marker(&d).map(|m| m.tag);
    Ok((d, version))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Marker {
    pub repo: String,
    pub tag: String,
    pub asset: String,
    pub installed_at: String,
    /// The files this release put in the folder (relative), so the next update can remove the ones it
    /// no longer ships. Anything else in the folder (logs, a setup's uninstaller) is never touched.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

fn read_marker(dir: &Path) -> Option<Marker> {
    serde_json::from_slice(&std::fs::read(dir.join(MARKER)).ok()?).ok()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub tag: String,
    pub name: String,
    pub published_at: String,
    pub html_url: String,
    pub asset_name: String,
    pub asset_url: String,
    pub size: u64,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum JobStep {
    Checking,
    Downloading,
    Extracting,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobState {
    pub step: JobStep,
    pub message: String,
    pub received: u64,
    pub total: u64,
    pub tag: Option<String>,
}

pub type Job = Arc<Mutex<JobState>>;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TierBuildStatus {
    pub tier: Tier,
    /// "downloaded" (installed by the launcher), "local" (the original MID/HIGH scripts on this
    /// PC) or "none" (needs a download).
    pub source: String,
    pub installed: bool,
    pub dir: Option<String>,
    /// The release tag installed ("local" builds have none).
    pub version: Option<String>,
    pub repo: String,
    pub repo_url: String,
    pub builds_dir: Option<String>,
    /// A download or update in progress (or the last one's result).
    pub job: Option<JobState>,
}

fn local_script(layout: &InstallLayout, t: Tier) -> PathBuf {
    match t {
        Tier::Mid => layout.mid_launcher(),
        Tier::High => layout.high_launcher(),
    }
}

/// The tier's build folder, when it holds its launch script: the one the user located, else
/// `<builds folder>\<tier>`, else the one a MID / HIGH setup recorded.
pub fn downloaded(cfg: &AppConfig, t: Tier) -> Option<PathBuf> {
    [located(cfg, t), default_dir(cfg, t), registered(t)].into_iter().flatten().find(|d| d.join(LAUNCH_SCRIPT).is_file())
}

pub fn status(cfg: &AppConfig, layout: &InstallLayout, t: Tier, job: Option<&Job>) -> TierBuildStatus {
    let job = job.map(|j| j.lock().unwrap().clone());
    let dir = default_dir(cfg, t);
    let (source, installed, shown, version) = if let Some(d) = downloaded(cfg, t) {
        let v = read_marker(&d).map(|m| m.tag);
        ("downloaded", true, Some(d), v)
    } else if local_script(layout, t).is_file() {
        ("local", true, local_script(layout, t).parent().map(Path::to_path_buf), None)
    } else {
        ("none", false, dir.clone(), None)
    };
    TierBuildStatus {
        tier: t,
        source: source.into(),
        installed,
        dir: shown.map(|d| d.display().to_string()),
        version,
        repo: repo(t).into(),
        repo_url: repo_url(t),
        builds_dir: cfg.paths.builds_dir.clone(),
        job,
    }
}

/// The latest release of the tier's repository and its build zip.
pub fn latest_release(t: Tier) -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo(t));
    let resp = agent()?
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(30))
        .call();
    let resp = match resp {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => {
            return Err(format!("No release is published on {} yet (or the repository is private).", repo_url(t)))
        }
        Err(ureq::Error::Status(403, _)) => return Err("GitHub refused the request (rate limit). Try again in a few minutes.".into()),
        Err(e) => return Err(format!("Could not reach GitHub: {e}")),
    };
    let text = resp.into_string().map_err(|e| format!("GitHub sent an unreadable answer: {e}"))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("GitHub sent an unreadable answer: {e}"))?;
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    let assets = v.get("assets").and_then(|a| a.as_array()).cloned().unwrap_or_default();
    // the build zip: not the source archive a release also carries (`…-source.zip`)
    let zips: Vec<&serde_json::Value> = assets
        .iter()
        .filter(|a| {
            a.get("name").and_then(|n| n.as_str()).is_some_and(|n| {
                let n = n.to_lowercase();
                n.ends_with(".zip") && !n.contains("source") && !n.contains("-src")
            })
        })
        .collect();
    let pick = zips
        .iter()
        .find(|a| a.get("name").and_then(|n| n.as_str()).is_some_and(|n| n.to_lowercase().contains(tier_name(t))))
        .or(zips.first())
        .ok_or_else(|| format!("The latest release on {} has no .zip to download.", repo_url(t)))?;
    Ok(Release {
        tag: s("tag_name"),
        name: s("name"),
        published_at: s("published_at"),
        html_url: s("html_url"),
        asset_name: pick.get("name").and_then(|x| x.as_str()).unwrap_or_default().into(),
        asset_url: pick.get("browser_download_url").and_then(|x| x.as_str()).unwrap_or_default().into(),
        size: pick.get("size").and_then(|x| x.as_u64()).unwrap_or(0),
    })
}

fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
}

/// Windows' own tar (bsdtar, reads zip files), not another `tar` first on PATH (Git's GNU tar can't).
pub(crate) fn tar_exe() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join("System32").join("tar.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("tar"))
}

fn game_running() -> bool {
    !crate::processes::list_game_processes().is_empty()
}

/// Downloads the latest release and installs it as the tier's build, in the background.
pub fn start_install(cfg: &AppConfig, t: Tier) -> Result<Job, String> {
    let target = build_dir(cfg, t).ok_or("Choose a builds folder first (Settings → Paths).")?;
    // the download and unpacking happen next to the build (a setup's build may be outside the builds folder)
    let builds = match (target.exists(), cfg.paths.builds_dir.clone().filter(|s| !s.trim().is_empty())) {
        (true, _) | (false, None) => target.parent().map(|p| p.display().to_string()).ok_or("The build folder has no parent folder.")?,
        (false, Some(b)) => b,
    };
    if target.exists() && game_running() {
        return Err("Close the game before updating its build.".into());
    }
    let job: Job = Arc::new(Mutex::new(JobState { step: JobStep::Checking, message: "Looking for the latest release…".into(), received: 0, total: 0, tag: None }));
    let j = job.clone();
    std::thread::spawn(move || {
        let fail = |msg: String| {
            let mut s = j.lock().unwrap();
            s.step = JobStep::Failed;
            s.message = msg;
        };
        if let Err(e) = install(t, Path::new(&builds), &target, &j) {
            fail(e);
        }
    });
    Ok(job)
}

fn install(t: Tier, builds: &Path, target: &Path, j: &Job) -> Result<(), String> {
    let rel = latest_release(t)?;
    {
        let mut s = j.lock().unwrap();
        s.step = JobStep::Downloading;
        s.message = format!("Downloading {} ({})…", rel.asset_name, rel.tag);
        s.total = rel.size;
        s.tag = Some(rel.tag.clone());
    }
    let work = builds.join(".furrvi-downloads");
    std::fs::create_dir_all(&work).map_err(|e| format!("Cannot create {}: {e}", work.display()))?;
    let zip = work.join(format!("{}.zip", tier_name(t)));
    let resp = agent()?
        .get(&rel.asset_url)
        .timeout(std::time::Duration::from_secs(60 * 60))
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;
    if j.lock().unwrap().total == 0 {
        j.lock().unwrap().total = resp.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    }
    let mut reader = resp.into_reader();
    let mut out = std::fs::File::create(&zip).map_err(|e| format!("Cannot write {}: {e}", zip.display()))?;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| format!("Cannot write {}: {e}", zip.display()))?;
        j.lock().unwrap().received += n as u64;
    }
    drop(out);
    let (got, want) = {
        let s = j.lock().unwrap();
        (s.received, s.total)
    };
    if want > 0 && got != want {
        return Err(format!("The download stopped early ({got} of {want} bytes). Try again."));
    }

    {
        let mut s = j.lock().unwrap();
        s.step = JobStep::Extracting;
        s.message = "Unpacking…".into();
    }
    install_zip(t, &zip, builds, target, &rel.tag, &rel.asset_name)?;
    let _ = std::fs::remove_file(&zip);
    let mut s = j.lock().unwrap();
    s.step = JobStep::Done;
    s.message = format!("Installed {}.", rel.tag);
    Ok(())
}

/// Unpacks a build zip and installs it. A first install moves the unpacked folder into place; an update
/// copies the release's files over the build in place (merge), so anything else in the folder stays, and
/// player data (saves, the game's settings, the launcher's settings) is never in it.
fn install_zip(t: Tier, zip: &Path, builds: &Path, target: &Path, tag: &str, asset_name: &str) -> Result<(), String> {
    let staging = builds.join(format!(".{}.new", tier_name(t)));
    if staging.exists() {
        std::fs::remove_dir_all(&staging).map_err(|e| format!("Cannot clear {}: {e}", staging.display()))?;
    }
    std::fs::create_dir_all(&staging).map_err(|e| format!("Cannot create {}: {e}", staging.display()))?;
    // Windows' own tar (bsdtar) reads zip files.
    let mut tar = Command::new(tar_exe());
    tar.arg("-xf").arg(zip).arg("-C").arg(&staging).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    no_window(&mut tar);
    let out = tar.output().map_err(|e| format!("Could not start tar to unpack: {e}"))?;
    if !out.status.success() {
        return Err(format!("Unpacking failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    // a zip of one top folder: that folder is the build
    let mut root = staging.clone();
    if !root.join(LAUNCH_SCRIPT).is_file() {
        let entries: Vec<PathBuf> = std::fs::read_dir(&staging).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
        if entries.len() == 1 && entries[0].is_dir() && entries[0].join(LAUNCH_SCRIPT).is_file() {
            root = entries[0].clone();
        }
    }
    if !root.join(LAUNCH_SCRIPT).is_file() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("{asset_name} holds no {LAUNCH_SCRIPT} at its top level, so FurrVI can't start it."));
    }
    let files = files_under(&root).map_err(|e| format!("Cannot list the new build: {e}"))?;
    let marker = Marker {
        repo: repo(t).into(),
        tag: tag.into(),
        asset: asset_name.into(),
        installed_at: chrono::Local::now().to_rfc3339(),
        files: files.iter().map(|f| f.display().to_string()).collect(),
    };
    let marker_bytes = serde_json::to_vec_pretty(&marker).unwrap_or_default();

    if game_running() && target.exists() {
        return Err("Close the game before updating its build.".into());
    }
    if !target.exists() {
        // a first install: the unpacked folder becomes the build
        std::fs::write(root.join(MARKER), &marker_bytes).map_err(|e| e.to_string())?;
        if let Some(p) = target.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        std::fs::rename(&root, target).map_err(|e| format!("Cannot put the new build in place: {e}"))?;
        let _ = std::fs::remove_dir_all(&staging);
        return Ok(());
    }
    let previous = read_marker(target);
    merge_into(&root, target, &files, &builds.join(format!(".{}.old", tier_name(t))))?;
    // files the previous release shipped and this one no longer does
    if let Some(prev) = previous {
        let now: std::collections::HashSet<&str> = marker.files.iter().map(String::as_str).collect();
        for f in prev.files.iter().filter(|f| !now.contains(f.as_str())) {
            let rel = Path::new(f);
            if rel.is_relative() && !rel.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                let _ = std::fs::remove_file(target.join(rel));
                remove_empty_parents(target, rel);
            }
        }
    }
    std::fs::write(target.join(MARKER), &marker_bytes).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

/// Every file under `root`, relative to it (the marker left out).
fn files_under(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        for e in std::fs::read_dir(root.join(&rel))? {
            let e = e?;
            let r = rel.join(e.file_name());
            if e.file_type()?.is_dir() {
                stack.push(r);
            } else if r.as_os_str() != MARKER {
                out.push(r);
            }
        }
    }
    out.sort();
    Ok(out)
}

fn remove_empty_parents(base: &Path, rel: &Path) {
    let mut p = rel.parent();
    while let Some(d) = p.filter(|d| !d.as_os_str().is_empty()) {
        if std::fs::remove_dir(base.join(d)).is_err() {
            break;
        }
        p = d.parent();
    }
}

/// Copies the new release's files over the build in place. Only those files change: whatever else the
/// folder holds stays. Each file it replaces is saved in `backup` first, so a failure puts every file
/// back as it was.
fn merge_into(src: &Path, target: &Path, files: &[PathBuf], backup: &Path) -> Result<(), String> {
    if backup.exists() {
        let _ = std::fs::remove_dir_all(backup);
    }
    let mut done: Vec<(PathBuf, bool)> = Vec::new(); // (file, it existed before)
    let restore = |done: &[(PathBuf, bool)]| {
        for (rel, existed) in done.iter().rev() {
            if *existed {
                let _ = std::fs::copy(backup.join(rel), target.join(rel));
            } else {
                let _ = std::fs::remove_file(target.join(rel));
            }
        }
    };
    for rel in files {
        let (from, to) = (src.join(rel), target.join(rel));
        let existed = to.is_file();
        let step = (|| -> std::io::Result<()> {
            if existed {
                let b = backup.join(rel);
                if let Some(p) = b.parent() {
                    std::fs::create_dir_all(p)?;
                }
                std::fs::copy(&to, &b)?;
            }
            if let Some(p) = to.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::copy(&from, &to).map(drop)
        })();
        if let Err(e) = step {
            restore(&done);
            if existed {
                let _ = std::fs::copy(backup.join(rel), &to);
            }
            let _ = std::fs::remove_dir_all(backup);
            return Err(format!("Cannot update {} (is it open?): {e}. The build was left as it was.", to.display()));
        }
        done.push((rel.clone(), existed));
    }
    let _ = std::fs::remove_dir_all(backup);
    Ok(())
}

/// Deletes a build the launcher downloaded (never the original scripts' folders).
pub fn delete(cfg: &AppConfig, t: Tier) -> Result<(), String> {
    let dir = downloaded(cfg, t).ok_or("There is no downloaded build to delete.")?;
    if game_running() {
        return Err("Close the game before deleting its build.".into());
    }
    std::fs::remove_dir_all(&dir).map_err(|e| format!("Could not delete {}: {e}", dir.display()))
}

/// The FurrVI menu shows its Multiplayer section only where the game has the multiplayer plugin
/// (`shvi\plugins\furrvi_mp.asi`): `mods\viper-trainer\mp_available.txt` says so, and goes where it does not.
pub fn mark_multiplayer(game_dir: &Path) {
    let mark = game_dir.join(r"mods\viper-trainer\mp_available.txt");
    if game_dir.join(r"shvi\plugins\furrvi_mp.asi").is_file() {
        if let Some(d) = mark.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&mark, b"multiplayer");
    } else {
        let _ = std::fs::remove_file(&mark);
    }
}

/// What the launcher carries for multiplayer (`furrvi\mp`: the game plugin, the relay server, ScriptHookVI's native
/// names for the game build), when it does.
pub fn bundled_mp() -> Option<PathBuf> {
    bundled().map(|r| r.join("mp")).filter(|d| d.join("furrvi_mp.asi").is_file())
}

/// Says the launcher put multiplayer into this game (so it keeps it up to date there). A game whose plugin came
/// another way (the multiplayer project's own build on its PC) has no such file and is left alone.
pub const MP_INSTALLED: &str = r"mods\viper-trainer\mp_installed.txt";
const MP_NATIVES: &str = "1794606036.json";

fn same_bytes(a: &Path, b: &Path) -> bool {
    matches!((std::fs::read(a), std::fs::read(b)), (Ok(x), Ok(y)) if x == y)
}

/// Puts the multiplayer plugin the launcher carries into the game (and the native-name table it needs, where the
/// game has none or a shorter one), marks it as the launcher's, and lets the menu show its Multiplayer section.
/// A plugin that is already the same is not written again, so this works while the game runs with it.
pub fn install_multiplayer(game_dir: &Path) -> Result<(), String> {
    let res = bundled_mp().ok_or("This launcher build doesn't carry multiplayer.")?;
    install_multiplayer_from(&res, game_dir)
}

fn install_multiplayer_from(res: &Path, game_dir: &Path) -> Result<(), String> {
    let put = |src: &Path, dst: &Path, what: &str| -> Result<(), String> {
        if let Some(d) = dst.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        std::fs::copy(src, dst).map(|_| ()).map_err(|e| format!("{what} could not be put into the game (close the game first): {e}"))
    };
    let (src, dst) = (res.join("furrvi_mp.asi"), game_dir.join(r"shvi\plugins\furrvi_mp.asi"));
    if !same_bytes(&src, &dst) {
        put(&src, &dst, "The multiplayer plugin")?;
    }
    let (src, dst) = (res.join(MP_NATIVES), game_dir.join(r"shvi\natives").join(MP_NATIVES));
    let len = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    if src.is_file() && len(&dst) < len(&src) {
        put(&src, &dst, "ScriptHookVI's native names")?;
    }
    let mark = game_dir.join(MP_INSTALLED);
    if let Some(d) = mark.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(&mark, b"launcher").map_err(|e| format!("{}: {e}", mark.display()))?;
    mark_multiplayer(game_dir);
    Ok(())
}

/// Takes the launcher's multiplayer plugin out of the game again (only one the launcher put there).
pub fn remove_multiplayer(game_dir: &Path) -> Result<(), String> {
    let mark = game_dir.join(MP_INSTALLED);
    if !mark.is_file() {
        return Ok(());
    }
    let plugin = game_dir.join(r"shvi\plugins\furrvi_mp.asi");
    if plugin.is_file() {
        std::fs::remove_file(&plugin).map_err(|e| format!("The multiplayer plugin could not be removed (close the game first): {e}"))?;
    }
    let _ = std::fs::remove_file(&mark);
    mark_multiplayer(game_dir);
    Ok(())
}

/// Copies the bundled FurrVI menu into the game folder and takes emotes an older launcher put into its anim.rpf in as
/// the Marketplace's emote item (a launch of a downloaded build; the original MID/HIGH scripts stage it themselves).
pub fn stage_furrvi(game_dir: &Path, trainer: bool) -> Vec<String> {
    let mut notes = Vec::new();
    let Some(res) = RESOURCES.get().map(|r| r.join("furrvi")) else {
        notes.push("FurrVI files are not bundled with this launcher build.".into());
        return notes;
    };
    if trainer {
        for rel in [r"mods\viper_trainer.dll", r"shvi\shvi_core.dll", r"shvi\plugins\trainer.asi", r"shvi\plugins\furrvi_cam.asi"] {
            let (src, dst) = (res.join(rel), game_dir.join(rel));
            if let Some(p) = dst.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            match std::fs::copy(&src, &dst) {
                Ok(_) => {}
                Err(e) => notes.push(format!("{rel} not staged: {e}")),
            }
        }
        // ScriptHook's trainer.asi draws its own "VI TRAINER" menu on F4 unless shvi\trainer.menu.off exists;
        // FurrVI only uses it for commands, so F4 must open the FurrVI menu alone. Not shvi\overlay.off (what
        // launchers before 1.0.24 wrote): that turns ScriptHook's whole overlay off, and under MAX (Darner) the
        // FurrVI menu draws through it, so it never showed. Any overlay.off is taken out (one a tool wrote with text
        // in it hid the menu on a player's PC).
        let off = game_dir.join(r"shvi\trainer.menu.off");
        if !off.is_file() {
            if let Err(e) = std::fs::write(&off, b"") {
                notes.push(format!(r"shvi\trainer.menu.off not written (ScriptHook's own menu stays on F4): {e}"));
            }
        }
        // multiplayer the launcher put into this game: kept the same as the one this launcher carries
        if game_dir.join(MP_INSTALLED).is_file() && bundled_mp().is_some() {
            if let Err(e) = install_multiplayer(game_dir) {
                notes.push(e);
            }
        }
        mark_multiplayer(game_dir);
        let old = game_dir.join(r"shvi\overlay.off");
        if old.exists() {
            if let Err(e) = std::fs::remove_file(&old) {
                notes.push(format!(r"shvi\overlay.off not removed (the FurrVI menu cannot draw under MAX): {e}"));
            }
        }
    }
    // The emotes are a Marketplace item since 1.0.57 (the Fortnite Emotes Pack): a game that has them from an older
    // launcher keeps them, taken in as installed; nothing is put into a game that doesn't.
    if let Err(e) = crate::market::adopt_emotes(game_dir, &res.join("emotes")) {
        notes.push(format!("emotes not taken in as a Marketplace item: {e}"));
    }
    crate::market::refresh_extras(game_dir);
    notes
}

/// The FurrVI files this launcher carries (menu, ScriptHook, emotes), when it is an installed build.
pub fn bundled() -> Option<PathBuf> {
    RESOURCES.get().map(|r| r.join("furrvi")).filter(|d| d.is_dir())
}

/// The Viper patcher of an installed MID / HIGH build (its `viper\viper.exe`).
pub fn build_viper(cfg: &AppConfig) -> Option<(PathBuf, PathBuf)> {
    [cfg.selected_tier, Tier::Mid, Tier::High]
        .into_iter()
        .filter_map(|t| downloaded(cfg, t))
        .map(|d| d.join(r"viper\viper.exe"))
        .find(|p| p.is_file())
        // no MID / HIGH downloaded (a MAX-only player): the patcher the launcher carries
        .or_else(|| bundled().map(|r| r.join(r"viper\viper.exe")).filter(|p| p.is_file()))
        .map(|p| (p.clone(), p.parent().and_then(Path::parent).map(Path::to_path_buf).unwrap_or_default()))
}

/// The launch of a downloaded build: its own script with the game folder and its folder.
/// `-Name` (a parameter), not a value such as -0.5.
fn is_param_name(v: &str) -> bool {
    v.len() > 1 && v.starts_with('-') && v[1..].chars().all(|c| c.is_ascii_alphabetic())
}

pub fn plan(t: Tier, input: &PlanInput, dir: &Path) -> LaunchPlan {
    let script = dir.join(LAUNCH_SCRIPT);
    let game = input.layout.package_dir.clone();
    let checks = vec![
        PreflightCheck { id: "build-script".into(), label: format!("{} build script", tier_name(t).to_uppercase()), ok: script.is_file(), blocking: true, detail: script.display().to_string() },
        PreflightCheck {
            id: "game-folder".into(),
            label: "Game folder (game_scarlett_master.exe)".into(),
            ok: game.join("game_scarlett_master.exe").is_file(),
            blocking: true,
            detail: game.display().to_string(),
        },
        PreflightCheck { id: "not-running".into(), label: "No game running".into(), ok: input.running.is_empty(), blocking: true, detail: String::new() },
        PreflightCheck { id: "launcher-idle".into(), label: "No launch in progress".into(), ok: !input.launcher_busy, blocking: true, detail: String::new() },
    ];
    let blockers: Vec<String> = checks.iter().filter(|c| c.blocking && !c.ok).map(|c| format!("{}: {}", c.label, if c.detail.is_empty() { "no".into() } else { c.detail.clone() })).collect();
    let program = launcher::powershell_exe();
    let mut args = launcher::base_args(&script);
    args.extend(["-GameDir".to_string(), game.display().to_string(), "-BuildDir".to_string(), dir.display().to_string()]);
    // The Graphics page's choices (console, resolution, DLSS / FSR, frame generation, ray tracing, mouse look, FPS
    // counter, mod menu, texture memory...): the same mapping as the developer's scripts, each passed only when this
    // build's script declares that parameter. Without them every start used the script's defaults (Series S...).
    let sub = match t {
        Tier::Mid => launcher::mid::plan_with(input, &script),
        Tier::High => launcher::high::plan_with(input, &script),
    };
    let base = launcher::base_args(&script).len();
    let mut i = base;
    while i < sub.args.len() {
        let a = &sub.args[i];
        // a value follows unless the next item is another -Name (switches such as -MouseLook)
        let has_value = sub.args.get(i + 1).is_some_and(|v| !is_param_name(v));
        if !matches!(a.as_str(), "-GameDir" | "-BuildDir" | "-DryRun" | "-SettingsFile") {
            args.push(a.clone());
            if has_value {
                args.push(sub.args[i + 1].clone());
            }
        }
        i += if has_value { 2 } else { 1 };
    }
    let settings = sub.settings;
    LaunchPlan {
        tier: t,
        script: script.display().to_string(),
        launcher_command: launcher::display_command(&program, &args),
        program,
        args,
        env: vec![],
        cwd: dir.display().to_string(),
        game_command: None,
        settings,
        ready: blockers.is_empty(),
        blockers,
        checks,
        run_prefix: None,
        runs_dir: dir.join("runs").display().to_string(),
        host_exe: Some(dir.join("bin").join(format!("furrvi-{}.exe", tier_name(t))).display().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiplayer_goes_into_the_game_from_the_launcher_and_out_again() {
        let tmp = tempfile::tempdir().unwrap();
        let (res, game) = (tmp.path().join("mp"), tmp.path().join("game"));
        std::fs::create_dir_all(&res).unwrap();
        std::fs::create_dir_all(game.join(r"shvi\natives")).unwrap();
        std::fs::write(res.join("furrvi_mp.asi"), b"plugin v2").unwrap();
        std::fs::write(res.join(MP_NATIVES), b"the whole table").unwrap();
        // an older plugin (a test kit's) and a shorter native table are replaced
        std::fs::create_dir_all(game.join(r"shvi\plugins")).unwrap();
        std::fs::write(game.join(r"shvi\plugins\furrvi_mp.asi"), b"plugin v1").unwrap();
        std::fs::write(game.join(r"shvi\natives").join(MP_NATIVES), b"short").unwrap();
        install_multiplayer_from(&res, &game).unwrap();
        assert_eq!(std::fs::read(game.join(r"shvi\plugins\furrvi_mp.asi")).unwrap(), b"plugin v2");
        assert_eq!(std::fs::read(game.join(r"shvi\natives").join(MP_NATIVES)).unwrap(), b"the whole table");
        assert!(game.join(MP_INSTALLED).is_file(), "marked as the launcher's");
        assert!(game.join(r"mods\viper-trainer\mp_available.txt").is_file(), "the menu shows Multiplayer");
        // a longer table that is already there stays
        std::fs::write(game.join(r"shvi\natives").join(MP_NATIVES), b"a longer table from elsewhere").unwrap();
        install_multiplayer_from(&res, &game).unwrap();
        assert_eq!(std::fs::read(game.join(r"shvi\natives").join(MP_NATIVES)).unwrap(), b"a longer table from elsewhere");
        remove_multiplayer(&game).unwrap();
        assert!(!game.join(r"shvi\plugins\furrvi_mp.asi").exists());
        assert!(!game.join(MP_INSTALLED).exists());
        assert!(!game.join(r"mods\viper-trainer\mp_available.txt").exists(), "and hides it again");
        // a plugin the launcher did not put there (the multiplayer project's own) is never removed
        std::fs::write(game.join(r"shvi\plugins\furrvi_mp.asi"), b"dev build").unwrap();
        remove_multiplayer(&game).unwrap();
        assert!(game.join(r"shvi\plugins\furrvi_mp.asi").is_file());
    }
    use std::os::windows::fs::OpenOptionsExt;

    /// A downloaded build gets the Graphics page's choices as its script's parameters (the released 1.0.3 scripts).
    #[test]
    fn downloaded_builds_get_the_graphics_settings() {
        use crate::config::{ConsoleProfile, Resolution, Upscaler};
        let t = tempfile::tempdir().unwrap();
        let layout = crate::paths::InstallLayout::from_root(t.path());
        let mut cfg = AppConfig::default();
        cfg.graphics.high.console = ConsoleProfile::SeriesX;
        cfg.graphics.high.resolution = Resolution::R1440;
        cfg.graphics.high.upscaler = Upscaler::DlssBalanced;
        cfg.graphics.high.frame_generation = true;
        cfg.graphics.high.mouse_look = true;
        cfg.graphics.mid.console = ConsoleProfile::SeriesX;
        cfg.graphics.mid.fsr_quality = 3;
        cfg.trainer.enabled = false;
        let input = PlanInput { layout: &layout, cfg: &cfg, hw: None, running: &[], launcher_busy: false };
        let after = |a: &[String], f: &str| a.iter().position(|x| x == f).and_then(|i| a.get(i + 1)).cloned();
        for (tier, fixture) in [(Tier::High, "release-high-Launch-FurrVI.ps1"), (Tier::Mid, "release-mid-Launch-FurrVI.ps1")] {
            let dir = t.path().join(tier_name(tier));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(fixture), dir.join(LAUNCH_SCRIPT)).unwrap();
            let p = plan(tier, &input, &dir);
            let a = &p.args;
            assert_eq!(after(a, "-Console").as_deref(), Some("series-x"), "{tier:?}: {a:?}");
            assert_eq!(after(a, "-Trainer").as_deref(), Some("Off"), "{tier:?}");
            assert_eq!(a.iter().filter(|x| *x == "-GameDir").count(), 1);
            assert!(!p.settings.is_empty());
            if tier == Tier::High {
                assert_eq!(after(a, "-DisplayMode").as_deref(), Some("2560x1440"));
                assert_eq!(after(a, "-Dlss").as_deref(), Some("balanced"));
                assert_eq!(after(a, "-FrameGen").as_deref(), Some("On"));
                let i = a.iter().position(|x| x == "-MouseLook").expect("mouse look switch");
                assert!(a[i + 1].starts_with('-'), "a switch takes no value: {a:?}");
            } else {
                assert_eq!(after(a, "-FsrQuality").as_deref(), Some("3"));
            }
        }
    }

    /// The released builds' scripts accept every value the launcher passes (their ValidateSet / ValidateRange):
    /// -DryRun with this PC's hardware and the user's saved settings. `cargo test --lib live_release_scripts -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_release_scripts_take_the_arguments() {
        let gta = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(r"Downloads\GTA");
        let layout = crate::paths::InstallLayout::from_root(&gta);
        let hw = crate::hardware::detect();
        let cfg = crate::config::ConfigStore::new(&PathBuf::from(std::env::var_os("APPDATA").unwrap()).join("com.furrvi.launcher")).load().0;
        let input = PlanInput { layout: &layout, cfg: &cfg, hw: Some(&hw), running: &[], launcher_busy: false };
        for tier in [Tier::Mid, Tier::High] {
            let dir = gta.join(format!(r"FurrVI\release\out\furrVI-{}", tier_name(tier)));
            if !dir.join(LAUNCH_SCRIPT).is_file() {
                continue;
            }
            let p = plan(tier, &input, &dir);
            let mut args = p.args.clone();
            args.push("-DryRun".into());
            let out = std::process::Command::new(&p.program).args(&args).output().unwrap();
            let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            eprintln!("{tier:?}: {}\n{text}", launcher::display_command(&p.program, &args));
            assert!(out.status.success() && text.contains("Dry run"), "{tier:?} refused its arguments");
        }
    }

    #[test]
    fn build_dirs_follow_the_builds_folder() {
        let mut cfg = AppConfig::default();
        assert!(build_dir(&cfg, Tier::Mid).is_none());
        cfg.paths.builds_dir = Some(r"D:\FurrVI-builds".into());
        assert_eq!(build_dir(&cfg, Tier::High).unwrap(), PathBuf::from(r"D:\FurrVI-builds\high"));
        assert_eq!(repo_url(Tier::Mid), "https://github.com/furrVIco/furrVI-mid");
    }

    #[test]
    fn a_folder_with_the_script_counts_as_downloaded() {
        let tmp = tempfile::tempdir().unwrap();
        let mut cfg = AppConfig::default();
        cfg.paths.builds_dir = Some(tmp.path().display().to_string());
        assert!(downloaded(&cfg, Tier::Mid).is_none());
        std::fs::create_dir_all(tmp.path().join("mid")).unwrap();
        std::fs::write(tmp.path().join("mid").join(LAUNCH_SCRIPT), "param()").unwrap();
        assert!(downloaded(&cfg, Tier::Mid).is_some());
        delete(&cfg, Tier::Mid).unwrap();
        assert!(!tmp.path().join("mid").exists());
    }

    #[test]
    fn a_release_zip_is_unpacked_and_swapped_in() {
        let tmp = tempfile::tempdir().unwrap();
        let builds = tmp.path();
        // a zip of one top folder holding the script, as GitHub release zips often are
        let src = builds.join("src").join("FurrVI-HIGH");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join(LAUNCH_SCRIPT), "param($GameDir, $BuildDir)").unwrap();
        std::fs::write(src.join("payload.txt"), "v2").unwrap();
        let zip = builds.join("high.zip");
        let ok = Command::new(tar_exe()).arg("-a").arg("-cf").arg(&zip).arg("-C").arg(builds.join("src")).arg("FurrVI-HIGH").status().unwrap();
        assert!(ok.success());
        // an older build already in place
        let target = builds.join("high");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("payload.txt"), "v1").unwrap();
        install_zip(Tier::High, &zip, builds, &target, "v2.0", "high.zip").unwrap();
        assert_eq!(std::fs::read_to_string(target.join("payload.txt")).unwrap(), "v2");
        assert!(target.join(LAUNCH_SCRIPT).is_file());
        assert_eq!(read_marker(&target).unwrap().tag, "v2.0");
        assert!(!builds.join(".high.old").exists() && !builds.join(".high.new").exists());
        // a zip without the script is refused and the build stays
        let bad = builds.join("bad");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(bad.join("x.txt"), "x").unwrap();
        let badzip = builds.join("bad.zip");
        assert!(Command::new(tar_exe()).arg("-a").arg("-cf").arg(&badzip).arg("-C").arg(&bad).arg("x.txt").status().unwrap().success());
        assert!(install_zip(Tier::High, &badzip, builds, &target, "v3", "bad.zip").is_err());
        assert_eq!(std::fs::read_to_string(target.join("payload.txt")).unwrap(), "v2");
    }

    #[test]
    fn an_update_merges_over_the_build_in_place() {
        let tmp = tempfile::tempdir().unwrap();
        let builds = tmp.path();
        let zip_of = |name: &str, files: &[(&str, &str)]| {
            let src = builds.join(format!("src-{name}"));
            for (f, text) in files {
                let p = src.join(f);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, text).unwrap();
            }
            let zip = builds.join(format!("{name}.zip"));
            assert!(Command::new(tar_exe()).arg("-a").arg("-cf").arg(&zip).arg("-C").arg(&src).arg(".").status().unwrap().success());
            zip
        };
        let target = builds.join("mid");
        let v1 = zip_of("v1", &[(LAUNCH_SCRIPT, "param()"), (r"bin\old.dll", "1"), (r"extras\a.ps1", "1")]);
        install_zip(Tier::Mid, &v1, builds, &target, "v1", "v1.zip").unwrap();
        // things that are not the release's: a setup's uninstaller, logs
        std::fs::write(target.join("uninstall.exe"), "u").unwrap();
        std::fs::create_dir_all(target.join("runs")).unwrap();
        std::fs::write(target.join(r"runs\log.txt"), "l").unwrap();
        let v2 = zip_of("v2", &[(LAUNCH_SCRIPT, "param($SettingsFile)"), (r"extras\a.ps1", "2"), (r"extras\FurrVI-Settings.ps1", "s")]);
        install_zip(Tier::Mid, &v2, builds, &target, "v2", "v2.zip").unwrap();
        assert_eq!(std::fs::read_to_string(target.join(r"extras\a.ps1")).unwrap(), "2");
        assert!(target.join(r"extras\FurrVI-Settings.ps1").is_file());
        assert!(!target.join(r"bin\old.dll").exists() && !target.join("bin").exists(), "a file v2 no longer ships goes");
        assert!(target.join("uninstall.exe").is_file() && target.join(r"runs\log.txt").is_file(), "other files stay");
        assert_eq!(read_marker(&target).unwrap().tag, "v2");
        assert!(!builds.join(".mid.old").exists());

        // a file that can't be written: everything goes back as it was
        let v3 = zip_of("v3", &[(LAUNCH_SCRIPT, "v3"), (r"extras\a.ps1", "3")]);
        let locked = std::fs::OpenOptions::new().read(true).share_mode(0).open(target.join(r"extras\a.ps1"));
        if let Ok(_lock) = locked {
            assert!(install_zip(Tier::Mid, &v3, builds, &target, "v3", "v3.zip").is_err());
            assert_eq!(std::fs::read_to_string(target.join(LAUNCH_SCRIPT)).unwrap(), "param($SettingsFile)");
            assert_eq!(read_marker(&target).unwrap().tag, "v2");
        }
    }

    /// Downloads the real MID release from GitHub into a temporary builds folder
    /// (`cargo test -- --ignored live_`; needs the network).
    #[test]
    #[ignore]
    fn live_download_of_the_mid_release() {
        let rel = latest_release(Tier::Mid).unwrap();
        assert!(!rel.asset_name.contains("source"), "picked {}", rel.asset_name);
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("mid");
        let job: Job = Arc::new(Mutex::new(JobState { step: JobStep::Checking, message: String::new(), received: 0, total: 0, tag: None }));
        install(Tier::Mid, tmp.path(), &target, &job).unwrap();
        let s = job.lock().unwrap().clone();
        assert_eq!(s.step, JobStep::Done, "{}", s.message);
        assert!(target.join(LAUNCH_SCRIPT).is_file());
        assert!(target.join("bin").join("furrvi-mid.exe").is_file());
        assert_eq!(read_marker(&target).unwrap().tag, rel.tag);
        assert_eq!(s.received, s.total);
    }

    #[test]
    fn validate_checks_the_build_and_steps_into_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        // HIGH unzipped by hand: the picked folder holds furrVI-high
        let b = tmp.path().join("furrVI-high");
        std::fs::create_dir_all(b.join("bin").join("streamline")).unwrap();
        std::fs::write(b.join(LAUNCH_SCRIPT), "param()").unwrap();
        assert!(validate(Tier::High, tmp.path()).unwrap_err().contains("furrvi-high.exe"));
        std::fs::write(b.join("bin").join("furrvi-high.exe"), "x").unwrap();
        assert!(validate(Tier::High, tmp.path()).unwrap_err().contains("Streamline"));
        std::fs::write(b.join("bin").join("streamline").join("sl.interposer.dll"), "x").unwrap();
        let (dir, version) = validate(Tier::High, tmp.path()).unwrap();
        assert_eq!(dir, b);
        assert_eq!(version, None);
        // the wrong tier, an empty folder, and a MID exe that isn't the frozen build
        assert!(validate(Tier::Mid, tmp.path()).is_err());
        assert!(validate(Tier::High, &tmp.path().join("nope")).unwrap_err().contains(LAUNCH_SCRIPT));
        let m = tmp.path().join("mid");
        std::fs::create_dir_all(m.join("bin")).unwrap();
        std::fs::write(m.join(LAUNCH_SCRIPT), "param()").unwrap();
        std::fs::write(m.join("bin").join("furrvi-mid.exe"), "not the frozen build").unwrap();
        assert!(validate(Tier::Mid, &m).unwrap_err().contains("checksum"));
    }

    #[test]
    fn a_located_folder_comes_first() {
        let tmp = tempfile::tempdir().unwrap();
        let mut cfg = AppConfig::default();
        cfg.paths.builds_dir = Some(tmp.path().join("builds").display().to_string());
        let elsewhere = tmp.path().join("Games").join("FurrVI MID");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(elsewhere.join(LAUNCH_SCRIPT), "param()").unwrap();
        cfg.paths.mid_build = Some(elsewhere.display().to_string());
        assert_eq!(downloaded(&cfg, Tier::Mid).unwrap(), elsewhere);
        assert_eq!(build_dir(&cfg, Tier::Mid).unwrap(), elsewhere);
    }

    /// After running the MID and HIGH setups: the launcher finds both through the registry, and both pass
    /// validation (`cargo test -- --ignored live_`).
    #[test]
    #[ignore]
    fn live_installed_setups_are_found_and_valid() {
        let cfg = AppConfig::default();
        for t in [Tier::Mid, Tier::High] {
            let dir = downloaded(&cfg, t).unwrap_or_else(|| panic!("{} not found through the registry", tier_name(t)));
            let (d, version) = validate(t, &dir).unwrap();
            assert_eq!(d, dir);
            assert!(version.as_deref().is_some_and(|v| v.starts_with("v1.")), "{version:?}");
        }
    }
}

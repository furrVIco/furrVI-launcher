//! Custom builds: a VIctory fork cloned from GitHub, built with cargo, and launched with the MID
//! recipe through `resources/Launch-Custom.ps1` (trainer staging, SHVI core, seeded save, settings).

pub mod settings;
pub mod msvc;
pub mod toolchain;

use crate::config::{AppConfig, CustomBuild};
use crate::launcher::facts;
use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

pub const LAUNCH_SCRIPT: &str = include_str!("../../resources/Launch-Custom.ps1");
/// ScriptHookVI's host loader (scripthook-vi `hosts/victory/load_host_dlls.patch`): no published
/// fork carries it, so FurrVI adds it to every clone before building.
pub const LOADER_FN: &str = include_str!("../../resources/load_host_dlls.rs");
const LOADER_ANCHOR: &str = "Arc::new(image).spawn_main(";
/// Written into a source tree downloaded as a zip (no git on this PC), so a rebuild reuses it.
pub const SOURCE_MARKER: &str = ".furrvi-source";

/// The folder already holds the source: a git checkout or FurrVI's zip download.
pub fn has_source(dir: &Path) -> bool {
    dir.join(".git").is_dir() || dir.join(SOURCE_MARKER).is_file()
}

/// Adds the VICTORY_LOAD_DLLS host-DLL loader to `apps/victory/src/run.rs`: a call right before the
/// title's main thread starts, and the function at the end of the file. Idempotent.
pub fn apply_trainer_loader(repo: &Path) -> Result<&'static str, String> {
    let file = host_app(repo).map(|a| a.dir.join(r"src\run.rs")).unwrap_or_else(|| repo.join(r"apps\victory\src\run.rs"));
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    // The loader's kernel32 GetProcAddress takes the return type the fork's own declaration has: two differing
    // ones warn (`clashing_extern_declarations`). The loader works with either.
    const MUT: &str = "fn GetProcAddress(module: *mut core::ffi::c_void, name: *const u8) -> *mut core::ffi::c_void;";
    const CONST: &str = "fn GetProcAddress(module: *mut core::ffi::c_void, name: *const u8) -> *const core::ffi::c_void;";
    let src_dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
    let fork_const = std::fs::read_dir(&src_dir).into_iter().flatten().flatten().filter(|e| e.path() != file && e.path().extension().is_some_and(|x| x == "rs")).any(|e| {
        std::fs::read_to_string(e.path()).is_ok_and(|t| t.lines().any(|l| l.contains("fn GetProcAddress(") && l.contains("-> *const")))
    });
    let (from, to) = if fork_const { (MUT, CONST) } else { (CONST, MUT) };
    if text.contains("VICTORY_LOAD_DLLS") || text.contains("fn load_host_dlls") {
        // an earlier FurrVI patch: only its own declaration (inside load_host_dlls) is brought in line
        if let Some(at) = text.find("fn load_host_dlls") {
            if text[at..].contains(from) {
                let fixed = format!("{}{}", &text[..at], text[at..].replacen(from, to, 1));
                std::fs::write(&file, fixed).map_err(|e| e.to_string())?;
                return Ok("already present (GetProcAddress declaration matched to the fork's)");
            }
        }
        return Ok("already present");
    }
    let loader = LOADER_FN.replace(MUT, to);
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = String::with_capacity(text.len() + LOADER_FN.len() + 256);
    let mut inserted = false;
    for line in text.split_inclusive('\n') {
        if !inserted && line.contains(LOADER_ANCHOR) {
            let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
            out.push_str(&format!("{indent}// FurrVI: host DLLs in VICTORY_LOAD_DLLS (ScriptHookVI) see the mapped title first.{nl}"));
            out.push_str(&format!("{indent}load_host_dlls(image.base(), image.info().size_of_image as u64, exe);{nl}"));
            inserted = true;
        }
        out.push_str(line);
    }
    if !inserted {
        return Err(format!("{} has no `{LOADER_ANCHOR}` line to hook; the trainer cannot load in this fork.", file.display()));
    }
    keep_original(&file, &text);
    if !out.ends_with('\n') {
        out.push_str(nl);
    }
    out.push_str(nl);
    out.push_str(&loader.replace("\r\n", "\n").replace('\n', nl));
    std::fs::write(&file, out).map_err(|e| e.to_string())?;
    Ok("added")
}

/// `https://github.com/<owner>/<repo>` with an optional `.git` / trailing slash.
/// FurrVI's window fix (`resources/window_fix.rs`): the mouse is the game's only after a click in its picture (Alt
/// or another window in front lets it go, so the window can be resized), and the Window "Fullscreen" screen mode.
pub const WINDOW_FIX_FN: &str = include_str!("../../resources/window_fix.rs");
const WINDOW_FIX_FILE: &str = r"crates\victory-hle\src\modules\lifecycle.rs";
/// (anchor, replacement) pairs in the forks' `lifecycle.rs` (VIctory's window procedure and mouse code).
const WINDOW_FIX_EDITS: &[(&str, &str)] = &[
    ("fn keep_cursor(hwnd: HWND, active: bool) {", "fn keep_cursor(hwnd: HWND, active: bool) {\n    let active = active && !furrvi_mouse_free();"),
    ("wm::WM_INPUT => raw_mouse(lparam),", "wm::WM_INPUT if !furrvi_mouse_free() => raw_mouse(lparam),"),
    ("&& crate::modules::gameinput::controls().mouse => {", "&& crate::modules::gameinput::controls().mouse && !furrvi_mouse_free() => {"),
    ("    if (message == wm::WM_KEYDOWN || message == wm::WM_SYSKEYDOWN) && tell_launcher(wparam, lparam) {",
     "    furrvi_window_fix(hwnd, message, wparam);\n    if (message == wm::WM_KEYDOWN || message == wm::WM_SYSKEYDOWN) && tell_launcher(wparam, lparam) {"),
];

/// Adds the window fix to a fork. Idempotent; a fork whose window code differs is left as it is (Err says why).
pub fn apply_window_fix(repo: &Path) -> Result<&'static str, String> {
    let file = hle_lifecycle(repo);
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    if text.contains("fn furrvi_window_fix") {
        return Ok("already present");
    }
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = text.replace("\r\n", "\n");
    for (anchor, with) in WINDOW_FIX_EDITS {
        if out.matches(anchor).count() != 1 {
            return Err(format!("{} has no single `{anchor}`: this fork's window code differs, left as it is.", file.display()));
        }
        out = out.replacen(anchor, with, 1);
    }
    keep_original(&file, &text);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&WINDOW_FIX_FN.replace("\r\n", "\n"));
    std::fs::write(&file, out.replace('\n', nl)).map_err(|e| e.to_string())?;
    Ok("added")
}

/// The fork's `lifecycle.rs`: `crates\victory-hle`, else the HLE crate a renamed fork has (`crates\darner-hle`).
fn hle_lifecycle(repo: &Path) -> PathBuf {
    let main = repo.join(WINDOW_FIX_FILE);
    if main.is_file() {
        return main;
    }
    let mut c: Vec<PathBuf> = std::fs::read_dir(repo.join("crates"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with("-hle"))
        .map(|e| e.path().join(r"src\modules\lifecycle.rs"))
        .filter(|p| p.is_file())
        .collect();
    c.sort();
    c.into_iter().next().unwrap_or(main)
}

/// Before FurrVI first patches a file in a fork, its original is kept beside it (`<file>.furrvi-orig`), so a
/// folder imported from this PC (not a clone) can be put back by hand.
fn keep_original(file: &Path, text: &str) {
    let mut orig = file.as_os_str().to_owned();
    orig.push(".furrvi-orig");
    let orig = PathBuf::from(orig);
    if !orig.exists() {
        let _ = std::fs::write(orig, text);
    }
}

pub fn parse_github_url(url: &str) -> Result<(String, String), String> {
    parse_github_ref(url).map(|(o, r, _)| (o, r))
}

/// Same, also accepting a branch link `https://github.com/<owner>/<repo>/tree/<branch>`.
pub fn parse_github_ref(url: &str) -> Result<(String, String, Option<String>), String> {
    const HINT: &str = "Use a GitHub address like https://github.com/owner/repo (a /tree/<branch> link works too).";
    let u = url.trim().trim_end_matches('/');
    let rest = u.strip_prefix("https://github.com/").ok_or(HINT)?;
    let (repo_part, branch) = match rest.split_once("/tree/") {
        Some((r, b)) => (r, Some(b)),
        None => (rest, None),
    };
    let repo_part = repo_part.strip_suffix(".git").unwrap_or(repo_part);
    let mut parts = repo_part.split('/');
    let (owner, repo) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let ok = |s: &str| !s.is_empty() && s.len() <= 100 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) && !s.starts_with('.');
    if parts.next().is_some() || !ok(owner) || !ok(repo) {
        return Err(HINT.into());
    }
    let branch = match branch {
        None => None,
        Some(b) => {
            let good = !b.is_empty()
                && b.len() <= 200
                && !b.starts_with('-')
                && !b.contains("..")
                && b.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c));
            if !good {
                return Err(HINT.into());
            }
            Some(b.to_string())
        }
    };
    Ok((owner.to_string(), repo.to_string(), branch))
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// Installing Rust and the C++ build tools.
    Tools,
    Cloning,
    Building,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobState {
    pub step: Step,
    pub log: String,
    pub message: String,
    /// Failed because Rust or the C++ build tools are missing and installing them was not allowed.
    pub needs_tools: bool,
}

pub type Job = Arc<Mutex<JobState>>;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomStatus {
    pub build: CustomBuild,
    /// "installing", "ready", "failed", "not-built" or "missing".
    pub state: String,
    pub step: Option<Step>,
    pub message: String,
    pub exe: Option<String>,
    /// The build reads VICTORY_LOAD_DLLS or VICTORY_SHVI_CORE, so the FurrVI trainer loads.
    pub trainer_loader: Option<bool>,
    pub data_dir: String,
    pub log: Option<String>,
    pub log_tail: Vec<String>,
    /// The last build stopped for want of Rust / the C++ build tools: Build again offers to install them.
    pub needs_tools: bool,
    /// A folder on this PC imported as it is (not cloned by FurrVI): deleting never touches its files.
    pub imported: bool,
    /// larp (a release or its source): plays with ASTRA's settings, not the MID recipe
    pub larp: bool,
    /// A Vodka release: plays with ASTRA's settings; the FurrVI menu through FurrVI's build of that Vodka version.
    pub vodka: bool,
}

/// Imported from a folder on this PC: its "url" is that folder.
pub fn is_imported(b: &CustomBuild) -> bool {
    !b.url.starts_with("https://") && Path::new(&b.url) == Path::new(&b.dir)
}

/// The host program in a fork: `apps\victory`, or the app a renamed fork has (`apps\darner`), found by the
/// `spawn_main(` that starts the title in its `src\run.rs`.
pub struct HostApp {
    pub dir: PathBuf,
    /// Its cargo package (`cargo build -p`).
    pub package: String,
    /// The programs it builds (`[[bin]] name`s, else the package name).
    pub bins: Vec<String>,
}

pub fn host_app(repo: &Path) -> Option<HostApp> {
    let read = |dir: PathBuf| {
        let manifest = dir.join("Cargo.toml");
        let package = package_name(&manifest)?;
        let mut bins = bin_names(&manifest);
        if bins.is_empty() {
            bins.push(package.clone());
        }
        Some(HostApp { dir, package, bins })
    };
    let main = repo.join(r"apps\victory");
    if main.join("Cargo.toml").is_file() {
        return read(main);
    }
    let mut apps: Vec<PathBuf> = std::fs::read_dir(repo.join("apps")).ok()?.flatten().map(|e| e.path()).filter(|p| p.join("Cargo.toml").is_file()).collect();
    apps.sort();
    let runs_title = |p: &PathBuf| std::fs::read_to_string(p.join(r"src\run.rs")).is_ok_and(|t| t.contains(LOADER_ANCHOR) || t.contains("spawn_main("));
    let pick = match apps.iter().position(runs_title) {
        Some(i) => apps.swap_remove(i),
        None if apps.len() == 1 => apps.pop()?,
        None => return None,
    };
    read(pick)
}

/// `[package] name` of a Cargo manifest.
fn package_name(manifest: &Path) -> Option<String> {
    let text = std::fs::read_to_string(manifest).ok()?;
    let mut in_pkg = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_pkg = line == "[package]";
        } else if in_pkg {
            if let Some(v) = line.strip_prefix("name").map(str::trim_start).and_then(|r| r.strip_prefix('=')) {
                let v = v.trim().trim_matches('"');
                if !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

/// While cargo runs: how many crates it has compiled and the last one, from its log.
fn build_progress(log: &Path) -> Option<String> {
    let text = std::fs::read(log).map(|b| String::from_utf8_lossy(&b).into_owned()).ok()?;
    // only this build's part of the log (after FurrVI's `cargo build` line)
    let text = text.rsplit_once("== FurrVI: cargo build").map(|(_, t)| t.to_string()).unwrap_or(text);
    let compiled: Vec<&str> = text.lines().map(str::trim).filter_map(|l| l.strip_prefix("Compiling ")).collect();
    let last = compiled.last()?.split_whitespace().next().unwrap_or("");
    Some(format!("Building with cargo: {} crates compiled, now {last}… (the last one, the host, takes longest)", compiled.len()))
}

/// larp's source (apps\larp, or a fork of it): built like any fork, played with ASTRA's settings (`astra::launch`).
pub fn is_larp(dir: &Path) -> bool {
    larp_release(dir).is_some() || host_app(dir).is_some_and(|a| a.package == "larp" || a.bins.iter().any(|n| n == "larp"))
}

/// A ready-to-run larp release (`Larp\bin\larp.exe` beside its shader-replace, dlss, fsr and D3D12 folders, no
/// source): nothing to build, it plays as it is, with its own cache, data and logs folders.
pub fn larp_release(dir: &Path) -> Option<PathBuf> {
    let exe = dir.join(r"bin\larp.exe");
    (exe.is_file() && !dir.join("Cargo.toml").is_file()).then_some(exe).or_else(|| vodka_release(dir))
}

/// A Vodka release (skuza-oss/vodka, a larp fork): `vodka.exe` with its `shader-replace` folder beside it, no
/// source. It plays as a larp release, with ASTRA's settings.
pub fn vodka_release(dir: &Path) -> Option<PathBuf> {
    let exe = dir.join("vodka.exe");
    (exe.is_file() && dir.join("shader-replace").is_dir() && !dir.join("Cargo.toml").is_file()).then_some(exe)
}

/// A Vodka release's version: the first `## <version>` heading of the `CHANGELOG.md` it ships (vodka.exe itself
/// carries none).
pub fn vodka_version(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("CHANGELOG.md")).ok()?;
    let line = text.lines().find(|l| l.starts_with("## "))?;
    let v = line[3..].split(|c: char| c.is_whitespace()).next()?.trim_start_matches('v');
    (!v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.')).then(|| v.to_string())
}

/// Whether `exe` is Vodka's program.
pub fn is_vodka(exe: &Path) -> bool {
    exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("vodka.exe"))
}

/// Where Vodka keeps its cache and saves by default (`%LOCALAPPDATA%\larp`): a Vodka build uses the same, so the
/// shaders its own launcher compiled and its saves carry over.
pub fn vodka_home() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("larp")
}

/// A ready-to-run VIctory fork (a folder with victory.exe, or a renamed host like darner.exe, and no source):
/// nothing to build, it plays as it is. Backups beside it (`victory-before-x.exe`, `victory.exe.bak-…`) are
/// not the program.
pub fn victory_release(dir: &Path) -> Option<PathBuf> {
    if dir.join("Cargo.toml").is_file() || larp_release(dir).is_some() {
        return None;
    }
    ["victory.exe", "darner.exe"].iter().map(|n| dir.join(n)).find(|e| e.is_file())
}

/// A folder that plays as it is: a larp release or a ready-made VIctory fork.
pub fn ready_to_run(dir: &Path) -> Option<PathBuf> {
    larp_release(dir).or_else(|| victory_release(dir))
}

/// Microsoft's Agility SDK runtime (`D3D12\D3D12Core.dll`) beside a built larp.exe: larp's build exports
/// D3D12SDKVersion 620, and without that folder Windows makes no D3D12 device. Not in its source: the nuget package
/// `Microsoft.Direct3D.D3D12` 1.620.2 (redistributable), downloaded once into the build's target\release.
pub fn ensure_agility(exe: &Path, log: &Path) -> Result<String, String> {
    let d3d = exe.parent().ok_or("larp.exe has no folder")?.join("D3D12");
    if d3d.join("D3D12Core.dll").is_file() {
        return Ok("already there".into());
    }
    const URL: &str = "https://www.nuget.org/api/v2/package/Microsoft.Direct3D.D3D12/1.620.2";
    let tmp = exe.parent().unwrap_or(Path::new(".")).join(".agility");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let pkg = tmp.join("d3d12.nupkg.zip");
    let resp = crate::tierbuild::agent()?.get(URL).timeout(std::time::Duration::from_secs(600)).call().map_err(|e| format!("download failed: {e}"))?;
    let mut out = std::fs::File::create(&pkg).map_err(|e| e.to_string())?;
    std::io::copy(&mut resp.into_reader(), &mut out).map_err(|e| format!("download interrupted: {e}"))?;
    drop(out);
    let mut tar = Command::new(crate::tierbuild::tar_exe());
    tar.arg("-xf").arg(&pkg).arg("-C").arg(&tmp).arg("build/native/bin/x64");
    run_logged(&mut tar, log)?;
    let bin = tmp.join(r"build\native\bin\x64");
    std::fs::create_dir_all(&d3d).map_err(|e| e.to_string())?;
    for f in ["D3D12Core.dll", "d3d12SDKLayers.dll"] {
        let from = bin.join(f);
        if from.is_file() {
            std::fs::copy(&from, d3d.join(f)).map_err(|e| format!("could not copy {f}: {e}"))?;
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    if d3d.join("D3D12Core.dll").is_file() { Ok(format!("downloaded into {}", d3d.display())) } else { Err("the package had no D3D12Core.dll".into()) }
}

/// Saves and logs live next to the clone, not in it: VIctory refuses game data inside its source tree.
pub fn work_dir(b: &CustomBuild) -> PathBuf {
    let dir = Path::new(&b.dir);
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| b.id.clone());
    dir.with_file_name(format!("{name}-furrvi"))
}

pub fn data_dir(b: &CustomBuild) -> PathBuf {
    work_dir(b).join("data")
}

pub fn logs_dir(b: &CustomBuild) -> PathBuf {
    work_dir(b).join("logs")
}

/// The built host: `target\release\victory.exe`, else another `victory*.exe` there.
pub fn find_exe(dir: &Path) -> Option<PathBuf> {
    if let Some(exe) = ready_to_run(dir) {
        return Some(exe);
    }
    let rel = dir.join(r"target\release");
    let main = rel.join("victory.exe");
    if main.is_file() {
        return Some(main);
    }
    // a fork that renames its program (`[[bin]] name = "whiplash-nvidia"`) or its app (`apps\darner`)
    for name in exe_names(dir) {
        let exe = rel.join(format!("{name}.exe"));
        if exe.is_file() {
            return Some(exe);
        }
    }
    let mut c: Vec<PathBuf> = std::fs::read_dir(&rel)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            n.starts_with("victory") && n.ends_with(".exe")
        })
        .collect();
    c.sort();
    c.into_iter().next()
}

fn tail(path: &Path, n: usize) -> Vec<String> {
    let text = std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let lines: Vec<String> = text.lines().map(|l| crate::monitoring::strip_ansi(l.trim_end_matches('\r'))).filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(n)..].to_vec()
}

pub fn status(b: &CustomBuild, job: Option<&Job>) -> CustomStatus {
    let dir = Path::new(&b.dir);
    let exe = find_exe(dir);
    let job = job.map(|j| j.lock().unwrap().clone());
    let (state, step, message, log) = match &job {
        Some(j) if matches!(j.step, Step::Tools | Step::Cloning | Step::Building) => {
            let msg = if j.step == Step::Building { build_progress(Path::new(&j.log)).unwrap_or_else(|| j.message.clone()) } else { j.message.clone() };
            ("installing", Some(j.step.clone()), msg, Some(j.log.clone()))
        }
        Some(j) if j.step == Step::Failed => ("failed", Some(Step::Failed), j.message.clone(), Some(j.log.clone())),
        _ if !dir.is_dir() => ("missing", None, format!("{} no longer exists.", dir.display()), None),
        _ if exe.is_some() => ("ready", job.as_ref().map(|j| j.step.clone()), "Built and ready to play.".into(), job.as_ref().map(|j| j.log.clone())),
        _ => ("not-built", None, format!("{}, but no target\\release\\{}.exe yet. Build it.", if is_imported(b) { "Imported" } else { "Cloned" }, exe_names(dir).first().map(String::as_str).unwrap_or("victory")), job.as_ref().map(|j| j.log.clone())),
    };
    let trainer_loader = exe.as_deref().and_then(|e| facts::file_contains(e, &["VICTORY_LOAD_DLLS", "VICTORY_SHVI_CORE"]).ok()).map(|v| v.iter().any(|x| *x));
    CustomStatus {
        build: b.clone(),
        state: state.into(),
        step,
        message,
        exe: exe.map(|e| e.display().to_string()),
        trainer_loader,
        data_dir: match larp_release(dir) {
            Some(e) if is_vodka(&e) => vodka_home().join("data"),
            Some(_) => dir.join("data"),
            None => data_dir(b),
        }
        .display()
        .to_string(),
        log_tail: log.as_deref().map(|l| tail(Path::new(l), 12)).unwrap_or_default(),
        log,
        needs_tools: job.as_ref().map(|j| j.step == Step::Failed && j.needs_tools).unwrap_or(false),
        imported: is_imported(b),
        larp: is_larp(dir),
        vodka: larp_release(dir).is_some_and(|e| is_vodka(&e)),
    }
}

pub(crate) fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
}

pub(crate) fn run_logged(cmd: &mut Command, log: &Path) -> Result<(), String> {
    let out = std::fs::OpenOptions::new().create(true).append(true).open(log).map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    no_window(cmd);
    let status = cmd.stdin(Stdio::null()).stdout(out).stderr(err).status().map_err(|e| format!("Could not start {:?}: {e}", cmd.get_program()))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{:?} exited with code {}", cmd.get_program(), status.code().unwrap_or(-1)))
    }
}

/// Installs the build tools if needed (and allowed), gets the source unless the folder already has it (git clone,
/// or GitHub's zip without git), and builds, in the background.
pub fn start_install(b: &CustomBuild, log: PathBuf, install_tools: bool) -> Job {
    let first = if is_imported(b) || has_source(Path::new(&b.dir)) { "Preparing the source…" } else { "Cloning…" };
    let job: Job = Arc::new(Mutex::new(JobState { step: Step::Cloning, log: log.display().to_string(), message: first.into(), needs_tools: false }));
    let (j, b) = (job.clone(), b.clone());
    std::thread::spawn(move || {
        let set = |step: Step, msg: &str| {
            let mut s = j.lock().unwrap();
            s.step = step;
            s.message = msg.into();
        };
        let note = |text: &str| {
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
                let _ = writeln!(f, "== FurrVI: {text}");
            }
        };
        let dir = PathBuf::from(&b.dir);
        if let Some(exe) = larp_release(&dir) {
            if is_vodka(&exe) {
                note(&format!("Vodka release ({}): nothing to build.", exe.display()));
                return set(Step::Done, "Vodka release: nothing to build.");
            }
            note(&format!("Ready-to-run larp release ({}): nothing to build.", exe.display()));
            return set(Step::Done, "Ready-to-run larp release: nothing to build.");
        }
        if let Some(exe) = victory_release(&dir) {
            note(&format!("Ready-made build ({}): nothing to build.", exe.display()));
            return set(Step::Done, "Ready-made build: nothing to build.");
        }
        let tools = toolchain::check();
        if tools.missing() {
            if !install_tools {
                note("Rust and/or the C++ build tools are missing; Build again installs them.");
                let mut s = j.lock().unwrap();
                s.needs_tools = true;
                s.step = Step::Failed;
                s.message = "This PC needs Rust and Microsoft's C++ build tools to build it. Build again installs them for you.".into();
                return;
            }
            set(Step::Tools, "Installing Rust and the C++ build tools (one time, can take 10–30 minutes)…");
            if let Err(e) = toolchain::install(&note, &log) {
                note(&e);
                return set(Step::Failed, &format!("Could not install the build tools: {e}"));
            }
        }
        let Some(cargo) = toolchain::find_cargo() else {
            return set(Step::Failed, "cargo.exe was not found after installing Rust.");
        };
        if is_imported(&b) {
            if !dir.join("Cargo.toml").is_file() {
                note(&format!("{} has no Cargo.toml.", dir.display()));
                return set(Step::Failed, &format!("{} no longer holds the fork's source (no Cargo.toml).", dir.display()));
            }
            note(&format!("Imported folder; building it where it is: {}", dir.display()));
        } else if has_source(&dir) {
            note("Already cloned; building the existing checkout.");
        } else if tools.git.is_none() && b.url.starts_with("https://github.com/") {
            set(Step::Cloning, "Downloading the source…");
            note(&format!("git not found; downloading the source zip of {}{}", b.url, b.branch.as_deref().map(|x| format!(" ({x})")).unwrap_or_default()));
            if let Err(e) = toolchain::download_source(&b.url, b.branch.as_deref(), &dir, &log) {
                note(&e);
                return set(Step::Failed, &format!("Download failed: {e}"));
            }
        } else {
            set(Step::Cloning, "Cloning…");
            note(&format!("git clone --depth 1 {}{} {}", b.branch.as_deref().map(|x| format!("--branch {x} ")).unwrap_or_default(), b.url, dir.display()));
            let mut git = Command::new(tools.git.as_deref().unwrap_or("git"));
            git.args(["clone", "--depth", "1"]);
            if let Some(branch) = &b.branch {
                git.args(["--branch", branch]);
            }
            if let Err(e) = run_logged(git.args(["--", &b.url]).arg(&dir), &log) {
                note(&e);
                return set(Step::Failed, &format!("Clone failed: {e}"));
            }
        }
        let larp = is_larp(&dir);
        if larp {
            // larp loads the FurrVI menu and handles its window itself (ASTRA's runner sets it up at Play)
            note("larp source: built as it is, played with ASTRA's settings.");
        } else {
            match apply_trainer_loader(&dir) {
                Ok(r) => note(&format!("trainer loader (VICTORY_LOAD_DLLS): {r}")),
                Err(e) => note(&format!("trainer loader not added: {e}")),
            }
            match apply_window_fix(&dir) {
                Ok(r) => note(&format!("window fix (mouse let go for resizing, Window modes): {r}")),
                Err(e) => note(&format!("window fix not added: {e}")),
            }
        }
        set(Step::Building, "Building with cargo (this takes several minutes)…");
        // only the host program: a workspace's tools and xtask aren't needed to play (and may not build here)
        let app = host_app(&dir);
        let mut args = vec!["build".to_string(), "--release".into()];
        if let Some(a) = &app {
            args.extend(["-p".into(), a.package.clone()]);
        }
        note(&format!("cargo {}", args.join(" ")));
        let started = std::time::SystemTime::now();
        // A global CARGO_TARGET_DIR would put the exe outside the clone, where find_exe looks. A repo's pinned
        // toolchain (rust-toolchain.toml) is fetched by rustup on first use.
        let mut cargo_cmd = Command::new(&cargo);
        cargo_cmd.args(&args).current_dir(&dir).env_remove("CARGO_TARGET_DIR").env("RUSTUP_AUTO_INSTALL", "1").env("PATH", toolchain::build_path(&cargo));
        // FurrVI's own unpacked C++ tools (no Visual Studio on this PC): their PATH / INCLUDE / LIB, cargo's bin first
        for (k, v) in toolchain::msvc_env() {
            let v = if k == "PATH" { format!("{};{v}", cargo.parent().map(|p| p.display().to_string()).unwrap_or_default()) } else { v };
            cargo_cmd.env(k, v);
        }
        if let Err(e) = run_logged(&mut cargo_cmd, &log) {
            note(&e);
            return set(Step::Failed, &format!("Build failed: {e}"));
        }
        let Some(exe) = find_exe(&dir) else {
            let want = exe_names(&dir).first().cloned().unwrap_or_else(|| "victory".into());
            note(&format!("No {want}.exe in target\\release after the build."));
            return set(Step::Failed, &format!("The build finished but produced no {want}.exe in target\\release."));
        };
        // cargo leaves an up-to-date exe alone; anything else older than this build is a leftover
        let fresh = std::fs::metadata(&exe).and_then(|m| m.modified()).is_ok_and(|t| t + std::time::Duration::from_secs(5) >= started);
        let log_text = std::fs::read(&log).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let up_to_date = log_text.rsplit_once("== FurrVI: cargo build").is_some_and(|(_, t)| !t.contains("Compiling "));
        if !fresh && !up_to_date {
            note(&format!("{} was not rewritten by this build.", exe.display()));
            return set(Step::Failed, &format!("cargo finished but {} is from an earlier build.", exe.display()));
        }
        note(&format!("Built {}.", exe.display()));
        if larp {
            set(Step::Building, "Getting the D3D12 runtime larp needs…");
            match ensure_agility(&exe, &log) {
                Ok(r) => note(&format!("D3D12 Agility SDK 1.620.2: {r}")),
                Err(e) => {
                    note(&format!("D3D12 Agility SDK not added: {e}"));
                    return set(Step::Failed, &format!("Built, but the D3D12 runtime larp needs could not be downloaded ({e}). Build again to retry."));
                }
            }
        }
        note("Done.");
        set(Step::Done, "Built and ready to play.");
    });
    job
}

/// The programs the fork's host app builds (see `host_app`), `victory` first when it is one of them.
pub fn exe_names(dir: &Path) -> Vec<String> {
    let mut v = host_app(dir).map(|a| a.bins).unwrap_or_default();
    v.sort_by_key(|n| n != "victory");
    v
}

/// The `[[bin]]` names a Cargo manifest gives its programs.
fn bin_names(manifest: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(manifest) else { return Vec::new() };
    let mut names = Vec::new();
    let mut in_bin = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_bin = line == "[[bin]]";
        } else if in_bin {
            if let Some(v) = line.strip_prefix("name").map(str::trim_start).and_then(|r| r.strip_prefix('=')) {
                let v = v.trim().trim_matches('"');
                if !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                    names.push(v.to_string());
                }
            }
        }
    }
    names
}

/// A folder on this PC that holds a VIctory fork's source (its workspace Cargo.toml and apps\victory), used where
/// it is instead of cloning. FurrVI marks it as source (SOURCE_MARKER) so building never tries to clone into it.
pub fn local_source(path: &str) -> Option<PathBuf> {
    let p = PathBuf::from(path.trim().trim_matches('"'));
    (p.is_absolute() && p.join("Cargo.toml").is_file() && host_app(&p).is_some()).then_some(p)
}

/// Whether `dir` is a build folder FurrVI may delete: a checkout or FurrVI's zip download, or a folder with
/// nothing but a cargo build in it. Never a drive root or a short path.
fn deletable(dir: &Path) -> bool {
    dir.is_absolute() && dir.components().count() >= 3 && (has_source(dir) || dir.join("Cargo.toml").is_file() || find_exe(dir).is_some())
}

/// Deletes a folder tree, read-only files included (git marks its objects read-only).
pub fn remove_tree(dir: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(_) if dir.exists() => {
            fn writable(p: &Path) {
                if let Ok(rd) = std::fs::read_dir(p) {
                    for e in rd.flatten() {
                        let path = e.path();
                        if let Ok(m) = std::fs::symlink_metadata(&path) {
                            if m.is_dir() {
                                writable(&path);
                            } else {
                                let mut perm = m.permissions();
                                #[allow(clippy::permissions_set_readonly_false)]
                                perm.set_readonly(false);
                                let _ = std::fs::set_permissions(&path, perm);
                            }
                        }
                    }
                }
            }
            writable(dir);
            std::fs::remove_dir_all(dir)
        }
        Err(e) => Err(e),
    }
}

/// Deletes a custom build's folder and its `-furrvi` folder (saves, logs, settings). What was deleted, as a sentence.
pub fn delete_files(b: &CustomBuild) -> Result<String, String> {
    let dir = PathBuf::from(&b.dir);
    let work = work_dir(b);
    let mut gone = Vec::new();
    let mut kept = Vec::new();
    if is_imported(b) {
        return Ok(format!("{} was taken off the list. Its folder {} is yours, so FurrVI left it (and its saves in {}) on disk.", b.name, dir.display(), work.display()));
    }
    if dir.exists() {
        if deletable(&dir) {
            remove_tree(&dir).map_err(|e| format!("Could not delete {}: {e}. Close anything using it (the game, a terminal, an editor) and try again.", dir.display()))?;
            gone.push(dir.display().to_string());
        } else {
            kept.push(dir.display().to_string());
        }
    }
    // only the work folder FurrVI made beside the clone (`<name>-furrvi`)
    if work.is_dir() && work.file_name().is_some_and(|n| n.to_string_lossy().ends_with("-furrvi")) && kept.is_empty() {
        remove_tree(&work).map_err(|e| format!("Could not delete {}: {e}", work.display()))?;
        gone.push(work.display().to_string());
    }
    let mut msg = if gone.is_empty() { format!("{} was taken off the list.", b.name) } else { format!("Deleted {}.", gone.join(" and ")) };
    if !kept.is_empty() {
        msg.push_str(&format!(" {} doesn't look like a build folder FurrVI made, so it was left on disk.", kept.join(", ")));
    }
    Ok(msg)
}

pub struct LaunchInput<'a> {
    pub build: &'a CustomBuild,
    pub cfg: &'a AppConfig,
    pub layout: &'a crate::paths::InstallLayout,
    /// MID's seed `data` folder, copied on the first launch.
    pub seed_data: Option<PathBuf>,
    pub script_dir: &'a Path,
}

/// The PowerShell arguments for `Launch-Custom.ps1`; graphics come from the MID settings.
pub fn launch_args(i: &LaunchInput, exe: &Path, script: &Path) -> Vec<String> {
    let g = &i.cfg.graphics.custom;
    // the launcher's own copy of the FPS counter, written next to the scripts folder (`prepare`)
    let fps_overlay = overlay_root(i.script_dir).join(r"fps-overlay\Start-DisplayedFpsOverlay.ps1");
    let mut a: Vec<String> = ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"].map(String::from).to_vec();
    a.push(script.display().to_string());
    let mut kv = |k: &str, v: String| {
        a.push(format!("-{k}"));
        a.push(v);
    };
    kv("Exe", exe.display().to_string());
    kv("GameDir", i.layout.package_dir.display().to_string());
    kv("DataDir", data_dir(i.build).display().to_string());
    if let Some(s) = &i.seed_data {
        kv("SeedData", s.display().to_string());
    }
    // A player's install has no Sync-Trainer.ps1: FurrVI stages the trainer itself before the start
    // (`commands::custom_launch`) and the script skips that step.
    if let Some(sync) = i.layout.dev_sync_script() {
        kv("SyncTrainer", sync.display().to_string());
    }
    kv("ShviCore", i.layout.shvi_core().display().to_string());
    kv("FpsOverlay", fps_overlay.display().to_string());
    kv("DisplayMode", g.resolution.display_mode().into());
    kv("WindowMode", g.window_mode.cli().into());
    kv("FsrQuality", g.fsr_quality.min(4).to_string());
    kv("FsrSharpen", format!("{:.2}", g.fsr_sharpen));
    kv("Console", g.console.cli().into());
    kv("FpsCounter", if i.cfg.trainer.fps_counter { "On" } else { "Off" }.into());
    kv("Trainer", if i.cfg.trainer.enabled { "On" } else { "Off" }.into());
    kv("EnvFile", env_file(i.build).display().to_string());
    if !i.cfg.advanced.custom.game.is_empty() {
        kv("SettingsFile", custom_settings_file(i.script_dir).display().to_string());
    }
    a
}

/// The launcher's config folder (the scripts folder's parent), where the FPS counter is written.
fn overlay_root(script_dir: &Path) -> &Path {
    script_dir.parent().unwrap_or(script_dir)
}

/// The Graphics page's Custom game settings (settings.xml values), written by `prepare` for the script.
pub fn custom_settings_file(script_dir: &Path) -> PathBuf {
    script_dir.join("furrvi-settings-custom.json")
}

/// The build's gear settings as `VAR=value` lines, next to its data folder.
pub fn env_file(b: &CustomBuild) -> PathBuf {
    data_dir(b).parent().map(|p| p.join("furrvi-settings.env")).unwrap_or_else(|| data_dir(b).join("furrvi-settings.env"))
}

/// Writes the launch script and the build's settings file: the built exe and the PowerShell arguments of a start.
pub fn prepare(i: &LaunchInput) -> Result<(PathBuf, Vec<String>), String> {
    let exe = find_exe(Path::new(&i.build.dir)).ok_or("This build has no victory.exe yet. Build it first.")?;
    std::fs::create_dir_all(i.script_dir).map_err(|e| e.to_string())?;
    let script = i.script_dir.join("Launch-Custom.ps1");
    std::fs::write(&script, LAUNCH_SCRIPT).map_err(|e| e.to_string())?;
    let mut game = i.cfg.advanced.custom.clone();
    game.sanitize();
    game.env.clear();
    std::fs::write(custom_settings_file(i.script_dir), serde_json::to_vec_pretty(&game).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    if i.cfg.trainer.fps_counter {
        // a counter that can't be written only means no counter (the script checks the path)
        if let Err(e) = crate::fps_overlay::stage(overlay_root(i.script_dir)) {
            eprintln!("FurrVI: FPS counter not staged: {e}");
        }
    }
    let args = launch_args(i, &exe, &script);
    let env = env_file(i.build);
    if let Some(p) = env.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    std::fs::write(&env, settings::env_file_text(&i.build.settings)).map_err(|e| format!("Could not write {}: {e}", env.display()))?;
    Ok((exe, args))
}

/// Writes the launch script and starts it detached; its console output goes to `out_log`.
pub fn launch(i: &LaunchInput, out_log: &Path) -> Result<String, String> {
    let (_, args) = prepare(i)?;
    if let Some(p) = out_log.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let out = std::fs::File::create(out_log).map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(crate::launcher::powershell_exe());
    cmd.args(&args).current_dir(i.layout.package_dir.clone()).stdin(Stdio::null()).stdout(out).stderr(err);
    no_window(&mut cmd);
    cmd.spawn().map_err(|e| format!("Could not start PowerShell: {e}"))?;
    Ok(crate::launcher::display_command(&crate::launcher::powershell_exe(), &args))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_urls() {
        assert_eq!(parse_github_url("https://github.com/Marvisak/VIctory").unwrap(), ("Marvisak".into(), "VIctory".into()));
        assert_eq!(parse_github_url(" https://github.com/trustno1-coder/VIctory-NVIDIA.git/ ").unwrap().1, "VIctory-NVIDIA");
        for bad in ["http://github.com/a/b", "https://gitlab.com/a/b", "https://github.com/a", "https://github.com/a/b/blob/main", "https://github.com/a/b;rm", "https://github.com/../b", "https://github.com/a/b/tree/-x", "https://github.com/a/b/tree/a..b", "https://github.com/a/b/tree/x;rm"] {
            assert!(parse_github_ref(bad).is_err(), "{bad}");
        }
        assert_eq!(
            parse_github_ref("https://github.com/trustno1-coder/VIctory-NVIDIA/tree/main").unwrap(),
            ("trustno1-coder".into(), "VIctory-NVIDIA".into(), Some("main".into()))
        );
        assert_eq!(parse_github_ref("https://github.com/a/b/tree/feature/x/").unwrap().2.as_deref(), Some("feature/x"));
        assert_eq!(parse_github_ref("https://github.com/a/b").unwrap().2, None);
    }

    #[test]
    fn larp_source_is_recognised() {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path();
        std::fs::write(ws.join("Cargo.toml"), "[workspace]\nmembers = [\"apps/larp\"]\n").unwrap();
        std::fs::create_dir_all(ws.join(r"apps\larp")).unwrap();
        std::fs::write(ws.join(r"apps\larp\Cargo.toml"), "[package]\nname = \"larp\"\nversion = \"1.1.3\"\n").unwrap();
        assert!(local_source(&ws.display().to_string()).is_some());
        assert!(is_larp(ws));
        assert_eq!(exe_names(ws), vec!["larp".to_string()]);
        std::fs::create_dir_all(ws.join(r"target\release")).unwrap();
        std::fs::write(ws.join(r"target\release\larp.exe"), b"MZ").unwrap();
        assert_eq!(find_exe(ws), Some(ws.join(r"target\release\larp.exe")));
        // a VIctory fork is not larp
        std::fs::write(ws.join(r"apps\larp\Cargo.toml"), "[package]\nname = \"victory\"\n").unwrap();
        assert!(!is_larp(ws));
    }

    #[test]
    fn vodka_version_comes_from_its_changelog() {
        let dir = std::env::temp_dir().join(format!("furrvi-vodka-version-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(vodka_version(&dir), None);
        std::fs::write(dir.join("CHANGELOG.md"), "# Changelog\r\n\r\n## 0.6.1 - Nightclub lighting\r\n\r\n## 0.6.0 - Frame pacing\r\n").unwrap();
        assert_eq!(vodka_version(&dir).as_deref(), Some("0.6.1"));
        std::fs::write(dir.join("CHANGELOG.md"), "## v0.5.5 \u{2014} Warm pipeline\n").unwrap();
        assert_eq!(vodka_version(&dir).as_deref(), Some("0.5.5"));
        std::fs::write(dir.join("CHANGELOG.md"), "## Unreleased\n").unwrap();
        assert_eq!(vodka_version(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vodka_release_is_recognised() {
        let dir = std::env::temp_dir().join(format!("furrvi-vodka-release-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("shader-replace")).unwrap();
        assert!(larp_release(&dir).is_none());
        std::fs::write(dir.join("vodka.exe"), b"MZ").unwrap();
        std::fs::write(dir.join("vodka-launcher.exe"), b"MZ").unwrap();
        assert_eq!(larp_release(&dir), Some(dir.join("vodka.exe")));
        assert_eq!(find_exe(&dir), Some(dir.join("vodka.exe")));
        assert!(is_larp(&dir) && is_vodka(&dir.join("vodka.exe")) && victory_release(&dir).is_none());
        std::fs::write(dir.join("Cargo.toml"), b"[workspace]").unwrap();
        assert!(vodka_release(&dir).is_none(), "Vodka's source is built, not played as it is");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn victory_release_is_recognised() {
        let dir = std::env::temp_dir().join(format!("furrvi-victory-release-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("victory-before-dilih.exe"), b"MZ").unwrap();
        std::fs::write(dir.join("victory.exe.bak-before-harp"), b"MZ").unwrap();
        assert!(victory_release(&dir).is_none(), "backups are not the program");
        std::fs::write(dir.join("victory.exe"), b"MZ").unwrap();
        assert_eq!(victory_release(&dir), Some(dir.join("victory.exe")));
        assert_eq!(find_exe(&dir), Some(dir.join("victory.exe")));
        assert!(!is_larp(&dir));
        std::fs::write(dir.join("Cargo.toml"), b"[workspace]").unwrap();
        assert!(victory_release(&dir).is_none(), "a source tree is built, not played as it is");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn larp_release_is_recognised() {
        let t = tempfile::tempdir().unwrap();
        let larp = t.path().join("Larp");
        std::fs::create_dir_all(larp.join(r"bin\shader-replace")).unwrap();
        assert!(larp_release(&larp).is_none());
        std::fs::write(larp.join(r"bin\larp.exe"), b"MZ").unwrap();
        assert_eq!(larp_release(&larp), Some(larp.join(r"bin\larp.exe")));
        assert!(is_larp(&larp));
        assert_eq!(find_exe(&larp), Some(larp.join(r"bin\larp.exe")));
        // a source tree with a bin folder is built, not played as a release
        std::fs::write(larp.join("Cargo.toml"), "[workspace]\n").unwrap();
        assert!(larp_release(&larp).is_none());
    }

    #[test]
    fn launch_args_carry_mid_graphics() {
        let t = tempfile::tempdir().unwrap();
        let mut cfg = AppConfig::default();
        cfg.graphics.custom.fsr_quality = 3;
        cfg.trainer.fps_counter = false;
        let layout = crate::paths::InstallLayout::from_root(t.path());
        let b = CustomBuild { id: "x".into(), name: "x".into(), url: "https://github.com/a/b".into(), dir: t.path().join("b").display().to_string(), added_at: String::new(), branch: None, settings: Default::default() };
        let i = LaunchInput { build: &b, cfg: &cfg, layout: &layout, seed_data: None, script_dir: t.path() };
        let a = launch_args(&i, Path::new("C:/b/target/release/victory.exe"), Path::new("C:/s.ps1"));
        let after = |f: &str| a.iter().position(|x| x == f).map(|i| a[i + 1].as_str());
        assert_eq!(after("-FsrQuality"), Some("3"));
        assert_eq!(after("-FpsCounter"), Some("Off"));
        assert_eq!(after("-Console"), Some("series-s"));
        assert!(after("-DataDir").unwrap().ends_with(r"b-furrvi\data"), "saves live next to the clone, outside its source tree");
        assert_eq!(after("-SyncTrainer"), None, "no Sync-Trainer.ps1 here: the launcher stages the trainer itself");
        std::fs::create_dir_all(&layout.furrvi_dir).unwrap();
        std::fs::write(layout.sync_trainer_script(), "# sync").unwrap();
        let a = launch_args(&i, Path::new("C:/b/target/release/victory.exe"), Path::new("C:/s.ps1"));
        let after = |f: &str| a.iter().position(|x| x == f).map(|i| a[i + 1].as_str());
        assert_eq!(after("-SyncTrainer"), None, "a player's Sync-Trainer.ps1 (one a tool wrote) is never run");
        std::fs::create_dir_all(layout.furrvi_dir.parent().unwrap().join("FurrVI-dev")).unwrap();
        let a = launch_args(&i, Path::new("C:/b/target/release/victory.exe"), Path::new("C:/s.ps1"));
        let after = |f: &str| a.iter().position(|x| x == f).map(|i| a[i + 1].as_str());
        assert!(after("-SyncTrainer").unwrap().ends_with("Sync-Trainer.ps1"));
    }

    /// The real clone + `cargo build --release` job, against a local repository (no network).
    #[test]
    fn clone_and_build_a_local_repo() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("origin");
        std::fs::create_dir_all(src.join("src")).unwrap();
        std::fs::write(src.join("Cargo.toml"), "[package]\nname = \"victory\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n").unwrap();
        std::fs::write(src.join("src/main.rs"), "fn main() { let _ = \"VICTORY_LOAD_DLLS\"; println!(\"{}\", std::env::var(\"VICTORY_LOAD_DLLS\").unwrap_or_default()); }\n").unwrap();
        let git = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&src).output().unwrap().status.success(), "{args:?}");
        git(&["init", "-q"]);
        git(&["add", "."]);
        git(&["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-qm", "init"]);

        let b = CustomBuild { id: "t".into(), name: "t".into(), url: src.display().to_string(), dir: t.path().join("clone").display().to_string(), added_at: String::new(), branch: None, settings: Default::default() };
        let job = start_install(&b, t.path().join("install.log"), false);
        for _ in 0..600 {
            if matches!(job.lock().unwrap().step, Step::Done | Step::Failed) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let s = status(&b, Some(&job));
        assert_eq!(s.state, "ready", "{} / {:?}", s.message, s.log_tail);
        assert!(s.exe.unwrap().ends_with(r"target\release\victory.exe"));
        assert_eq!(s.trainer_loader, Some(true));
        assert!(s.log_tail.iter().any(|l| l.contains("cargo build --release")));
    }

    #[test]
    fn a_renamed_program_and_a_local_source_are_found() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join(r"apps\victory")).unwrap();
        std::fs::create_dir_all(t.path().join(r"target\release")).unwrap();
        std::fs::write(t.path().join("Cargo.toml"), "[workspace]\n").unwrap();
        std::fs::write(
            t.path().join(r"apps\victory\Cargo.toml"),
            "[package]\nname = \"victory\"\n\n[[bin]]\nname = \"whiplash-nvidia\"\npath = \"src/main.rs\"\n\n[dependencies]\nname = \"x\"\n",
        )
        .unwrap();
        assert_eq!(find_exe(t.path()), None);
        std::fs::write(t.path().join(r"target\release\whiplash-nvidia.exe"), b"MZ").unwrap();
        assert!(find_exe(t.path()).unwrap().ends_with("whiplash-nvidia.exe"));
        assert_eq!(local_source(&t.path().display().to_string()).as_deref(), Some(t.path()));
        assert_eq!(local_source("https://github.com/a/b"), None);
    }

    /// A renamed fork (`apps\darner`, `crates\darner-hle`, like FurrVI-builds\custom\bc) imported from a folder.
    #[test]
    fn a_renamed_fork_is_found_and_an_imported_folder_is_never_deleted() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("bc");
        for d in [r"apps\darner\src", r"apps\tool\src", r"target\release"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("Cargo.toml"), "[workspace]\n").unwrap();
        std::fs::write(root.join(r"apps\tool\Cargo.toml"), "[package]\nname = \"tool\"\n").unwrap();
        std::fs::write(root.join(r"apps\darner\Cargo.toml"), "[package]\nname = \"darner\"\nversion.workspace = true\n").unwrap();
        std::fs::write(root.join(r"apps\darner\src\run.rs"), "fn run() {\n    let main = unsafe { Arc::new(image).spawn_main(dlls)? };\n}\n").unwrap();
        let app = host_app(&root).unwrap();
        assert_eq!((app.package.as_str(), app.bins.clone()), ("darner", vec!["darner".to_string()]));
        assert_eq!(local_source(&root.display().to_string()).as_deref(), Some(root.as_path()));
        assert_eq!(apply_trainer_loader(&root), Ok("added"));
        assert!(root.join(r"apps\darner\src\run.rs.furrvi-orig").is_file(), "the original is kept");
        assert_eq!(find_exe(&root), None);
        std::fs::write(root.join(r"target\release\darner.exe"), b"MZ").unwrap();
        assert!(find_exe(&root).unwrap().ends_with("darner.exe"));

        let dir = root.display().to_string();
        let b = CustomBuild { id: "bc".into(), name: "bc".into(), url: dir.clone(), dir, added_at: String::new(), branch: None, settings: Default::default() };
        assert!(is_imported(&b) && status(&b, None).imported);
        assert!(delete_files(&b).unwrap().contains("left it"));
        assert!(root.join(r"apps\darner\Cargo.toml").is_file(), "an imported folder stays");
    }

    #[test]
    fn window_fix_hooks_the_window_procedure_once() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join(WINDOW_FIX_FILE);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        let src = "fn keep_cursor(hwnd: HWND, active: bool) {\r\n}\r\nfn p() {\r\n    if (message == wm::WM_KEYDOWN || message == wm::WM_SYSKEYDOWN) && tell_launcher(wparam, lparam) {\r\n    }\r\n    match message {\r\n        wm::WM_INPUT => raw_mouse(lparam),\r\n        wm::WM_SETCURSOR if x && crate::modules::gameinput::controls().mouse => {\r\n        }\r\n    }\r\n}\r\n";
        std::fs::write(&f, src).unwrap();
        assert_eq!(apply_window_fix(t.path()), Ok("added"));
        let s = std::fs::read_to_string(&f).unwrap();
        assert!(s.contains("    furrvi_window_fix(hwnd, message, wparam);\r\n    if (message") && s.contains("fn furrvi_exclusive"));
        assert!(s.contains("WM_INPUT if !furrvi_mouse_free()") && !s.replace("\r\n", "").contains('\n'));
        assert_eq!(apply_window_fix(t.path()), Ok("already present"));
        std::fs::write(&f, "fn other() {}\n").unwrap();
        assert!(apply_window_fix(t.path()).is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "fn other() {}\n");
    }

    /// The fix on the custom build checked out on this PC (FURRVI_LIVE_FORK=<clone>), then `cargo build` there.
    #[test]
    #[ignore]
    fn live_window_fix_applies() {
        let Some(dir) = std::env::var_os("FURRVI_LIVE_FORK") else { return };
        println!("{:?}", apply_window_fix(Path::new(&dir)));
    }

    /// The launcher's own import + Build job on a folder on this PC (FURRVI_LIVE_IMPORT=<folder>), as the Build
    /// button runs it: `cargo test --lib live_import_builds -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_import_builds() {
        let Some(dir) = std::env::var_os("FURRVI_LIVE_IMPORT") else { return };
        let dir = local_source(&dir.to_string_lossy()).expect("not a fork's source folder");
        let d = dir.display().to_string();
        let b = CustomBuild { id: "live".into(), name: "live".into(), url: d.clone(), dir: d, added_at: String::new(), branch: None, settings: Default::default() };
        let log = std::env::temp_dir().join("furrvi-live-import.log");
        let _ = std::fs::remove_file(&log);
        println!("log: {}", log.display());
        let job = start_install(&b, log, false);
        let mut last = String::new();
        loop {
            let s = status(&b, Some(&job));
            if s.message != last {
                println!("[{}] {}", s.state, s.message);
                last = s.message.clone();
            }
            if s.state != "installing" {
                println!("{}", s.log_tail.join("\n"));
                assert_eq!(s.state, "ready", "{}", s.message);
                println!("exe: {:?}  trainer loader: {:?}", s.exe, s.trainer_loader);
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
    }

    #[test]
    fn loader_is_hooked_before_the_title_runs() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join(r"apps\victory\src\run.rs");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, "use std::path::Path;\r\npub fn run(exe: &Path) {\r\n    // SAFETY: x\r\n    let main = unsafe { Arc::new(image).spawn_main(dlls)? };\r\n}\r\n").unwrap();
        assert_eq!(apply_trainer_loader(t.path()), Ok("added"));
        let s = std::fs::read_to_string(&f).unwrap();
        let call = s.find("    load_host_dlls(image.base()").unwrap();
        assert!(call < s.find("spawn_main").unwrap(), "call goes right before the title starts");
        assert!(s.contains("fn load_host_dlls(base: usize, size: u64, exe: &Path)") && s.contains("VICTORY_LOAD_DLLS"));
        assert!(!s.contains("\r\r") && !s.replace("\r\n", "").contains('\n'), "line endings kept");
        assert_eq!(apply_trainer_loader(t.path()), Ok("already present"));
        std::fs::write(&f, "fn other() {}\n").unwrap();
        assert!(apply_trainer_loader(t.path()).is_err());
    }

    /// Real upstream VIctory (local checkout): clone it, add the loader, and type-check the app.
    /// Slow; run with `cargo test --lib live_upstream_loader -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_upstream_loader_compiles() {
        let src = Path::new(r"C:\Users\dev\Downloads\GTA\xcl-dev\victory-research");
        if !src.join(".git").is_dir() {
            return;
        }
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("victory");
        assert!(Command::new("git").args(["clone", "--depth", "1", "--", &src.display().to_string()]).arg(&dir).status().unwrap().success());
        assert_eq!(apply_trainer_loader(&dir), Ok("added"));
        let out = Command::new("cargo")
            .args(["check", "-p", "victory", "--quiet"])
            .current_dir(&dir)
            .env("CARGO_TARGET_DIR", src.join("target"))
            .output()
            .unwrap();
        eprintln!("{}", String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "the patched upstream does not compile");
    }

    #[test]
    fn delete_removes_the_clone_and_its_saves_only() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("builds").join("NV");
        std::fs::create_dir_all(dir.join(r".git\objects")).unwrap();
        let obj = dir.join(r".git\objects\ab");
        std::fs::write(&obj, "x").unwrap();
        let mut p = std::fs::metadata(&obj).unwrap().permissions();
        p.set_readonly(true);
        std::fs::set_permissions(&obj, p).unwrap();
        std::fs::create_dir_all(t.path().join(r"builds\NV-furrvi\data")).unwrap();
        std::fs::create_dir_all(t.path().join(r"builds\Other")).unwrap();
        let b = CustomBuild { id: "n".into(), name: "NV".into(), url: String::new(), dir: dir.display().to_string(), added_at: String::new(), branch: None, settings: Default::default() };
        let msg = delete_files(&b).unwrap();
        assert!(!dir.exists() && !t.path().join(r"builds\NV-furrvi").exists(), "{msg}");
        assert!(t.path().join(r"builds\Other").is_dir(), "neighbours stay");

        // a folder that isn't a build is never deleted
        let plain = t.path().join("Documents");
        std::fs::create_dir_all(&plain).unwrap();
        std::fs::write(plain.join("a.txt"), "keep").unwrap();
        let b2 = CustomBuild { dir: plain.display().to_string(), ..b };
        assert!(delete_files(&b2).unwrap().contains("left on disk"));
        assert!(plain.join("a.txt").is_file());
    }

    #[test]
    fn launch_script_parses_its_own_params() {
        let p = crate::launcher::probe::ScriptProbe::parse(Path::new("C:/x.ps1"), LAUNCH_SCRIPT);
        for n in ["Exe", "GameDir", "DataDir", "SyncTrainer", "DisplayMode", "WindowMode", "FsrQuality", "FsrSharpen", "Console", "FpsCounter"] {
            assert!(p.param(n).is_some(), "{n}");
        }
    }
}

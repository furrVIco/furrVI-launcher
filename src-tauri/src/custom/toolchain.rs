//! What a custom build needs on the player's PC, and installing it for them.
//!
//! A VIctory fork is compiled on this PC: Rust (cargo, through rustup) and Microsoft's C++ build tools (the MSVC
//! linker and the Windows SDK). When either is missing the launcher asks once, then installs both silently from
//! their official hosts. Git is optional: without it the source comes as GitHub's zip of the branch.

use serde::Serialize;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const RUSTUP_URL: &str = "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe";
const VS_BUILD_TOOLS_URL: &str = "https://aka.ms/vs/17/release/vs_BuildTools.exe";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tools {
    /// cargo.exe, if found (PATH, CARGO_HOME or the profile's .cargo\bin).
    pub cargo: Option<String>,
    /// The MSVC x64 compiler tools and a Windows SDK are installed.
    pub msvc: bool,
    /// git.exe, if found; without it the source is downloaded as a zip.
    pub git: Option<String>,
}

impl Tools {
    /// Something has to be installed before this PC can build.
    pub fn missing(&self) -> bool {
        self.cargo.is_none() || !self.msvc
    }
}

fn on_path(exe: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(exe)).find(|f| f.is_file()))
}

fn cargo_bin_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(h) = std::env::var_os("CARGO_HOME") {
        v.push(PathBuf::from(h).join("bin"));
    }
    if let Some(h) = std::env::var_os("USERPROFILE") {
        v.push(PathBuf::from(h).join(".cargo").join("bin"));
    }
    v
}

/// cargo even when the launcher started before rustup put it on PATH (it keeps the PATH it started with).
pub fn find_cargo() -> Option<PathBuf> {
    on_path("cargo.exe").or_else(|| cargo_bin_dirs().into_iter().map(|d| d.join("cargo.exe")).find(|f| f.is_file()))
}

pub fn find_git() -> Option<PathBuf> {
    on_path("git.exe").or_else(|| {
        ["ProgramFiles", "ProgramW6432", "LOCALAPPDATA"]
            .iter()
            .filter_map(|v| std::env::var_os(v))
            .flat_map(|d| [PathBuf::from(&d).join(r"Git\cmd\git.exe"), PathBuf::from(&d).join(r"Programs\Git\cmd\git.exe")])
            .find(|f| f.is_file())
    })
}

fn vswhere() -> Option<PathBuf> {
    let base = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    Some(base.join(r"Microsoft Visual Studio\Installer\vswhere.exe")).filter(|p| p.is_file())
}

fn windows_sdk() -> bool {
    let base = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    std::fs::read_dir(base.join(r"Windows Kits\10\Lib"))
        .map(|d| d.flatten().any(|e| e.path().join(r"um\x64\kernel32.lib").is_file()))
        .unwrap_or(false)
}

/// The C++ tools a build can use: an installed Visual Studio / Build Tools, or FurrVI's own unpacked copy
/// (`msvc.rs`, which needs its environment passed to cargo: `msvc_env`).
pub fn msvc_ready() -> bool {
    vs_msvc_ready() || super::msvc::installed().is_some()
}

/// The environment cargo needs for FurrVI's unpacked C++ tools; nothing when Visual Studio has them installed
/// (rustc finds those by itself).
pub fn msvc_env() -> Vec<(String, String)> {
    if vs_msvc_ready() {
        return vec![];
    }
    super::msvc::installed().map(|(root, m)| super::msvc::env(&root, &m)).unwrap_or_default()
}

/// Any Visual Studio (or Build Tools) with the x64 C++ tools, plus a Windows SDK.
fn vs_msvc_ready() -> bool {
    let Some(vw) = vswhere() else { return false };
    let mut cmd = Command::new(vw);
    cmd.args(["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"]);
    super::no_window(&mut cmd);
    let found = cmd.output().map(|o| o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().is_empty()).unwrap_or(false);
    found && windows_sdk()
}

pub fn check() -> Tools {
    Tools { cargo: find_cargo().map(|p| p.display().to_string()), msvc: msvc_ready(), git: find_git().map(|p| p.display().to_string()) }
}

/// Downloads `url` (HTTPS) to `dir\name`.
pub fn download(url: &str, dir: &Path, name: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let path = dir.join(name);
    let resp = crate::tierbuild::agent()?
        .get(url)
        .timeout(std::time::Duration::from_secs(60 * 60))
        .call()
        .map_err(|e| format!("Download of {url} failed: {e}"))?;
    let mut reader = resp.into_reader();
    let mut out = std::fs::File::create(&path).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    }
    Ok(path)
}

fn is_exe(p: &Path) -> bool {
    let mut h = [0u8; 2];
    std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut h)).is_ok() && &h == b"MZ"
}

/// Installs whatever of Rust and the C++ build tools is missing. `note` writes to the build log.
pub fn install(note: &dyn Fn(&str), log: &Path) -> Result<(), String> {
    let dir = std::env::temp_dir().join("FurrVI-buildtools");
    if !msvc_ready() {
        // first without the Visual Studio Installer (it fails on some PCs): Microsoft's packages, unpacked
        note("Getting Microsoft's C++ compiler and the Windows SDK (about 300 MB, no installer, no administrator prompt)…");
        match super::msvc::install(note) {
            Ok(_) => {}
            Err(e) => note(&format!("Unpacking the C++ tools failed ({e}); trying the Visual Studio Build Tools installer instead.")),
        }
    }
    if !msvc_ready() {
        note("Installing Microsoft C++ Build Tools (C++ workload + Windows SDK, a few GB; this takes a while)…");
        let vs = download(VS_BUILD_TOOLS_URL, &dir, "vs_BuildTools.exe")?;
        if !is_exe(&vs) {
            return Err("The Visual Studio Build Tools download is not a program.".into());
        }
        note("Windows asks for administrator permission now: the Build Tools installer needs it (accept the prompt).");
        let started = std::time::SystemTime::now();
        let code = run_vs_installer(&vs)?;
        // 3010: installed, a restart is suggested (not needed to build)
        if code != 0 && code != 3010 {
            for l in vs_installer_log_tail(started, 25) {
                note(&format!("installer log: {l}"));
            }
            return Err(vs_exit_message(code));
        }
        if !msvc_ready() {
            return Err("The Build Tools installer finished, but the C++ tools or Windows SDK are still missing.".into());
        }
        note("C++ Build Tools installed.");
    }
    if find_cargo().is_none() {
        note("Installing Rust (rustup, stable toolchain)…");
        let ri = download(RUSTUP_URL, &dir, "rustup-init.exe")?;
        if !is_exe(&ri) {
            return Err("The rustup download is not a program.".into());
        }
        let mut cmd = Command::new(&ri);
        cmd.args(["-y", "--no-modify-path", "--profile", "minimal", "--default-toolchain", "stable", "--default-host", "x86_64-pc-windows-msvc"]);
        super::run_logged(&mut cmd, log)?;
        // rustup normally adds .cargo\bin to the user's PATH; do it ourselves so a terminal finds cargo too
        let _ = add_cargo_to_user_path();
        if find_cargo().is_none() {
            return Err("rustup finished, but cargo.exe is still missing.".into());
        }
        note("Rust installed.");
    }
    Ok(())
}

/// The Build Tools installer's switches: the C++ workload with its recommended parts (MSVC x64 tools and a
/// Windows SDK). `--passive` shows its progress window and needs no clicks.
const VS_ARGS: [&str; 7] = ["--passive", "--wait", "--norestart", "--add", "Microsoft.VisualStudio.Workload.VCTools", "--includeRecommended", "--nocache"];

/// Runs the Build Tools installer elevated and returns its exit code. Its silent mode needs administrator
/// rights: started unelevated and windowless (as the launcher used to), it exited with code 1 on players'
/// PCs (2026-11-30). 1223: the player declined the Windows prompt.
fn run_vs_installer(vs: &Path) -> Result<i32, String> {
    let quoted: Vec<String> = VS_ARGS.iter().map(|a| format!("'{a}'")).collect();
    let script = format!(
        "$ErrorActionPreference='Stop'; try {{ $p = Start-Process -FilePath '{}' -ArgumentList @({}) -Verb RunAs -Wait -PassThru; exit $p.ExitCode }} catch {{ exit 1223 }}",
        vs.display().to_string().replace('\'', "''"),
        quoted.join(",")
    );
    let mut cmd = Command::new(crate::launcher::powershell_exe());
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script]);
    super::no_window(&mut cmd);
    let status = cmd.status().map_err(|e| format!("Could not start the Build Tools installer: {e}"))?;
    Ok(status.code().unwrap_or(-1))
}

pub fn vs_exit_message(code: i32) -> String {
    const MANUAL: &str = "Or install \"Desktop development with C++\" yourself from visualstudio.microsoft.com/visual-cpp-build-tools, then press Build again.";
    let why = match code {
        1223 => "Windows' administrator prompt was declined, so the Build Tools were not installed. Press Build again and accept it.".to_string(),
        1602 | 5004 => "The Build Tools installation was cancelled.".to_string(),
        1618 | 5005 => "Another installation is running (Windows Update or another installer). Wait for it to finish, then press Build again.".to_string(),
        5007 => "The Build Tools installer says this PC does not meet its requirements (Windows 10 1809 or newer, 64-bit).".to_string(),
        3015 | 1641 | 5100 => "Windows needs a restart before the Build Tools can install. Restart the PC, then press Build again.".to_string(),
        8006 => "The Visual Studio Installer is open or busy. Close it, then press Build again.".to_string(),
        _ => format!("The Build Tools installer exited with code {code} (its log is in the build log above). Restart the PC and press Build again."),
    };
    format!("{why} {MANUAL}")
}

/// The newest lines of the Visual Studio installer's own logs written since `since` (%TEMP%\dd_*.log),
/// error logs first: why an installation failed.
fn vs_installer_log_tail(since: std::time::SystemTime, n: usize) -> Vec<String> {
    let tmp = std::env::temp_dir();
    let mut logs: Vec<(bool, std::time::SystemTime, PathBuf)> = std::fs::read_dir(&tmp)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_lowercase();
                    let t = e.metadata().ok()?.modified().ok()?;
                    (name.starts_with("dd_") && name.ends_with(".log") && t >= since).then(|| (name.contains("error"), t, e.path()))
                })
                .collect()
        })
        .unwrap_or_default();
    logs.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let Some((_, _, p)) = logs.into_iter().find(|(_, _, p)| std::fs::metadata(p).is_ok_and(|m| m.len() > 0)) else { return vec![] };
    let text = std::fs::read(&p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let lines: Vec<String> = text.lines().filter(|l| !l.trim().is_empty()).map(|l| l.chars().take(300).collect()).collect();
    let mut out = vec![p.display().to_string()];
    out.extend(lines[lines.len().saturating_sub(n)..].iter().cloned());
    out
}

/// Puts `%USERPROFILE%\.cargo\bin` on the user's PATH (what rustup does without --no-modify-path),
/// through PowerShell's .NET call so the existing value is kept as it is.
fn add_cargo_to_user_path() -> Result<(), String> {
    let script = "$d = Join-Path $env:USERPROFILE '.cargo\\bin'; $p = [Environment]::GetEnvironmentVariable('Path','User'); \
                  if (-not $p) { $p = '' }; if (($p -split ';') -notcontains $d) { [Environment]::SetEnvironmentVariable('Path', (($p.TrimEnd(';') + ';' + $d).TrimStart(';')), 'User') }";
    let mut cmd = Command::new(crate::launcher::powershell_exe());
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    super::no_window(&mut cmd);
    cmd.status().map_err(|e| e.to_string()).map(|_| ())
}

/// PATH for cargo: its own bin folder first, so the rustup proxies (rustc, the repo's pinned toolchain) resolve.
pub fn build_path(cargo: &Path) -> std::ffi::OsString {
    let mut dirs: Vec<PathBuf> = cargo.parent().map(|p| vec![p.to_path_buf()]).unwrap_or_default();
    if let Some(p) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&p));
    }
    std::env::join_paths(dirs).unwrap_or_default()
}

/// The source without git: GitHub's zip of the branch (or the default branch), unpacked into `dir`
/// with its top folder stripped. Uses Windows' own tar.exe.
pub fn download_source(url: &str, branch: Option<&str>, dir: &Path, log: &Path) -> Result<(), String> {
    let (owner, repo) = super::parse_github_url(url)?;
    let zip_url = match branch {
        Some(b) => format!("https://api.github.com/repos/{owner}/{repo}/zipball/{b}"),
        None => format!("https://api.github.com/repos/{owner}/{repo}/zipball"),
    };
    let tmp = std::env::temp_dir().join("FurrVI-source");
    let zip = download(&zip_url, &tmp, &format!("{repo}.zip"))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let tar = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join(r"System32\tar.exe")).filter(|p| p.is_file()).unwrap_or_else(|| PathBuf::from("tar.exe"));
    let r = super::run_logged(Command::new(tar).args(["-xf"]).arg(&zip).args(["--strip-components=1", "-C"]).arg(dir), log);
    let _ = std::fs::remove_file(&zip);
    r?;
    std::fs::write(dir.join(super::SOURCE_MARKER), format!("{zip_url}\n")).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_means_rust_or_msvc() {
        let t = Tools { cargo: Some("c".into()), msvc: true, git: None };
        assert!(!t.missing(), "git is optional");
        assert!(Tools { cargo: None, ..t.clone() }.missing());
        assert!(Tools { msvc: false, ..t }.missing());
    }

    #[test]
    fn installer_codes_say_what_to_do() {
        assert!(vs_exit_message(1223).contains("declined"));
        assert!(vs_exit_message(1618).contains("Another installation"));
        assert!(vs_exit_message(1).contains("code 1") && vs_exit_message(1).contains("Desktop development with C++"));
        assert!(VS_ARGS.contains(&"--passive") && !VS_ARGS.contains(&"--quiet"));
    }

    #[test]
    fn cargo_path_goes_first() {
        let p = build_path(Path::new(r"C:\x\.cargo\bin\cargo.exe"));
        assert_eq!(std::env::split_paths(&p).next().unwrap(), PathBuf::from(r"C:\x\.cargo\bin"));
    }

    /// This dev PC has everything.
    #[test]
    #[ignore]
    fn live_check() {
        let t = check();
        eprintln!("{t:?}");
        assert!(!t.missing());
    }

    /// Real GitHub zip download + unpack. `cargo test --lib live_source -- --ignored`
    #[test]
    #[ignore]
    fn live_source_zip() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("r");
        download_source("https://github.com/furrVIco/furrVI-launcher", None, &d, &t.path().join("l.log")).unwrap();
        assert!(d.join("README.md").is_file() || d.join("package.json").is_file());
        assert!(d.join(crate::custom::SOURCE_MARKER).is_file());
    }
}

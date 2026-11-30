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

/// Any Visual Studio (or Build Tools) with the x64 C++ tools, plus a Windows SDK.
pub fn msvc_ready() -> bool {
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
        note("Installing Microsoft C++ Build Tools (C++ workload + Windows SDK, a few GB; this takes a while)…");
        let vs = download(VS_BUILD_TOOLS_URL, &dir, "vs_BuildTools.exe")?;
        if !is_exe(&vs) {
            return Err("The Visual Studio Build Tools download is not a program.".into());
        }
        let mut cmd = Command::new(&vs);
        cmd.args(["--quiet", "--wait", "--norestart", "--nocache", "--add", "Microsoft.VisualStudio.Workload.VCTools", "--includeRecommended"]);
        super::no_window(&mut cmd);
        let code = cmd.status().map_err(|e| format!("Could not start the Build Tools installer: {e}"))?.code().unwrap_or(-1);
        // 3010: installed, a restart is suggested (not needed to build)
        if code != 0 && code != 3010 {
            return Err(format!("The Build Tools installer exited with code {code}. Run it again, or install \"Desktop development with C++\" from visualstudio.microsoft.com/visual-cpp-build-tools."));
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

//! Microsoft's C++ compiler, linker and Windows SDK without the Visual Studio Installer ("portable MSVC").
//!
//! The Build Tools installer fails on some players' PCs (exit code 1 a few seconds in, 2026-11-30), so FurrVI takes
//! the same packages the installer would, straight from Microsoft's Visual Studio 2022 channel manifest
//! (aka.ms/vs/17/release/channel): the MSVC x64 tools as .vsix (zip) packages and the Windows SDK as .msi + .cab
//! files, each checked against the SHA-256 the manifest lists, unpacked into `%LOCALAPPDATA%\FurrVI\buildtools\msvc`
//! (.msi through `msiexec /a`, an administrative unpack that installs nothing). No administrator rights, nothing
//! registered with Windows. The same approach as mmozeiko's portable-msvc.py.
//!
//! A build then runs with that folder's PATH / INCLUDE / LIB (and VCINSTALLDIR, so rustc and the cc crate take the
//! tools from PATH instead of looking for an installed Visual Studio).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const CHANNEL_URL: &str = "https://aka.ms/vs/17/release/channel";
/// What the unpacked folder holds, written last: its presence means a complete install.
const MARKER: &str = "furrvi-msvc.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Installed {
    /// e.g. 14.44.35207 (the folder under VC\Tools\MSVC)
    pub msvc: String,
    /// e.g. 10.0.26100.0 (the folder under Windows Kits\10\bin)
    pub sdk: String,
    pub license: String,
}

pub fn root() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("FurrVI").join("buildtools").join("msvc"))
}

pub fn installed() -> Option<(PathBuf, Installed)> {
    let r = root()?;
    let m: Installed = serde_json::from_str(&std::fs::read_to_string(r.join(MARKER)).ok()?).ok()?;
    let link = r.join(format!(r"VC\Tools\MSVC\{}\bin\Hostx64\x64\link.exe", m.msvc));
    let kernel32 = r.join(format!(r"Windows Kits\10\Lib\{}\um\x64\kernel32.lib", m.sdk));
    (link.is_file() && kernel32.is_file()).then_some((r, m))
}

/// The environment a build needs to use the unpacked tools (what `vcvars64.bat` sets).
pub fn env(root: &Path, m: &Installed) -> Vec<(String, String)> {
    let vc = root.join(format!(r"VC\Tools\MSVC\{}", m.msvc));
    let kits = root.join(r"Windows Kits\10");
    let s = |p: PathBuf| p.display().to_string();
    let sdk = &m.sdk;
    let mut path = vec![vc.join(r"bin\Hostx64\x64"), kits.join(format!(r"bin\{sdk}\x64")), kits.join(format!(r"bin\{sdk}\x64\ucrt"))];
    if let Some(p) = std::env::var_os("PATH") {
        path.extend(std::env::split_paths(&p));
    }
    let include = [vc.join("include"), kits.join(format!(r"Include\{sdk}\ucrt")), kits.join(format!(r"Include\{sdk}\shared")), kits.join(format!(r"Include\{sdk}\um")), kits.join(format!(r"Include\{sdk}\winrt")), kits.join(format!(r"Include\{sdk}\cppwinrt"))];
    let lib = [vc.join(r"lib\x64"), kits.join(format!(r"Lib\{sdk}\ucrt\x64")), kits.join(format!(r"Lib\{sdk}\um\x64"))];
    let join = |v: &[PathBuf]| v.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(";");
    vec![
        ("PATH".into(), std::env::join_paths(path).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()),
        ("INCLUDE".into(), join(&include)),
        ("LIB".into(), join(&lib)),
        ("VCINSTALLDIR".into(), format!("{}\\", s(root.join("VC")))),
        ("VCToolsInstallDir".into(), format!("{}\\", s(vc.clone()))),
        ("VCToolsVersion".into(), m.msvc.clone()),
        ("WindowsSdkDir".into(), format!("{}\\", s(kits.clone()))),
        ("WindowsSDKVersion".into(), format!("{sdk}\\")),
        ("VSCMD_ARG_HOST_ARCH".into(), "x64".into()),
        ("VSCMD_ARG_TGT_ARCH".into(), "x64".into()),
        ("Platform".into(), "x64".into()),
    ]
}

fn get(url: &str) -> Result<Vec<u8>, String> {
    let resp = crate::tierbuild::agent()?.get(url).timeout(std::time::Duration::from_secs(30 * 60)).call().map_err(|e| format!("Download of {url} failed: {e}"))?;
    let mut v = Vec::new();
    resp.into_reader().read_to_end(&mut v).map_err(|e| format!("Download of {url} interrupted: {e}"))?;
    Ok(v)
}

/// Downloads a manifest payload into `dir\name` (kept from an earlier try when its SHA-256 matches).
fn fetch(payload: &Value, dir: &Path, name: &str) -> Result<PathBuf, String> {
    let url = payload["url"].as_str().ok_or("a payload without url")?;
    let want = payload["sha256"].as_str().unwrap_or_default().to_ascii_lowercase();
    if !url.starts_with("https://") {
        return Err(format!("{name}: not an https download"));
    }
    let path = dir.join(name);
    let hex = |b: &[u8]| Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    if let Ok(old) = std::fs::read(&path) {
        if !want.is_empty() && hex(&old) == want {
            return Ok(path);
        }
    }
    let data = get(url)?;
    if !want.is_empty() && hex(&data) != want {
        return Err(format!("{name}: the download does not match the SHA-256 Microsoft's manifest lists."));
    }
    std::fs::File::create(&path).and_then(|mut f| f.write_all(&data)).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    Ok(path)
}

/// `Microsoft.VisualStudio.Component.VC.14.44.17.14.x86.x64` → ("14.44", "14.44.17.14")
fn msvc_component(id: &str) -> Option<(String, String)> {
    let rest = id.strip_prefix("microsoft.visualstudio.component.vc.")?.strip_suffix(".x86.x64")?;
    let parts: Vec<&str> = rest.split('.').collect();
    (parts.len() >= 2 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))).then(|| (format!("{}.{}", parts[0], parts[1]), rest.to_string()))
}

/// `Microsoft.VisualStudio.Component.Windows11SDK.26100` → 26100
fn sdk_component(id: &str) -> Option<u32> {
    let rest = id.strip_prefix("microsoft.visualstudio.component.windows10sdk.").or_else(|| id.strip_prefix("microsoft.visualstudio.component.windows11sdk."))?;
    rest.parse().ok()
}

fn ver_key(v: &str) -> Vec<u32> {
    v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// The .cab files an SDK .msi names (32 hex characters + ".cab"), which `msiexec /a` reads beside it.
fn msi_cabs(msi: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(pos) = msi[i..].windows(4).position(|w| w == b".cab") {
        let at = i + pos;
        if at >= 32 {
            let name = &msi[at - 32..at + 4];
            if name[..32].iter().all(|c| c.is_ascii_hexdigit()) {
                let s = String::from_utf8_lossy(name).into_owned();
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
        i = at + 4;
    }
    out
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let dst = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_tree(&e.path(), &dst)?;
        } else {
            std::fs::copy(e.path(), dst)?;
        }
    }
    Ok(())
}

fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
}

/// A .vsix is a zip; its `Contents\` folder is what goes into the tools folder (Windows' own tar.exe unpacks zips).
fn unpack_vsix(vsix: &Path, out: &Path, scratch: &Path) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(scratch);
    std::fs::create_dir_all(scratch).map_err(|e| e.to_string())?;
    let tar = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join(r"System32\tar.exe")).filter(|p| p.is_file()).unwrap_or_else(|| PathBuf::from("tar.exe"));
    let mut cmd = Command::new(tar);
    cmd.arg("-xf").arg(vsix).arg("-C").arg(scratch);
    no_window(&mut cmd);
    let st = cmd.status().map_err(|e| format!("tar: {e}"))?;
    if !st.success() {
        return Err(format!("Could not unpack {}", vsix.display()));
    }
    let contents = scratch.join("Contents");
    if contents.is_dir() {
        copy_tree(&contents, out).map_err(|e| format!("Copying {}: {e}", vsix.display()))?;
    }
    let _ = std::fs::remove_dir_all(scratch);
    Ok(())
}

/// Downloads and unpacks MSVC x64 + the newest Windows SDK. `note` writes progress into the build log.
pub fn install(note: &dyn Fn(&str)) -> Result<Installed, String> {
    let out = root().ok_or("No %LOCALAPPDATA%.")?;
    let downloads = out.with_file_name("downloads");
    std::fs::create_dir_all(&downloads).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(out.join(MARKER));

    note("Reading Microsoft's Visual Studio 2022 package manifest…");
    let channel: Value = serde_json::from_slice(&get(CHANNEL_URL)?).map_err(|e| format!("channel manifest: {e}"))?;
    let items = channel["channelItems"].as_array().ok_or("channel manifest without channelItems")?;
    let item = |id: &str| items.iter().find(|x| x["id"].as_str() == Some(id));
    let vs = item("Microsoft.VisualStudio.Manifests.VisualStudio").ok_or("no Visual Studio manifest in the channel")?;
    let vs_url = vs["payloads"][0]["url"].as_str().ok_or("no Visual Studio manifest url")?;
    let license = item("Microsoft.VisualStudio.Product.BuildTools")
        .and_then(|t| t["localizedResources"].as_array()?.iter().find(|r| r["language"].as_str() == Some("en-us"))?["license"].as_str().map(String::from))
        .unwrap_or_default();
    let vsman: Value = serde_json::from_slice(&get(vs_url)?).map_err(|e| format!("Visual Studio manifest: {e}"))?;
    let mut packages: std::collections::HashMap<String, Vec<&Value>> = std::collections::HashMap::new();
    for p in vsman["packages"].as_array().ok_or("manifest without packages")? {
        if let Some(id) = p["id"].as_str() {
            packages.entry(id.to_ascii_lowercase()).or_default().push(p);
        }
    }
    // the newest toolset the installer offers (component VC.14.44.17.14 → "14.44")
    let (short, _) = packages.keys().filter_map(|k| msvc_component(k)).max_by_key(|(short, _)| ver_key(short)).ok_or("no MSVC tools in the manifest")?;
    let sdk_id = packages.keys().filter_map(|k| sdk_component(k).map(|n| (n, k.clone()))).max().map(|(_, k)| k).ok_or("no Windows SDK in the manifest")?;
    // its packages are named by the tools' own version (microsoft.vc.14.44.35207.tools...)
    let msvc_pkg_ver = packages
        .keys()
        .filter_map(|k| k.strip_prefix("microsoft.vc.")?.strip_suffix(".tools.hostx64.targetx64.base").map(String::from))
        .filter(|v| v.starts_with(&format!("{short}.")) && v.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())))
        .max_by_key(|v| ver_key(v))
        .ok_or("no MSVC x64 tools package in the manifest")?;
    note(&format!("MSVC {msvc_pkg_ver}, Windows SDK component {sdk_id}. Licence: {license}"));

    let v = &msvc_pkg_ver;
    let msvc_packages = [
        format!("microsoft.vc.{v}.crt.headers.base"),
        format!("microsoft.vc.{v}.crt.source.base"),
        format!("microsoft.vc.{v}.tools.hostx64.targetx64.base"),
        format!("microsoft.vc.{v}.tools.hostx64.targetx64.res.base"),
        format!("microsoft.vc.{v}.crt.x64.desktop.base"),
        format!("microsoft.vc.{v}.crt.x64.store.base"),
        format!("microsoft.vc.{v}.premium.tools.hostx64.targetx64.base"),
        format!("microsoft.vc.{v}.pgo.x64.base"),
        format!("microsoft.vc.{v}.asan.headers.base"),
        format!("microsoft.vc.{v}.asan.x64.base"),
    ];
    let scratch = downloads.join("unpack");
    for (n, id) in msvc_packages.iter().enumerate() {
        let Some(list) = packages.get(id) else { continue };
        let p = list.iter().find(|p| p["language"].as_str().map_or(true, |l| l.eq_ignore_ascii_case("en-us"))).copied().unwrap_or(list[0]);
        for payload in p["payloads"].as_array().into_iter().flatten() {
            let name = payload["fileName"].as_str().unwrap_or("package.vsix").rsplit(['\\', '/']).next().unwrap_or("package.vsix").to_string();
            note(&format!("MSVC {}/{}: {name}", n + 1, msvc_packages.len()));
            let file = fetch(payload, &downloads, &format!("{id}-{name}"))?;
            unpack_vsix(&file, &out, &scratch)?;
        }
    }

    // the SDK component depends on the package with the .msi installers
    let sdk = packages.get(&sdk_id).and_then(|l| l.first()).ok_or("Windows SDK component missing")?;
    let dep = sdk["dependencies"].as_object().and_then(|d| d.keys().next().cloned()).ok_or("Windows SDK component without its installers")?;
    let sdk_pkg = packages.get(&dep.to_ascii_lowercase()).and_then(|l| l.first()).ok_or("Windows SDK installers missing")?;
    let payloads = sdk_pkg["payloads"].as_array().ok_or("Windows SDK without payloads")?;
    // "Installers/<name>" (older manifests: "Installers\<name>")
    let by_name = |n: &str| payloads.iter().find(|p| p["fileName"].as_str().is_some_and(|f| f.replace('\\', "/").eq_ignore_ascii_case(&format!("Installers/{n}"))));
    let msis = [
        "Windows SDK for Windows Store Apps Tools-x86_en-us.msi",
        "Windows SDK for Windows Store Apps Headers-x86_en-us.msi",
        "Windows SDK for Windows Store Apps Headers OnecoreUap-x86_en-us.msi",
        "Windows SDK for Windows Store Apps Libs-x86_en-us.msi",
        "Universal CRT Headers Libraries and Sources-x86_en-us.msi",
        "Windows SDK Desktop Headers x64-x86_en-us.msi",
        "Windows SDK Desktop Headers x86-x86_en-us.msi",
        "Windows SDK OnecoreUap Headers x64-x86_en-us.msi",
        "Windows SDK Desktop Libs x64-x86_en-us.msi",
        "Windows SDK Desktop Tools x64-x86_en-us.msi",
    ];
    let sdk_dir = downloads.join("sdk");
    std::fs::create_dir_all(&sdk_dir).map_err(|e| e.to_string())?;
    let mut got = Vec::new();
    for (n, m) in msis.iter().enumerate() {
        let Some(p) = by_name(m) else { continue };
        note(&format!("Windows SDK {}/{}: {m}", n + 1, msis.len()));
        let file = fetch(p, &sdk_dir, m)?;
        let bytes = std::fs::read(&file).map_err(|e| e.to_string())?;
        for cab in msi_cabs(&bytes) {
            if let Some(cp) = by_name(&cab) {
                fetch(cp, &sdk_dir, &cab)?;
            }
        }
        got.push(file);
    }
    if got.is_empty() {
        return Err("No Windows SDK installers found in the manifest.".into());
    }
    note("Unpacking the Windows SDK (msiexec /a: unpacks only, installs nothing)…");
    for msi in &got {
        let mut cmd = Command::new("msiexec.exe");
        cmd.arg("/a").arg(msi).args(["/quiet", "/qn"]).arg(format!("TARGETDIR={}", out.display()));
        no_window(&mut cmd);
        let st = cmd.status().map_err(|e| format!("msiexec: {e}"))?;
        if !st.success() {
            let code = st.code().unwrap_or(-1);
            let hint = if code == 1618 { " (another installation is running; wait for it and press Build again)" } else { "" };
            return Err(format!("msiexec could not unpack {} (code {code}){hint}.", msi.file_name().unwrap_or_default().to_string_lossy()));
        }
    }
    // msiexec /a leaves a copy of each .msi in the target
    if let Ok(rd) = std::fs::read_dir(&out) {
        for e in rd.flatten() {
            if e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("msi")) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    let newest = |dir: PathBuf| -> Option<String> {
        std::fs::read_dir(dir).ok()?.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).max_by_key(|n| ver_key(n))
    };
    let msvc = newest(out.join(r"VC\Tools\MSVC")).ok_or("MSVC was not unpacked")?;
    let sdk = newest(out.join(r"Windows Kits\10\Lib")).ok_or("The Windows SDK was not unpacked")?;
    let m = Installed { msvc, sdk, license };
    std::fs::write(out.join(MARKER), serde_json::to_string_pretty(&m).unwrap_or_default()).map_err(|e| e.to_string())?;
    if installed().is_none() {
        return Err("The C++ tools were unpacked, but link.exe or the Windows SDK libraries are missing.".into());
    }
    let _ = std::fs::remove_dir_all(&downloads);
    note(&format!("C++ tools ready: MSVC {}, Windows SDK {} in {}", m.msvc, m.sdk, out.display()));
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_ids() {
        assert_eq!(msvc_component("microsoft.visualstudio.component.vc.14.44.17.14.x86.x64"), Some(("14.44".into(), "14.44.17.14".into())));
        assert_eq!(msvc_component("microsoft.visualstudio.component.vc.tools.x86.x64"), None);
        assert_eq!(sdk_component("microsoft.visualstudio.component.windows11sdk.26100"), Some(26100));
        assert_eq!(sdk_component("microsoft.visualstudio.component.windows10sdk"), None);
    }

    #[test]
    fn cabs_named_in_an_msi() {
        let mut msi = b"xx".to_vec();
        msi.extend_from_slice(b"0123456789abcdef0123456789ABCDEF.cab..");
        msi.extend_from_slice(b"not-a-cab-name-at-all-here-xxxxx.cab");
        assert_eq!(msi_cabs(&msi), vec!["0123456789abcdef0123456789ABCDEF.cab".to_string()]);
    }

    /// Real download (~300 MB) into %LOCALAPPDATA%\FurrVI\buildtools, then a tiny Rust program built with only
    /// those tools. `cargo test --lib live_portable_msvc -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_portable_msvc() {
        let m = install(&|s| eprintln!("{s}")).unwrap();
        let (r, m2) = installed().unwrap();
        assert_eq!(m, m2);
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("src")).unwrap();
        std::fs::write(t.path().join("Cargo.toml"), "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n").unwrap();
        std::fs::write(t.path().join("src/main.rs"), "fn main() { println!(\"ok\"); }\n").unwrap();
        let mut cmd = Command::new(crate::custom::toolchain::find_cargo().unwrap());
        cmd.args(["build", "--release", "-v"]).current_dir(t.path()).env("CARGO_TARGET_DIR", t.path().join("target"));
        for (k, v) in env(&r, &m) {
            cmd.env(k, v);
        }
        let o = cmd.output().unwrap();
        eprintln!("{}", String::from_utf8_lossy(&o.stderr));
        assert!(o.status.success());
    }
}

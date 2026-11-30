//! The launcher updating itself (2026-11-30) from the latest GitHub release of furrVIco/furrVI-launcher.
//!
//! - **Check:** the release's tag against this build's version; the asset is the NSIS setup
//!   (`FurrVI_<version>_x64-setup.exe`).
//! - **Update** (only after the player said yes): download the setup next to the system temp folder,
//!   check its size and the SHA-256 GitHub publishes for it, then run it with `/P /R` (a progress bar
//!   only, and the launcher starts again when it's done). The launcher closes itself so the setup can
//!   replace it.
//! - **Unchanged by the setup:** the launcher's settings, the builds and the saves (none of them live in
//!   the install folder).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use sha2::{Digest, Sha256};

pub const REPO: &str = "furrVIco/furrVI-launcher";
/// Each edition updates only from its own setup: `FurrVI_<v>_x64-setup.exe`, or `FurrVI-Win10_<v>_x64-setup.exe`
/// for the Windows 10 edition. The same release carries both.
pub const SETUP_PREFIX: &str = if cfg!(feature = "win10") { "furrvi-win10_" } else { "furrvi_" };
/// The edition's name, shown in Settings → Updates ("" for the normal launcher).
pub const EDITION: &str = if cfg!(feature = "win10") { "Windows 10" } else { "" };

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LauncherUpdate {
    /// This launcher's version, e.g. "1.0.8".
    pub current: String,
    /// The latest release's tag, e.g. "v1.0.9".
    pub latest: String,
    pub newer: bool,
    pub name: String,
    pub published_at: String,
    pub html_url: String,
    pub asset_name: String,
    pub asset_url: String,
    pub size: u64,
    /// The setup's SHA-256 as GitHub reports it (lowercase hex), when it does.
    pub sha256: Option<String>,
    /// "Windows 10" for the Windows 10 edition, else empty.
    pub edition: String,
}

fn parts(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).filter_map(|s| s.parse().ok()).collect()
}

/// Whether release tag `latest` ("v1.0.9") is newer than version `current` ("1.0.8").
pub fn is_newer(latest: &str, current: &str) -> bool {
    let (a, b) = (parts(latest), parts(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// Reads the release JSON GitHub returns for `releases/latest`.
pub fn from_release_json(v: &serde_json::Value, current: &str) -> Result<LauncherUpdate, String> {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    let assets = v.get("assets").and_then(|a| a.as_array()).cloned().unwrap_or_default();
    let setup = assets
        .iter()
        .find(|a| {
            a.get("name").and_then(|n| n.as_str()).is_some_and(|n| {
                let n = n.to_lowercase();
                n.ends_with("-setup.exe") && n.starts_with(SETUP_PREFIX)
            })
        })
        .ok_or("The latest launcher release has no setup to download.")?;
    let latest = s("tag_name");
    let sha256 = setup
        .get("digest")
        .and_then(|d| d.as_str())
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|h| h.to_ascii_lowercase());
    Ok(LauncherUpdate {
        current: current.to_string(),
        newer: is_newer(&latest, current),
        latest,
        name: s("name"),
        published_at: s("published_at"),
        html_url: s("html_url"),
        asset_name: setup.get("name").and_then(|x| x.as_str()).unwrap_or_default().into(),
        asset_url: setup.get("browser_download_url").and_then(|x| x.as_str()).unwrap_or_default().into(),
        size: setup.get("size").and_then(|x| x.as_u64()).unwrap_or(0),
        sha256,
        edition: EDITION.into(),
    })
}

pub fn check(current: &str) -> Result<LauncherUpdate, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let resp = crate::tierbuild::agent()?
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(30))
        .call();
    let resp = match resp {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => return Err("No launcher release is published yet.".into()),
        Err(ureq::Error::Status(403, _)) => return Err("GitHub refused the request (rate limit). Try again in a few minutes.".into()),
        Err(e) => return Err(format!("Could not reach GitHub: {e}")),
    };
    let text = resp.into_string().map_err(|e| format!("GitHub sent an unreadable answer: {e}"))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("GitHub sent an unreadable answer: {e}"))?;
    from_release_json(&v, current)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Downloads the setup into `dir` and checks it (size, SHA-256 when GitHub gives one, and that it is a
/// Windows program). Returns its path.
pub fn download(u: &LauncherUpdate, dir: &Path) -> Result<PathBuf, String> {
    if !u.asset_url.starts_with("https://github.com/") {
        return Err("The update's download link is not on GitHub.".into());
    }
    let safe_name = u.asset_name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if !safe_name || !u.asset_name.to_lowercase().ends_with(".exe") {
        return Err("The update's file name is not a FurrVI setup.".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let path = dir.join(&u.asset_name);
    let resp = crate::tierbuild::agent()?
        .get(&u.asset_url)
        .timeout(std::time::Duration::from_secs(30 * 60))
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;
    let mut reader = resp.into_reader();
    let mut out = std::fs::File::create(&path).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    let (mut hasher, mut got, mut buf) = (Sha256::new(), 0u64, vec![0u8; 1 << 20]);
    let mut first = Vec::new();
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        if first.len() < 2 {
            first.extend_from_slice(&buf[..n.min(2)]);
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
        got += n as u64;
    }
    drop(out);
    let fail = |msg: String| {
        let _ = std::fs::remove_file(&path);
        Err(msg)
    };
    if u.size > 0 && got != u.size {
        return fail(format!("The download stopped early ({got} of {} bytes). Try again.", u.size));
    }
    if first.as_slice() != b"MZ" {
        return fail("The download is not a Windows program.".into());
    }
    if let Some(want) = &u.sha256 {
        let have = hex(&hasher.finalize());
        if &have != want {
            return fail("The download doesn't match the checksum GitHub publishes for it. Nothing was installed.".into());
        }
    }
    Ok(path)
}

/// Starts the setup: a progress bar only (`/P`), and the launcher starts again afterwards (`/R`).
pub fn run_installer(setup: &Path) -> Result<(), String> {
    std::process::Command::new(setup)
        .args(["/P", "/R"])
        .spawn()
        .map(drop)
        .map_err(|e| format!("Could not start the update: {e}"))
}

/// Where updates are downloaded.
pub fn download_dir() -> PathBuf {
    std::env::temp_dir().join("FurrVI-update")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("v1.0.9", "1.0.8"));
        assert!(is_newer("v1.0.10", "1.0.9"));
        assert!(is_newer("v1.1.0", "1.0.99"));
        assert!(!is_newer("v1.0.8", "1.0.8"));
        assert!(!is_newer("v1.0.7", "1.0.8"));
    }

    #[test]
    fn picks_the_setup_and_its_checksum() {
        let v = serde_json::json!({
            "tag_name": "v1.0.9", "name": "FurrVI launcher v1.0.9", "published_at": "2026-11-30T05:00:00Z",
            "html_url": "https://github.com/furrVIco/furrVI-launcher/releases/tag/v1.0.9",
            "assets": [
                { "name": "low-end-pc.json", "browser_download_url": "https://github.com/x/low.json", "size": 10 },
                { "name": "FurrVI-Win10_1.0.9_x64-setup.exe", "size": 17000001,
                  "browser_download_url": "https://github.com/furrVIco/furrVI-launcher/releases/download/v1.0.9/FurrVI-Win10_1.0.9_x64-setup.exe",
                  "digest": "sha256:ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789" },
                { "name": "FurrVI_1.0.9_x64-setup.exe", "size": 17000000,
                  "browser_download_url": "https://github.com/furrVIco/furrVI-launcher/releases/download/v1.0.9/FurrVI_1.0.9_x64-setup.exe",
                  "digest": "sha256:ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789" }
            ]
        });
        let u = from_release_json(&v, "1.0.8").unwrap();
        assert!(u.newer);
        // each edition takes only its own setup from the shared release
        let want = if cfg!(feature = "win10") { "FurrVI-Win10_1.0.9_x64-setup.exe" } else { "FurrVI_1.0.9_x64-setup.exe" };
        assert_eq!(u.asset_name, want);
        assert_eq!(u.sha256.as_deref(), Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"));
        assert!(!from_release_json(&v, "1.0.9").unwrap().newer);
    }

    /// The real latest release (`cargo test -- --ignored live_`; needs the network).
    #[test]
    #[ignore]
    fn live_download_is_checked() {
        let mut u = check("0.0.1").unwrap();
        assert!(u.sha256.is_some(), "GitHub gave no checksum for {}", u.asset_name);
        let dir = tempfile::tempdir().unwrap();
        let p = download(&u, dir.path()).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().len(), u.size);
        // a wrong checksum is refused and the file removed
        u.sha256 = Some("0".repeat(64));
        assert!(download(&u, dir.path()).is_err());
        assert!(!dir.path().join(&u.asset_name).exists());
    }

    #[test]
    #[ignore]
    fn live_check_finds_the_setup() {
        let u = check("0.0.1").unwrap();
        assert!(u.newer && u.asset_name.ends_with("_x64-setup.exe") && u.size > 1_000_000, "{u:?}");
    }
}

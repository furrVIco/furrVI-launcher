//! DLSS unlock for older RTX cards: ShyVortex/dlss-unlocked (OptiScaler with the `dlssg_sm86`
//! frame-generation unlock). It is a proxy `dxgi.dll` placed next to the game executable, so for
//! HIGH it goes into the host's folder. FurrVI copies it from a folder the player downloaded and
//! extracted, records what it wrote, backs up anything it replaced, and can undo it.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const RELEASES_URL: &str = "https://github.com/ShyVortex/dlss-unlocked/releases";
const MANIFEST: &str = "furrvi-dlss-unlock.json";
const BACKUP_DIR: &str = "furrvi-dlss-unlock-backup";
/// Top-level files of the standalone package; `OptiScaler\` is copied as a folder.
const FILES: [&str; 4] = ["dxgi.dll", "OptiScaler.ini", "nvngx.dll_dlssnr.dll", "nvngx_dlssnr.dll"];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub files: Vec<String>,
    pub dirs: Vec<String>,
    pub backed_up: Vec<String>,
    pub source: String,
    pub installed_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnlockStatus {
    pub host_dir: String,
    /// Installed by FurrVI (manifest present).
    pub installed: Option<Installed>,
    /// A dxgi.dll / OptiScaler.ini FurrVI did not put there.
    pub foreign: bool,
    pub releases_url: String,
}

pub fn status(host_dir: &Path) -> UnlockStatus {
    let installed = std::fs::read(host_dir.join(MANIFEST)).ok().and_then(|b| serde_json::from_slice::<Installed>(&b).ok());
    let foreign = installed.is_none() && (host_dir.join("dxgi.dll").exists() || host_dir.join("OptiScaler.ini").exists());
    UnlockStatus { host_dir: host_dir.display().to_string(), installed, foreign, releases_url: RELEASES_URL.into() }
}

/// The extracted package root: `source` itself or one level down (zips often nest a folder).
pub fn package_root(source: &Path) -> Option<PathBuf> {
    let ok = |d: &Path| d.join("dxgi.dll").is_file() && d.join("OptiScaler.ini").is_file();
    if ok(source) {
        return Some(source.to_path_buf());
    }
    std::fs::read_dir(source).ok()?.flatten().map(|e| e.path()).find(|p| p.is_dir() && ok(p))
}

pub fn install(source: &Path, host_dir: &Path) -> Result<Installed, String> {
    if status(host_dir).installed.is_some() {
        return Err("DLSS unlock is already installed. Remove it first to reinstall.".into());
    }
    let root = package_root(source).ok_or_else(|| {
        format!("{} is not an extracted dlss-unlocked standalone package (no dxgi.dll + OptiScaler.ini).", source.display())
    })?;
    let backup = host_dir.join(BACKUP_DIR);
    let mut done = Installed { source: root.display().to_string(), installed_at: chrono::Local::now().to_rfc3339(), ..Default::default() };
    for f in FILES {
        let from = root.join(f);
        if !from.is_file() {
            continue;
        }
        let to = host_dir.join(f);
        if to.exists() {
            std::fs::create_dir_all(&backup).map_err(|e| e.to_string())?;
            std::fs::copy(&to, backup.join(f)).map_err(|e| format!("Could not back up {f}: {e}"))?;
            done.backed_up.push(f.into());
        }
        std::fs::copy(&from, &to).map_err(|e| format!("Could not copy {f}: {e}"))?;
        done.files.push(f.into());
    }
    let opti = root.join("OptiScaler");
    if opti.is_dir() {
        if host_dir.join("OptiScaler").exists() {
            return Err("An OptiScaler folder already exists next to the host; remove it first.".into());
        }
        crate::saves::copy_dir(&opti, &host_dir.join("OptiScaler")).map_err(|e| format!("Could not copy OptiScaler\\: {e}"))?;
        done.dirs.push("OptiScaler".into());
    }
    let ini = host_dir.join("OptiScaler.ini");
    if ini.is_file() {
        let text = std::fs::read_to_string(&ini).map_err(|e| e.to_string())?;
        std::fs::write(&ini, safe_ini(&text)).map_err(|e| e.to_string())?;
    }
    std::fs::write(host_dir.join(MANIFEST), serde_json::to_vec_pretty(&done).unwrap()).map_err(|e| e.to_string())?;
    Ok(done)
}

/// OptiScaler's overlay menu crashes the HIGH host on its first present (E_NOINTERFACE, then an
/// access violation); with it and the overlays off HIGH runs normally (tested 2026-11-29).
pub fn safe_ini(text: &str) -> String {
    let mut section = String::new();
    text.split_inclusive('\n')
        .map(|line| {
            let t = line.trim();
            if t.starts_with('[') && t.ends_with(']') {
                section = t[1..t.len() - 1].to_string();
            }
            let key = t.split('=').next().unwrap_or("").trim();
            let eol = &line[line.trim_end_matches(['\r', '\n']).len()..];
            match (section.as_str(), key) {
                ("Menu", "OverlayMenu") => format!("OverlayMenu=false{eol}"),
                ("Hotfix", "DisableOverlays") => format!("DisableOverlays=true{eol}"),
                _ => line.to_string(),
            }
        })
        .collect()
}

/// Deletes exactly what `install` wrote and puts back what it replaced.
pub fn remove(host_dir: &Path) -> Result<(), String> {
    let inst = status(host_dir).installed.ok_or("DLSS unlock was not installed by FurrVI.")?;
    for f in &inst.files {
        let p = host_dir.join(f);
        if p.exists() {
            std::fs::remove_file(&p).map_err(|e| format!("Could not remove {f}: {e}"))?;
        }
    }
    for d in &inst.dirs {
        let p = host_dir.join(d);
        if p.exists() {
            std::fs::remove_dir_all(&p).map_err(|e| format!("Could not remove {d}: {e}"))?;
        }
    }
    // OptiScaler writes its own log next to the host.
    let _ = std::fs::remove_file(host_dir.join("OptiScaler.log"));
    let backup = host_dir.join(BACKUP_DIR);
    for f in &inst.backed_up {
        std::fs::copy(backup.join(f), host_dir.join(f)).map_err(|e| format!("Could not restore {f}: {e}"))?;
    }
    let _ = std::fs::remove_dir_all(&backup);
    std::fs::remove_file(host_dir.join(MANIFEST)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_menu_is_turned_off() {
        let ini = "[Menu]\r\nOverlayMenu=auto\r\nScale=auto\r\n[Hotfix]\r\nDisableOverlays=auto\r\n[Other]\r\nOverlayMenu=auto\r\n";
        let out = safe_ini(ini);
        assert_eq!(out, "[Menu]\r\nOverlayMenu=false\r\nScale=auto\r\n[Hotfix]\r\nDisableOverlays=true\r\n[Other]\r\nOverlayMenu=auto\r\n");
        // The real package's ini has both keys.
        let real = Path::new(r"C:\Users\dev\Downloads\GTA\downloads\dlss-unlocked\extracted\OptiScaler.ini");
        if let Ok(t) = std::fs::read_to_string(real) {
            let s = safe_ini(&t);
            assert!(s.contains("OverlayMenu=false") && s.contains("DisableOverlays=true"));
            assert_eq!(s.len() - t.len(), "false".len() + "true".len() - 2 * "auto".len());
        }
    }

    #[test]
    fn install_and_remove_round_trip() {
        let t = tempfile::tempdir().unwrap();
        let pkg = t.path().join("dl").join("dlss-unlocked-standalone");
        std::fs::create_dir_all(pkg.join(r"OptiScaler\streamline")).unwrap();
        for f in ["dxgi.dll", "OptiScaler.ini", "nvngx_dlssnr.dll"] {
            std::fs::write(pkg.join(f), f).unwrap();
        }
        std::fs::write(pkg.join(r"OptiScaler\streamline\sl.dlss_g.dll"), b"x").unwrap();
        let host = t.path().join("release");
        std::fs::create_dir_all(&host).unwrap();
        std::fs::write(host.join("dxgi.dll"), b"original").unwrap();
        std::fs::write(host.join("furrvi-high.exe"), b"exe").unwrap();

        assert!(status(&host).foreign);
        // The nested folder of the zip is found from its parent.
        let inst = install(&t.path().join("dl"), &host).unwrap();
        assert_eq!(inst.files, ["dxgi.dll", "OptiScaler.ini", "nvngx_dlssnr.dll"]);
        assert_eq!(inst.backed_up, ["dxgi.dll"]);
        assert!(host.join(r"OptiScaler\streamline\sl.dlss_g.dll").is_file());
        assert!(status(&host).installed.is_some() && !status(&host).foreign);
        assert!(install(&pkg, &host).is_err(), "no double install");

        remove(&host).unwrap();
        assert_eq!(std::fs::read(host.join("dxgi.dll")).unwrap(), b"original");
        assert!(!host.join("OptiScaler.ini").exists() && !host.join("OptiScaler").exists());
        assert!(host.join("furrvi-high.exe").is_file());
        assert!(status(&host).installed.is_none());

        assert!(install(&t.path().join("nothing"), &host).is_err());
    }
}

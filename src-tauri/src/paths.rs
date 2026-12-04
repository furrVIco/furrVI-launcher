//! Install layout: every path FurrVI reads, derived from one GTA root.
//!
//! The layout mirrors `FurrVI\paths.ps1` and the two tier launchers. The launcher scripts
//! remain the authority for what they do with these paths; this module only finds files so
//! the app can validate them before calling a script.

use serde::Serialize;
use std::path::{Path, PathBuf};

pub const PACKAGE_REL: &str = r"xcl-dev\retail-runs\package-1.0.2.1";
pub const MID_LAUNCHER_REL: &str = r"cool_fox-release\strong3\Launch-Impressed-3436-SM-Frozen-1F30.ps1";
pub const MID_FROZEN_EXE_REL: &str =
    r"cool_fox-release\strong3\ab-current-1F30F1D5DB95\victory-fox-strong3-rt.exe";
pub const HIGH_LAUNCHER_REL: &str = r"victory-dev-v2\Launch-TrustNo1-1080p-SM-Trainer.ps1";
pub const HIGH_EXE_REL: &str =
    r"victory-dev-v2\trustno1-victory-nvidia\target\release\victory-fox-strong3-rt.exe";
pub const STREAMLINE_REL: &str = r"victory-dev-v2\trustno1-victory-nvidia\nvidia-sdk\Streamline\bin\x64";
pub const RUNS_REL: &str = r"victory-dev-v2\runs";

/// The executable name both tiers must keep (the NVIDIA Smooth Motion profile matches it).
pub const GAME_EXE_NAME: &str = "victory-fox-strong3-rt.exe";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallLayout {
    pub gta_root: PathBuf,
    pub furrvi_dir: PathBuf,
    pub package_dir: PathBuf,
}

impl InstallLayout {
    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        let gta_root = root.into();
        Self {
            furrvi_dir: gta_root.join("FurrVI"),
            package_dir: gta_root.join(PACKAGE_REL),
            gta_root,
        }
    }

    pub fn with_overrides(root: impl Into<PathBuf>, furrvi: Option<PathBuf>, package: Option<PathBuf>) -> Self {
        let mut l = Self::from_root(root);
        if let Some(f) = furrvi {
            l.furrvi_dir = f;
        }
        if let Some(p) = package {
            l.package_dir = p;
        }
        l
    }

    pub fn mid_launcher(&self) -> PathBuf {
        self.gta_root.join(MID_LAUNCHER_REL)
    }
    pub fn mid_frozen_exe(&self) -> PathBuf {
        self.gta_root.join(MID_FROZEN_EXE_REL)
    }
    pub fn high_launcher(&self) -> PathBuf {
        self.gta_root.join(HIGH_LAUNCHER_REL)
    }
    pub fn high_exe(&self) -> PathBuf {
        self.gta_root.join(HIGH_EXE_REL)
    }
    pub fn streamline_dir(&self) -> PathBuf {
        self.gta_root.join(STREAMLINE_REL)
    }
    pub fn runs_dir(&self) -> PathBuf {
        self.gta_root.join(RUNS_REL)
    }
    pub fn viper_exe(&self) -> PathBuf {
        self.gta_root.join(r"viper\app\viper.exe")
    }
    pub fn sync_trainer_script(&self) -> PathBuf {
        self.furrvi_dir.join("Sync-Trainer.ps1")
    }
    /// Sync-Trainer.ps1 where it is the developer's (FurrVI-dev beside the FurrVI folder). On a player's PC a
    /// script of that name (one a tool wrote, say) is never run: the menu comes from this launcher's own copy.
    pub fn dev_sync_script(&self) -> Option<PathBuf> {
        let dev = self.furrvi_dir.parent().map(|p| p.join("FurrVI-dev"))?;
        Some(self.sync_trainer_script()).filter(|s| s.is_file() && dev.is_dir())
    }
    pub fn paths_script(&self) -> PathBuf {
        self.furrvi_dir.join("paths.ps1")
    }
    pub fn dist_asi(&self) -> PathBuf {
        self.dist_file(r"shvi\plugins\trainer.asi")
    }
    pub fn dist_dll(&self) -> PathBuf {
        self.dist_file(r"mods\viper_trainer.dll")
    }
    /// A trainer file from `FurrVI\dist` (the developer's tree), else the copy this launcher carries
    /// (players' installs have no `FurrVI\dist`).
    fn dist_file(&self, rel: &str) -> PathBuf {
        let dev = self.furrvi_dir.join("dist").join(rel);
        if dev.is_file() {
            return dev;
        }
        crate::tierbuild::bundled().map(|b| b.join(rel)).filter(|p| p.is_file()).unwrap_or(dev)
    }
    pub fn package_exe(&self) -> PathBuf {
        self.package_dir.join("game_scarlett_master.exe")
    }
    pub fn package_viper(&self) -> PathBuf {
        self.package_dir.join("game_scarlett_master.viper")
    }
    pub fn package_viper_toml(&self) -> PathBuf {
        self.package_dir.join("viper.toml")
    }
    pub fn package_asi(&self) -> PathBuf {
        self.package_dir.join(r"shvi\plugins\trainer.asi")
    }
    pub fn package_dll(&self) -> PathBuf {
        self.package_dir.join(r"mods\viper_trainer.dll")
    }
    pub fn shvi_core(&self) -> PathBuf {
        self.package_dir.join(r"shvi\shvi_core.dll")
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileCheck {
    pub label: String,
    pub path: String,
    pub present: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageValidation {
    pub path: String,
    pub valid: bool,
    pub files: Vec<FileCheck>,
    pub message: String,
}

fn check(label: &str, path: &Path) -> FileCheck {
    FileCheck { label: label.to_string(), path: path.display().to_string(), present: path.is_file() }
}

/// A package is accepted only when both the executable and its `.viper` image are present.
pub fn validate_package(dir: &Path) -> PackageValidation {
    // the .viper is made by the Viper patch on the first launch, so a fresh game folder has none yet
    let required = [check("game_scarlett_master.exe", &dir.join("game_scarlett_master.exe"))];
    let optional = [
        check("game_scarlett_master.viper", &dir.join("game_scarlett_master.viper")),
        check(r"shvi\shvi_core.dll", &dir.join(r"shvi\shvi_core.dll")),
        check(r"shvi\plugins\trainer.asi", &dir.join(r"shvi\plugins\trainer.asi")),
        check(r"mods\viper_trainer.dll", &dir.join(r"mods\viper_trainer.dll")),
    ];
    let valid = dir.is_dir() && required.iter().all(|f| f.present);
    let message = if !dir.is_dir() {
        "Folder not found.".to_string()
    } else if valid {
        "Game package found.".to_string()
    } else {
        let missing: Vec<_> = required.iter().filter(|f| !f.present).map(|f| f.label.clone()).collect();
        format!("Missing {}.", missing.join(" and "))
    };
    PackageValidation {
        path: dir.display().to_string(),
        valid,
        files: required.into_iter().chain(optional).collect(),
        message,
    }
}

/// Given a folder the user picked, find the GTA root it belongs to: the folder itself, or an
/// ancestor that holds the known package. Accepts a package folder too.
pub fn root_from_selection(selected: &Path) -> Option<PathBuf> {
    for dir in selected.ancestors() {
        if validate_package(&dir.join(PACKAGE_REL)).valid {
            return Some(dir.to_path_buf());
        }
    }
    None
}

/// Candidate GTA roots, most specific first: the configured root, the folders above the
/// running launcher, and `%USERPROFILE%\Downloads\GTA`.
pub fn candidate_roots(configured: Option<&Path>, exe: Option<&Path>, userprofile: Option<&Path>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut push = |p: PathBuf| {
        if !out.iter().any(|q| same_path(q, &p)) {
            out.push(p);
        }
    };
    if let Some(c) = configured {
        push(c.to_path_buf());
    }
    if let Some(e) = exe {
        for a in e.ancestors().skip(1).take(8) {
            push(a.to_path_buf());
        }
    }
    if let Some(u) = userprofile {
        push(u.join(r"Downloads\GTA"));
    }
    out
}

pub fn detect_root(configured: Option<&Path>) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok();
    let profile = std::env::var_os("USERPROFILE").map(PathBuf::from);
    candidate_roots(configured, exe.as_deref(), profile.as_deref())
        .into_iter()
        .find(|r| validate_package(&r.join(PACKAGE_REL)).valid)
}

/// Case-insensitive, separator-insensitive path comparison (Windows semantics).
pub fn same_path(a: &Path, b: &Path) -> bool {
    normalize(a) == normalize(b)
}

pub fn normalize(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\");
    s.trim_end_matches('\\').to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_paths_ps1() {
        let l = InstallLayout::from_root(r"C:\G");
        assert_eq!(l.package_dir, PathBuf::from(r"C:\G\xcl-dev\retail-runs\package-1.0.2.1"));
        assert_eq!(l.dist_asi(), PathBuf::from(r"C:\G\FurrVI\dist\shvi\plugins\trainer.asi"));
        assert_eq!(l.dist_dll(), PathBuf::from(r"C:\G\FurrVI\dist\mods\viper_trainer.dll"));
        assert!(l.high_exe().ends_with(GAME_EXE_NAME));
        assert!(l.mid_frozen_exe().ends_with(GAME_EXE_NAME));
    }

    #[test]
    fn package_validation_requires_the_exe_only() {
        // a fresh game folder has no .viper until the first launch patches it (public installs)
        let t = tempfile::tempdir().unwrap();
        let v = validate_package(t.path());
        assert!(!v.valid);
        assert!(v.message.contains("game_scarlett_master.exe"));
        std::fs::write(t.path().join("game_scarlett_master.exe"), b"x").unwrap();
        assert!(validate_package(t.path()).valid);
        assert!(v.files.iter().any(|f| f.label == "game_scarlett_master.viper"));
        assert!(!validate_package(&t.path().join("nope")).valid);
    }

    #[test]
    fn root_from_selection_walks_up() {
        let t = tempfile::tempdir().unwrap();
        let pkg = t.path().join(PACKAGE_REL);
        std::fs::create_dir_all(&pkg).unwrap();
        std::fs::write(pkg.join("game_scarlett_master.exe"), b"x").unwrap();
        std::fs::write(pkg.join("game_scarlett_master.viper"), b"x").unwrap();
        assert!(same_path(&root_from_selection(t.path()).unwrap(), t.path()));
        assert!(same_path(&root_from_selection(&pkg).unwrap(), t.path()));
        let other = tempfile::tempdir().unwrap();
        assert!(root_from_selection(other.path()).is_none());
    }

    #[test]
    fn same_path_ignores_case_and_slashes() {
        assert!(same_path(Path::new(r"C:\A\b\"), Path::new("c:/a/B")));
        assert!(!same_path(Path::new(r"C:\A"), Path::new(r"C:\AB")));
    }

    #[test]
    fn candidates_are_deduplicated() {
        let c = candidate_roots(Some(Path::new(r"C:\G")), Some(Path::new(r"C:\G\FurrVI\launcher\x.exe")), Some(Path::new(r"C:\U")));
        assert_eq!(c[0], PathBuf::from(r"C:\G"));
        assert_eq!(c.iter().filter(|p| same_path(p, Path::new(r"C:\G"))).count(), 1);
        assert!(c.contains(&PathBuf::from(r"C:\U\Downloads\GTA")));
    }
}

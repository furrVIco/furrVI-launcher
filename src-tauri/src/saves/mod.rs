//! Game saves: where each build reads them, listing slots, and importing a save folder.
//!
//! Every build keeps the title's data under `<data>\7952987A`. Saves live in
//! `saves\<user>\<container>\<Slot>~<hash>\v<N>\{0,1,manifest}`; a "container" is the folder that
//! holds the slot folders (`SARC0000~…` save slots, `Player~…`, `SettingsProfileSettings~…`).

pub mod edit;
pub mod inspect;

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveSlot {
    /// Folder name, e.g. `SARC0002~f3a9b2e1a0576930`.
    pub folder: String,
    /// "save" (SARC slots), "profile" (Player), "settings" or "other".
    pub kind: String,
    pub label: String,
    /// Highest `v<N>` revision present.
    pub revision: u32,
    pub size: u64,
    pub modified: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveLocation {
    /// "mid", "mid-latest", "high" or "custom:<id>".
    pub id: String,
    pub label: String,
    /// How this build uses the saves.
    pub note: String,
    /// The data folder the build points VICTORY_DATA_DIR at.
    pub data_dir: String,
    pub container: Option<String>,
    pub slots: Vec<SaveSlot>,
    /// Whether FurrVI may import into it.
    pub importable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub target: String,
    pub copied: Vec<String>,
    pub backup: Option<String>,
}

fn is_slot_name(name: &str) -> bool {
    let Some((head, hash)) = name.split_once('~') else { return false };
    !hash.is_empty() && hash.chars().all(|c| c.is_ascii_hexdigit()) && (head.starts_with("SARC") || head == "Player" || head == "SettingsProfileSettings")
}

fn slot_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).filter(|e| e.path().is_dir() && is_slot_name(&e.file_name().to_string_lossy())).map(|e| e.path()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// The save container inside `dir`: `dir` itself or the first descendant (up to 6 levels) that
/// holds slot folders. Accepts a data folder, `7952987A`, `saves`, a user or container folder, or
/// one slot folder (`SARC0015~…`, `Player~…`): then the folder holding it.
pub fn find_container(dir: &Path) -> Option<PathBuf> {
    if dir.file_name().is_some_and(|n| is_slot_name(&n.to_string_lossy())) {
        if let Some(parent) = dir.parent().filter(|p| !slot_dirs(p).is_empty()) {
            return Some(parent.to_path_buf());
        }
    }
    fn walk(d: &Path, depth: u32) -> Option<PathBuf> {
        if !slot_dirs(d).is_empty() {
            return Some(d.to_path_buf());
        }
        if depth == 0 {
            return None;
        }
        let mut kids: Vec<PathBuf> = std::fs::read_dir(d).ok()?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
        // the game's own `saves` first; copies such as `bench-save-backup` last, so they never
        // stand in for the live saves just because they sort earlier
        kids.sort_by_key(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            (n.contains("backup") || n.contains("bak"), n != "saves", n)
        });
        kids.iter().find_map(|k| walk(k, depth - 1))
    }
    walk(dir, 6)
}

fn dir_stats(dir: &Path) -> (u64, Option<std::time::SystemTime>) {
    let mut size = 0;
    let mut newest = None;
    for e in walkdir(dir) {
        if let Ok(m) = e.metadata() {
            if m.is_file() {
                size += m.len();
                let t = m.modified().ok();
                if t > newest {
                    newest = t;
                }
            }
        }
    }
    (size, newest)
}

fn walkdir(dir: &Path) -> Vec<std::fs::DirEntry> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                if e.path().is_dir() {
                    stack.push(e.path());
                }
                out.push(e);
            }
        }
    }
    out
}

pub fn list_slots(container: &Path) -> Vec<SaveSlot> {
    slot_dirs(container)
        .into_iter()
        .map(|p| {
            let folder = p.file_name().unwrap().to_string_lossy().into_owned();
            let head = folder.split('~').next().unwrap_or("").to_string();
            let (kind, label) = if let Some(n) = head.strip_prefix("SARC") {
                ("save", format!("Save slot {}", n.parse::<u32>().map(|n| n.to_string()).unwrap_or_else(|_| n.to_string())))
            } else if head == "Player" {
                ("profile", "Player profile".to_string())
            } else if head == "SettingsProfileSettings" {
                ("settings", "Profile settings".to_string())
            } else {
                ("other", head.clone())
            };
            let revision = std::fs::read_dir(&p)
                .map(|rd| rd.flatten().filter_map(|e| e.file_name().to_string_lossy().strip_prefix('v').and_then(|n| n.parse::<u32>().ok())).max().unwrap_or(0))
                .unwrap_or(0);
            let (size, newest) = dir_stats(&p);
            SaveSlot {
                folder,
                kind: kind.into(),
                label,
                revision,
                size,
                modified: newest.map(|t| chrono::DateTime::<chrono::Local>::from(t).to_rfc3339()),
            }
        })
        .collect()
}

pub fn location(id: &str, label: &str, note: &str, data_dir: &Path, importable: bool) -> SaveLocation {
    let container = find_container(data_dir);
    SaveLocation {
        id: id.into(),
        label: label.into(),
        note: note.into(),
        data_dir: data_dir.display().to_string(),
        slots: container.as_deref().map(list_slots).unwrap_or_default(),
        container: container.map(|c| c.display().to_string()),
        importable,
    }
}

/// The container to write into: the existing one, or the standard path under `data_dir`.
pub fn target_container(data_dir: &Path) -> PathBuf {
    find_container(data_dir).unwrap_or_else(|| data_dir.join(r"7952987A\saves\0009000000000001\00000000-0000-0000-0000-00007952987a"))
}

pub fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &to)?;
        } else {
            std::fs::copy(e.path(), &to)?;
        }
    }
    Ok(())
}

/// Copies every slot folder of `source` into `target_data`'s container, replacing slots with the
/// same name and keeping the others. The whole existing container is backed up first.
pub fn import(source: &Path, target_data: &Path, backup_root: &Path, target_id: &str) -> Result<ImportResult, String> {
    let src = find_container(source).ok_or_else(|| format!("No GTA VI save slots (SARC…, Player…) were found in {}.", source.display()))?;
    let dst = target_container(target_data);
    if src == dst {
        return Err("That folder is already this build's save folder.".into());
    }
    let backup = if dst.is_dir() {
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let b = backup_root.join(format!("{}-{stamp}", target_id.replace(':', "-")));
        copy_dir(&dst, &b).map_err(|e| format!("Could not back up the current saves: {e}"))?;
        Some(b.display().to_string())
    } else {
        None
    };
    std::fs::create_dir_all(&dst).map_err(|e| e.to_string())?;
    let mut copied = Vec::new();
    for slot in slot_dirs(&src) {
        let name = slot.file_name().unwrap();
        let to = dst.join(name);
        if to.exists() {
            std::fs::remove_dir_all(&to).map_err(|e| format!("Could not replace {}: {e}", to.display()))?;
        }
        copy_dir(&slot, &to).map_err(|e| format!("Could not copy {}: {e}", slot.display()))?;
        copied.push(name.to_string_lossy().into_owned());
    }
    Ok(ImportResult { target: dst.display().to_string(), copied, backup })
}

// ---- slot management -------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBackup {
    /// Folder name under the backup root, e.g. `high-20261129-101500` or `high-removed-…`.
    pub name: String,
    /// The save location it came from (`mid`, `high`, `custom-<id>`).
    pub target: String,
    pub created: Option<String>,
    pub path: String,
    pub slots: Vec<SaveSlot>,
}

fn stamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

/// Copies a location's whole container to `<backup_root>\<target>-<stamp>`.
pub fn backup(target_data: &Path, backup_root: &Path, target_id: &str) -> Result<String, String> {
    let src = find_container(target_data).ok_or("This build has no saves yet.")?;
    let b = backup_root.join(format!("{}-{}", target_id.replace(':', "-"), stamp()));
    copy_dir(&src, &b).map_err(|e| format!("Could not back up the saves: {e}"))?;
    Ok(b.display().to_string())
}

/// Every backup FurrVI made, newest first.
pub fn list_backups(backup_root: &Path) -> Vec<SaveBackup> {
    let mut v: Vec<SaveBackup> = std::fs::read_dir(backup_root)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    // `<target>-YYYYMMDD-HHMMSS` or `<target>-removed-YYYYMMDD-HHMMSS`.
                    let parts: Vec<&str> = name.rsplitn(3, '-').collect();
                    let target = if parts.len() == 3 { parts[2].trim_end_matches("-removed").to_string() } else { name.clone() };
                    let path = e.path();
                    let container = find_container(&path).unwrap_or_else(|| path.clone());
                    SaveBackup {
                        created: e.metadata().ok().and_then(|m| m.modified().ok()).map(|t| chrono::DateTime::<chrono::Local>::from(t).to_rfc3339()),
                        slots: list_slots(&container),
                        path: path.display().to_string(),
                        name,
                        target,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.created.cmp(&a.created));
    v
}

/// A slot folder directly inside `container`, refusing anything that is not a slot name.
fn slot_in(container: &Path, slot: &str) -> Result<PathBuf, String> {
    if !is_slot_name(slot) {
        return Err(format!("\"{slot}\" is not a save slot."));
    }
    let p = container.join(slot);
    if p.is_dir() { Ok(p) } else { Err(format!("{slot} is not in {}.", container.display())) }
}

/// The folder of `slot` in the save container of `data`, for reading.
pub fn slot_path(data: &Path, slot: &str) -> Result<PathBuf, String> {
    let container = find_container(data).ok_or("This build has no saves.")?;
    slot_in(&container, slot)
}

/// Copies one slot from `source_data` into `target_data`, replacing a slot of the same name.
/// The target's container is backed up first when it exists.
pub fn copy_slot(source_data: &Path, slot: &str, target_data: &Path, backup_root: &Path, target_id: &str) -> Result<ImportResult, String> {
    let src_container = find_container(source_data).ok_or("The source has no saves.")?;
    let src = slot_in(&src_container, slot)?;
    let dst = target_container(target_data);
    if src_container == dst {
        return Err("Source and target are the same save folder.".into());
    }
    let backup = if dst.is_dir() { Some(backup(target_data, backup_root, target_id)?) } else { None };
    std::fs::create_dir_all(&dst).map_err(|e| e.to_string())?;
    let to = dst.join(slot);
    if to.exists() {
        std::fs::remove_dir_all(&to).map_err(|e| format!("Could not replace {}: {e}", to.display()))?;
    }
    copy_dir(&src, &to).map_err(|e| format!("Could not copy {slot}: {e}"))?;
    Ok(ImportResult { target: dst.display().to_string(), copied: vec![slot.to_string()], backup })
}

/// Takes one slot out of a build: it is moved into `<target>-removed-<stamp>`, not deleted.
pub fn remove_slot(target_data: &Path, slot: &str, backup_root: &Path, target_id: &str) -> Result<String, String> {
    let container = find_container(target_data).ok_or("This build has no saves.")?;
    let src = slot_in(&container, slot)?;
    let dir = backup_root.join(format!("{}-removed-{}", target_id.replace(':', "-"), stamp()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let to = dir.join(slot);
    // Same volume: a move. Otherwise copy, then remove the original.
    if std::fs::rename(&src, &to).is_err() {
        copy_dir(&src, &to).map_err(|e| format!("Could not set {slot} aside: {e}"))?;
        std::fs::remove_dir_all(&src).map_err(|e| format!("Copied {slot} aside but could not remove it: {e}"))?;
    }
    Ok(to.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picked_slot_folder_means_its_container() {
        let t = tempfile::tempdir().unwrap();
        let c = t.path().join("my saves");
        for name in ["SARC0015~f3ad35e1a05a7da0", "Player~333dc56ddffd8ea0", "SettingsProfileSettings~0b4e25fca06268d0"] {
            std::fs::create_dir_all(c.join(name).join("v7")).unwrap();
        }
        assert_eq!(find_container(&c).unwrap(), c);
        assert_eq!(find_container(&c.join("SARC0015~f3ad35e1a05a7da0")).unwrap(), c);
        assert_eq!(find_container(&c.join("Player~333dc56ddffd8ea0")).unwrap(), c);
        assert_eq!(find_container(t.path()).unwrap(), c);
    }

    #[test]
    fn live_saves_win_over_a_backup_that_sorts_first() {
        let t = tempfile::tempdir().unwrap();
        let tail = r"0009000000000001\00000000-0000-0000-0000-00007952987a\SARC0004~f3a9b8e1a0577362\v1";
        let base = t.path().join("data").join("7952987A");
        std::fs::create_dir_all(base.join("bench-save-backup").join("saves").join(tail)).unwrap();
        std::fs::create_dir_all(base.join("saves").join(tail)).unwrap();
        let live = base.join(r"saves\0009000000000001\00000000-0000-0000-0000-00007952987a");
        assert_eq!(find_container(&t.path().join("data")).unwrap(), live);
        assert_eq!(target_container(&t.path().join("data")), live);
    }

    #[test]
    fn slot_management_keeps_everything_recoverable() {
        let t = tempfile::tempdir().unwrap();
        let (a, b, backups) = (t.path().join("a"), t.path().join("b"), t.path().join("backups"));
        for (root, rev) in [(&a, 2u32), (&b, 5)] {
            for name in ["SARC0001~aa", "SARC0015~bb", "Player~cc"] {
                let v = root.join(r"7952987A\saves\0009000000000001\00000000-0000-0000-0000-00007952987a").join(name).join(format!("v{rev}"));
                std::fs::create_dir_all(&v).unwrap();
                std::fs::write(v.join("0"), [rev as u8]).unwrap();
            }
        }
        // Copy one slot a -> b: only that slot changes, b is backed up first.
        let r = copy_slot(&a, "SARC0015~bb", &b, &backups, "high").unwrap();
        let cb = find_container(&b).unwrap();
        assert!(cb.join(r"SARC0015~bb\v2").is_dir() && !cb.join(r"SARC0015~bb\v5").exists());
        assert!(cb.join(r"SARC0001~aa\v5").is_dir(), "other slots untouched");
        assert!(Path::new(r.backup.as_ref().unwrap()).join(r"SARC0015~bb\v5").is_dir());
        // Path tricks are refused.
        assert!(copy_slot(&a, r"..\x", &b, &backups, "high").is_err());
        assert!(remove_slot(&b, "SARC0001~aa\\..", &backups, "high").is_err());
        // Remove sets the slot aside.
        let aside = remove_slot(&b, "SARC0001~aa", &backups, "high").unwrap();
        assert!(!cb.join("SARC0001~aa").exists() && Path::new(&aside).join("v5").is_dir());
        // Manual backup, then the list shows both with their slots and target.
        backup(&b, &backups, "high").unwrap();
        let list = list_backups(&backups);
        assert!(list.len() >= 2);
        assert!(list.iter().all(|x| x.target == "high"), "{:?}", list.iter().map(|x| (&x.name, &x.target)).collect::<Vec<_>>());
        assert!(list.iter().any(|x| x.slots.iter().any(|s| s.folder == "SARC0001~aa")));
        // Restore = import from a backup folder.
        let removed = list.iter().find(|x| x.name.contains("-removed-")).unwrap();
        import(Path::new(&removed.path), &b, &backups, "high").unwrap();
        assert!(cb.join(r"SARC0001~aa\v5").is_dir());
    }

    fn slot(root: &Path, name: &str, rev: u32, bytes: &[u8]) {
        let d = root.join(name).join(format!("v{rev}"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("0"), bytes).unwrap();
        std::fs::write(d.join("manifest"), b"m").unwrap();
    }

    #[test]
    fn finds_lists_and_imports_with_backup() {
        let t = tempfile::tempdir().unwrap();
        let container = |data: &Path| data.join(r"7952987A\saves\0009000000000001\00000000-0000-0000-0000-00007952987a");
        let src_data = t.path().join("export");
        slot(&container(&src_data), "SARC0003~aa11", 7, b"new save");
        slot(&container(&src_data), "Player~bb22", 9, b"new player");
        let dst_data = t.path().join("seed\\data");
        slot(&container(&dst_data), "SARC0003~aa11", 2, b"old save");
        slot(&container(&dst_data), "SARC0001~cc33", 1, b"keep me");

        // Any level of the tree is accepted as the source.
        assert_eq!(find_container(&src_data.join("7952987A")), Some(container(&src_data)));
        let listed = list_slots(&container(&src_data));
        assert_eq!(listed.iter().map(|s| (s.label.as_str(), s.revision)).collect::<Vec<_>>(), [("Player profile", 9), ("Save slot 3", 7)]);

        let r = import(&src_data, &dst_data, &t.path().join("backups"), "mid").unwrap();
        assert_eq!(r.copied, ["Player~bb22", "SARC0003~aa11"]);
        let dst = container(&dst_data);
        assert_eq!(std::fs::read(dst.join(r"SARC0003~aa11\v7\0")).unwrap(), b"new save");
        assert!(!dst.join(r"SARC0003~aa11\v2").exists(), "the replaced slot is the imported one only");
        assert_eq!(std::fs::read(dst.join(r"SARC0001~cc33\v1\0")).unwrap(), b"keep me");
        let backup = PathBuf::from(r.backup.unwrap());
        assert_eq!(std::fs::read(backup.join(r"SARC0003~aa11\v2\0")).unwrap(), b"old save");

        assert!(import(&t.path().join("nothing"), &dst_data, &t.path().join("backups"), "mid").is_err());
    }
}

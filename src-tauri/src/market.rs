//! Marketplace items in the game (2026-12-07).
//!
//! An item the player owns downloads as a pack (`.fvpack`, made by FurrVI-dev\market\make_pack.py): a gzip of
//! `FVPACK1\n`, a u32 LE manifest length, the JSON manifest and a blob of new bytes. The pack holds no game data,
//! only what the mod changed: each patched file is described as copies from the player's own stock file plus new
//! bytes. Installing rebuilds each patched file next to the stock one (`<file>.furrvi-new`), checks it by SHA-256,
//! then renames the stock file to `<file>.furrvi-original` and the new one into its place. Renaming (never writing
//! into the stock file) keeps any other hard link to the stock file untouched. Remove renames the stock file back.
//!
//! The launcher keeps what it installed in `market-installed.json` (config folder) and tells the FurrVI menu which
//! items are in the game through `mods\viper-trainer\extras.txt` (one item id per line): the menu's Extra page
//! shows a row for each.
//!
//! The download URL is a short-lived signed URL of the private `market-packs` storage bucket, which the launcher
//! asks Supabase for as the signed-in player: the bucket's policy only signs it for an account that owns the item.

use crate::commands::{layout_from, AppState};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::State;

const MAGIC: &[u8] = b"FVPACK1\n";
const MAX_PACK: u64 = 512 << 20;
const RECORD: &str = "market-installed.json";
const EXTRAS: &str = r"mods\viper-trainer\extras.txt";
const ORIGINAL: &str = "furrvi-original";
const NEW: &str = "furrvi-new";

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MarketJob {
    pub item: String,
    /// "download", "check", "patch", "done" or "error"
    pub step: String,
    pub message: String,
    pub done: u64,
    pub total: u64,
}

type Job = Arc<Mutex<MarketJob>>;

static JOBS: once_cell::sync::Lazy<Mutex<BTreeMap<String, Job>>> = once_cell::sync::Lazy::new(Default::default);

#[derive(Debug, Clone, Deserialize)]
struct FileId {
    size: u64,
    sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
struct PackFile {
    path: String,
    original: FileId,
    patched: FileId,
    /// [0, offset in the stock file, length] or [1, offset in the blob, length]
    ops: Vec<[u64; 3]>,
}

#[derive(Debug, Clone, Deserialize)]
struct Manifest {
    format: u32,
    id: String,
    version: String,
    files: Vec<PackFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstalledFile {
    path: String,
    original_size: u64,
    patched_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstalledItem {
    version: String,
    game_dir: String,
    files: Vec<InstalledFile>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Record {
    items: BTreeMap<String, InstalledItem>,
}

/// An item in the game, as the Marketplace shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub id: String,
    pub version: String,
}

fn record_path(state: &AppState) -> PathBuf {
    state.config_dir.join(RECORD)
}

fn read_record(state: &AppState) -> Record {
    std::fs::read(record_path(state)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn write_record(state: &AppState, r: &Record) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(r).map_err(|e| e.to_string())?;
    std::fs::write(record_path(state), json).map_err(|e| format!("couldn't save the list of installed items: {e}"))
}

fn game_dir(state: &AppState) -> PathBuf {
    layout_from(&state.cfg.lock().unwrap()).package_dir
}

fn game_running() -> bool {
    !crate::processes::list_game_processes().is_empty()
}

fn with_ext(p: &Path, ext: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".");
    s.push(ext);
    PathBuf::from(s)
}

/// `a/b/c.ext` under the game folder; nothing absolute and no `..`.
fn target(game: &Path, rel: &str) -> Result<PathBuf, String> {
    let mut out = game.to_path_buf();
    for part in rel.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." || part.contains(':') {
            return Err(format!("the pack names a bad path: {rel}"));
        }
        out.push(part);
    }
    Ok(out)
}

/// Writes the menu's list of items in the game (only the items installed into this game folder).
fn write_extras(game: &Path, r: &Record) -> Result<(), String> {
    let here = game.display().to_string();
    let ids: Vec<&str> = r.items.iter().filter(|(_, i)| i.game_dir == here).map(|(id, _)| id.as_str()).collect();
    let path = game.join(EXTRAS);
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("couldn't create {}: {e}", p.display()))?;
    }
    let mut text = ids.join("\n");
    text.push('\n');
    std::fs::write(&path, text).map_err(|e| format!("couldn't tell the FurrVI menu about it ({}): {e}", path.display()))
}

fn sha_file(path: &Path, job: &Job) -> Result<String, String> {
    let f = std::fs::File::open(path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    let mut r = BufReader::with_capacity(1 << 20, f);
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = r.read(&mut buf).map_err(|e| format!("can't read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        job.lock().unwrap().done += n as u64;
    }
    Ok(hex(&h.finalize()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn set(job: &Job, step: &str, message: &str, total: u64) {
    let mut j = job.lock().unwrap();
    j.step = step.into();
    j.message = message.into();
    j.done = 0;
    j.total = total;
}

fn download(url: &str, sha256: &str, job: &Job) -> Result<Vec<u8>, String> {
    let resp = crate::tierbuild::agent()?.get(url).call().map_err(|e| match e {
        ureq::Error::Status(403, _) | ureq::Error::Status(400, _) => "The download was refused: this account doesn't own the item.".to_string(),
        ureq::Error::Status(404, _) => "The item's files aren't uploaded yet.".to_string(),
        e => format!("Download failed: {e}"),
    })?;
    let total = resp.header("Content-Length").and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    if total > MAX_PACK {
        return Err("The download is too big.".into());
    }
    job.lock().unwrap().total = total;
    let mut out = Vec::with_capacity(total as usize);
    let mut reader = resp.into_reader().take(MAX_PACK + 1);
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
        job.lock().unwrap().done = out.len() as u64;
    }
    if out.len() as u64 > MAX_PACK {
        return Err("The download is too big.".into());
    }
    if !sha256.is_empty() && hex(&Sha256::digest(&out)) != sha256.to_ascii_lowercase() {
        return Err("The download is damaged (checksum). Try again.".into());
    }
    Ok(out)
}

fn unpack(gz: &[u8]) -> Result<(Manifest, Vec<u8>), String> {
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(gz)
        .take(MAX_PACK * 4)
        .read_to_end(&mut raw)
        .map_err(|e| format!("The download isn't a FurrVI pack: {e}"))?;
    if !raw.starts_with(MAGIC) || raw.len() < MAGIC.len() + 4 {
        return Err("The download isn't a FurrVI pack.".into());
    }
    let n = u32::from_le_bytes(raw[MAGIC.len()..MAGIC.len() + 4].try_into().unwrap()) as usize;
    let start = MAGIC.len() + 4;
    let man: Manifest = raw
        .get(start..start + n)
        .ok_or("The pack is cut short.")
        .and_then(|b| serde_json::from_slice(b).map_err(|_| "The pack's list of files is damaged."))
        .map_err(str::to_string)?;
    if man.format != 1 {
        return Err("This pack needs a newer launcher. Update FurrVI.".into());
    }
    Ok((man, raw[start + n..].to_vec()))
}

/// Rebuilds the patched file from the stock one and the pack's new bytes, as `<file>.furrvi-new`.
fn build(src: &Path, f: &PackFile, blob: &[u8], job: &Job) -> Result<PathBuf, String> {
    let out = with_ext(src, NEW);
    let result = (|| -> Result<(), String> {
        let mut a = BufReader::with_capacity(1 << 20, std::fs::File::open(src).map_err(|e| format!("can't read {}: {e}", src.display()))?);
        let w = std::fs::File::create(&out).map_err(|e| format!("can't write {}: {e}", out.display()))?;
        let mut w = BufWriter::with_capacity(1 << 20, w);
        let mut h = Sha256::new();
        let mut buf = vec![0u8; 1 << 20];
        let mut pos = 0u64;
        for &[kind, at, len] in &f.ops {
            match kind {
                0 => {
                    if at + len > f.original.size {
                        return Err("the pack copies past the end of the stock file".into());
                    }
                    if at != pos {
                        a.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
                    }
                    let mut left = len;
                    while left > 0 {
                        let n = left.min(buf.len() as u64) as usize;
                        a.read_exact(&mut buf[..n]).map_err(|e| format!("can't read {}: {e}", src.display()))?;
                        h.update(&buf[..n]);
                        w.write_all(&buf[..n]).map_err(|e| format!("can't write {} (disk full?): {e}", out.display()))?;
                        left -= n as u64;
                        job.lock().unwrap().done += n as u64;
                    }
                    pos = at + len;
                }
                1 => {
                    let bytes = blob.get(at as usize..(at + len) as usize).ok_or("the pack is cut short")?;
                    h.update(bytes);
                    w.write_all(bytes).map_err(|e| format!("can't write {} (disk full?): {e}", out.display()))?;
                    job.lock().unwrap().done += len;
                }
                _ => return Err("the pack has an unknown step".into()),
            }
        }
        w.flush().map_err(|e| format!("can't write {}: {e}", out.display()))?;
        if hex(&h.finalize()) != f.patched.sha256 {
            return Err(format!("{} didn't come out right (checksum)", f.path));
        }
        Ok(())
    })();
    match result {
        Ok(()) => Ok(out),
        Err(e) => {
            let _ = std::fs::remove_file(&out);
            Err(e)
        }
    }
}

/// Patches the game folder with an unpacked pack; returns the manifest. Refuses, before changing anything, when a
/// file is neither the stock file the pack was made from nor already patched.
fn apply(game: &Path, item: &str, pack: &[u8], job: &Job) -> Result<Manifest, String> {
    let (man, blob) = unpack(pack)?;
    if man.id != item {
        return Err("The download is a different item.".into());
    }

    // what each file is now: stock, already this item's, or something else
    let total: u64 = man.files.iter().map(|f| f.original.size).sum();
    set(job, "check", "Checking your game files", total);
    let mut todo = Vec::new();
    for f in &man.files {
        let t = target(game, &f.path)?;
        let size = std::fs::metadata(&t).map_err(|_| format!("{} isn't in your game folder.", f.path))?.len();
        let state_of = if size == f.original.size || size == f.patched.size {
            let h = sha_file(&t, job)?;
            if size == f.original.size && h == f.original.sha256 {
                "original"
            } else if size == f.patched.size && h == f.patched.sha256 {
                "installed"
            } else {
                "other"
            }
        } else {
            "other"
        };
        match state_of {
            "original" => todo.push((t, f)),
            "installed" => {}
            _ => {
                return Err(format!(
                    "{} isn't the game file this item was made for (another mod or game version changed it). Nothing was changed.",
                    f.path
                ))
            }
        }
    }

    // build every patched file first, then swap them in
    let total: u64 = todo.iter().map(|(_, f)| f.patched.size).sum();
    set(job, "patch", "Patching your game", total);
    let mut built = Vec::new();
    for (t, f) in &todo {
        match build(t, f, &blob, job) {
            Ok(p) => built.push((t.clone(), p)),
            Err(e) => {
                for (_, p) in &built {
                    let _ = std::fs::remove_file(p);
                }
                return Err(e);
            }
        }
    }
    for (t, new) in &built {
        let orig = with_ext(t, ORIGINAL);
        if orig.exists() {
            // a stock copy left by an earlier install; the file in place is checked as stock, so this one goes
            std::fs::remove_file(&orig).map_err(|e| format!("can't replace {}: {e}", orig.display()))?;
        }
        std::fs::rename(t, &orig).map_err(|e| format!("can't set {} aside (is the game running?): {e}", t.display()))?;
        if let Err(e) = std::fs::rename(new, t) {
            let _ = std::fs::rename(&orig, t);
            return Err(format!("can't put the new {} in place: {e}", t.display()));
        }
    }
    Ok(man)
}

/// Puts the stock files back (renames `<file>.furrvi-original` over the patched file).
fn restore(game: &Path, files: &[InstalledFile]) -> Result<(), String> {
    for f in files {
        let t = target(game, &f.path)?;
        let orig = with_ext(&t, ORIGINAL);
        if !orig.is_file() {
            continue; // already back (or the game was reinstalled)
        }
        if std::fs::metadata(&orig).map(|m| m.len()).unwrap_or(0) != f.original_size {
            return Err(format!("{} isn't the stock file any more; nothing was changed.", orig.display()));
        }
        let aside = with_ext(&t, NEW);
        if t.exists() {
            std::fs::rename(&t, &aside).map_err(|e| format!("can't take {} out (is the game running?): {e}", t.display()))?;
        }
        if let Err(e) = std::fs::rename(&orig, &t) {
            let _ = std::fs::rename(&aside, &t);
            return Err(format!("can't put the stock {} back: {e}", t.display()));
        }
        let _ = std::fs::remove_file(&aside);
    }
    Ok(())
}

fn installed_files(man: &Manifest) -> Vec<InstalledFile> {
    man.files.iter().map(|f| InstalledFile { path: f.path.clone(), original_size: f.original.size, patched_size: f.patched.size }).collect()
}

fn install(state: &AppState, item: &str, url: &str, sha256: &str, job: &Job) -> Result<String, String> {
    let game = game_dir(state);
    if !game.join("game_scarlett_master.exe").is_file() {
        return Err(format!("No game in {} (Settings → Paths).", game.display()));
    }
    set(job, "download", "Downloading", 0);
    let pack = download(url, sha256, job)?;
    let man = apply(&game, item, &pack, job)?;
    let mut r = read_record(state);
    r.items.insert(item.to_string(), InstalledItem { version: man.version.clone(), game_dir: game.display().to_string(), files: installed_files(&man) });
    write_record(state, &r)?;
    write_extras(&game, &r)?;
    Ok(man.version)
}

/// Starts downloading and installing an item (see `market_job` for its progress).
#[tauri::command]
pub fn market_install(app: tauri::AppHandle, item: String, url: String, sha256: String) -> Result<(), String> {
    if game_running() {
        return Err("Close the game first.".into());
    }
    let job: Job = Arc::new(Mutex::new(MarketJob { item: item.clone(), step: "download".into(), ..Default::default() }));
    {
        let mut jobs = JOBS.lock().unwrap();
        if jobs.values().any(|j| matches!(j.lock().unwrap().step.as_str(), "download" | "check" | "patch")) {
            return Err("Another item is installing. Wait for it to finish.".into());
        }
        jobs.insert(item.clone(), job.clone());
    }
    std::thread::spawn(move || {
        use tauri::Manager;
        let state = app.state::<AppState>();
        let r = install(&state, &item, &url, &sha256, &job);
        let mut j = job.lock().unwrap();
        match r {
            Ok(v) => {
                j.step = "done".into();
                j.message = format!("Installed version {v}");
            }
            Err(e) => {
                eprintln!("FurrVI: marketplace install of {item} failed: {e}");
                j.step = "error".into();
                j.message = e;
            }
        }
    });
    Ok(())
}

#[tauri::command]
pub fn market_job(item: String) -> Option<MarketJob> {
    JOBS.lock().unwrap().get(&item).map(|j| j.lock().unwrap().clone())
}

/// The items in the game folder the launcher plays (its files still the patched size, the stock copy beside them).
#[tauri::command]
pub fn market_installed(state: State<'_, AppState>) -> Vec<Installed> {
    let game = game_dir(&state);
    let here = game.display().to_string();
    read_record(&state)
        .items
        .into_iter()
        .filter(|(_, i)| i.game_dir == here)
        .filter(|(_, i)| {
            i.files.iter().all(|f| {
                target(&game, &f.path).is_ok_and(|t| {
                    std::fs::metadata(&t).is_ok_and(|m| m.len() == f.patched_size) && with_ext(&t, ORIGINAL).is_file()
                })
            })
        })
        .map(|(id, i)| Installed { id, version: i.version })
        .collect()
}

/// Takes an item out of the game: its stock files go back.
#[tauri::command]
pub fn market_remove(state: State<'_, AppState>, item: String) -> Result<(), String> {
    if game_running() {
        return Err("Close the game first.".into());
    }
    let mut r = read_record(&state);
    let Some(it) = r.items.get(&item).cloned() else {
        return Ok(());
    };
    let game = PathBuf::from(&it.game_dir);
    restore(&game, &it.files)?;
    r.items.remove(&item);
    write_record(&state, &r)?;
    write_extras(&game, &r)?;
    JOBS.lock().unwrap().remove(&item);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The RM shirt pack on a scratch game folder of hard links to the stock files (set FURRVI_PACK_TEST=<pack>
    /// and FURRVI_STOCK=<folder with data.rpf and data\ttdb\peds\decorations_0_3.ttpf>): installs, checks the stock
    /// files are untouched, installs again (no change), removes, and checks the folder is stock again.
    #[test]
    #[ignore]
    fn rm_shirt_pack_installs_and_restores() {
        let pack = std::fs::read(std::env::var("FURRVI_PACK_TEST").unwrap()).unwrap();
        let stock = PathBuf::from(std::env::var("FURRVI_STOCK").unwrap());
        let game = stock.join("furrvi-market-test");
        let _ = std::fs::remove_dir_all(&game);
        let job: Job = Default::default();
        let (man, _) = unpack(&pack).unwrap();
        for f in &man.files {
            let t = target(&game, &f.path).unwrap();
            std::fs::create_dir_all(t.parent().unwrap()).unwrap();
            std::fs::hard_link(target(&stock, &f.path).unwrap(), &t).unwrap();
        }
        let before: Vec<String> = man.files.iter().map(|f| sha_file(&target(&stock, &f.path).unwrap(), &job).unwrap()).collect();
        apply(&game, &man.id, &pack, &job).unwrap();
        for (f, b) in man.files.iter().zip(&before) {
            assert_eq!(&sha_file(&target(&stock, &f.path).unwrap(), &job).unwrap(), b, "stock file changed");
            assert_eq!(sha_file(&target(&game, &f.path).unwrap(), &job).unwrap(), f.patched.sha256);
            assert!(with_ext(&target(&game, &f.path).unwrap(), ORIGINAL).is_file());
        }
        assert!(apply(&game, "someone-else", &pack, &job).is_err());
        apply(&game, &man.id, &pack, &job).unwrap(); // already in: nothing to do
        restore(&game, &installed_files(&man)).unwrap();
        for f in &man.files {
            assert_eq!(sha_file(&target(&game, &f.path).unwrap(), &job).unwrap(), f.original.sha256);
            assert!(!with_ext(&target(&game, &f.path).unwrap(), ORIGINAL).exists());
        }
        std::fs::remove_dir_all(&game).unwrap();
    }
}

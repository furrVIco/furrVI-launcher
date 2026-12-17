//! Marketplace items in the game (2026-12-07).
//!
//! An item the player owns downloads as a pack (`.fvpack`, made by FurrVI's pack tool): a gzip of
//! `FVPACK1\n`, a u32 LE manifest length, the JSON manifest and a blob of new bytes. The pack holds no game data,
//! only what the mod changed. A pack can change a game file three ways:
//!
//! - `files` (format 1): the whole file, as copies from the player's own stock file plus new bytes. Installing
//!   rebuilds it next to the stock one (`<file>.furrvi-new`), checks it by SHA-256, then renames the stock file to
//!   `<file>.furrvi-original` and the new one into its place. Renaming (never writing into the stock file) keeps any
//!   other hard link to the stock file untouched. Remove renames the stock file back. One item per file.
//! - `ranges` (format 2): byte ranges of a same-size archive, written in place. Each range is checked against the
//!   SHA-256 of its stock bytes first, and the player's stock bytes are kept in the config folder for Remove. Items
//!   whose ranges don't overlap share the file (every ported car changes its own rows of `levels.rpf`). A file with
//!   other hard links is refused: writing into it would change every copy.
//! - `textures` (format 2): whole textures of a `.ttpf` texture pack, as pieces. The stock pack is renamed to
//!   `<file>.furrvi-original` and the pack in place is rebuilt from it with the pieces of every installed item
//!   (FurrVI's `furrvi-ttpf` tool), so items whose textures change size still combine. Pieces are kept in the
//!   config folder so a Remove can rebuild the pack without the item's textures.
//!
//! The launcher keeps what it installed in `market-installed.json` (config folder) and tells the FurrVI menu which
//! items are in the game through `mods\viper-trainer\extras.txt` (one item id per line): the menu's Extra page
//! shows a row for each.
//!
//! Format 3 (2026-12-09) adds mods (`mod`): script mods and menus that change no game file; see `market_mods.rs`.
//!
//! Items can be turned off and on again. A game-file item turned off is taken out of the game (as Remove does) and
//! kept in the record as off; turning it on installs it again. A mod turned off stays in the launcher's folder and is
//! left out of the next Play.
//!
//! The download URL is a short-lived signed URL of the private `market-packs` storage bucket, which the launcher
//! asks Supabase for as the signed-in player: the bucket's policy only signs it for an account that owns the item.

use crate::commands::{layout_from, AppState};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::State;

const MAGIC: &[u8] = b"FVPACK1\n";
const MAX_PACK: u64 = 512 << 20;
const RECORD: &str = "market-installed.json";
const STORE: &str = "market";
const EXTRAS: &str = r"mods\viper-trainer\extras.txt";
const ORIGINAL: &str = "furrvi-original";
const NEW: &str = "furrvi-new";
const FORMAT: u32 = mods::MOD_FORMAT;

#[path = "market_mods.rs"]
mod mods;
pub use mods::{stop_helpers, Prepared};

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

/// Byte ranges of a same-size file: `parts` are [offset in the file, length, offset in the blob]; `old` and `new`
/// the SHA-256 of each part's stock and new bytes.
#[derive(Debug, Clone, Deserialize)]
struct RangeFile {
    path: String,
    size: u64,
    parts: Vec<[u64; 3]>,
    old: Vec<String>,
    new: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Piece {
    index: u32,
    blob: u64,
    len: u64,
    sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
struct TexFile {
    path: String,
    stock: FileId,
    pieces: Vec<Piece>,
}

#[derive(Debug, Clone, Deserialize)]
struct Manifest {
    format: u32,
    id: String,
    version: String,
    #[serde(default)]
    files: Vec<PackFile>,
    #[serde(default)]
    ranges: Vec<RangeFile>,
    #[serde(default)]
    textures: Vec<TexFile>,
    #[serde(default, rename = "mod")]
    r#mod: Option<mods::ModSpec>,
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
struct InstalledRanges {
    path: String,
    size: u64,
    /// [offset, length]
    parts: Vec<[u64; 2]>,
    old: Vec<String>,
    new: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstalledTextures {
    path: String,
    stock_size: u64,
    stock_sha256: String,
    pieces: Vec<u32>,
}

/// Where a pack came from: "local" for a .fvpack the player picked, with the SHA-256 of the pack kept for it. The id
/// keys the record; the SHA-256 names the exact pack, so the same id with another pack is refused.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    kind: String,
    sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstalledItem {
    version: String,
    game_dir: String,
    files: Vec<InstalledFile>,
    #[serde(default)]
    ranges: Vec<InstalledRanges>,
    #[serde(default)]
    textures: Vec<InstalledTextures>,
    /// found already in the game (a game whose files carry it), not written by the launcher: no stock copy is kept,
    /// so Remove and Off leave its bytes where they are and only take it off the menu's list
    #[serde(default)]
    adopted: bool,
    /// where its pack came from: None for the Marketplace, Some for a local .fvpack
    #[serde(default)]
    source: Option<Source>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Record {
    items: BTreeMap<String, InstalledItem>,
    /// adopted items turned off: still in the game's files, left off the menu's list
    #[serde(default)]
    hidden: std::collections::BTreeSet<String>,
    /// game-file items turned off: out of the game, installed again when turned on
    #[serde(default)]
    off: BTreeMap<String, OffItem>,
    /// mods (format 3), in the launcher's folder
    #[serde(default)]
    mods: BTreeMap<String, ModEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OffItem {
    version: String,
    game_dir: String,
    #[serde(default)]
    source: Option<Source>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModEntry {
    version: String,
    enabled: bool,
    #[serde(rename = "mod")]
    m: mods::InstalledMod,
    #[serde(default)]
    source: Option<Source>,
}

/// An item in the game, as the Marketplace shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub id: String,
    pub version: String,
    /// on (in the game, or loaded at Play)
    pub enabled: bool,
    /// "game" (changes game files) or "mod"
    pub kind: String,
    /// found already in the game's files (see `InstalledItem::adopted`)
    pub adopted: bool,
    /// imported from a local .fvpack rather than the Marketplace
    pub local: bool,
}

fn store_root(state: &AppState) -> PathBuf {
    state.config_dir.join(STORE)
}

fn read_record(state: &AppState) -> Record {
    read_record_at(&state.config_dir)
}

fn write_record(state: &AppState, r: &Record) -> Result<(), String> {
    write_record_at(&state.config_dir, r)
}

fn read_record_at(config: &Path) -> Record {
    std::fs::read(config.join(RECORD)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn write_record_at(config: &Path, r: &Record) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(r).map_err(|e| e.to_string())?;
    std::fs::write(config.join(RECORD), json).map_err(|e| format!("couldn't save the list of installed items: {e}"))
}

/// The launcher's config folder, for work that runs without the app state (the game folder's staging).
static CONFIG: once_cell::sync::OnceCell<PathBuf> = once_cell::sync::OnceCell::new();

pub fn set_config_dir(dir: PathBuf) {
    let _ = CONFIG.set(dir);
}

/// The Marketplace item the launcher's emote pack is.
const EMOTES_ID: &str = "fortnite-emotes";

#[derive(Deserialize)]
struct EmoteRange {
    offset: u64,
    length: u64,
    blob_offset: u64,
    original_sha256: String,
    patched_sha256: String,
}

#[derive(Deserialize)]
struct EmotePack {
    archive: String,
    archive_size: u64,
    ranges: Vec<EmoteRange>,
    blob: String,
    blob_sha256: String,
}

/// Launchers before 1.0.57 put the emotes into every game's anim.rpf on every launch (`dist\emotes`, an XOR pack).
/// They are the Marketplace's Fortnite Emotes Pack now. A game that has them keeps them: the first launch takes them
/// in as that item, installed, with the stock bytes worked out from the XOR difference and kept like an install's,
/// so Remove works, and the menu lists them through extras.txt. A game without them gets nothing (the Marketplace
/// installs them for owners). Returns whether it took them in.
pub fn adopt_emotes(game: &Path, emotes: &Path) -> Result<bool, String> {
    let Some(config) = CONFIG.get() else { return Ok(false) };
    adopt_emotes_at(config, game, emotes)
}

fn adopt_emotes_at(config: &Path, game: &Path, emotes: &Path) -> Result<bool, String> {
    let here = game.display().to_string();
    let mut r = read_record_at(config);
    if r.items.get(EMOTES_ID).is_some_and(|i| i.game_dir == here) {
        return Ok(false);
    }
    let m: EmotePack = std::fs::read(emotes.join("furrvi-emotes.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or("the emote pack's list is missing")?;
    let archive = target(game, &m.archive)?;
    let Ok(mut f) = File::open(&archive) else { return Ok(false) };
    if f.metadata().map(|x| x.len()).unwrap_or(0) != m.archive_size {
        return Ok(false);
    }
    let mut now = Vec::new();
    for x in &m.ranges {
        let b = read_at(&mut f, x.offset, x.length, &archive)?;
        if hex(&Sha256::digest(&b)) != x.patched_sha256 {
            return Ok(false); // not (all) in: nothing to take in
        }
        now.push(b);
    }
    let mut gz = Vec::new();
    let raw = std::fs::read(emotes.join(&m.blob)).map_err(|e| format!("the emote pack is missing: {e}"))?;
    flate2::read::GzDecoder::new(&raw[..]).read_to_end(&mut gz).map_err(|e| format!("the emote pack is damaged: {e}"))?;
    if hex(&Sha256::digest(&gz)) != m.blob_sha256 {
        return Err("the emote pack is damaged (checksum)".into());
    }
    let mut stock = Vec::new();
    for (x, b) in m.ranges.iter().zip(&now) {
        let d = gz.get(x.blob_offset as usize..(x.blob_offset + x.length) as usize).ok_or("the emote pack is cut short")?;
        let s: Vec<u8> = b.iter().zip(d).map(|(a, c)| a ^ c).collect();
        if hex(&Sha256::digest(&s)) != x.original_sha256 {
            return Err("the emote pack doesn't give the stock bytes back (checksum)".into());
        }
        stock.extend(s);
    }
    let store = config.join(STORE);
    std::fs::create_dir_all(store.join(EMOTES_ID)).map_err(|e| e.to_string())?;
    std::fs::write(stock_path(&store, EMOTES_ID, 0), &stock).map_err(|e| format!("can't keep the stock bytes: {e}"))?;
    r.items.insert(
        EMOTES_ID.into(),
        InstalledItem {
            version: "1.0".into(),
            game_dir: here,
            files: Vec::new(),
            ranges: vec![InstalledRanges {
                path: m.archive.clone(),
                size: m.archive_size,
                parts: m.ranges.iter().map(|x| [x.offset, x.length]).collect(),
                old: m.ranges.iter().map(|x| x.original_sha256.clone()).collect(),
                new: m.ranges.iter().map(|x| x.patched_sha256.clone()).collect(),
            }],
            textures: Vec::new(),
            adopted: false,
            source: None,
        },
    );
    write_record_at(config, &r)?;
    write_extras(game, &r)?;
    Ok(true)
}

/// Rewrites the menu's list of items for a game about to be played (every launch): an item whose files left the
/// game, or a list copied in with someone else's game folder, stops showing in the menu's Extra page.
pub fn refresh_extras(game: &Path) {
    let Some(config) = CONFIG.get() else { return };
    if let Err(e) = write_extras(game, &read_record_at(config)) {
        eprintln!("FurrVI: {e}");
    }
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

/// Two pack paths naming the same game file (either slash, any case).
fn same_path(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.replace('\\', "/").to_ascii_lowercase();
    norm(a) == norm(b)
}

fn piece_path(store: &Path, item: &str, index: u32) -> PathBuf {
    store.join(item).join(format!("tex-{index}.fvtex"))
}

fn stock_path(store: &Path, item: &str, k: usize) -> PathBuf {
    store.join(item).join(format!("stock-{k}.bin"))
}

/// Writes the menu's list of items in the game: only the items installed into this game folder whose files are
/// still in it (`still_in`), so a game whose files were put back to stock (a fresh download, a repair, a new build)
/// no longer shows them in Extra.
fn write_extras(game: &Path, r: &Record) -> Result<(), String> {
    let here = game.display().to_string();
    let ids: Vec<&str> = r
        .items
        .iter()
        .filter(|(id, i)| i.game_dir == here && !r.hidden.contains(*id) && still_in(game, i))
        .map(|(id, _)| id.as_str())
        .collect();
    let path = game.join(EXTRAS);
    if ids.is_empty() && !path.exists() {
        return Ok(());
    }
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("couldn't create {}: {e}", p.display()))?;
    }
    let mut text = ids.join("\n");
    text.push('\n');
    std::fs::write(&path, text).map_err(|e| format!("couldn't tell the FurrVI menu about it ({}): {e}", path.display()))
}

fn sha_file(path: &Path, job: &Job) -> Result<String, String> {
    let f = File::open(path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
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
    if man.format == 0 || man.format > FORMAT {
        return Err("This pack needs a newer launcher. Update FurrVI.".into());
    }
    let blob = raw[start + n..].to_vec();
    let fits = |at: u64, len: u64| at.checked_add(len).is_some_and(|end| end <= blob.len() as u64);
    for r in &man.ranges {
        if r.parts.len() != r.old.len() || r.parts.len() != r.new.len() {
            return Err("The pack's list of files is damaged.".into());
        }
        let mut end = 0;
        for (i, &[at, len, b]) in r.parts.iter().enumerate() {
            if at < end || at.checked_add(len).is_none_or(|e| e > r.size) || !fits(b, len) {
                return Err("The pack's list of files is damaged.".into());
            }
            // the blob holds the new bytes the manifest says they are
            if hex(&Sha256::digest(&blob[b as usize..(b + len) as usize])) != r.new[i] {
                return Err("The pack is damaged (checksum). Try again.".into());
            }
            end = at + len;
        }
    }
    if man.textures.iter().flat_map(|t| &t.pieces).any(|p| !fits(p.blob, p.len)) {
        return Err("The pack is cut short.".into());
    }
    Ok((man, blob))
}

/// Rebuilds the patched file from the stock one and the pack's new bytes, as `<file>.furrvi-new`.
fn build(src: &Path, f: &PackFile, blob: &[u8], job: &Job) -> Result<PathBuf, String> {
    let out = with_ext(src, NEW);
    let result = (|| -> Result<(), String> {
        let mut a = BufReader::with_capacity(1 << 20, File::open(src).map_err(|e| format!("can't read {}: {e}", src.display()))?);
        let w = File::create(&out).map_err(|e| format!("can't write {}: {e}", out.display()))?;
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

/// How many names the file has: writing into a file with more than one changes every copy.
#[cfg(windows)]
fn link_count(f: &File) -> u32 {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    match unsafe { GetFileInformationByHandle(HANDLE(f.as_raw_handle()), &mut info) } {
        Ok(()) => info.nNumberOfLinks,
        Err(_) => 1,
    }
}

#[cfg(not(windows))]
fn link_count(_: &File) -> u32 {
    1
}

fn read_at(f: &mut File, at: u64, len: u64, path: &Path) -> Result<Vec<u8>, String> {
    let mut b = vec![0u8; len as usize];
    f.seek(SeekFrom::Start(at)).and_then(|_| f.read_exact(&mut b)).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    Ok(b)
}

/// Which parts of the file already hold their new bytes (true) or still their stock bytes (false); an error when a
/// part holds anything else, or the file is another size.
fn range_states(t: &Path, path: &str, size: u64, parts: &[[u64; 2]], old: &[String], new: &[String], job: &Job) -> Result<Vec<bool>, String> {
    let mut f = File::open(t).map_err(|_| format!("{path} isn't in your game folder."))?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    if len != size {
        return Err(format!("{path} isn't the game file this item was made for (another mod or game version changed it). Nothing was changed."));
    }
    let mut out = Vec::with_capacity(parts.len());
    for (i, &[at, n]) in parts.iter().enumerate() {
        let h = hex(&Sha256::digest(read_at(&mut f, at, n, t)?));
        job.lock().unwrap().done += n;
        if h == new[i] {
            out.push(true);
        } else if h == old[i] {
            out.push(false);
        } else {
            return Err(format!("{path} isn't the game file this item was made for (another mod or game version changed it). Nothing was changed."));
        }
    }
    Ok(out)
}

/// The stock bytes kept for Remove, if the file is there and right.
fn saved_stock(p: &Path, parts: &[[u64; 2]], old: &[String]) -> Option<Vec<u8>> {
    let b = std::fs::read(p).ok()?;
    let mut at = 0usize;
    for (i, &[_, n]) in parts.iter().enumerate() {
        let piece = b.get(at..at + n as usize)?;
        if hex(&Sha256::digest(piece)) != old[i] {
            return None;
        }
        at += n as usize;
    }
    (at == b.len()).then_some(b)
}

/// Writes `bytes` (the parts' bytes, one after another) into the parts of `t` where `which` says.
fn write_parts(t: &Path, parts: &[[u64; 2]], bytes: &[u8], which: &[bool], job: &Job) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .open(t)
        .map_err(|e| format!("can't write {} (is the game running?): {e}", t.display()))?;
    let mut at = 0usize;
    for (i, &[off, n]) in parts.iter().enumerate() {
        if which[i] {
            f.seek(SeekFrom::Start(off))
                .and_then(|_| f.write_all(&bytes[at..at + n as usize]))
                .map_err(|e| format!("can't write {}: {e}", t.display()))?;
            job.lock().unwrap().done += n;
        }
        at += n as usize;
    }
    f.sync_all().map_err(|e| format!("can't write {}: {e}", t.display()))
}

/// FurrVI's texture pack tool: bundled with the launcher (`furrvi\tools\furrvi-ttpf.exe`), or FURRVI_TTPF.
fn ttpf_tool() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("FURRVI_TTPF").map(PathBuf::from).filter(|p| p.is_file()) {
        return Ok(p);
    }
    crate::tierbuild::bundled()
        .map(|d| d.join("tools").join("furrvi-ttpf.exe"))
        .filter(|p| p.is_file())
        .ok_or_else(|| "This launcher can't install textures (its texture tool is missing). Update FurrVI.".to_string())
}

/// Rebuilds a texture pack: `stock` with every piece put in, written to `<target>.furrvi-new` and renamed over `target`.
fn compose(stock: &Path, target_file: &Path, pieces: &[PathBuf]) -> Result<(), String> {
    let tool = ttpf_tool()?;
    let out = with_ext(target_file, NEW);
    let mut cmd = std::process::Command::new(&tool);
    cmd.arg("compose").arg(stock).arg(&out).args(pieces);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let run = cmd.output().map_err(|e| format!("couldn't run the texture tool: {e}"))?;
    if !run.status.success() {
        let _ = std::fs::remove_file(&out);
        let why = String::from_utf8_lossy(&run.stderr).trim().to_string();
        return Err(format!("couldn't rebuild {}: {why}", target_file.display()));
    }
    std::fs::rename(&out, target_file).map_err(|e| {
        let _ = std::fs::remove_file(&out);
        format!("can't put the new {} in place (is the game running?): {e}", target_file.display())
    })
}

/// The pieces every other installed item put into texture pack `path`.
fn other_pieces(store: &Path, path: &str, others: &[(String, InstalledItem)]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for (id, it) in others {
        for t in it.textures.iter().filter(|t| same_path(&t.path, path)) {
            out.extend(t.pieces.iter().map(|&i| piece_path(store, id, i)));
        }
    }
    out
}

/// Refuses, before anything changes, a pack that changes what another installed item changed.
fn conflicts(man: &Manifest, others: &[(String, InstalledItem)]) -> Result<(), String> {
    let clash = |id: &str, path: &str| {
        Err(format!("This item and \"{id}\" both change the same part of {path}. Remove \"{id}\" first. Nothing was changed."))
    };
    for (id, it) in others {
        let whole = |p: &str| it.files.iter().any(|g| same_path(&g.path, p));
        for f in &man.files {
            let shared = it.ranges.iter().any(|g| same_path(&g.path, &f.path)) || it.textures.iter().any(|g| same_path(&g.path, &f.path));
            if whole(&f.path) || shared {
                return clash(id, &f.path);
            }
        }
        for r in &man.ranges {
            if whole(&r.path) {
                return clash(id, &r.path);
            }
            for o in it.ranges.iter().filter(|o| same_path(&o.path, &r.path)) {
                let overlap = r.parts.iter().any(|&[a, n, _]| o.parts.iter().any(|&[b, m]| a < b + m && b < a + n));
                if overlap {
                    return clash(id, &r.path);
                }
            }
        }
        for t in &man.textures {
            if whole(&t.path) {
                return clash(id, &t.path);
            }
            for o in it.textures.iter().filter(|o| same_path(&o.path, &t.path)) {
                if t.pieces.iter().any(|p| o.pieces.contains(&p.index)) {
                    return clash(id, &t.path);
                }
            }
        }
    }
    Ok(())
}

fn installed_ranges(man: &Manifest) -> Vec<InstalledRanges> {
    man.ranges
        .iter()
        .map(|r| InstalledRanges {
            path: r.path.clone(),
            size: r.size,
            parts: r.parts.iter().map(|&[a, n, _]| [a, n]).collect(),
            old: r.old.clone(),
            new: r.new.clone(),
        })
        .collect()
}

fn installed_textures(man: &Manifest) -> Vec<InstalledTextures> {
    man.textures
        .iter()
        .map(|t| InstalledTextures {
            path: t.path.clone(),
            stock_size: t.stock.size,
            stock_sha256: t.stock.sha256.clone(),
            pieces: t.pieces.iter().map(|p| p.index).collect(),
        })
        .collect()
}

/// Patches the game folder with an unpacked pack; returns the manifest. Refuses, before changing anything, when a
/// file is neither the stock file the pack was made from nor already patched, or another installed item (`others`,
/// installed into this game folder) changes the same bytes or textures. `store` is the folder for kept stock bytes
/// and texture pieces (one folder per item).
fn apply(game: &Path, item: &str, pack: &[u8], job: &Job, others: &[(String, InstalledItem)], store: &Path) -> Result<Manifest, String> {
    let (man, blob) = unpack(pack)?;
    if man.id != item {
        return Err("The download is a different item.".into());
    }
    conflicts(&man, others)?;
    if !man.textures.is_empty() {
        ttpf_tool()?;
    }

    // what each file is now: stock, already this item's, or something else
    let total: u64 = man.files.iter().map(|f| f.original.size).sum::<u64>()
        + man.ranges.iter().flat_map(|r| &r.parts).map(|p| p[1]).sum::<u64>()
        + man.textures.iter().map(|t| t.stock.size).sum::<u64>();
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
    let ranges = installed_ranges(&man);
    let mut range_todo = Vec::new();
    for (k, r) in ranges.iter().enumerate() {
        let t = target(game, &r.path)?;
        let states = range_states(&t, &r.path, r.size, &r.parts, &r.old, &r.new, job)?;
        if states.iter().all(|&s| s) {
            continue; // already in
        }
        let f = File::open(&t).map_err(|e| format!("can't read {}: {e}", t.display()))?;
        if link_count(&f) > 1 {
            return Err(format!(
                "{} is shared with another copy of the game (a hard link), so it can't be changed in place. Nothing was changed.",
                r.path
            ));
        }
        range_todo.push((k, t, states));
    }
    for t in &man.textures {
        let p = target(game, &t.path)?;
        let orig = with_ext(&p, ORIGINAL);
        let base = if orig.is_file() { orig } else { p };
        let size = std::fs::metadata(&base).map_err(|_| format!("{} isn't in your game folder.", t.path))?.len();
        if size != t.stock.size || sha_file(&base, job)? != t.stock.sha256 {
            return Err(format!(
                "{} isn't the game file this item was made for (another mod or game version changed it). Nothing was changed.",
                t.path
            ));
        }
        for piece in &t.pieces {
            let b = &blob[piece.blob as usize..(piece.blob + piece.len) as usize];
            if hex(&Sha256::digest(b)) != piece.sha256 {
                return Err("The pack is damaged (checksum). Try again.".into());
            }
        }
    }

    // keep what Remove needs: the stock bytes under every range, and the texture pieces
    let mine = store.join(item);
    std::fs::create_dir_all(&mine).map_err(|e| format!("can't create {}: {e}", mine.display()))?;
    let mut stock_bytes = Vec::new();
    for (k, t, states) in &range_todo {
        let r = &ranges[*k];
        let saved = stock_path(store, item, *k);
        let bytes = match saved_stock(&saved, &r.parts, &r.old) {
            Some(b) => b,
            None if states.iter().all(|&s| !s) => {
                let mut f = File::open(t).map_err(|e| format!("can't read {}: {e}", t.display()))?;
                let mut b = Vec::new();
                for &[at, n] in &r.parts {
                    b.extend(read_at(&mut f, at, n, t)?);
                }
                std::fs::write(&saved, &b).map_err(|e| format!("can't keep the stock bytes of {} ({}): {e}", r.path, saved.display()))?;
                b
            }
            None => return Err(format!("{} has part of this item already, but its stock copy is missing. Verify the game files, then install again.", r.path)),
        };
        stock_bytes.push(bytes);
    }
    for t in &man.textures {
        for piece in &t.pieces {
            let b = &blob[piece.blob as usize..(piece.blob + piece.len) as usize];
            let p = piece_path(store, item, piece.index);
            std::fs::write(&p, b).map_err(|e| format!("can't keep {}: {e}", p.display()))?;
        }
    }

    // build every whole file first, then swap them in
    let total: u64 = todo.iter().map(|(_, f)| f.patched.size).sum::<u64>()
        + range_todo.iter().flat_map(|(k, _, _)| &ranges[*k].parts).map(|p| p[1]).sum::<u64>()
        + man.textures.iter().map(|t| t.stock.size).sum::<u64>();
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
    for (k, t, states) in &range_todo {
        let r = &man.ranges[*k];
        let mut new_bytes = Vec::new();
        for &[_, n, b] in &r.parts {
            new_bytes.extend_from_slice(&blob[b as usize..(b + n) as usize]);
        }
        let which: Vec<bool> = states.iter().map(|&s| !s).collect();
        write_parts(t, &ranges[*k].parts, &new_bytes, &which, job)?;
    }
    drop(stock_bytes);
    for t in &man.textures {
        let p = target(game, &t.path)?;
        let orig = with_ext(&p, ORIGINAL);
        let fresh = !orig.is_file();
        if fresh {
            std::fs::rename(&p, &orig).map_err(|e| format!("can't set {} aside (is the game running?): {e}", p.display()))?;
        }
        let mut pieces = other_pieces(store, &t.path, others);
        pieces.extend(t.pieces.iter().map(|piece| piece_path(store, item, piece.index)));
        if let Err(e) = compose(&orig, &p, &pieces) {
            if fresh {
                let _ = std::fs::rename(&orig, &p);
            }
            return Err(e);
        }
        job.lock().unwrap().done += t.stock.size;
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

/// Takes an item's ranges and textures out: its parts get their stock bytes back, and each texture pack it changed is
/// rebuilt from stock with the other items' pieces (or the stock pack goes back when none are left).
fn restore_shared(game: &Path, item: &str, it: &InstalledItem, others: &[(String, InstalledItem)], store: &Path) -> Result<(), String> {
    let job: Job = Default::default();
    // check everything first
    let mut writes = Vec::new();
    for (k, r) in it.ranges.iter().enumerate() {
        let t = target(game, &r.path)?;
        if !t.is_file() {
            continue; // the game was removed or reinstalled
        }
        let states = range_states(&t, &r.path, r.size, &r.parts, &r.old, &r.new, &job)
            .map_err(|_| format!("{} was changed by something else since this item went in; verify the game files instead. Nothing was changed.", r.path))?;
        if states.iter().all(|&s| !s) {
            continue; // already stock
        }
        // No stock copy: the item's bytes were in the file before it was installed (nothing was written then), so
        // they stay, as they were.
        let Some(bytes) = saved_stock(&stock_path(store, item, k), &r.parts, &r.old) else { continue };
        let f = File::open(&t).map_err(|e| format!("can't read {}: {e}", t.display()))?;
        if link_count(&f) > 1 {
            return Err(format!(
                "{} is shared with another copy of the game (a hard link), so it can't be changed in place. Nothing was changed.",
                r.path
            ));
        }
        writes.push((t, k, bytes, states));
    }
    for (t, k, bytes, states) in &writes {
        write_parts(t, &it.ranges[*k].parts, bytes, states, &job)?;
    }
    for tex in &it.textures {
        let p = target(game, &tex.path)?;
        let orig = with_ext(&p, ORIGINAL);
        if !orig.is_file() {
            continue; // already stock (or reinstalled)
        }
        if std::fs::metadata(&orig).map(|m| m.len()).unwrap_or(0) != tex.stock_size {
            return Err(format!("{} isn't the stock file any more; nothing was changed.", orig.display()));
        }
        let pieces = other_pieces(store, &tex.path, others);
        if pieces.is_empty() {
            std::fs::rename(&orig, &p).map_err(|e| format!("can't put the stock {} back (is the game running?): {e}", p.display()))?;
        } else {
            compose(&orig, &p, &pieces)?;
        }
    }
    let _ = std::fs::remove_dir_all(store.join(item));
    Ok(())
}

fn installed_files(man: &Manifest) -> Vec<InstalledFile> {
    man.files.iter().map(|f| InstalledFile { path: f.path.clone(), original_size: f.original.size, patched_size: f.patched.size }).collect()
}

/// The other items installed into `game`.
fn others_in(r: &Record, game: &Path, item: &str) -> Vec<(String, InstalledItem)> {
    let here = game.display().to_string();
    r.items.iter().filter(|(id, i)| id.as_str() != item && i.game_dir == here).map(|(id, i)| (id.clone(), i.clone())).collect()
}

fn install(state: &AppState, item: &str, url: &str, sha256: &str, job: &Job) -> Result<String, String> {
    set(job, "download", "Downloading", 0);
    let pack = download(url, sha256, job)?;
    install_pack(state, item, &pack, None, job)
}

/// The rest of an install once the pack is at hand; `source` is what the record keeps about where it came from.
fn install_pack(state: &AppState, item: &str, pack: &[u8], source: Option<&Source>, job: &Job) -> Result<String, String> {
    let game = game_dir(state);
    let (man, blob) = unpack(pack)?;
    if man.id != item {
        return Err("The download is a different item.".into());
    }
    if man.r#mod.is_some() {
        let store = store_root(state);
        let m = mods::install_mod(&store, item, &man, &blob, job)?;
        let mut r = read_record(state);
        // on again after an update or a reinstall, as it was before
        let enabled = r.mods.get(item).map_or(true, |e| e.enabled);
        r.mods.insert(item.to_string(), ModEntry { version: man.version.clone(), enabled, m, source: source.cloned() });
        write_record(state, &r)?;
        return Ok(man.version);
    }
    drop(blob);
    if !game.join("game_scarlett_master.exe").is_file() {
        return Err(format!("No game in {} (Settings → Paths).", game.display()));
    }
    if let Some(ranges) = already_in(&game, &man, job)? {
        adopt(state, &game, item, &man, ranges, source)?;
        return Ok(man.version);
    }
    let others = others_in(&read_record(state), &game, item);
    let man = apply(&game, item, pack, job, &others, &store_root(state))?;
    let mut r = read_record(state);
    r.items.insert(
        item.to_string(),
        InstalledItem {
            version: man.version.clone(),
            game_dir: game.display().to_string(),
            files: installed_files(&man),
            ranges: installed_ranges(&man),
            textures: installed_textures(&man),
            adopted: false,
            source: source.cloned(),
        },
    );
    r.off.remove(item);
    r.hidden.remove(item);
    write_record(state, &r)?;
    write_extras(&game, &r)?;
    Ok(man.version)
}

/// Whether an item is in the game already without the launcher having put it there (a game whose files were built with
/// it, such as a developer's): every range file is its size, holds the item's new bytes in at least nine parts in ten
/// and its stock bytes in none, and every texture pack it changes is no longer the stock one. Returns the parts that
/// hold the new bytes (what `still_in` checks later), or None. Whole-file and mod packs are never found this way.
fn already_in(game: &Path, man: &Manifest, job: &Job) -> Result<Option<Vec<InstalledRanges>>, String> {
    if !man.files.is_empty() || man.r#mod.is_some() || (man.ranges.is_empty() && man.textures.is_empty()) {
        return Ok(None);
    }
    let mut out = Vec::new();
    for r in &man.ranges {
        let t = target(game, &r.path)?;
        let Ok(mut f) = File::open(&t) else { return Ok(None) };
        if f.metadata().map(|m| m.len()).unwrap_or(0) != r.size {
            return Ok(None);
        }
        let mut keep = InstalledRanges { path: r.path.clone(), size: r.size, parts: Vec::new(), old: Vec::new(), new: Vec::new() };
        for (i, &[at, n, _]) in r.parts.iter().enumerate() {
            let h = hex(&Sha256::digest(read_at(&mut f, at, n, &t)?));
            job.lock().unwrap().done += n;
            if h == r.old[i] {
                return Ok(None); // stock bytes: not (all) in
            }
            if h == r.new[i] {
                keep.parts.push([at, n]);
                keep.old.push(r.old[i].clone());
                keep.new.push(r.new[i].clone());
            }
        }
        if keep.parts.is_empty() || keep.parts.len() * 10 < r.parts.len() * 9 {
            return Ok(None);
        }
        out.push(keep);
    }
    for x in &man.textures {
        let p = target(game, &x.path)?;
        if !p.is_file() || with_ext(&p, ORIGINAL).is_file() {
            return Ok(None);
        }
        let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        if size == x.stock.size && sha_file(&p, job)? == x.stock.sha256 {
            return Ok(None); // the stock pack
        }
    }
    Ok(Some(out))
}

/// Records an item found in the game (`already_in`) as installed and on, without writing to the game.
fn adopt(state: &AppState, game: &Path, item: &str, man: &Manifest, ranges: Vec<InstalledRanges>, source: Option<&Source>) -> Result<(), String> {
    let mut r = read_record(state);
    r.items.insert(
        item.to_string(),
        InstalledItem {
            version: man.version.clone(),
            game_dir: game.display().to_string(),
            files: Vec::new(),
            ranges,
            textures: Vec::new(),
            adopted: true,
            source: source.cloned(),
        },
    );
    r.off.remove(item);
    r.hidden.remove(item);
    write_record(state, &r)?;
    write_extras(game, &r)
}

/// Checks whether an item the account owns is in the game already (its pack is downloaded to compare; nothing is
/// written to the game) and records it as installed if so. Returns whether it is in.
#[tauri::command(async)]
pub fn market_detect(state: State<'_, AppState>, item: String, url: String, sha256: String) -> Result<bool, String> {
    let game = game_dir(&state);
    let here = game.display().to_string();
    let r = read_record(&state);
    if r.items.get(&item).is_some_and(|i| i.game_dir == here) || r.mods.contains_key(&item) {
        return Ok(true);
    }
    if !game.join("game_scarlett_master.exe").is_file() {
        return Ok(false);
    }
    let job: Job = Default::default();
    let pack = download(&url, &sha256, &job)?;
    let (man, blob) = unpack(&pack)?;
    drop(blob);
    if man.id != item {
        return Err("The download is a different item.".into());
    }
    match already_in(&game, &man, &job)? {
        Some(ranges) => {
            adopt(&state, &game, &item, &man, ranges, None)?;
            Ok(true)
        }
        None => Ok(false),
    }
}

/// Where a local pack is kept, by the SHA-256 of its bytes.
fn pack_path(store: &Path, sha256: &str) -> PathBuf {
    store.join("packs").join(format!("{sha256}.fvpack"))
}

/// The manifest id is a record key, a JOBS key and a folder name, so only plain names are taken.
fn safe_item(id: &str) -> Result<(), String> {
    let ok = !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if ok && id != "." && id != ".." {
        Ok(())
    } else {
        Err(format!("The pack's item id can't be used as a name: {id}"))
    }
}

/// A picked file, read whole: a file, no bigger than a download may be.
fn read_pack(path: &Path) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Can't read {}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{} isn't a file.", path.display()));
    }
    if meta.len() > MAX_PACK {
        return Err("The pack is too big.".into());
    }
    let mut out = Vec::with_capacity(meta.len() as usize);
    File::open(path)
        .and_then(|f| f.take(MAX_PACK + 1).read_to_end(&mut out))
        .map_err(|e| format!("Can't read {}: {e}", path.display()))?;
    if out.len() as u64 > MAX_PACK {
        return Err("The pack is too big.".into());
    }
    Ok(out)
}

/// A picked .fvpack read, checked and kept: ready to install, or the same pack already installed.
enum Import {
    Ready { item: String, pack: Vec<u8>, source: Source, stale: Option<Source> },
    Already(String),
}

/// The sync part of an import: reads and unpacks the picked file, checks its id, keeps it at
/// `market\packs\<sha256>.fvpack` and refuses an id installed from another pack. `stale` is the pack of an off item
/// of that id (another SHA-256), to delete once the new one is in.
fn prepare_import(state: &AppState, path: &Path) -> Result<Import, String> {
    let pack = read_pack(path)?;
    let (man, _) = unpack(&pack)?;
    safe_item(&man.id)?;
    let item = man.id;
    let source = Source { kind: "local".into(), sha256: hex(&Sha256::digest(&pack)) };
    let r = read_record(state);
    if r.items.contains_key(&item) || r.mods.contains_key(&item) {
        let have = r.items.get(&item).and_then(|i| i.source.clone()).or_else(|| r.mods.get(&item).and_then(|m| m.source.clone()));
        if have.is_some_and(|s| s.sha256 == source.sha256) {
            return Ok(Import::Already(item));
        }
        return Err(format!("{item} is already installed. Remove it first."));
    }
    // outside market\<item>: restore_shared deletes that folder
    let kept = pack_path(&store_root(state), &source.sha256);
    if let Some(p) = kept.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("can't create {}: {e}", p.display()))?;
    }
    std::fs::write(&kept, &pack).map_err(|e| format!("can't keep {}: {e}", kept.display()))?;
    let stale = r.off.get(&item).and_then(|o| o.source.clone()).filter(|s| s.sha256 != source.sha256);
    Ok(Import::Ready { item, pack, source, stale })
}

/// A .fvpack the player picked, installed without account, catalog or URL; returns the item id. The command's work
/// without the app handle (the tests use it).
#[cfg(test)]
fn import_file(state: &AppState, path: &Path, job: &Job) -> Result<String, String> {
    match prepare_import(state, path)? {
        Import::Already(item) => Ok(item),
        Import::Ready { item, pack, source, stale } => {
            let out = install_pack(state, &item, &pack, Some(&source), job);
            match out {
                Ok(_) => {
                    if let Some(s) = stale {
                        let _ = std::fs::remove_file(pack_path(&store_root(state), &s.sha256));
                    }
                    Ok(item)
                }
                Err(e) => Err(e),
            }
        }
    }
}

/// Starts installing a pack in the background (see `market_job` for its progress).
fn start(app: tauri::AppHandle, item: String, pack: Vec<u8>, source: Source, stale: Option<Source>) -> Result<(), String> {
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
        let r = install_pack(&state, &item, &pack, Some(&source), &job);
        if r.is_ok() {
            if let Some(s) = stale {
                let _ = std::fs::remove_file(pack_path(&store_root(&state), &s.sha256));
            }
        }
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

/// Adds a .fvpack the player picked from disk (the dialog's `path`): unpacks and checks it, keeps it at
/// `market\packs\<sha256>.fvpack` and installs it as a Marketplace item would; returns the item id, polled via
/// `market_job(item)`.
#[tauri::command(async)]
pub fn market_import(app: tauri::AppHandle, state: State<'_, AppState>, path: String) -> Result<String, String> {
    if game_running() {
        return Err("Close the game first.".into());
    }
    match prepare_import(&state, Path::new(&path))? {
        Import::Already(item) => Ok(item),
        Import::Ready { item, pack, source, stale } => {
            start(app, item.clone(), pack, source, stale)?;
            Ok(item)
        }
    }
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

/// Whether an installed item still looks in place: whole files the patched size with the stock copy beside them,
/// range files the right size with the item's smallest part holding its new bytes, texture packs with the stock copy
/// beside them.
fn still_in(game: &Path, i: &InstalledItem) -> bool {
    let files = i.files.iter().all(|f| {
        target(game, &f.path)
            .is_ok_and(|t| std::fs::metadata(&t).is_ok_and(|m| m.len() == f.patched_size) && with_ext(&t, ORIGINAL).is_file())
    });
    let ranges = i.ranges.iter().all(|r| {
        let Ok(t) = target(game, &r.path) else { return false };
        let Some((k, &[at, n])) = r.parts.iter().enumerate().min_by_key(|(_, p)| p[1]) else { return true };
        File::open(&t).is_ok_and(|mut f| {
            f.metadata().is_ok_and(|m| m.len() == r.size)
                && read_at(&mut f, at, n, &t).is_ok_and(|b| hex(&Sha256::digest(b)) == r.new[k])
        })
    });
    let textures = i.textures.iter().all(|x| target(game, &x.path).is_ok_and(|t| with_ext(&t, ORIGINAL).is_file()));
    files && ranges && textures
}

/// The items in the game folder the launcher plays.
#[tauri::command]
pub fn market_installed(state: State<'_, AppState>) -> Vec<Installed> {
    let game = game_dir(&state);
    let here = game.display().to_string();
    let store = store_root(&state);
    let r = read_record(&state);
    let mut out: Vec<Installed> = r
        .items
        .into_iter()
        .filter(|(_, i)| i.game_dir == here && still_in(&game, i))
        .map(|(id, i)| Installed { enabled: !r.hidden.contains(&id), id, version: i.version, kind: "game".into(), adopted: i.adopted, local: i.source.is_some() })
        .collect();
    out.extend(
        r.off
            .into_iter()
            .filter(|(_, i)| i.game_dir == here)
            .map(|(id, i)| Installed { id, version: i.version, enabled: false, kind: "game".into(), adopted: false, local: i.source.is_some() }),
    );
    out.extend(
        r.mods
            .into_iter()
            .filter(|(id, e)| mods::mod_present(&store, id, &e.m))
            .map(|(id, e)| Installed { id, version: e.version, enabled: e.enabled, kind: "mod".into(), adopted: false, local: e.source.is_some() }),
    );
    out
}

/// Takes an item out of the game: its stock files and bytes go back, and the pack kept for a local one goes.
fn remove(state: &AppState, item: &str) -> Result<(), String> {
    if game_running() {
        return Err("Close the game first.".into());
    }
    let mut r = read_record(state);
    let source = r
        .items
        .get(item)
        .and_then(|i| i.source.clone())
        .or_else(|| r.off.get(item).and_then(|o| o.source.clone()))
        .or_else(|| r.mods.get(item).and_then(|m| m.source.clone()));
    let drop_pack = || {
        if let Some(s) = &source {
            let _ = std::fs::remove_file(pack_path(&store_root(state), &s.sha256));
        }
    };
    if r.mods.remove(item).is_some() || r.off.remove(item).is_some() {
        mods::remove_mod(&store_root(state), item)?;
        write_record(state, &r)?;
        JOBS.lock().unwrap().remove(item);
        drop_pack();
        return Ok(());
    }
    let Some(it) = r.items.get(item).cloned() else {
        return Ok(());
    };
    let game = PathBuf::from(&it.game_dir);
    let others = others_in(&r, &game, item);
    restore_shared(&game, item, &it, &others, &store_root(state))?;
    restore(&game, &it.files)?;
    r.items.remove(item);
    r.hidden.remove(item);
    write_record(state, &r)?;
    write_extras(&game, &r)?;
    JOBS.lock().unwrap().remove(item);
    drop_pack();
    Ok(())
}

/// Takes an item out of the game: its stock files and bytes go back.
#[tauri::command]
pub fn market_remove(state: State<'_, AppState>, item: String) -> Result<(), String> {
    remove(&state, &item)
}

/// Removes a local item (installed, off or mod) and the pack kept for it.
#[tauri::command]
pub fn market_local_remove(state: State<'_, AppState>, item: String) -> Result<(), String> {
    remove(&state, &item)
}

/// Turns an item off or on. A mod: left out of (or back in) the next Play. A game-file item turned off: taken out of
/// the game (its stock files and bytes back) and kept as off. Turning that on needs its pack again: returns "download"
/// (the Marketplace installs it as usual) or "local" (it was imported from a .fvpack, see `market_local_enable`);
/// otherwise "ok".
fn set_enabled(state: &AppState, item: &str, enabled: bool) -> Result<String, String> {
    let mut r = read_record(state);
    if let Some(e) = r.mods.get_mut(item) {
        e.enabled = enabled;
        write_record(state, &r)?;
        return Ok("ok".into());
    }
    if let Some(it) = r.items.get(item).filter(|i| i.adopted).cloned() {
        // its bytes are part of the game's files: off only takes it off the menu's list
        if enabled {
            r.hidden.remove(item);
        } else {
            r.hidden.insert(item.to_string());
        }
        write_record(state, &r)?;
        write_extras(Path::new(&it.game_dir), &r)?;
        return Ok("ok".into());
    }
    if enabled {
        let local = r.off.get(item).is_some_and(|o| o.source.is_some());
        return Ok(if local { "local" } else if r.off.contains_key(item) { "download" } else { "ok" }.into());
    }
    let Some(it) = r.items.get(item).cloned() else {
        return Ok("ok".into());
    };
    if game_running() {
        return Err("Close the game first.".into());
    }
    let game = PathBuf::from(&it.game_dir);
    let others = others_in(&r, &game, item);
    restore_shared(&game, item, &it, &others, &store_root(state))?;
    restore(&game, &it.files)?;
    r.items.remove(item);
    r.off.insert(item.to_string(), OffItem { version: it.version, game_dir: it.game_dir, source: it.source.clone() });
    write_record(state, &r)?;
    write_extras(&game, &r)?;
    JOBS.lock().unwrap().remove(item);
    Ok("ok".into())
}

#[tauri::command]
pub fn market_set_enabled(state: State<'_, AppState>, item: String, enabled: bool) -> Result<String, String> {
    set_enabled(&state, &item, enabled)
}

/// Reinstalls a local item turned off, from the pack kept for it (what `market_set_enabled` answers "local" for).
#[tauri::command]
pub fn market_local_enable(app: tauri::AppHandle, state: State<'_, AppState>, item: String) -> Result<(), String> {
    if game_running() {
        return Err("Close the game first.".into());
    }
    let source = read_record(&state).off.get(&item).and_then(|o| o.source.clone()).ok_or("That item isn't a local pack turned off.")?;
    let pack = std::fs::read(pack_path(&store_root(&state), &source.sha256))
        .map_err(|_| format!("The pack kept for {item} is gone. Import it again."))?;
    start(app, item, pack, source, None)
}

/// A mod as the Mods page shows it: what it runs on, what it needs, and its settings with their values.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInfo {
    pub id: String,
    pub version: String,
    pub enabled: bool,
    pub builds: Vec<String>,
    pub requires: Vec<String>,
    pub settings: Vec<mods::Setting>,
    pub values: BTreeMap<String, String>,
    pub folder: String,
}

#[tauri::command]
pub fn market_mods(state: State<'_, AppState>) -> Vec<ModInfo> {
    let values = mods::read_values(&state.config_dir);
    let store = store_root(&state);
    read_record(&state)
        .mods
        .into_iter()
        .filter(|(id, e)| mods::mod_present(&store, id, &e.m))
        .map(|(id, e)| ModInfo {
            values: e.m.settings.iter().map(|s| (s.id.clone(), mods::value_of(&values, &id, s))).collect(),
            settings: e.m.settings.iter().map(|s| s.public()).collect(),
            builds: e.m.builds.clone(),
            requires: e.m.requires.clone(),
            folder: mods::run_root(&state.config_dir).join(&e.m.folder).display().to_string(),
            version: e.version,
            enabled: e.enabled,
            id,
        })
        .collect()
}

/// Sets one of a mod's settings (written into its files at the next Play).
#[tauri::command]
pub fn market_mod_set(state: State<'_, AppState>, item: String, setting: String, value: String) -> Result<(), String> {
    let r = read_record(&state);
    let e = r.mods.get(&item).ok_or("That mod isn't installed.")?;
    let s = e.m.settings.iter().find(|s| s.id == setting).ok_or("That mod has no such setting.")?;
    let mut v = mods::read_values(&state.config_dir);
    mods::set_value(&mut v, &item, s, &value)?;
    mods::write_values(&state.config_dir, &v)
}

/// Stages the mods turned on for a Play of `build` ("max", "astra", "potato") and says what to load. `title`: the
/// image the build runs.
pub fn prepare_mods(config: &Path, build: &str, title: Option<&Path>) -> Result<Prepared, String> {
    let r = read_record_at(config);
    let store = config.join(STORE);
    let items: BTreeMap<String, (bool, mods::InstalledMod)> =
        r.mods.into_iter().filter(|(id, e)| mods::mod_present(&store, id, &e.m)).map(|(id, e)| (id, (e.enabled, e.m))).collect();
    if items.is_empty() && !mods::run_root(config).is_dir() {
        return Ok(Prepared::default());
    }
    mods::prepare_with(config, &store, &items, build, title)
}

/// Starts the mods' helpers (AI NPCs' voice and chat) beside the game; returns what didn't start.
pub fn start_mod_helpers(config: &Path, p: &Prepared) -> Vec<String> {
    if p.helpers.is_empty() {
        return Vec::new();
    }
    mods::start_helpers(config, &p.helpers)
}

/// `VICTORY_LOAD_DLLS`: the FurrVI menu's core first (when on), then the mods'.
pub fn load_list(core: Option<&Path>, p: &Prepared) -> Option<std::ffi::OsString> {
    let all: Vec<&Path> = core.into_iter().chain(p.dlls.iter().map(PathBuf::as_path)).collect();
    if all.is_empty() {
        return None;
    }
    let mut s = std::ffi::OsString::new();
    for (i, d) in all.iter().enumerate() {
        if i > 0 {
            s.push(";");
        }
        s.push(d.as_os_str());
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- local .fvpack import -------------------------------------------------------------------------------------

    use flate2::{write::GzEncoder, Compression};
    use serde_json::json;
    use std::io::Write;

    fn sha(b: &[u8]) -> String {
        hex(&Sha256::digest(b))
    }

    fn gzip(raw: &[u8]) -> Vec<u8> {
        let mut e = GzEncoder::new(Vec::new(), Compression::default());
        e.write_all(raw).unwrap();
        e.finish().unwrap()
    }

    /// A .fvpack: gzip of MAGIC, the u32 LE manifest length, the manifest JSON and the blob.
    fn fvpack(man: serde_json::Value, blob: &[u8]) -> Vec<u8> {
        let j = serde_json::to_vec(&man).unwrap();
        let mut raw = MAGIC.to_vec();
        raw.extend((j.len() as u32).to_le_bytes());
        raw.extend(&j);
        raw.extend(blob);
        gzip(&raw)
    }

    /// A format-2 ranges pack: parts [offset, length] of `file`, `news` the new bytes.
    fn ranges(id: &str, file: &str, size: u64, stock: &[u8], parts: &[[u64; 2]], news: &[&[u8]]) -> Vec<u8> {
        let mut at = 0u64;
        let list: Vec<[u64; 3]> = parts
            .iter()
            .zip(news)
            .map(|(p, n)| {
                let x = [p[0], p[1], at];
                at += n.len() as u64;
                x
            })
            .collect();
        fvpack(
            json!({"format": 2, "id": id, "version": "1.0", "ranges": [{"path": file, "size": size, "parts": list,
                "old": parts.iter().map(|p| sha(&stock[p[0] as usize..(p[0] + p[1]) as usize])).collect::<Vec<_>>(),
                "new": news.iter().map(|n| sha(n)).collect::<Vec<_>>()}]}),
            &news.concat(),
        )
    }

    fn write(t: &tempfile::TempDir, name: &str, b: &[u8]) -> PathBuf {
        let p = t.path().join(name);
        std::fs::write(&p, b).unwrap();
        p
    }

    /// A temp config, a game folder (x.rpf = the 200 bytes 0..200, plus the exe an import checks) and a job.
    fn setup() -> (tempfile::TempDir, PathBuf, Vec<u8>, AppState, Job) {
        let t = tempfile::tempdir().unwrap();
        let g = t.path().join("game");
        let stock: Vec<u8> = (0..200u8).collect();
        std::fs::create_dir_all(&g).unwrap();
        std::fs::write(g.join("x.rpf"), &stock).unwrap();
        std::fs::write(g.join("game_scarlett_master.exe"), b"exe").unwrap();
        let s = AppState::new(t.path().join("config"));
        std::fs::create_dir_all(&s.config_dir).unwrap();
        s.cfg.lock().unwrap().paths.package_dir = Some(g.display().to_string());
        (t, g, stock, s, Job::default())
    }

    #[test]
    fn import_keys_by_manifest_id_and_writes_every_part() {
        let (t, g, stock, s, job) = setup();
        let f = write(&t, "some-civic-download.fvpack", &ranges("honda-civic-coupe-94", "x.rpf", 200, &stock, &[[10, 5], [40, 5]], &[b"AAAAA", b"BBBBB"]));
        assert_eq!(import_file(&s, &f, &job).unwrap(), "honda-civic-coupe-94");
        let r = read_record_at(&s.config_dir);
        assert!(r.items.contains_key("honda-civic-coupe-94") && !r.items.contains_key("some-civic-download"));
        assert!(still_in(&g, &r.items["honda-civic-coupe-94"]));
        let mut x = File::open(g.join("x.rpf")).unwrap();
        assert_eq!(read_at(&mut x, 10, 5, &g).unwrap(), &b"AAAAA"[..]);
        assert!(std::fs::read_to_string(g.join(EXTRAS)).unwrap().contains("honda-civic-coupe-94"));
    }

    #[test]
    fn a_duplicate_import_is_a_noop_and_a_changed_pack_is_refused_until_removed() {
        let (t, _g, stock, s, job) = setup();
        let f = write(&t, "a.fvpack", &ranges("civic", "x.rpf", 200, &stock, &[[10, 5]], &[b"AAAAA"]));
        import_file(&s, &f, &job).unwrap();
        let bin = std::fs::read(stock_path(&s.config_dir.join(STORE), "civic", 0)).unwrap();
        assert_eq!(import_file(&s, &f, &job).unwrap(), "civic");
        assert_eq!(std::fs::read(stock_path(&s.config_dir.join(STORE), "civic", 0)).unwrap(), bin);
        let f2 = write(&t, "b.fvpack", &ranges("civic", "x.rpf", 200, &stock, &[[40, 5]], &[b"BBBBB"]));
        assert!(import_file(&s, &f2, &job).is_err(), "another pack for the same id went in");
        remove(&s, "civic").unwrap();
        import_file(&s, &f2, &job).unwrap();
        assert_eq!(read_record_at(&s.config_dir).items["civic"].ranges[0].parts, vec![[40, 5]]);
    }

    #[test]
    fn corrupt_packs_and_another_game_build_are_refused_with_nothing_changed() {
        let (t, g, stock, _s, job) = setup();
        let good = ranges("civic", "x.rpf", 200, &stock, &[[10, 5]], &[b"AAAAA"]);
        let p = |parts: serde_json::Value, old: serde_json::Value, new: serde_json::Value| {
            fvpack(
                json!({"format": 2, "id": "civic", "version": "1.0", "ranges": [{"path": "x.rpf", "size": 200, "parts": parts, "old": old, "new": new}]}),
                &[b'A'; 15],
            )
        };
        let j = serde_json::to_vec(&json!({"format": 2, "id": "civic", "version": "1.0"})).unwrap();
        let mut len = MAGIC.to_vec();
        len.extend(((j.len() + 9) as u32).to_le_bytes());
        len.extend(&j);
        let bad = [
            ("bad magic", gzip(b"NOPE")),
            ("truncated gzip", good[..good.len() / 2].to_vec()),
            ("manifest length past the end", gzip(&len)),
            ("part past the file", p(json!([[199, 5, 0]]), json!([sha(&stock[199..])]), json!([sha(b"AAAAA")]))),
            ("overlapping parts", p(json!([[10, 10, 0], [15, 5, 10]]), json!([sha(&stock[10..20]), sha(&stock[15..20])]), json!([sha(&[0; 10]), sha(&[0; 5])]))),
            ("bad old hash", p(json!([[10, 5, 0]]), json!([sha(b"nope!")]), json!([sha(b"AAAAA")]))),
            ("bad new hash", p(json!([[10, 5, 0]]), json!([sha(&stock[10..15])]), json!([sha(b"nope!")]))),
        ];
        for (what, b) in bad {
            assert!(apply(&g, "civic", &b, &job, &[], &t.path().join("store")).is_err(), "{what} was taken");
            assert_eq!(std::fs::read(g.join("x.rpf")).unwrap(), stock, "{what} changed the file");
        }
        let mut other = stock.clone();
        other[10] ^= 0x5a;
        std::fs::write(g.join("x.rpf"), &other).unwrap();
        let e = apply(&g, "civic", &good, &job, &[], &t.path().join("store")).unwrap_err();
        assert!(e.contains("isn't the game file"), "{e}");
        assert_eq!(std::fs::read(g.join("x.rpf")).unwrap(), other);
    }

    #[test]
    fn a_pack_overlapping_an_installed_item_is_refused() {
        let (t, g, stock, s, job) = setup();
        import_file(&s, &write(&t, "a.fvpack", &ranges("one", "x.rpf", 200, &stock, &[[10, 10]], &[b"AAAAAAAAAA"])), &job).unwrap();
        let before = std::fs::read(g.join("x.rpf")).unwrap();
        let e = import_file(&s, &write(&t, "b.fvpack", &ranges("two", "x.rpf", 200, &stock, &[[15, 5]], &[b"BBBBB"])), &job).unwrap_err();
        assert!(e.contains("one") && e.contains("Nothing was changed"), "{e}");
        assert_eq!(std::fs::read(g.join("x.rpf")).unwrap(), before);
    }

    #[test]
    fn off_and_remove_restore_the_stock_bytes() {
        let (t, g, stock, s, job) = setup();
        let f = write(&t, "civic.fvpack", &ranges("civic", "x.rpf", 200, &stock, &[[10, 5], [40, 5]], &[b"AAAAA", b"BBBBB"]));
        import_file(&s, &f, &job).unwrap();
        remove(&s, "civic").unwrap();
        assert_eq!(sha(&std::fs::read(g.join("x.rpf")).unwrap()), sha(&stock), "Remove didn't restore");
        import_file(&s, &f, &job).unwrap();
        assert_eq!(set_enabled(&s, "civic", false).unwrap(), "ok");
        assert_eq!(sha(&std::fs::read(g.join("x.rpf")).unwrap()), sha(&stock), "Off didn't restore");
        assert!(read_record_at(&s.config_dir).off.contains_key("civic"));
    }

    /// A local item turned off answers "local" to a set_enabled(true), is installed again from its kept pack, and
    /// Remove deletes the pack.
    #[test]
    fn a_local_item_off_comes_back_from_its_pack_and_remove_deletes_it() {
        let (t, _g, stock, s, job) = setup();
        let f = write(&t, "civic.fvpack", &ranges("civic", "x.rpf", 200, &stock, &[[10, 5]], &[b"AAAAA"]));
        import_file(&s, &f, &job).unwrap();
        let kept = pack_path(&store_root(&s), &read_record_at(&s.config_dir).items["civic"].source.clone().unwrap().sha256);
        assert!(kept.is_file(), "the imported pack isn't kept");
        assert_eq!(set_enabled(&s, "civic", false).unwrap(), "ok");
        assert_eq!(set_enabled(&s, "civic", true).unwrap(), "local");
        // what market_local_enable does with the kept pack
        let source = read_record_at(&s.config_dir).off["civic"].source.clone().unwrap();
        let pack = std::fs::read(&kept).unwrap();
        install_pack(&s, "civic", &pack, Some(&source), &job).unwrap();
        let r = read_record_at(&s.config_dir);
        assert!(r.items.contains_key("civic") && !r.off.contains_key("civic"));
        remove(&s, "civic").unwrap();
        assert!(!kept.exists(), "the kept pack stayed after Remove");
    }

    #[test]
    fn a_format_3_mod_pack_goes_to_the_mods_record() {
        let (t, _g, _stock, s, job) = setup();
        let p = fvpack(
            json!({"format": 3, "id": "spotify-radio", "version": "0.7", "mod": {"folder": "vise",
                "files": [{"path": "SpotifyRadio.asi", "blob": 0, "len": 3, "sha256": sha(b"asi")}],
                "load": ["SpotifyRadio.asi"], "builds": ["max"]}}),
            b"asi",
        );
        import_file(&s, &write(&t, "spotify.fvpack", &p), &job).unwrap();
        let r = read_record_at(&s.config_dir);
        let store = s.config_dir.join(STORE);
        assert!(r.items.is_empty());
        assert_eq!(r.mods["spotify-radio"].version, "0.7");
        assert!(mods::mod_present(&store, "spotify-radio", &r.mods["spotify-radio"].m));
    }

    /// The menu's list names an item only while its bytes are in the game: a game put back to stock (or a list
    /// copied in with someone else's folder) shows nothing in Extra.
    #[test]
    fn extras_list_only_items_still_in_the_game() {
        let game = std::env::temp_dir().join(format!("furrvi-extras-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&game);
        std::fs::create_dir_all(&game).unwrap();
        let file = game.join("levels.rpf");
        std::fs::write(&file, b"stockNEWBYTESstock").unwrap();
        let new = hex(&Sha256::digest(b"NEWBYTES"));
        let item = InstalledItem {
            version: "1".into(),
            game_dir: game.display().to_string(),
            files: Vec::new(),
            ranges: vec![InstalledRanges { path: "levels.rpf".into(), size: 18, parts: vec![[5, 8]], old: vec![String::new()], new: vec![new] }],
            textures: Vec::new(),
            adopted: false,
            source: None,
        };
        let mut r = Record::default();
        r.items.insert("nissan-gt-r".into(), item);        write_extras(&game, &r).unwrap();
        assert_eq!(std::fs::read_to_string(game.join(EXTRAS)).unwrap().trim(), "nissan-gt-r");
        // the game's file back to stock: the item leaves the list
        std::fs::write(&file, b"stockOLDBYTESstock").unwrap();
        write_extras(&game, &r).unwrap();
        assert_eq!(std::fs::read_to_string(game.join(EXTRAS)).unwrap().trim(), "");
        // a game folder with no list and nothing in it gets none
        let other = game.join("other");
        std::fs::create_dir_all(&other).unwrap();
        write_extras(&other, &r).unwrap();
        assert!(!other.join(EXTRAS).exists());
        let _ = std::fs::remove_dir_all(&game);
    }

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
        let store = game.join("store");
        let (man, _) = unpack(&pack).unwrap();
        for f in &man.files {
            let t = target(&game, &f.path).unwrap();
            std::fs::create_dir_all(t.parent().unwrap()).unwrap();
            std::fs::hard_link(target(&stock, &f.path).unwrap(), &t).unwrap();
        }
        let before: Vec<String> = man.files.iter().map(|f| sha_file(&target(&stock, &f.path).unwrap(), &job).unwrap()).collect();
        apply(&game, &man.id, &pack, &job, &[], &store).unwrap();
        for (f, b) in man.files.iter().zip(&before) {
            assert_eq!(&sha_file(&target(&stock, &f.path).unwrap(), &job).unwrap(), b, "stock file changed");
            assert_eq!(sha_file(&target(&game, &f.path).unwrap(), &job).unwrap(), f.patched.sha256);
            assert!(with_ext(&target(&game, &f.path).unwrap(), ORIGINAL).is_file());
        }
        assert!(apply(&game, "someone-else", &pack, &job, &[], &store).is_err());
        apply(&game, &man.id, &pack, &job, &[], &store).unwrap(); // already in: nothing to do
        restore(&game, &installed_files(&man)).unwrap();
        for f in &man.files {
            assert_eq!(sha_file(&target(&game, &f.path).unwrap(), &job).unwrap(), f.original.sha256);
            assert!(!with_ext(&target(&game, &f.path).unwrap(), ORIGINAL).exists());
        }
        std::fs::remove_dir_all(&game).unwrap();
    }

    /// A game file that already holds an item's bytes is found; a stock one, or one with too few of them, is not.
    #[test]
    fn already_in_needs_the_new_bytes_and_no_stock_ones() {
        let t = tempfile::tempdir().unwrap();
        let game = t.path();
        let stock: Vec<u8> = (0..200u8).collect();
        let parts = [[10u64, 5], [40, 5], [90, 5], [120, 5], [150, 5], [170, 5], [180, 5], [185, 5], [190, 5], [195, 5]];
        let sha = |b: &[u8]| hex(&Sha256::digest(b));
        let newb = |k: usize| vec![0xA0 + k as u8; 5];
        let man: Manifest = serde_json::from_value(serde_json::json!({
            "format": 2, "id": "x", "version": "1.0",
            "ranges": [{
                "path": "x.rpf", "size": 200,
                "parts": parts.iter().enumerate().map(|(k, p)| [p[0], p[1], (k * 5) as u64]).collect::<Vec<_>>(),
                "old": parts.iter().map(|p| sha(&stock[p[0] as usize..(p[0] + p[1]) as usize])).collect::<Vec<_>>(),
                "new": (0..parts.len()).map(|k| sha(&newb(k))).collect::<Vec<_>>(),
            }],
        }))
        .unwrap();
        let job: Job = Default::default();
        let write = |which: &dyn Fn(usize) -> Option<Vec<u8>>| {
            let mut b = stock.clone();
            for (k, p) in parts.iter().enumerate() {
                if let Some(x) = which(k) {
                    b[p[0] as usize..(p[0] + p[1]) as usize].copy_from_slice(&x);
                }
            }
            std::fs::write(game.join("x.rpf"), b).unwrap();
        };
        write(&|_| None);
        assert!(already_in(game, &man, &job).unwrap().is_none(), "stock");
        write(&|k| Some(newb(k)));
        assert_eq!(already_in(game, &man, &job).unwrap().unwrap()[0].parts.len(), 10);
        // one part changed by something else: still in, that part left out of the record
        write(&|k| Some(if k == 3 { vec![1; 5] } else { newb(k) }));
        let r = already_in(game, &man, &job).unwrap().unwrap();
        assert_eq!(r[0].parts.len(), 9);
        assert!(!r[0].parts.contains(&parts[3]));
        // one part still stock: not in
        write(&|k| (k != 5).then(|| newb(k)));
        assert!(already_in(game, &man, &job).unwrap().is_none(), "a stock part");
        // two parts in ten something else: too few
        write(&|k| Some(if k < 2 { vec![1; 5] } else { newb(k) }));
        assert!(already_in(game, &man, &job).unwrap().is_none(), "80%");
    }

    /// The real packs against a game that carries them (a developer's game): read only. FURRVI_PACKS, FURRVI_GAME.
    #[test]
    #[ignore]
    fn already_in_real_packs() {
        let dir = PathBuf::from(std::env::var("FURRVI_PACKS").unwrap());
        let game = PathBuf::from(std::env::var("FURRVI_GAME").unwrap());
        let job: Job = Default::default();
        let mut found = 0;
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "fvpack") {
                continue;
            }
            let (m, _) = unpack(&std::fs::read(&p).unwrap()).unwrap();
            let r = already_in(&game, &m, &job).unwrap();
            eprintln!("{} {}: {}", m.id, m.version, r.as_ref().map_or("not in".to_string(), |x| format!("in ({} range files)", x.len())));
            found += r.is_some() as usize;
        }
        assert!(found > 0);
    }

    fn item_of(game: &Path, man: &Manifest) -> InstalledItem {
        InstalledItem {
            version: man.version.clone(),
            game_dir: game.display().to_string(),
            files: installed_files(man),
            ranges: installed_ranges(man),
            textures: installed_textures(man),
            adopted: false,
            source: None,
        }
    }

    /// Every car pack in FURRVI_PACKS (a folder of .fvpack) on a scratch game folder made from FURRVI_STOCK (the
    /// stock game): range files are sparse copies holding only the stock bytes under the packs' parts (so a 76 GB
    /// archive costs a few MB), texture packs full copies. Installs every pack, checks every part holds its new
    /// bytes and the texture pack is rebuilt with every piece (FURRVI_TTPF_EXPECT, when set, is the pack the dev
    /// build has: compared texture by texture), checks a pack can't go in twice over the same bytes, removes them in
    /// another order and checks every part and texture pack is stock again. Needs FURRVI_TTPF (the tool) and
    /// FURRVI_SCRATCH (a folder on a drive with sparse files).
    #[test]
    #[ignore]
    fn car_packs_combine_and_restore() {
        let dir = PathBuf::from(std::env::var("FURRVI_PACKS").unwrap());
        let stock = PathBuf::from(std::env::var("FURRVI_STOCK").unwrap());
        let game = PathBuf::from(std::env::var("FURRVI_SCRATCH").unwrap()).join("furrvi-market-cars");
        let store = game.join("store");
        let _ = std::fs::remove_dir_all(&game);
        std::fs::create_dir_all(&store).unwrap();
        let job: Job = Default::default();
        let mut packs: Vec<(Vec<u8>, Manifest, Vec<u8>)> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "fvpack"))
            .map(|p| std::fs::read(p).unwrap())
            .map(|b| {
                let (m, blob) = unpack(&b).unwrap();
                (b, m, blob)
            })
            .filter(|(_, m, _)| m.format == 2)
            .collect();
        packs.sort_by(|a, b| a.1.id.cmp(&b.1.id));
        // an item whose bytes in FURRVI_STOCK aren't stock (this PC's anim.rpf has the emotes) can't start from stock
        packs.retain(|(_, m, _)| {
            let stock_ok = m.ranges.iter().all(|r| {
                let parts: Vec<[u64; 2]> = r.parts.iter().map(|&[a, n, _]| [a, n]).collect();
                let t = target(&stock, &r.path).unwrap();
                range_states(&t, &r.path, r.size, &parts, &r.old, &r.new, &job).is_ok_and(|s| s.iter().all(|&x| !x))
            });
            if !stock_ok {
                eprintln!("{}: skipped, its bytes in {} aren't stock", m.id, stock.display());
            }
            stock_ok
        });
        assert!(packs.len() >= 2, "need car packs");

        // the scratch game; FURRVI_FULL ("data.rpf|packs.rpf"): range files copied whole instead of sparse
        let full_list = std::env::var("FURRVI_FULL").unwrap_or_default();
        let full: Vec<&str> = full_list.split('|').filter(|p| !p.is_empty()).collect();
        let mut made = std::collections::BTreeSet::new();
        for (_, m, _) in &packs {
            for r in &m.ranges {
                let t = target(&game, &r.path).unwrap();
                if full.iter().any(|f| same_path(f, &r.path)) {
                    if made.insert(t.clone()) {
                        std::fs::create_dir_all(t.parent().unwrap()).unwrap();
                        std::fs::copy(target(&stock, &r.path).unwrap(), &t).unwrap();
                    }
                    continue;
                }
                if made.insert(t.clone()) {
                    std::fs::create_dir_all(t.parent().unwrap()).unwrap();
                    File::create(&t).unwrap();
                    let ok = std::process::Command::new("fsutil").args(["sparse", "setflag"]).arg(&t).status().unwrap();
                    assert!(ok.success(), "fsutil sparse setflag");
                    std::fs::OpenOptions::new().write(true).open(&t).unwrap().set_len(r.size).unwrap();
                }
                let mut src = File::open(target(&stock, &r.path).unwrap()).unwrap();
                let mut dst = std::fs::OpenOptions::new().write(true).open(&t).unwrap();
                for &[at, n, _] in &r.parts {
                    let b = read_at(&mut src, at, n, &t).unwrap();
                    dst.seek(SeekFrom::Start(at)).unwrap();
                    dst.write_all(&b).unwrap();
                }
            }
            for x in &m.textures {
                let t = target(&game, &x.path).unwrap();
                if made.insert(t.clone()) {
                    std::fs::create_dir_all(t.parent().unwrap()).unwrap();
                    std::fs::copy(target(&stock, &x.path).unwrap(), &t).unwrap();
                }
            }
        }

        // all in, one after another
        let mut installed: Vec<(String, InstalledItem)> = Vec::new();
        for (b, m, _) in &packs {
            apply(&game, &m.id, b, &job, &installed, &store).unwrap_or_else(|e| panic!("{}: {e}", m.id));
            installed.push((m.id.clone(), item_of(&game, m)));
        }
        for (_, m, blob) in &packs {
            for r in &m.ranges {
                let t = target(&game, &r.path).unwrap();
                let mut f = File::open(&t).unwrap();
                for &[at, n, b] in &r.parts {
                    assert_eq!(read_at(&mut f, at, n, &t).unwrap(), &blob[b as usize..(b + n) as usize], "{} {at}", m.id);
                }
            }
            assert!(still_in(&game, &item_of(&game, m)), "{} not seen as installed", m.id);
        }
        // FURRVI_TTPF_EXPECT: "<pack path>=<expected file>|..."
        for pair in std::env::var("FURRVI_TTPF_EXPECT").unwrap_or_default().split('|').filter(|p| !p.is_empty()) {
            let (path, expect) = pair.split_once('=').unwrap();
            let run = std::process::Command::new(ttpf_tool().unwrap())
                .arg("same")
                .arg(target(&game, path).unwrap())
                .arg(expect)
                .output()
                .unwrap();
            assert!(run.status.success(), "rebuilt {path} differs: {}", String::from_utf8_lossy(&run.stdout));
        }

        // FURRVI_EXPECT_FILES ("<pack path>=<file>|..."): whole files that must now be byte for byte that file
        let expect_files = std::env::var("FURRVI_EXPECT_FILES").unwrap_or_default();
        let expect_files: Vec<(&str, &str)> = expect_files.split('|').filter_map(|p| p.split_once('=')).collect();
        let stock_sha: Vec<String> = expect_files.iter().map(|(p, _)| sha_file(&target(&stock, p).unwrap(), &job).unwrap()).collect();
        for (path, file) in &expect_files {
            let got = sha_file(&target(&game, path).unwrap(), &job).unwrap();
            assert_eq!(got, sha_file(Path::new(file), &job).unwrap(), "{path} isn't {file} after every install");
            eprintln!("{path}: byte for byte the dev file");
        }

        // the same pack again over another item's bytes is refused, and again for itself is a no-op
        let (b0, m0, _) = &packs[0];
        let pretend: Vec<(String, InstalledItem)> = vec![("someone-else".into(), item_of(&game, m0))];
        assert!(apply(&game, &m0.id, b0, &job, &pretend, &store).unwrap_err().contains("someone-else"));
        let rest: Vec<_> = installed.iter().filter(|(id, _)| *id != m0.id).cloned().collect();
        apply(&game, &m0.id, b0, &job, &rest, &store).unwrap();

        // out again, last first but the first one in the middle
        let mut order: Vec<usize> = (0..packs.len()).rev().collect();
        order.swap(0, packs.len() / 2);
        for i in order {
            let id = packs[i].1.id.clone();
            let it = installed.iter().find(|(x, _)| *x == id).unwrap().1.clone();
            installed.retain(|(x, _)| *x != id);
            restore_shared(&game, &id, &it, &installed, &store).unwrap_or_else(|e| panic!("remove {id}: {e}"));
        }
        for (_, m, _) in &packs {
            for r in &m.ranges {
                let t = target(&game, &r.path).unwrap();
                let parts: Vec<[u64; 2]> = r.parts.iter().map(|&[a, n, _]| [a, n]).collect();
                let states = range_states(&t, &r.path, r.size, &parts, &r.old, &r.new, &job).unwrap();
                assert!(states.iter().all(|&s| !s), "{} {} not stock", m.id, r.path);
            }
            for x in &m.textures {
                let t = target(&game, &x.path).unwrap();
                assert_eq!(sha_file(&t, &job).unwrap(), x.stock.sha256, "{} not stock", x.path);
                assert!(!with_ext(&t, ORIGINAL).exists());
            }
        }
        for ((path, _), want) in expect_files.iter().zip(&stock_sha) {
            assert_eq!(&sha_file(&target(&game, path).unwrap(), &job).unwrap(), want, "{path} isn't stock after every remove");
            eprintln!("{path}: byte for byte stock again");
        }
        std::fs::remove_dir_all(&game).unwrap();
    }

    /// A scratch game for `mans`: range files sparse (only the stock bytes under the parts), texture packs copied.
    fn make_scratch(game: &Path, stock: &Path, mans: &[&Manifest]) {
        let _ = std::fs::remove_dir_all(game);
        let mut made = std::collections::BTreeSet::new();
        for m in mans {
            for r in &m.ranges {
                let t = target(game, &r.path).unwrap();
                if made.insert(t.clone()) {
                    std::fs::create_dir_all(t.parent().unwrap()).unwrap();
                    File::create(&t).unwrap();
                    assert!(std::process::Command::new("fsutil").args(["sparse", "setflag"]).arg(&t).status().unwrap().success());
                    std::fs::OpenOptions::new().write(true).open(&t).unwrap().set_len(r.size).unwrap();
                }
                let mut src = File::open(target(stock, &r.path).unwrap()).unwrap();
                let mut dst = std::fs::OpenOptions::new().write(true).open(&t).unwrap();
                for &[at, n, _] in &r.parts {
                    let b = read_at(&mut src, at, n, &t).unwrap();
                    dst.seek(SeekFrom::Start(at)).unwrap();
                    dst.write_all(&b).unwrap();
                }
            }
            for x in &m.textures {
                let t = target(game, &x.path).unwrap();
                if made.insert(t.clone()) {
                    std::fs::create_dir_all(t.parent().unwrap()).unwrap();
                    std::fs::copy(target(stock, &x.path).unwrap(), &t).unwrap();
                }
            }
        }
    }

    fn parts_state(game: &Path, m: &Manifest) -> Vec<bool> {
        let job: Job = Default::default();
        let mut out = Vec::new();
        for r in installed_ranges(m) {
            out.extend(range_states(&target(game, &r.path).unwrap(), &r.path, r.size, &r.parts, &r.old, &r.new, &job).unwrap());
        }
        out
    }

    /// Edge cases on a scratch game (env as car_packs_combine_and_restore; FURRVI_GTR_ONLY = the dev texture pack with
    /// only the GT-R's livery, ttdb_vehicles.ttpf.pre-svj5): an install cut short resumes; a game whose bytes differ
    /// (another version or mod) is refused with nothing changed; Remove after something else changed the bytes is
    /// refused with nothing changed; a hard-linked file is refused; a missing texture tool is refused before any change;
    /// texture items in any install/remove order leave the pack exactly what the remaining items make.
    #[test]
    #[ignore]
    fn pack_edge_cases() {
        let dir = PathBuf::from(std::env::var("FURRVI_PACKS").unwrap());
        let stock = PathBuf::from(std::env::var("FURRVI_STOCK").unwrap());
        let game = PathBuf::from(std::env::var("FURRVI_SCRATCH").unwrap()).join("furrvi-market-edges");
        let store = game.join("store");
        let job: Job = Default::default();
        let load = |id: &str| {
            let b = std::fs::read(dir.join(format!("{id}-1.0.fvpack"))).unwrap();
            let (m, _) = unpack(&b).unwrap();
            (b, m)
        };
        let (hb, hm) = load("dodge-charger-hellcat");
        let (gb, gm) = load("nissan-gt-r");
        let (sb, sm) = load("lamborghini-aventador-svj");
        make_scratch(&game, &stock, &[&hm, &gm, &sm]);
        std::fs::create_dir_all(&store).unwrap();
        let level = |m: &Manifest| target(&game, &m.ranges[0].path).unwrap();

        // 1. cut short: install, then put half the parts back to stock by hand (as a crash mid-write leaves it)
        apply(&game, &hm.id, &hb, &job, &[], &store).unwrap();
        let r = &installed_ranges(&hm)[0];
        let saved = saved_stock(&stock_path(&store, &hm.id, 0), &r.parts, &r.old).unwrap();
        let half: Vec<bool> = (0..r.parts.len()).map(|i| i % 2 == 0).collect();
        write_parts(&level(&hm), &r.parts, &saved, &half, &job).unwrap();
        assert!(parts_state(&game, &hm).iter().any(|&s| !s) && parts_state(&game, &hm).iter().any(|&s| s));
        apply(&game, &hm.id, &hb, &job, &[], &store).unwrap();
        assert!(parts_state(&game, &hm).iter().all(|&s| s), "resume left stock parts");
        // and its Remove works from there
        restore_shared(&game, &hm.id, &item_of(&game, &hm), &[], &store).unwrap();
        assert!(parts_state(&game, &hm).iter().all(|&s| !s));
        eprintln!("1 ok: an install cut short resumes, and removes");

        // 2. another game version: one byte of one part differs from stock; nothing may change
        let t = level(&gm);
        let at = gm.ranges[0].parts[1][0] + 7;
        let mut f = std::fs::OpenOptions::new().read(true).write(true).open(&t).unwrap();
        let orig = read_at(&mut f, at, 1, &t).unwrap();
        f.seek(SeekFrom::Start(at)).unwrap();
        f.write_all(&[orig[0] ^ 0x5a]).unwrap();
        drop(f);
        let tex = target(&game, &gm.textures[0].path).unwrap();
        let tex_before = sha_file(&tex, &job).unwrap();
        let e = apply(&game, &gm.id, &gb, &job, &[], &store).unwrap_err();
        assert!(e.contains("isn't the game file"), "{e}");
        let st = parts_state_lenient(&game, &gm);
        assert!(st.iter().all(|s| *s != Some(true)), "a part was written");
        assert_eq!(sha_file(&tex, &job).unwrap(), tex_before);
        assert!(!with_ext(&tex, ORIGINAL).exists());
        let mut f = std::fs::OpenOptions::new().write(true).open(&t).unwrap();
        f.seek(SeekFrom::Start(at)).unwrap();
        f.write_all(&orig).unwrap();
        drop(f);
        eprintln!("2 ok: another game version is refused, nothing changed ({e})");

        // 3. Remove after something else changed the item's bytes: refused, nothing changed
        apply(&game, &gm.id, &gb, &job, &[], &store).unwrap();
        let at = gm.ranges[0].parts[0][0] + 3;
        let mut f = std::fs::OpenOptions::new().read(true).write(true).open(&t).unwrap();
        let was = read_at(&mut f, at, 1, &t).unwrap();
        f.seek(SeekFrom::Start(at)).unwrap();
        f.write_all(&[was[0] ^ 0x33]).unwrap();
        drop(f);
        let composed = sha_file(&tex, &job).unwrap();
        let e = restore_shared(&game, &gm.id, &item_of(&game, &gm), &[], &store).unwrap_err();
        assert!(e.contains("changed by something else"), "{e}");
        assert_eq!(sha_file(&tex, &job).unwrap(), composed, "texture pack changed by a refused Remove");
        let mut f = std::fs::OpenOptions::new().write(true).open(&t).unwrap();
        f.seek(SeekFrom::Start(at)).unwrap();
        f.write_all(&was).unwrap();
        drop(f);
        restore_shared(&game, &gm.id, &item_of(&game, &gm), &[], &store).unwrap();
        assert!(parts_state(&game, &gm).iter().all(|&s| !s));
        assert_eq!(sha_file(&tex, &job).unwrap(), gm.textures[0].stock.sha256);
        eprintln!("3 ok: Remove over bytes something else changed is refused ({e})");

        // 4. a hard-linked range file is refused before any change
        let link = with_ext(&level(&hm), "link");
        std::fs::hard_link(level(&hm), &link).unwrap();
        let e = apply(&game, &hm.id, &hb, &job, &[], &store).unwrap_err();
        assert!(e.contains("hard link"), "{e}");
        assert!(parts_state(&game, &hm).iter().all(|&s| !s));
        std::fs::remove_file(&link).unwrap();
        eprintln!("4 ok: hard-linked file refused ({e})");

        // 5. no texture tool: refused before any change
        let tool = std::env::var_os("FURRVI_TTPF").unwrap();
        std::env::set_var("FURRVI_TTPF", "C:\\nowhere\\furrvi-ttpf.exe");
        let e = apply(&game, &gm.id, &gb, &job, &[], &store);
        std::env::set_var("FURRVI_TTPF", &tool);
        if crate::tierbuild::bundled().is_none() {
            let e = e.unwrap_err();
            assert!(e.contains("texture tool"), "{e}");
            assert!(parts_state(&game, &gm).iter().all(|&s| !s));
            eprintln!("5 ok: missing texture tool refused ({e})");
        }

        // 6. textures in any order: GT-R in, out; SVJ in; GT-R in; SVJ out -> the pack is the GT-R-only pack
        apply(&game, &gm.id, &gb, &job, &[], &store).unwrap();
        restore_shared(&game, &gm.id, &item_of(&game, &gm), &[], &store).unwrap();
        assert_eq!(sha_file(&tex, &job).unwrap(), gm.textures[0].stock.sha256);
        apply(&game, &sm.id, &sb, &job, &[], &store).unwrap();
        let svj_in = vec![(sm.id.clone(), item_of(&game, &sm))];
        apply(&game, &gm.id, &gb, &job, &svj_in, &store).unwrap();
        let gtr_in = vec![(gm.id.clone(), item_of(&game, &gm))];
        restore_shared(&game, &sm.id, &item_of(&game, &sm), &gtr_in, &store).unwrap();
        if let Ok(only) = std::env::var("FURRVI_GTR_ONLY") {
            assert_eq!(sha_file(&tex, &job).unwrap(), sha_file(Path::new(&only), &job).unwrap(), "GT-R-only pack differs");
        }
        assert!(parts_state(&game, &sm).iter().all(|&s| !s), "SVJ parts left");
        assert!(parts_state(&game, &gm).iter().all(|&s| s), "GT-R parts lost");
        restore_shared(&game, &gm.id, &item_of(&game, &gm), &[], &store).unwrap();
        assert_eq!(sha_file(&tex, &job).unwrap(), gm.textures[0].stock.sha256);
        assert!(!with_ext(&tex, ORIGINAL).exists());
        eprintln!("6 ok: texture items in any order");

        // 7. a pack for another item id, and a damaged download
        assert!(apply(&game, "someone-else", &gb, &job, &[], &store).is_err());
        let mut broken = gb.clone();
        let n = broken.len();
        broken.truncate(n / 2);
        assert!(apply(&game, &gm.id, &broken, &job, &[], &store).is_err());
        assert!(parts_state(&game, &gm).iter().all(|&s| !s));
        eprintln!("7 ok: wrong item and cut-short pack refused");
        std::fs::remove_dir_all(&game).unwrap();
    }

    /// The emotes (env FURRVI_PACKS with fortnite-emotes-1.0.fvpack, FURRVI_STOCK, FURRVI_SCRATCH, FURRVI_EMOTES =
    /// FurrVI\dist\emotes): a stock game isn't taken in; a game an older launcher put the emotes into is taken in as
    /// the Marketplace item (record, extras.txt, stock bytes) and Remove puts the stock bytes back; the Marketplace
    /// pack then installs and removes; taking in again over the item does nothing.
    #[test]
    #[ignore]
    fn emotes_adopt_and_marketplace() {
        let dir = PathBuf::from(std::env::var("FURRVI_PACKS").unwrap());
        let stock = PathBuf::from(std::env::var("FURRVI_STOCK").unwrap());
        let emotes = PathBuf::from(std::env::var("FURRVI_EMOTES").unwrap());
        let root = PathBuf::from(std::env::var("FURRVI_SCRATCH").unwrap()).join("furrvi-market-emotes");
        let game = root.join("game");
        let config = root.join("config");
        let store = config.join(STORE);
        let job: Job = Default::default();
        let pack = std::fs::read(dir.join("fortnite-emotes-1.0.fvpack")).unwrap();
        let (man, blob) = unpack(&pack).unwrap();
        make_scratch(&game, &stock, &[&man]);
        std::fs::create_dir_all(&config).unwrap();
        let r = &man.ranges[0];
        let t = target(&game, &r.path).unwrap();
        // the scratch file may start from a stock or an emote anim.rpf (the user's has them): make it stock
        let parts: Vec<[u64; 2]> = r.parts.iter().map(|&[a, n, _]| [a, n]).collect();
        let st = range_states(&t, &r.path, r.size, &parts, &r.old, &r.new, &job).unwrap();
        if st.iter().any(|&x| x) {
            // stock bytes from the XOR pack
            assert!(adopt_emotes_at(&config, &game, &emotes).unwrap());
            let it = read_record_at(&config).items[EMOTES_ID].clone();
            restore_shared(&game, EMOTES_ID, &it, &[], &store).unwrap();
            let mut rec = read_record_at(&config);
            rec.items.remove(EMOTES_ID);
            write_record_at(&config, &rec).unwrap();
        }
        assert!(range_states(&t, &r.path, r.size, &parts, &r.old, &r.new, &job).unwrap().iter().all(|&x| !x));

        // stock: nothing taken in
        assert!(!adopt_emotes_at(&config, &game, &emotes).unwrap());
        assert!(!read_record_at(&config).items.contains_key(EMOTES_ID));
        eprintln!("stock game: nothing taken in");

        // an older launcher's install (the new bytes written by hand), then taken in
        let mut new_bytes = Vec::new();
        for &[_, n, b] in &r.parts {
            new_bytes.extend_from_slice(&blob[b as usize..(b + n) as usize]);
        }
        write_parts(&t, &parts, &new_bytes, &[true, true], &job).unwrap();
        assert!(adopt_emotes_at(&config, &game, &emotes).unwrap());
        let rec = read_record_at(&config);
        let it = rec.items[EMOTES_ID].clone();
        assert!(still_in(&game, &it));
        let extras = std::fs::read_to_string(game.join(EXTRAS)).unwrap();
        assert!(extras.lines().any(|l| l == EMOTES_ID));
        assert!(!adopt_emotes_at(&config, &game, &emotes).unwrap(), "taken in twice");
        // the Marketplace install over it changes nothing
        apply(&game, EMOTES_ID, &pack, &job, &[], &store).unwrap();
        restore_shared(&game, EMOTES_ID, &it, &[], &store).unwrap();
        assert!(range_states(&t, &r.path, r.size, &parts, &r.old, &r.new, &job).unwrap().iter().all(|&x| !x));
        eprintln!("older launcher's emotes: taken in, Remove puts stock back");

        // the Marketplace pack on a stock game
        apply(&game, EMOTES_ID, &pack, &job, &[], &store).unwrap();
        assert!(range_states(&t, &r.path, r.size, &parts, &r.old, &r.new, &job).unwrap().iter().all(|&x| x));
        restore_shared(&game, EMOTES_ID, &item_of(&game, &man), &[], &store).unwrap();
        assert!(range_states(&t, &r.path, r.size, &parts, &r.old, &r.new, &job).unwrap().iter().all(|&x| !x));
        eprintln!("Marketplace emotes: install and remove");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Each part: Some(true) new, Some(false) stock, None anything else.
    fn parts_state_lenient(game: &Path, m: &Manifest) -> Vec<Option<bool>> {
        let mut out = Vec::new();
        for r in installed_ranges(m) {
            let t = target(game, &r.path).unwrap();
            let mut f = File::open(&t).unwrap();
            for (i, &[at, n]) in r.parts.iter().enumerate() {
                let h = hex(&Sha256::digest(read_at(&mut f, at, n, &t).unwrap()));
                out.push(if h == r.new[i] { Some(true) } else if h == r.old[i] { Some(false) } else { None });
            }
        }
        out
    }

    /// The Civic pack on a scratch game from FURRVI_STOCK: each part holds the dev archive's bytes, read one part at
    /// a time. FURRVI_CIVIC_PACK, FURRVI_STOCK, FURRVI_SCRATCH, FURRVI_CIVIC_DEV (the dev levels.rpf).
    #[test]
    #[ignore]
    fn civic_pack_matches_dev() {
        let pack = std::fs::read(std::env::var("FURRVI_CIVIC_PACK").unwrap()).unwrap();
        let stock = PathBuf::from(std::env::var("FURRVI_STOCK").unwrap());
        let dev = PathBuf::from(std::env::var("FURRVI_CIVIC_DEV").unwrap());
        let game = PathBuf::from(std::env::var("FURRVI_SCRATCH").unwrap()).join("furrvi-market-civic");
        let store = game.join("store");
        let (man, _) = unpack(&pack).unwrap();
        make_scratch(&game, &stock, &[&man]);
        std::fs::create_dir_all(&store).unwrap();
        apply(&game, &man.id, &pack, &Default::default(), &[], &store).unwrap();
        let mut devf = File::open(&dev).unwrap();
        for r in &man.ranges {
            let t = target(&game, &r.path).unwrap();
            let mut f = File::open(&t).unwrap();
            for &[at, n, _] in &r.parts {
                assert_eq!(read_at(&mut f, at, n, &t).unwrap(), read_at(&mut devf, at, n, &dev).unwrap(), "{} {at}", r.path);
            }
        }
        restore_shared(&game, &man.id, &item_of(&game, &man), &[], &store).unwrap();
        assert!(parts_state(&game, &man).iter().all(|&s| !s), "not stock after Remove");
    }
}

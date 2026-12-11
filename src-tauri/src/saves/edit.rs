//! Editing GTA VI story saves (Xbox build, `SARC00xx` slots).
//!
//! The container (see `docs/save-format-research.md`, corrected 2026-12-09):
//! `ASAV header (0x170) ‖ AES-CTR(LZ4(JSAV) ‖ PKCS#7 pad) ‖ tag[32]`, where the tag is in the clear and is
//! HMAC-SHA256 over the header and the ciphertext, computed from two precomputed SHA-256 states (the key's
//! inner and outer pad blocks already absorbed). Those states are not shipped: they are read from a
//! `save-signing.txt` the player keeps beside the game (or in FurrVI's settings folder) and must match
//! [`KEYS_FINGERPRINT`]. The Xbox keeps a 296-byte "Save Game Header" blob (`1`) made from the data blob.
//!
//! Edits never re-serialise the save's JSON: the game is particular about its formatting, so each edit
//! replaces the exact bytes of one value or appends to one array, and the section is re-parsed afterwards
//! to prove it is still valid. The format facts (where money, stats, ledgers, time, health, armour, ammo and
//! consumables live, and the game's limits) follow the public notes of the Save Garage project and the
//! Noamb15 converter; no code of theirs is used.

use super::inspect::{asav_checksum, joaat, lz4_decompress, signed_joaat, SaveCipher, ASAV_HEADER, MAC_LEN};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub mod extra;
mod fogmap;
pub mod garage;
pub mod mods;

const DECOMPRESS_CAP: usize = 1 << 26;
/// The most a story save's JSAV may grow to: the Autosave's slot holds about this much.
pub const JSAV_MAX: usize = 2_080_000;
pub const KEYS_FILE: &str = "save-signing.txt";
/// SHA-256 of the 16 state words (inner then outer, big-endian). Reveals nothing about them.
const KEYS_FINGERPRINT: &str = "793a4f73ab1045d6ffc0245efa500518440777416dac932a43fee0afa897e7c4";
const SGH_SIZE: usize = 296;
const SGH_VERSION: u32 = 6;

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn put_u32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

// ---- signing -------------------------------------------------------------------------------

pub struct SignKeys {
    inner: [u32; 8],
    outer: [u32; 8],
}

impl SignKeys {
    /// 16 hexadecimal words (inner state, then outer), in any layout; `0x` prefixes allowed.
    pub fn parse(text: &str) -> Result<Self, String> {
        let words: Vec<u32> = text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .map(|t| t.trim_start_matches("0x").trim_start_matches("0X"))
            .filter(|t| t.len() == 8 && t.chars().all(|c| c.is_ascii_hexdigit()))
            .filter_map(|t| u32::from_str_radix(t, 16).ok())
            .collect();
        if words.len() != 16 {
            return Err(format!("{KEYS_FILE} must hold 16 hexadecimal words (it has {}).", words.len()));
        }
        use sha2::Digest;
        let mut h = sha2::Sha256::new();
        for w in &words {
            h.update(w.to_be_bytes());
        }
        let fp: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if fp != KEYS_FINGERPRINT {
            return Err(format!("{KEYS_FILE} does not hold the save signing states of game build 1.0.2.1."));
        }
        Ok(Self { inner: words[..8].try_into().unwrap(), outer: words[8..].try_into().unwrap() })
    }

    /// The first `save-signing.txt` found in `dirs`, else the states built into this release (see build.rs:
    /// release builds take them from `FURRVI_SAVE_SIGNING`, which never enters the public source).
    pub fn find(dirs: &[PathBuf]) -> Result<Self, String> {
        for d in dirs {
            let p = d.join(KEYS_FILE);
            if let Ok(t) = std::fs::read_to_string(&p) {
                return Self::parse(&t).map_err(|e| format!("{e} ({})", p.display()));
            }
        }
        match option_env!("FURRVI_SAVE_SIGNING_EMBED") {
            Some(t) if !t.trim().is_empty() => Self::parse(t).map_err(|e| format!("The save signing built into this FurrVI is wrong: {e}")),
            _ => Err(format!("Saves can be read but not written: this FurrVI was built without save signing, and {KEYS_FILE} was not found beside the game or in FurrVI's settings folder.")),
        }
    }

    fn compress(s: &mut [u32; 8], block: &[u8]) {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
            0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
            0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
            0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
        ];
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *s;
        for i in 0..64 {
            let t1 = h.wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25)).wrapping_add((e & f) ^ (!e & g)).wrapping_add(K[i]).wrapping_add(w[i]);
            let t2 = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22)).wrapping_add((a & b) ^ (a & c) ^ (b & c));
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in s.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *x = x.wrapping_add(y);
        }
    }

    fn resume(state: &[u32; 8], msg: &[u8]) -> [u8; 32] {
        let total = 64 + msg.len();
        let mut buf = Vec::with_capacity(msg.len() + 72);
        buf.extend_from_slice(msg);
        buf.push(0x80);
        while buf.len() % 64 != 56 {
            buf.push(0);
        }
        buf.extend_from_slice(&((total as u64) * 8).to_be_bytes());
        let mut s = *state;
        for block in buf.chunks(64) {
            Self::compress(&mut s, block);
        }
        let mut out = [0u8; 32];
        for (i, w) in s.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&w.to_be_bytes());
        }
        out
    }

    /// The integrity tag over header ‖ ciphertext.
    pub fn tag(&self, covered: &[u8]) -> [u8; 32] {
        Self::resume(&self.outer, &Self::resume(&self.inner, covered))
    }
}

// ---- LZ4 (block format) ----------------------------------------------------------------------

fn lz4_len(out: &mut Vec<u8>, mut n: usize) {
    while n >= 255 {
        out.push(255);
        n -= 255;
    }
    out.push(n as u8);
}

fn lz4_sequence(out: &mut Vec<u8>, lit: &[u8], m: Option<(usize, usize)>) {
    let ml = m.map(|(_, l)| l - 4).unwrap_or(0);
    out.push(((lit.len().min(15) as u8) << 4) | ml.min(15) as u8);
    if lit.len() >= 15 {
        lz4_len(out, lit.len() - 15);
    }
    out.extend_from_slice(lit);
    if let Some((off, _)) = m {
        out.extend_from_slice(&(off as u16).to_le_bytes());
        if ml >= 15 {
            lz4_len(out, ml - 15);
        }
    }
}

/// A plain greedy LZ4 block compressor (the format's end rules kept: the last 5 bytes are literals and no
/// match starts in the last 12).
pub fn lz4_compress(src: &[u8]) -> Vec<u8> {
    let n = src.len();
    let mut out = Vec::with_capacity(n / 3 + 16);
    let mut table = vec![usize::MAX; 1 << 16];
    let (mut anchor, mut i) = (0usize, 0usize);
    let word = |p: usize| u32::from_le_bytes(src[p..p + 4].try_into().unwrap());
    if n > 12 {
        let limit = n - 12;
        while i < limit {
            let w = word(i);
            let h = (w.wrapping_mul(2_654_435_761) >> 16) as usize;
            let cand = table[h];
            table[h] = i;
            if cand != usize::MAX && i - cand <= 65_535 && word(cand) == w {
                let max = n - 5 - i;
                let mut len = 4;
                while len < max && src[cand + len] == src[i + len] {
                    len += 1;
                }
                lz4_sequence(&mut out, &src[anchor..i], Some((i - cand, len)));
                i += len;
                anchor = i;
            } else {
                i += 1;
            }
        }
    }
    lz4_sequence(&mut out, &src[anchor..], None);
    out
}

// ---- the ASAV container ------------------------------------------------------------------------

/// A story save's data blob, opened: its header and its JSAV.
pub struct Opened {
    pub header: Vec<u8>,
    pub jsav: Vec<u8>,
    pub tag_ok: Option<bool>,
}

pub fn open(cipher: &SaveCipher, keys: Option<&SignKeys>, data: &[u8]) -> Result<Opened, String> {
    if data.len() < ASAV_HEADER + MAC_LEN + 16 || &data[..4] != b"ASAV" {
        return Err("Not an ASAV story save.".into());
    }
    if u32_at(data, 0x10) != 0x180 || u32_at(data, 0x14) != ASAV_HEADER as u32 {
        return Err("Not an encrypted story save (unexpected flags).".into());
    }
    let end = u32_at(data, 0x168) as usize;
    if end > data.len() || end < ASAV_HEADER + MAC_LEN + 16 || (end - ASAV_HEADER - MAC_LEN) % 16 != 0 {
        return Err("The save's length fields do not fit the file.".into());
    }
    let ct = &data[ASAV_HEADER..end - MAC_LEN];
    let tag_ok = keys.map(|k| k.tag(&data[..end - MAC_LEN]) == data[end - MAC_LEN..end]);
    let plain = cipher.crypt(ct);
    let pad = *plain.last().unwrap() as usize;
    if !(1..=16).contains(&pad) || plain[plain.len() - pad..].iter().any(|&b| b as usize != pad) {
        return Err("The save did not decrypt cleanly.".into());
    }
    let comp = &plain[..plain.len() - pad];
    if u32_at(data, 0x18) as usize != ASAV_HEADER + comp.len() {
        return Err("The save's compressed length does not match its header.".into());
    }
    let jsav = lz4_decompress(comp, DECOMPRESS_CAP)?;
    if u32_at(data, 0x1C) as usize != ASAV_HEADER + jsav.len() {
        return Err("The save's unpacked length does not match its header.".into());
    }
    Ok(Opened { header: data[..ASAV_HEADER].to_vec(), jsav, tag_ok })
}

/// Builds a data blob from a header (taken over from the save edited) and a JSAV.
pub fn seal(cipher: &SaveCipher, keys: &SignKeys, header: &[u8], jsav: &[u8]) -> Result<Vec<u8>, String> {
    let comp = lz4_compress(jsav);
    if lz4_decompress(&comp, DECOMPRESS_CAP)? != jsav {
        return Err("Internal error: the compressed save did not read back.".into());
    }
    let mut payload = comp.clone();
    let pad = 16 - payload.len() % 16;
    payload.extend(std::iter::repeat(pad as u8).take(pad));
    let ct = cipher.crypt(&payload);
    let mut h = header[..ASAV_HEADER].to_vec();
    put_u32(&mut h, 0x18, (ASAV_HEADER + comp.len()) as u32);
    put_u32(&mut h, 0x1C, (ASAV_HEADER + jsav.len()) as u32);
    put_u32(&mut h, 0x168, (ASAV_HEADER + ct.len() + MAC_LEN) as u32);
    let c = asav_checksum(&h);
    put_u32(&mut h, 0x160, c);
    let mut out = h;
    out.extend_from_slice(&ct);
    let tag = keys.tag(&out);
    out.extend_from_slice(&tag);
    Ok(out)
}

/// The Xbox "Save Game Header" blob made from a data blob.
pub fn save_game_header(data: &[u8]) -> Vec<u8> {
    let mut b = vec![0u8; SGH_SIZE];
    put_u32(&mut b, 0, SGH_VERSION);
    put_u32(&mut b, 4, data.len() as u32);
    put_u32(&mut b, 8, signed_joaat(data, 0));
    b[0x10..0x18].copy_from_slice(&data[0x20..0x28]);
    b[0x18..0x1C].copy_from_slice(&data[0x154..0x158]);
    b[0x1C..0x24].copy_from_slice(&data[0x18..0x20]);
    b[0x24..0x124].copy_from_slice(&data[0x28..0x128]);
    let mut x = 0;
    for (lo, hi) in [(0x10, 0x18), (0x24, 0x124), (0x18, 0x1C), (0x1C, 0x20), (0x20, 0x24), (0x08, 0x0C)] {
        x = signed_joaat(&b[lo..hi], x);
    }
    put_u32(&mut b, 0x0C, x);
    b
}

// ---- slot revisions (the emulator's v<N> folders) ----------------------------------------------

pub fn latest_revision(slot_dir: &Path) -> Result<u32, String> {
    std::fs::read_dir(slot_dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.path().join("manifest").is_file() && e.path().join("0").is_file())
        .filter_map(|e| e.file_name().to_string_lossy().strip_prefix('v').and_then(|n| n.parse::<u32>().ok()))
        .max()
        .ok_or_else(|| "This slot has no saved revision.".to_string())
}

/// Writes `data` as revision N+1 of the slot (the emulator reads only the newest), the way the emulator
/// commits: into `v<N+1>.new`, then renamed.
pub fn commit(slot_dir: &Path, data: &[u8]) -> Result<u32, String> {
    let n = latest_revision(slot_dir)?;
    let next = n + 1;
    let tmp = slot_dir.join(format!("v{next}.new"));
    let fin = slot_dir.join(format!("v{next}"));
    if fin.exists() {
        return Err(format!("Revision v{next} exists already."));
    }
    let _ = std::fs::remove_dir_all(&tmp);
    let io = |e: std::io::Error| format!("Could not write the save: {e}");
    std::fs::create_dir_all(&tmp).map_err(io)?;
    std::fs::write(tmp.join("0"), data).map_err(io)?;
    std::fs::write(tmp.join("1"), save_game_header(data)).map_err(io)?;
    std::fs::copy(slot_dir.join(format!("v{n}")).join("manifest"), tmp.join("manifest")).map_err(io)?;
    std::fs::rename(&tmp, &fin).map_err(io)?;
    Ok(next)
}

// ---- JSAV --------------------------------------------------------------------------------------

/// A JSAV taken apart into its JSON sections, the bytes between them and around them.
pub struct Jsav {
    head: Vec<u8>,
    ents: Vec<[u32; 5]>,
    pub secs: Vec<Vec<u8>>,
    gaps: Vec<Vec<u8>>,
    tail: Vec<u8>,
    min_len: usize,
}

impl Jsav {
    pub fn load(b: &[u8]) -> Result<Self, String> {
        if b.len() < 16 || &b[..4] != b"JSAV" || u32_at(b, 4) != 3 {
            return Err("The save is not a JSAV v3 container.".into());
        }
        let n = u32_at(b, 8) as usize + u32_at(b, 12) as usize;
        if n == 0 || 16 + n * 20 > b.len() {
            return Err("The JSAV section table is damaged.".into());
        }
        let ents: Vec<[u32; 5]> = (0..n).map(|i| std::array::from_fn(|k| u32_at(b, 16 + 20 * i + 4 * k))).collect();
        let span = |e: &[u32; 5]| (e[3] as usize, e[3] as usize + e[4] as usize);
        for w in ents.windows(2) {
            if span(&w[0]).1 > span(&w[1]).0 {
                return Err("The JSAV sections are out of order.".into());
            }
        }
        let end = span(&ents[n - 1]).1;
        if end + 4 > b.len() {
            return Err("The JSAV ends early.".into());
        }
        Ok(Self {
            head: b[..ents[0][3] as usize].to_vec(),
            secs: ents.iter().map(|e| b[span(e).0..span(e).1].to_vec()).collect(),
            gaps: (0..n - 1).map(|i| b[span(&ents[i]).1..span(&ents[i + 1]).0].to_vec()).collect(),
            tail: b[end..end + 4].to_vec(),
            min_len: b.len(),
            ents,
        })
    }

    pub fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.ents.iter().map(|e| e[0])
    }

    pub fn sec(&self, id: u32) -> Result<usize, String> {
        self.ents.iter().position(|e| e[0] == id).ok_or_else(|| format!("The save has no section {id:08x}."))
    }

    pub fn rebuild(&mut self) -> Vec<u8> {
        let mut out = self.head.clone();
        for i in 0..self.secs.len() {
            self.ents[i][3] = out.len() as u32;
            self.ents[i][4] = self.secs[i].len() as u32;
            out.extend_from_slice(&self.secs[i]);
            if i + 1 < self.secs.len() {
                out.extend_from_slice(&self.gaps[i]);
            }
        }
        out.extend_from_slice(&self.tail);
        for (i, e) in self.ents.iter().enumerate() {
            for (k, v) in e.iter().enumerate() {
                put_u32(&mut out, 16 + 20 * i + 4 * k, *v);
            }
        }
        // the game's padding: a NUL, then up to the next 16-byte boundary (2 to 17 zero bytes)
        let pad = 2 + (16 - (out.len() + 2) % 16) % 16;
        out.extend(std::iter::repeat(0).take(pad));
        if out.len() < self.min_len {
            out.resize(self.min_len, 0);
        }
        out
    }
}

// ---- JSON text, edited in place ----------------------------------------------------------------

fn ws(t: &[u8], mut i: usize) -> usize {
    while i < t.len() && matches!(t[i], b' ' | b'\t' | b'\r' | b'\n') {
        i += 1;
    }
    i
}

fn bad() -> String {
    "The save's JSON is not shaped as expected.".into()
}

fn skip_str(t: &[u8], mut i: usize) -> Result<usize, String> {
    i += 1;
    while i < t.len() {
        match t[i] {
            b'\\' => i += 2,
            b'"' => return Ok(i + 1),
            _ => i += 1,
        }
    }
    Err(bad())
}

/// Index just after the value starting at `i`.
fn skip(t: &[u8], i: usize) -> Result<usize, String> {
    let i = ws(t, i);
    match t.get(i) {
        Some(b'"') => skip_str(t, i),
        Some(b'{') | Some(b'[') => Ok(members(t, i)?.1),
        Some(_) => {
            let mut e = i;
            while e < t.len() && !matches!(t[e], b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n') {
                e += 1;
            }
            if e == i {
                Err(bad())
            } else {
                Ok(e)
            }
        }
        None => Err(bad()),
    }
}

/// (key, or index as text, value start, value end) of each member of the container at `i`.
fn children(t: &[u8], i: usize) -> Result<Vec<(String, usize, usize)>, String> {
    Ok(members(t, i)?.0)
}

/// The members of the container at `i`, and the index just after its closing bracket.
#[allow(clippy::type_complexity)]
fn members(t: &[u8], i: usize) -> Result<(Vec<(String, usize, usize)>, usize), String> {
    let i = ws(t, i);
    let obj = match t.get(i) {
        Some(b'{') => true,
        Some(b'[') => false,
        _ => return Err(bad()),
    };
    let close = if obj { b'}' } else { b']' };
    let mut out = Vec::new();
    let mut p = ws(t, i + 1);
    if t.get(p) == Some(&close) {
        return Ok((out, p + 1));
    }
    loop {
        let key = if obj {
            let ks = ws(t, p);
            if t.get(ks) != Some(&b'"') {
                return Err(bad());
            }
            let ke = skip_str(t, ks)?;
            let k = String::from_utf8_lossy(&t[ks + 1..ke - 1]).into_owned();
            p = ws(t, ke);
            if t.get(p) != Some(&b':') {
                return Err(bad());
            }
            p += 1;
            k
        } else {
            out.len().to_string()
        };
        let s = ws(t, p);
        let e = skip(t, s)?;
        out.push((key, s, e));
        p = ws(t, e);
        match t.get(p) {
            Some(b',') => p += 1,
            Some(c) if *c == close => return Ok((out, p + 1)),
            _ => return Err(bad()),
        }
    }
}

/// Byte span of the value at `path` (object keys as written, or array indexes).
pub fn find(t: &[u8], path: &[String]) -> Result<(usize, usize), String> {
    let mut span = (ws(t, 0), skip(t, 0)?);
    for step in path {
        let c = children(t, span.0)?;
        let hit = c.iter().find(|(k, _, _)| k == step).ok_or_else(|| format!("The save has no value at {}.", path.join(" / ")))?;
        span = (hit.1, hit.2);
    }
    Ok(span)
}

pub fn get<'a>(t: &'a [u8], path: &[String]) -> Result<&'a [u8], String> {
    let (s, e) = find(t, path)?;
    Ok(&t[s..e])
}

pub fn put(t: &[u8], path: &[String], token: &[u8]) -> Result<Vec<u8>, String> {
    let (s, e) = find(t, path)?;
    let mut out = t[..s].to_vec();
    out.extend_from_slice(token);
    out.extend_from_slice(&t[e..]);
    Ok(out)
}

fn path(steps: &[&str]) -> Vec<String> {
    steps.iter().map(|s| s.to_string()).collect()
}
fn hkey(h: u32) -> String {
    format!("$0x{h:08x}")
}
fn num(raw: &[u8]) -> Result<f64, String> {
    std::str::from_utf8(raw).ok().and_then(|s| s.trim().parse::<f64>().ok()).ok_or_else(bad)
}
fn fmt_float(v: f64) -> Vec<u8> {
    format!("{v:.6}").into_bytes()
}

// ---- the inventory -----------------------------------------------------------------------------

const SEC_INV: u32 = 0xd3f5_9a5e;
const SEC_STAT: u32 = 0x0635_cbd9;
const SEC_LEDGER: u32 = 0x6296_c122;
const K_INVS: &str = "$0x789bdd41";
const K_MAIN: &str = "$0xfc8f2620";
const K_GUID: &str = "$0xb4bfeab1";
const K_PARENT: &str = "$0xc5730137";
const K_ITEM: &str = "$0xbe8e255c";
const K_SLOT: &str = "$0x12ae4287";
const K_QTY: &str = "$0xe3fead7a";
const K_FLAG: &str = "$0x63b44f39";
const K_ITEMS: &str = "$0xabb1e011";
const K_PARENTS: &str = "$0xd558e4da";
const K_SUBLISTS: [&str; 4] = ["$0x6ebbccb1", "$0xc500ddf4", "$0x9098d12e", "$0x1085013f"];

/// The main list of one inventory (inventory 0 is Lucia's, 1 Jason's).
#[derive(Clone)]
struct Inv {
    guid: Vec<i64>,
    parent: Vec<i64>,
    item: Vec<u32>,
    slot: Vec<u32>,
    qty: Vec<i64>,
    parents: Vec<i64>,
    items_n: usize,
    used: HashSet<i64>,
}

fn data_of(v: Option<&Value>) -> Vec<Value> {
    match v {
        Some(Value::Array(a)) => a.clone(),
        Some(Value::Object(o)) => o.get("$data").and_then(|d| d.as_array()).cloned().unwrap_or_default(),
        _ => vec![],
    }
}
fn ints(v: Option<&Value>) -> Vec<i64> {
    data_of(v).iter().map(|x| x.as_i64().or_else(|| x.as_u64().map(|u| u as i64)).unwrap_or(0)).collect()
}

fn inv_count(sec: &[u8]) -> Result<usize, String> {
    let v: Value = serde_json::from_slice(sec).map_err(|_| bad())?;
    Ok(v["$0x7a47cb05"]["$0xd3f59a5e"][K_INVS].as_array().map(|a| a.len()).unwrap_or(0))
}

fn inventory(sec: &[u8], nth: usize) -> Result<Inv, String> {
    let v: Value = serde_json::from_slice(sec).map_err(|_| bad())?;
    let inv = v["$0x7a47cb05"]["$0xd3f59a5e"][K_INVS].get(nth).ok_or_else(bad)?;
    let m = &inv[K_MAIN];
    let mut i = Inv {
        guid: ints(m.get(K_GUID)),
        parent: ints(m.get(K_PARENT)),
        item: ints(m.get(K_ITEM)).iter().map(|&x| x as u32).collect(),
        slot: ints(m.get(K_SLOT)).iter().map(|&x| x as u32).collect(),
        qty: ints(m.get(K_QTY)),
        parents: ints(inv.get(K_PARENTS)),
        items_n: data_of(inv.get(K_ITEMS)).len(),
        used: HashSet::new(),
    };
    let n = i.guid.len();
    if [i.parent.len(), i.item.len(), i.slot.len(), i.qty.len()].iter().any(|&l| l != n) {
        return Err("The save's inventory columns differ in length.".into());
    }
    i.used = i.guid.iter().chain(i.parents.iter()).copied().collect();
    for k in K_SUBLISTS {
        i.used.extend(ints(inv.get(k).and_then(|l| l.get(K_GUID))));
    }
    Ok(i)
}

impl Inv {
    fn children(&self, row: usize) -> Vec<usize> {
        let g = self.guid[row];
        let Some(p) = self.parents.iter().position(|&x| x == g) else { return vec![] };
        (0..self.guid.len()).filter(|&r| r != row && self.parent[r] == p as i64).collect()
    }
    fn parent_row(&self, row: usize) -> Option<usize> {
        let g = *self.parents.get(usize::try_from(self.parent[row]).ok()?)?;
        self.guid.iter().position(|&x| x == g)
    }
    fn row_of(&self, item: u32) -> Option<usize> {
        self.item.iter().position(|&x| x == item)
    }
    /// A fresh Guid in the same family (high 32 bits) as `like`, counting up from that family's highest.
    fn fresh_guid(&mut self, like: i64) -> Result<i64, String> {
        let hi = (like as u64) >> 32;
        let mut g = self.used.iter().filter(|&&x| (x as u64) >> 32 == hi).copied().max().unwrap_or(like) as u64;
        loop {
            g = g.wrapping_add(1);
            if g >> 32 != hi {
                return Err("No free item id is left in the save.".into());
            }
            if !self.used.contains(&(g as i64)) {
                self.used.insert(g as i64);
                return Ok(g as i64);
            }
        }
    }
}

/// Position of the nth inventory's main list in the section text.
fn main_pos(t: &[u8], nth: usize) -> Result<usize, String> {
    let find_from = |pat: &[u8], from: usize| t[from..].windows(pat.len()).position(|w| w == pat).map(|p| p + from);
    let mut p = find_from(format!("\"{K_INVS}\":").as_bytes(), 0).ok_or_else(bad)?;
    for _ in 0..=nth {
        p = find_from(format!("\"{K_MAIN}\":").as_bytes(), p + 1).ok_or_else(bad)?;
    }
    Ok(p)
}

/// (start, end) of the contents of the first `key` array from the nth inventory's main list on.
fn array_span(t: &[u8], nth: usize, key: &str) -> Result<(usize, usize), String> {
    let m = main_pos(t, nth)?;
    let pat = format!("\"{key}\":");
    let k = t[m..].windows(pat.len()).position(|w| w == pat.as_bytes()).ok_or_else(bad)? + m;
    let e = t[k..].iter().position(|&c| c == b']').ok_or_else(bad)? + k;
    let s = t[..e].iter().rposition(|&c| c == b'[').ok_or_else(bad)? + 1;
    if s <= k {
        return Err(bad());
    }
    Ok((s, e))
}

fn append(t: &[u8], nth: usize, key: &str, val: &str) -> Result<Vec<u8>, String> {
    let (s, e) = array_span(t, nth, key)?;
    let mut out = t[..e].to_vec();
    if e > s {
        out.push(b',');
    }
    out.extend_from_slice(val.as_bytes());
    out.extend_from_slice(&t[e..]);
    Ok(out)
}

/// Replaces element `idx` of a comma-separated array span, checking it holds `old` first.
fn set_at(t: &[u8], span: (usize, usize), idx: usize, old: i64, new: i64) -> Result<Vec<u8>, String> {
    let body = &t[span.0..span.1];
    let mut items: Vec<&[u8]> = body.split(|&c| c == b',').collect();
    let cur = items.get(idx).ok_or_else(bad)?;
    if std::str::from_utf8(cur).ok().and_then(|s| s.trim().parse::<i64>().ok()) != Some(old) {
        return Err("The save changed while it was being edited (value check failed).".into());
    }
    let new_s = new.to_string();
    items[idx] = new_s.as_bytes();
    let mut out = t[..span.0].to_vec();
    out.extend_from_slice(&items.join(&b","[..]));
    out.extend_from_slice(&t[span.1..]);
    Ok(out)
}

fn set_qty(t: &[u8], nth: usize, row: usize, old: i64, new: i64) -> Result<Vec<u8>, String> {
    set_at(t, array_span(t, nth, K_QTY)?, row, old, new)
}

/// Index of a Guid in ParentGuids, appended when missing.
fn parent_index(t: Vec<u8>, nth: usize, inv: &mut Inv, guid: i64) -> Result<(Vec<u8>, i64), String> {
    if let Some(p) = inv.parents.iter().position(|&x| x == guid) {
        return Ok((t, p as i64));
    }
    let t = append(&t, nth, K_PARENTS, &guid.to_string())?;
    inv.parents.push(guid);
    Ok((t, inv.parents.len() as i64 - 1))
}

/// Adds a main-list row registered in Items; returns its Guid.
fn add_row(t: Vec<u8>, nth: usize, inv: &mut Inv, like: i64, parent_idx: i64, item: u32, slot: u32, qty: i64) -> Result<(Vec<u8>, i64), String> {
    let g = inv.fresh_guid(like)?;
    let row = inv.guid.len();
    let mut t = t;
    for (k, v) in [(K_GUID, g.to_string()), (K_PARENT, parent_idx.to_string()), (K_ITEM, item.to_string()), (K_SLOT, slot.to_string()), (K_QTY, qty.to_string())] {
        t = append(&t, nth, k, &v)?;
    }
    t = append(&t, nth, K_FLAG, "false")?;
    t = append(&t, nth, K_ITEMS, &((row << 4) | 1).to_string())?;
    inv.guid.push(g);
    inv.parent.push(parent_idx);
    inv.item.push(item);
    inv.slot.push(slot);
    inv.qty.push(qty);
    inv.items_n += 1;
    Ok((t, g))
}

// ---- money -------------------------------------------------------------------------------------

const CASH: u32 = 0x7c40_7083;
const BOX_SLOT: u32 = 0x58dd_14da; // slotid_currency_cash_container
const CASH_SLOT: u32 = 0xf824_8dc6; // slotid_currency_cash_20000
pub const CASH_MAX: i64 = 20_000;
/// Buck Me's own boxes in the game's fill order (box, money slot, capacity), one per tier.
const CHECKING_BOXES: [(u32, u32, i64, &str); 4] = [
    (0x2645_7c8e, 0x0068_54cf, 15_000, "Standard"),
    (0x3389_4998, 0x81cc_2559, 85_000, "Silver"),
    (0x00fc_0216, 0x9e5f_7b71, 400_000, "Gold"),
    (0xdb44_180c, 0x33af_f5cf, 1_500_000, "Black"),
];
fn savings_boxes() -> [(u32, u32, i64); 5] {
    [
        (0xcfef_dcf1, joaat("slotid_currency_cash_5000"), 5_000),
        (0xb84a_2da6, joaat("slotid_currency_cash_95000"), 95_000),
        (0xa61b_8949, joaat("slotid_currency_cash_400000"), 400_000),
        (0x6ab8_1283, joaat("slotid_currency_cash_500000"), 500_000),
        (0x88e6_4edf, joaat("slotid_currency_cash_1000000"), 1_000_000),
    ]
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankBox {
    pub label: String,
    /// What this box adds to the limit.
    pub capacity: i64,
    /// The Buck Me limit once this box is in.
    pub limit_with: i64,
    /// "active" (Buck Me holds it), "spare" (the save has it elsewhere: it can be moved in) or "missing".
    pub status: String,
    pub held: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankState {
    pub character: u32,
    pub value: i64,
    pub limit: i64,
    pub tier: String,
    pub boxes: Vec<BankBox>,
    /// Money rows past each box's first: the game does not spend them, and an edit is refused while they exist.
    pub extra_rows: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Amount {
    pub character: u32,
    pub label: String,
    pub value: i64,
    pub max: i64,
}

/// Money boxes (rows at the box slot) under an account row, with their money rows.
fn boxes_under(inv: &Inv, account_row: usize) -> Vec<(usize, Vec<usize>)> {
    inv.children(account_row)
        .into_iter()
        .filter(|&r| inv.slot[r] == BOX_SLOT)
        .map(|r| (r, inv.children(r).into_iter().filter(|&c| inv.item[c] == CASH).collect()))
        .collect()
}

fn checking_inv(jsav: &Jsav) -> Result<Option<(usize, Inv, usize)>, String> {
    let t = &jsav.secs[jsav.sec(SEC_INV)?];
    for n in 0..inv_count(t)?.min(2) {
        let inv = inventory(t, n)?;
        if let Some(r) = inv.row_of(joaat("bank_checking")) {
            return Ok(Some((n, inv, r)));
        }
    }
    Ok(None)
}

fn bank_state(n: usize, inv: &Inv, acct: usize) -> BankState {
    let boxes = boxes_under(inv, acct);
    let mut limit = 0;
    let mut out = Vec::new();
    let mut running = 0;
    let mut tier = "None".to_string();
    for (item, _, cap, label) in CHECKING_BOXES {
        let here = boxes.iter().find(|(r, _)| inv.item[*r] == item);
        let held = here.map(|(_, m)| m.iter().map(|&c| inv.qty[c]).sum()).unwrap_or(0);
        let cap_now = here.and_then(|(_, m)| m.first().map(|&c| inv.qty[c])).unwrap_or(0).max(cap);
        running += cap;
        let status = if here.is_some() {
            limit += cap_now;
            tier = label.into();
            "active"
        } else if spare_box(inv, acct, item).is_some() {
            "spare"
        } else {
            "missing"
        };
        out.push(BankBox { label: label.into(), capacity: cap, limit_with: running, status: status.into(), held });
    }
    let value = boxes.iter().flat_map(|(_, m)| m.iter()).map(|&c| inv.qty[c]).sum();
    let extra_rows = boxes.iter().map(|(_, m)| m.len().saturating_sub(1)).sum();
    BankState { character: n as u32 + 1, value, limit, tier, boxes: out, extra_rows }
}

/// An empty box of `item` the save holds outside Buck Me (one the menu's "give item" left elsewhere).
fn spare_box(inv: &Inv, checking_row: usize, item: u32) -> Option<usize> {
    (0..inv.guid.len()).find(|&r| inv.item[r] == item && inv.slot[r] == BOX_SLOT && inv.parent_row(r) != Some(checking_row) && !inv.children(r).iter().any(|&c| inv.item[c] == CASH && inv.qty[c] != 0))
}

// ---- stats and ledgers ------------------------------------------------------------------------

struct Stats {
    values: Vec<i64>,
    ids: Vec<i64>,
    owners: Vec<i64>,
    names: Vec<u32>,
    numeric: bool,
}

fn stats(t: &[u8]) -> Result<Stats, String> {
    let v: Value = serde_json::from_slice(t).map_err(|_| bad())?;
    let root = &v["$0x7a47cb05"]["$0x0635cbd9"];
    let st = &root["$0x97232209"];
    let raw = data_of(st.get("$0x450ce2f0"));
    let numeric = raw.iter().all(|x| x.is_i64() || x.is_u64());
    Ok(Stats {
        values: raw.iter().map(|x| x.as_i64().unwrap_or(0)).collect(),
        ids: ints(st.get("$0x92f37a48")),
        owners: ints(st.get("$0x46be9d78")),
        names: ints(root.get("$0x50983a95")).iter().map(|&x| x as u32).collect(),
        numeric,
    })
}

impl Stats {
    /// The base index of a named stat, or its usual index where the save's name table doesn't reach.
    fn base(&self, name: &str, usual: i64) -> Option<i64> {
        let h = joaat(name);
        match self.names.iter().position(|&x| x == h) {
            Some(p) => Some(p as i64),
            None if usual as usize >= self.names.len() => Some(usual),
            None => None,
        }
    }
    fn rows(&self, base: Option<i64>, owner: Option<i64>) -> Vec<usize> {
        let Some(b) = base else { return vec![] };
        (0..self.ids.len().min(self.values.len())).filter(|&i| self.ids[i] == b && owner.map_or(true, |o| self.owners.get(i) == Some(&o))).collect()
    }
}

fn stat_span(t: &[u8]) -> Result<(usize, usize), String> {
    let at = |pat: &str, from: usize| t[from..].windows(pat.len()).position(|w| w == pat.as_bytes()).map(|p| p + from).ok_or_else(bad);
    let p = at("\"$0x97232209\":", 0)?;
    let p = at("\"$0x450ce2f0\":", p)?;
    let s = t[p..].iter().position(|&c| c == b'[').ok_or_else(bad)? + p + 1;
    let e = t[s..].iter().position(|&c| c == b']').ok_or_else(bad)? + s;
    Ok((s, e))
}

/// Moves the stat rows `rows` from what they hold by `delta` (each row only if `keep(value)`).
fn shift_stats(t: Vec<u8>, st: &mut Stats, rows: &[usize], keep: impl Fn(i64) -> bool, to: impl Fn(i64) -> i64, log: &mut Vec<String>, what: &str) -> Result<Vec<u8>, String> {
    let mut t = t;
    for &r in rows {
        let old = st.values[r];
        if keep(old) && to(old) != old {
            t = set_at(&t, stat_span(&t)?, r, old, to(old))?;
            st.values[r] = to(old);
            log.push(format!("{what} stat: {old} → {}", to(old)));
        }
    }
    Ok(t)
}

const LEDGER_CHECKING: &str = "$0x1e1e8a08";
const LEDGER_SAVINGS: &str = "$0xf4a14422";

/// Sets the last entry of a ledger list (the newest by entry id) to `balance`, its delta moving by as much.
fn ledger_set(t: &[u8], list: &str, balance: i64, log: &mut Vec<String>) -> Result<Vec<u8>, String> {
    let v: Value = serde_json::from_slice(t).map_err(|_| bad())?;
    let book = &v["$0x24d043f2"]["$0x6296c122"]["$0x45a134ec"];
    let Some(entries) = book.get(list).and_then(|l| l.as_array()) else {
        log.push("no ledger list to update".into());
        return Ok(t.to_vec());
    };
    let Some(last) = entries.iter().filter(|e| e.get("$0x9d8e7980").is_some()).max_by_key(|e| e["$0x9d8e7980"].as_i64().unwrap_or(0)) else { return Ok(t.to_vec()) };
    let (id, delta, bal) = (last["$0x9d8e7980"].as_i64().unwrap_or(0), last["$0xa662d8be"].as_i64().ok_or_else(bad)?, last["$0x818f6f6d"].as_i64().ok_or_else(bad)?);
    if bal == balance {
        return Ok(t.to_vec());
    }
    let ls = t.windows(list.len() + 3).position(|w| w == format!("\"{list}\":").as_bytes()).ok_or_else(bad)?;
    let le = t[ls..].iter().position(|&c| c == b']').ok_or_else(bad)? + ls;
    let idpat = format!("\"$0x9d8e7980\":{id},");
    let k = t[ls..le].windows(idpat.len()).rposition(|w| w == idpat.as_bytes()).ok_or_else(bad)? + ls;
    let old = format!("\"$0xa662d8be\":{delta},\"$0x818f6f6d\":{bal}}}");
    let p = t[k..le].windows(old.len()).position(|w| w == old.as_bytes()).ok_or_else(bad)? + k;
    let new = format!("\"$0xa662d8be\":{},\"$0x818f6f6d\":{balance}}}", delta + balance - bal);
    let mut out = t[..p].to_vec();
    out.extend_from_slice(new.as_bytes());
    out.extend_from_slice(&t[p + old.len()..]);
    log.push(format!("ledger {list}: balance {bal} → {balance}"));
    Ok(out)
}

// ---- world -------------------------------------------------------------------------------------

const CODE: &str = "$0x7a47cb05";
const SCRIPT: &str = "$0x24d043f2";
const SEC_SIMPLE: u32 = 0x765f_b4e3;
const SEC_PERSIST: u32 = 0x5399_d3f4;
const SEC_SPAWN: u32 = 0xec2a_7ce9;
const SEC_PED: u32 = 0xe528_fe31;
const SEC_LOOKS: u32 = 0x9653_b39d;
const CLOCK: [(&str, &str); 6] = [("hour", "$0xc8893d05"), ("minute", "$0xfb8c5018"), ("second", "$0xae65d6cb"), ("day", "$0xdbcb068b"), ("month", "$0xbb64a995"), ("year", "$0x9ebbbabf")];
const HEALTH: &str = "$0x0834e1d0";
pub const HEALTH_MAX: f64 = 250.0;
const OUTFITS: &str = "$0x32fe6867";
const ARMOUR_PARTS: &str = "$0x5e8a4ee1";
const ARMOUR: &str = "$0x45b925e3";
const MAX_ARMOUR: &str = "$0x9f8e2fa0";

fn code_path(sec: u32, rest: &[&str]) -> Vec<String> {
    let mut p = vec![CODE.to_string(), hkey(sec)];
    p.extend(rest.iter().map(|s| s.to_string()));
    p
}
fn spawn_time_path() -> Vec<String> {
    path(&[SCRIPT, "$0xec2a7ce9", "$0x45a134ec", "$0xdee94c27", "$0x98775f68"])
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldState {
    pub hour: i64,
    pub minute: i64,
    pub health: f64,
    pub health_max: f64,
    pub armour: f64,
    pub armour_max: f64,
}

fn clock_of(t: &[u8]) -> Result<std::collections::HashMap<&'static str, i64>, String> {
    CLOCK.iter().map(|(k, h)| Ok((*k, num(get(t, &code_path(SEC_SIMPLE, &[h]))?)? as i64))).collect()
}

/// (character, part) paths of every armour part in the saved outfits.
fn armour_parts(t: &[u8]) -> Result<Vec<Vec<String>>, String> {
    let base = code_path(SEC_LOOKS, &[OUTFITS]);
    let (s, _) = find(t, &base)?;
    let mut out = Vec::new();
    for (c, cs, _) in children(t, s)? {
        let mut p = base.clone();
        p.push(c);
        p.push(ARMOUR_PARTS.into());
        let Ok((ps, _)) = find(t, &p) else { continue };
        let _ = cs;
        for (part, _, _) in children(t, ps)? {
            let mut q = p.clone();
            q.push(part);
            out.push(q);
        }
    }
    Ok(out)
}

fn world_state(j: &Jsav) -> Result<WorldState, String> {
    let clock = clock_of(&j.secs[j.sec(SEC_SIMPLE)?])?;
    let health = num(get(&j.secs[j.sec(SEC_PED)?], &code_path(SEC_PED, &[HEALTH]))?)?;
    let looks = &j.secs[j.sec(SEC_LOOKS)?];
    let (mut armour, mut armour_max) = (0.0, 0.0);
    for p in armour_parts(looks).unwrap_or_default() {
        let at = |k: &str| {
            let mut q = p.clone();
            q.push(k.into());
            get(looks, &q).and_then(num).unwrap_or(0.0)
        };
        armour += at(ARMOUR);
        armour_max += at(MAX_ARMOUR);
    }
    Ok(WorldState { hour: clock["hour"], minute: clock["minute"], health, health_max: HEALTH_MAX, armour, armour_max })
}

// ---- ammo and consumables (rows the characters already carry) ------------------------------------

const AMMO_FULL: [(&str, &str, i64); 10] = [
    ("pistol", "Pistol ammo", 100),
    ("revolver", "Revolver ammo", 100),
    ("smg", "SMG ammo", 300),
    ("rifle", "Assault rifle ammo", 300),
    ("shotgun", "Shotgun ammo", 100),
    ("sniper", "Sniper rifle ammo", 80),
    ("marksman", "Tactical rifle ammo", 120),
    ("mg", "Machine gun ammo", 200),
    ("minigun", "Minigun ammo", 300),
    ("sporting", "Small game rifle ammo", 200),
];
const CONSUMABLES: [(&str, &str, i64); 8] = [
    ("consumable_pocket_bullshark_001", "Adrenaline", 3),
    ("consumable_pocket_pills_001", "Zombix", 5),
    ("consumable_pocket_cigarettes_001", "Cigarettes", 40),
    ("consumable_pocket_cigars_001", "Macizo Cigar", 3),
    ("consumable_pocket_vape_001", "Driip Vape", 2),
    ("consumable_pocket_weed_420", "Joint", 1),
    ("consumable_pocket_manifestick_001", "Manifestick", 5),
    ("consumable_pocket_manifestick_002", "Pure Manifestick", 5),
];

/// (row, label, value, most) of the rows in the nth inventory of the given kind.
fn carried(inv: &Inv, ammo: bool) -> Vec<(usize, String, i64, i64)> {
    let (slot, table): (u32, Vec<(u32, &str, i64)>) = if ammo {
        (joaat("slotid_ammo"), AMMO_FULL.iter().map(|(n, l, m)| (joaat(&format!("ammo_{n}")), *l, *m)).collect())
    } else {
        (joaat("slotid_pocket"), CONSUMABLES.iter().map(|(n, l, m)| (joaat(n), *l, *m)).collect())
    };
    (0..inv.guid.len())
        .filter(|&r| inv.slot[r] == slot)
        .filter_map(|r| table.iter().find(|(h, _, _)| *h == inv.item[r]).map(|(_, l, m)| (r, l.to_string(), inv.qty[r], *m)))
        .collect()
}

// ---- the editor's view and its edits --------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionInfo {
    pub id: String,
    pub name: String,
    pub size: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorState {
    pub slot: String,
    pub revision: u32,
    pub title: String,
    pub saved_at: Option<String>,
    pub completion: f32,
    /// Writing is possible (signing states found, checks passed); else why not.
    pub can_write: bool,
    pub write_blocker: Option<String>,
    pub bank: Option<BankState>,
    pub savings: Option<Amount>,
    pub cash: Vec<Amount>,
    pub world: Option<WorldState>,
    pub ammo: Vec<Amount>,
    pub consumables: Vec<Amount>,
    pub sections: Vec<SectionInfo>,
    pub jsav_size: usize,
    pub jsav_max: usize,
    #[serde(flatten)]
    pub extra: extra::ExtraState,
    pub garage: garage::GarageState,
}

fn character_name(n: usize) -> &'static str {
    if n == 0 {
        "Lucia"
    } else {
        "Jason"
    }
}

fn section_name(id: u32) -> &'static str {
    match id {
        SEC_INV => "Inventory",
        SEC_STAT => "Stats",
        SEC_LEDGER => "Bank ledger",
        SEC_SIMPLE => "Clock and world",
        SEC_PERSIST => "Persistence",
        SEC_SPAWN => "Spawn point",
        SEC_PED => "Player",
        SEC_LOOKS => "Outfits",
        0x7e56_d644 => "Vehicles (checksummed: use the Garage tab)",
        0x029b_bf82 => "Version",
        0x6ac5_93ca => "Map fog",
        0x22a8_7829 => "Character attributes",
        _ => "",
    }
}

fn utf16z(b: &[u8]) -> String {
    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&w)
}

pub fn state(slot: &str, revision: u32, data: &[u8], blob1: Option<&[u8]>, opened: &Opened, keys: Result<&SignKeys, String>) -> Result<EditorState, String> {
    let j = Jsav::load(&opened.jsav)?;
    let blocker = match keys {
        Err(e) => Some(e),
        Ok(_) if opened.tag_ok != Some(true) => Some("This save's signature does not check out with the signing states, so FurrVI will not write it.".into()),
        Ok(_) if blob1.map(|b| b != save_game_header(data).as_slice()).unwrap_or(true) => Some("This save's header blob is not made the way FurrVI writes it, so FurrVI will not write it.".into()),
        Ok(_) => None,
    };
    let inv_t = &j.secs[j.sec(SEC_INV)?];
    let mut cash = Vec::new();
    let (mut ammo, mut consumables) = (Vec::new(), Vec::new());
    let mut savings = None;
    for n in 0..inv_count(inv_t)?.min(2) {
        let inv = inventory(inv_t, n)?;
        if let Some(r) = wallet_row(&inv) {
            cash.push(Amount { character: n as u32 + 1, label: character_name(n).into(), value: inv.qty[r], max: CASH_MAX });
        }
        if savings.is_none() {
            if let Some(acct) = inv.row_of(joaat("bank_savings")) {
                let v = boxes_under(&inv, acct).iter().flat_map(|(_, m)| m.iter()).map(|&c| inv.qty[c]).sum();
                savings = Some(Amount { character: n as u32 + 1, label: "Family Savings".into(), value: v, max: savings_boxes().iter().map(|b| b.2).sum() });
            }
        }
        for (_, l, v, m) in carried(&inv, true) {
            ammo.push(Amount { character: n as u32 + 1, label: l, value: v, max: m });
        }
        for (_, l, v, m) in carried(&inv, false) {
            consumables.push(Amount { character: n as u32 + 1, label: l, value: v, max: m });
        }
    }
    Ok(EditorState {
        slot: slot.into(),
        revision,
        title: utf16z(&data[0x28..0x128]),
        saved_at: chrono::DateTime::from_timestamp(u32_at(data, 0x20) as i64, 0).map(|t| t.to_rfc3339()),
        completion: f32::from_le_bytes(data[0x158..0x15C].try_into().unwrap()),
        can_write: blocker.is_none(),
        write_blocker: blocker,
        bank: checking_inv(&j)?.map(|(n, inv, r)| bank_state(n, &inv, r)),
        savings,
        cash,
        world: world_state(&j).ok(),
        ammo,
        consumables,
        sections: j.ids().map(|id| SectionInfo { id: format!("{id:08x}"), name: section_name(id).into(), size: j.secs[j.sec(id).unwrap()].len() }).collect(),
        jsav_size: opened.jsav.len(),
        jsav_max: JSAV_MAX,
        extra: extra::state(&j, &opened.jsav),
        garage: garage::state(&j),
    })
}

/// The wallet's money row: cash at the 20,000 slot, not under a bank account.
fn wallet_row(inv: &Inv) -> Option<usize> {
    let accounts = [joaat("bank_checking"), joaat("bank_savings"), joaat("property_storage")];
    (0..inv.guid.len()).find(|&r| {
        inv.item[r] == CASH && inv.slot[r] == CASH_SLOT && {
            let acct = inv.parent_row(r).and_then(|b| inv.parent_row(b)).map(|a| inv.item[a]);
            !acct.is_some_and(|a| accounts.contains(&a))
        }
    })
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CashEdit {
    pub character: u32,
    pub value: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawEdit {
    /// Section id, 8 hex digits.
    pub section: String,
    /// Object keys as written, or array indexes.
    pub path: Vec<String>,
    /// The new value as JSON text (a number, string, true, false or null).
    pub value: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EditRequest {
    /// Buck Me tier to reach: 1 Standard … 4 Black. Spare boxes are moved in, missing ones added.
    pub bank_tier: Option<u32>,
    pub bank: Option<i64>,
    pub savings: Option<i64>,
    #[serde(default)]
    pub cash: Vec<CashEdit>,
    pub hour: Option<i64>,
    pub minute: Option<i64>,
    pub health: Option<f64>,
    #[serde(default)]
    pub armour_full: bool,
    #[serde(default)]
    pub ammo_full: bool,
    #[serde(default)]
    pub consumables_full: bool,
    #[serde(default)]
    pub raw: Vec<RawEdit>,
    #[serde(flatten)]
    pub extra: extra::ExtraEdits,
    /// Vehicles to swap, remove and add.
    #[serde(default)]
    pub garage: garage::GarageEdits,
}

/// Applies `req` to a JSAV; returns the new JSAV and what changed.
pub fn apply(jsav: &[u8], req: &EditRequest) -> Result<(Vec<u8>, Vec<String>), String> {
    let mut j = Jsav::load(jsav)?;
    let mut log = Vec::new();
    let i_inv = j.sec(SEC_INV)?;
    let i_stat = j.sec(SEC_STAT)?;
    let mut st = stats(&j.secs[i_stat])?;
    let money_base = |st: &Stats, name: &str, usual: i64| st.base(name, usual);

    // Buck Me: its tier, then its balance
    if req.bank_tier.is_some() || req.bank.is_some() {
        let (n, mut inv, acct) = checking_inv(&j)?.ok_or("This save has no Buck Me account yet.")?;
        let mut t = j.secs[i_inv].clone();
        let before = bank_state(n, &inv, acct);
        if before.extra_rows > 0 {
            return Err(format!("Buck Me holds {} extra money stacks the game doesn't spend; FurrVI leaves such a bank alone.", before.extra_rows));
        }
        if let Some(tier) = req.bank_tier {
            let tier = (tier as usize).clamp(1, CHECKING_BOXES.len());
            let acct_guid = inv.guid[acct];
            for (item, _, _, label) in CHECKING_BOXES.iter().take(tier) {
                if boxes_under(&inv, acct).iter().any(|(r, _)| inv.item[*r] == *item) {
                    continue;
                }
                let (t2, idx) = parent_index(t, n, &mut inv, acct_guid)?;
                t = t2;
                if let Some(r) = spare_box(&inv, acct, *item) {
                    let old = inv.parent[r];
                    t = set_at(&t, array_span(&t, n, K_PARENT)?, r, old, idx)?;
                    inv.parent[r] = idx;
                    log.push(format!("Buck Me: moved the spare {label} box in"));
                } else {
                    let (t2, _) = add_row(t, n, &mut inv, acct_guid, idx, *item, BOX_SLOT, 1)?;
                    t = t2;
                    log.push(format!("Buck Me: added the {label} box"));
                }
            }
        }
        let now = bank_state(n, &inv, acct);
        let target = req.bank.unwrap_or(before.value);
        if !(0..=now.limit).contains(&target) {
            return Err(format!("Buck Me can hold at most ${} at its {} tier.", now.limit, now.tier));
        }
        // fill the own boxes in the game's order: each box's first money row
        let mut left = target;
        for (item, money_slot, cap, label) in CHECKING_BOXES {
            let Some((box_row, rows)) = boxes_under(&inv, acct).into_iter().find(|(r, _)| inv.item[*r] == item) else { continue };
            let cap = rows.first().map(|&c| inv.qty[c]).unwrap_or(0).max(cap);
            let amount = left.min(cap);
            left -= amount;
            match rows.first() {
                Some(&m) if inv.qty[m] != amount => {
                    t = set_qty(&t, n, m, inv.qty[m], amount)?;
                    log.push(format!("Buck Me {label} box: {} → {amount}", inv.qty[m]));
                    inv.qty[m] = amount;
                }
                Some(_) => {}
                None if amount > 0 => {
                    let bg = inv.guid[box_row];
                    let (t2, idx) = parent_index(t, n, &mut inv, bg)?;
                    let (t3, _) = add_row(t2, n, &mut inv, bg, idx, CASH, money_slot, amount)?;
                    t = t3;
                    log.push(format!("Buck Me {label} box: 0 → {amount}"));
                }
                None => {}
            }
        }
        j.secs[i_inv] = t;
        if target != before.value {
            let owner = Some(n as i64 + 1);
            let old = before.value;
            let mut s = j.secs[i_stat].clone();
            let rows = st.rows(money_base(&st, "moneyownednowbank", 262), owner);
            s = shift_stats(s, &mut st, &rows, |v| v >= old, |v| v - old + target, &mut log, "Bank")?;
            let rows = st.rows(money_base(&st, "moneyownednow", 274), owner);
            s = shift_stats(s, &mut st, &rows, |v| v >= old, |v| v - old + target, &mut log, "Money owned")?;
            j.secs[i_stat] = s;
            let i_led = j.sec(SEC_LEDGER)?;
            j.secs[i_led] = ledger_set(&j.secs[i_led], LEDGER_CHECKING, target, &mut log)?;
        }
    }

    // Family Savings
    if let Some(target) = req.savings {
        let t0 = j.secs[i_inv].clone();
        let mut done = false;
        for n in 0..inv_count(&t0)?.min(2) {
            let mut inv = inventory(&t0, n)?;
            let Some(acct) = inv.row_of(joaat("bank_savings")) else { continue };
            let max: i64 = savings_boxes().iter().map(|b| b.2).sum();
            if !(0..=max).contains(&target) {
                return Err(format!("Family Savings holds at most ${max}."));
            }
            let old: i64 = boxes_under(&inv, acct).iter().flat_map(|(_, m)| m.iter()).map(|&c| inv.qty[c]).sum();
            let mut t = t0.clone();
            let mut left = target;
            let acct_guid = inv.guid[acct];
            for (item, money_slot, cap) in savings_boxes() {
                let amount = left.min(cap);
                left -= amount;
                let found = boxes_under(&inv, acct).into_iter().find(|(r, _)| inv.item[*r] == item);
                match found {
                    Some((_, rows)) if !rows.is_empty() => {
                        let m = rows[0];
                        if inv.qty[m] != amount {
                            t = set_qty(&t, n, m, inv.qty[m], amount)?;
                            inv.qty[m] = amount;
                        }
                        for &extra in &rows[1..] {
                            if inv.qty[extra] != 0 {
                                t = set_qty(&t, n, extra, inv.qty[extra], 0)?;
                                inv.qty[extra] = 0;
                            }
                        }
                    }
                    _ if amount == 0 => {}
                    found => {
                        let box_guid = match found {
                            Some((r, _)) => inv.guid[r],
                            None => {
                                let (t2, idx) = parent_index(t, n, &mut inv, acct_guid)?;
                                let (t3, g) = add_row(t2, n, &mut inv, acct_guid, idx, item, BOX_SLOT, 1)?;
                                t = t3;
                                g
                            }
                        };
                        let (t2, idx) = parent_index(t, n, &mut inv, box_guid)?;
                        let (t3, _) = add_row(t2, n, &mut inv, box_guid, idx, CASH, money_slot, amount)?;
                        t = t3;
                    }
                }
            }
            j.secs[i_inv] = t;
            log.push(format!("Family Savings: {old} → {target}"));
            let rows = st.rows(money_base(&st, "moneyownednowsavings", 275), None);
            j.secs[i_stat] = shift_stats(j.secs[i_stat].clone(), &mut st, &rows, |v| v == old, |_| target, &mut log, "Savings")?;
            let i_led = j.sec(SEC_LEDGER)?;
            j.secs[i_led] = ledger_set(&j.secs[i_led], LEDGER_SAVINGS, target, &mut log)?;
            done = true;
            break;
        }
        if !done {
            return Err("This save has no Family Savings account yet.".into());
        }
    }

    // cash
    for c in &req.cash {
        let n = c.character.checked_sub(1).ok_or("Unknown character.")? as usize;
        if !(0..=CASH_MAX).contains(&c.value) {
            return Err(format!("Cash goes up to ${CASH_MAX}."));
        }
        let inv = inventory(&j.secs[i_inv], n)?;
        let r = wallet_row(&inv).ok_or("That character carries no cash row.")?;
        let old = inv.qty[r];
        if old == c.value {
            continue;
        }
        j.secs[i_inv] = set_qty(&j.secs[i_inv], n, r, old, c.value)?;
        log.push(format!("{} cash: {old} → {}", character_name(n), c.value));
        let owner = Some(n as i64 + 1);
        let rows = st.rows(money_base(&st, "moneyownednowpocket", 265), owner);
        let moved = rows.iter().any(|&r| st.values[r] == old);
        j.secs[i_stat] = shift_stats(j.secs[i_stat].clone(), &mut st, &rows, |v| v == old, |_| c.value, &mut log, "Cash")?;
        if moved {
            let rows = st.rows(money_base(&st, "moneyownednow", 274), owner);
            j.secs[i_stat] = shift_stats(j.secs[i_stat].clone(), &mut st, &rows, |v| v >= old, |v| v - old + c.value, &mut log, "Money owned")?;
        }
    }

    // time of day (three copies), health, armour
    if req.hour.is_some() || req.minute.is_some() {
        let (h, m) = (req.hour.unwrap_or(-1), req.minute.unwrap_or(0));
        if !(0..=23).contains(&h) || !(0..=59).contains(&m) {
            return Err("The time of day must be 00:00 to 23:59.".into());
        }
        let i_simple = j.sec(SEC_SIMPLE)?;
        let now = clock_of(&j.secs[i_simple])?;
        for sec in [SEC_SIMPLE, SEC_PERSIST] {
            let i = j.sec(sec)?;
            let mut t = j.secs[i].clone();
            for (k, v) in [("hour", h), ("minute", m), ("second", 0)] {
                let key = CLOCK.iter().find(|(n, _)| *n == k).unwrap().1;
                t = put(&t, &code_path(sec, &[key]), v.to_string().as_bytes())?;
            }
            j.secs[i] = t;
        }
        let date = chrono::NaiveDate::from_ymd_opt(now["year"] as i32, now["month"] as u32 + 1, now["day"] as u32).ok_or_else(bad)?;
        let epoch = date.and_hms_opt(h as u32, m as u32, 0).ok_or_else(bad)?.and_utc().timestamp();
        let i_spawn = j.sec(SEC_SPAWN)?;
        j.secs[i_spawn] = put(&j.secs[i_spawn], &spawn_time_path(), epoch.to_string().as_bytes())?;
        log.push(format!("Time of day: {:02}:{:02} → {h:02}:{m:02}", now["hour"], now["minute"]));
    }
    if let Some(v) = req.health {
        if !(1.0..=HEALTH_MAX).contains(&v) {
            return Err(format!("Health goes from 1 to {HEALTH_MAX}."));
        }
        let i = j.sec(SEC_PED)?;
        let p = code_path(SEC_PED, &[HEALTH]);
        let old = num(get(&j.secs[i], &p)?)?;
        j.secs[i] = put(&j.secs[i], &p, &fmt_float(v))?;
        log.push(format!("Health: {old} → {v}"));
    }
    if req.armour_full {
        let i = j.sec(SEC_LOOKS)?;
        let mut t = j.secs[i].clone();
        let mut n = 0;
        for p in armour_parts(&t)? {
            let mut a = p.clone();
            a.push(ARMOUR.into());
            let mut mx = p.clone();
            mx.push(MAX_ARMOUR.into());
            let (cur, max) = (num(get(&t, &a)?)?, num(get(&t, &mx)?)?);
            if max > cur {
                t = put(&t, &a, &fmt_float(max))?;
                n += 1;
            }
        }
        j.secs[i] = t;
        log.push(format!("Armour: {n} parts filled"));
    }

    // ammo and consumables: the rows the characters carry, filled to the game's own most
    for (on, ammo) in [(req.ammo_full, true), (req.consumables_full, false)] {
        if !on {
            continue;
        }
        for n in 0..inv_count(&j.secs[i_inv])?.min(2) {
            let inv = inventory(&j.secs[i_inv], n)?;
            for (r, label, v, most) in carried(&inv, ammo) {
                if v < most {
                    j.secs[i_inv] = set_qty(&j.secs[i_inv], n, r, v, most)?;
                    log.push(format!("{} {label}: {v} → {most}", character_name(n)));
                }
            }
        }
    }

    // position, map, characters, armour by value, items, every stat
    extra::apply(&mut j, &req.extra, &mut log)?;

    // vehicles
    garage::apply(&mut j, &req.garage, &mut log)?;

    // single values, by path
    for r in &req.raw {
        let id = u32::from_str_radix(r.section.trim_start_matches("0x"), 16).map_err(|_| "Bad section id.")?;
        if id == 0x7e56_d644 {
            return Err("The vehicles section carries its own checksum; use the Garage tab for vehicles.".into());
        }
        let new: Value = serde_json::from_str(&r.value).map_err(|_| format!("{} is not a JSON value.", r.value))?;
        if new.is_object() || new.is_array() {
            return Err("Only single values (numbers, text, true, false) can be edited.".into());
        }
        let i = j.sec(id)?;
        let old = get(&j.secs[i], &r.path)?.to_vec();
        let old_v: Value = serde_json::from_slice(&old).map_err(|_| bad())?;
        if old_v.is_object() || old_v.is_array() {
            return Err(format!("{} holds a group of values, not one.", r.path.join(" / ")));
        }
        j.secs[i] = put(&j.secs[i], &r.path, serde_json::to_string(&new).unwrap().as_bytes())?;
        log.push(format!("{:08x} {}: {} → {}", id, r.path.join("/"), String::from_utf8_lossy(&old), r.value));
    }

    // every section must still be JSON, and the inventory's columns must still line up
    for (k, s) in j.secs.iter().enumerate() {
        serde_json::from_slice::<serde::de::IgnoredAny>(s).map_err(|e| format!("Internal error: section {k} is no longer valid JSON ({e}); nothing was written."))?;
    }
    for n in 0..inv_count(&j.secs[i_inv])?.min(2) {
        let inv = inventory(&j.secs[i_inv], n)?;
        if inv.items_n < inv.guid.len().min(1) {
            return Err("Internal error: the inventory lost its item registry; nothing was written.".into());
        }
    }
    let _ = st.numeric;
    let out = j.rebuild();
    if out.len() > JSAV_MAX && out.len() > jsav.len() {
        return Err(format!("These edits would grow the save to {} bytes, past the {JSAV_MAX} the game's save slot holds; nothing was written.", out.len()));
    }
    Ok((out, log))
}

/// A section's text, for the Advanced view.
pub fn section_text(jsav: &[u8], id: &str) -> Result<String, String> {
    let j = Jsav::load(jsav)?;
    let id = u32::from_str_radix(id.trim_start_matches("0x"), 16).map_err(|_| "Bad section id.")?;
    Ok(String::from_utf8_lossy(&j.secs[j.sec(id)?]).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds with FURRVI_SAVE_SIGNING carry states that pass the fingerprint, and find them with no file.
    #[test]
    fn built_in_signing_checks_out() {
        if option_env!("FURRVI_SAVE_SIGNING_EMBED").is_none() {
            return;
        }
        let empty = std::env::temp_dir().join("furrvi-no-keys-here");
        assert!(SignKeys::find(&[empty]).is_ok());
    }

    #[test]
    fn lz4_round_trips() {
        let mut src = Vec::new();
        for i in 0..20_000u32 {
            src.extend_from_slice(format!("{{\"$0x{:08x}\":{}}},", i % 97, i % 13).as_bytes());
        }
        let c = lz4_compress(&src);
        assert!(c.len() < src.len() / 3);
        assert_eq!(lz4_decompress(&c, 1 << 24).unwrap(), src);
        for small in [&b""[..], b"a", b"abcdabcdabcdabcd", b"0123456789012"] {
            assert_eq!(lz4_decompress(&lz4_compress(small), 1 << 10).unwrap(), small);
        }
    }

    #[test]
    fn json_paths_edit_in_place() {
        let t = br#"{"a":{"b":[1, 2,3],"c":"x,y"},"d":1.500000}"#;
        assert_eq!(get(t, &path(&["a", "b", "1"])).unwrap(), b"2");
        assert_eq!(get(t, &path(&["a", "c"])).unwrap(), br#""x,y""#);
        let u = put(t, &path(&["d"]), b"2.000000").unwrap();
        assert_eq!(&u[..], &br#"{"a":{"b":[1, 2,3],"c":"x,y"},"d":2.000000}"#[..]);
        assert!(get(t, &path(&["a", "z"])).is_err());
        let e = br#"{"a":[],"b":{}}"#;
        assert_eq!(get(e, &path(&["b"])).unwrap(), b"{}");
    }

    /// The editor's newer edits on a real save (FURRVI_TEST_SAVE): position, map, characters, items and a stat,
    /// sealed, opened again and read back.
    #[test]
    fn live_extra_edits() {
        let Ok(p) = std::env::var("FURRVI_TEST_SAVE") else { return };
        let cipher = SaveCipher::from_exe(Path::new(&std::env::var("FURRVI_TEST_EXE").unwrap())).unwrap();
        let keys = SignKeys::find(&[PathBuf::from(std::env::var("FURRVI_TEST_KEYS").unwrap())]).unwrap();
        let data = std::fs::read(&p).unwrap();
        let o = open(&cipher, Some(&keys), &data).unwrap();
        let st = state("SARC", 1, &data, Some(&save_game_header(&data)), &o, Ok(&keys)).unwrap();
        eprintln!("before: pos {:?} map {:?} chars {:?}\nitems {} missing {:?} stats {} jsav {}", st.extra.position, st.extra.map, st.extra.characters, st.extra.items.len(), st.extra.missing_items.iter().map(|m| (m.character, m.label.clone())).collect::<Vec<_>>(), st.extra.stat_count, st.jsav_size);
        let bank = extra::stat_rows(&o.jsav, "moneyownednowbank", None, 10).unwrap();
        eprintln!("bank stat rows: {:?}", bank.rows.iter().map(|r| (r.group.clone(), r.row, r.owner, r.value.clone())).collect::<Vec<_>>());
        let row = bank.rows[0].clone();
        let mut items: Vec<extra::ItemEdit> = st.extra.items.iter().chain(st.extra.missing_items.iter()).map(|i| extra::ItemEdit { character: i.character, item: i.item.clone(), value: i.max }).collect();
        items.retain(|i| !i.item.is_empty());
        let req = EditRequest {
            extra: extra::ExtraEdits {
                teleport: Some([1643.571167, 1745.543701, 2.940661]),
                reveal_map: true,
                characters: vec![extra::CharacterEdit { character: 1, meter: Some(100), skills: Some(99), growth: vec![Some(100), Some(100), Some(100), Some(100)], profile: Some(4.0) }],
                armour: None,
                items,
                stats: vec![extra::StatEdit { group: row.group.clone(), row: row.row, old: row.value.clone(), value: (row.value.parse::<i64>().unwrap() + 1).to_string() }],
            },
            ..Default::default()
        };
        let (edited, log) = apply(&o.jsav, &req).unwrap();
        eprintln!("{}", log.join("\n"));
        let sealed = seal(&cipher, &keys, &o.header, &edited).unwrap();
        let back = open(&cipher, Some(&keys), &sealed).unwrap();
        assert_eq!(back.jsav, edited);
        assert_eq!(back.tag_ok, Some(true));
        let st2 = state("SARC", 2, &sealed, Some(&save_game_header(&sealed)), &back, Ok(&keys)).unwrap();
        assert!(st2.can_write);
        let pos = st2.extra.position.unwrap();
        assert!((pos.x - 1643.571167).abs() < 1e-4 && (pos.z - 2.940661).abs() < 1e-4);
        let map = st2.extra.map.unwrap();
        assert_eq!((map.revealed, map.visited), (map.total, map.visited_total));
        let lucia = st2.extra.characters.iter().find(|c| c.character == 1).unwrap();
        assert_eq!((lucia.meter, lucia.skills, lucia.growth.clone(), lucia.profile), (100, 99, vec![100; 4], 4.0));
        assert!(st2.extra.missing_items.is_empty());
        assert!(st2.extra.items.iter().all(|i| i.value == i.max));
        let bank2 = extra::stat_rows(&back.jsav, "moneyownednowbank", None, 10).unwrap();
        assert_eq!(bank2.rows[0].value, (row.value.parse::<i64>().unwrap() + 1).to_string());
        eprintln!("after: jsav {} → {} bytes", o.jsav.len(), edited.len());
        // a second run of the same edits changes nothing more
        let (again, log2) = apply(&edited, &EditRequest { extra: extra::ExtraEdits { reveal_map: true, ..Default::default() }, ..Default::default() }).unwrap();
        assert_eq!(again, edited, "{log2:?}");
    }

    /// The garage on a real save (FURRVI_TEST_SAVE): a vehicle added to every garage with room, one garage vehicle
    /// swapped, the others that may go removed; sealed, opened again and read back. Nothing else may change.
    #[test]
    fn live_garage_edits() {
        let Ok(p) = std::env::var("FURRVI_TEST_SAVE") else { return };
        let cipher = SaveCipher::from_exe(Path::new(&std::env::var("FURRVI_TEST_EXE").unwrap())).unwrap();
        let keys = SignKeys::find(&[PathBuf::from(std::env::var("FURRVI_TEST_KEYS").unwrap())]).unwrap();
        let data = std::fs::read(&p).unwrap();
        let o = open(&cipher, Some(&keys), &data).unwrap();
        let st = state("SARC", 1, &data, Some(&save_game_header(&data)), &o, Ok(&keys)).unwrap();
        let g = &st.garage;
        assert!(g.blocker.is_none(), "{:?}", g.blocker);
        let cat = garage::choices();
        let (a, b) = (&cat.models[0], &cat.models[cat.models.len() / 2]);
        let parked: Vec<_> = g.vehicles.iter().filter(|v| v.kind == "garage").collect();
        let swapped = parked.first().copied();
        let removed: Vec<_> = parked.iter().skip(1).filter(|v| v.remove_blocker.is_none()).map(|v| v.id.clone()).collect();
        let into: Vec<_> = g.garages.iter().filter(|x| x.free > 0).collect();
        let req = EditRequest {
            garage: garage::GarageEdits {
                swaps: swapped.iter().map(|v| garage::Swap { vehicle: v.id.clone(), model: b.hash.clone(), kit: b.kits[0].kit.clone() }).collect(),
                removes: removed.clone(),
                adds: into.iter().map(|x| garage::Add { garage: x.id.clone(), model: a.hash.clone(), kit: a.kits[0].kit.clone() }).collect(),
                mods: vec![],
            },
            ..Default::default()
        };
        let (edited, log) = apply(&o.jsav, &req).unwrap();
        eprintln!("{}", log.join("\n"));
        assert_eq!(log.len(), swapped.iter().count() + removed.len() + into.len());
        let sealed = seal(&cipher, &keys, &o.header, &edited).unwrap();
        let back = open(&cipher, Some(&keys), &sealed).unwrap();
        assert_eq!(back.jsav, edited);
        assert_eq!(back.tag_ok, Some(true));
        let st2 = state("SARC", 1, &sealed, Some(&save_game_header(&sealed)), &back, Ok(&keys)).unwrap();
        assert!(st2.can_write);
        let g2 = &st2.garage;
        assert!(g2.blocker.is_none(), "{:?}", g2.blocker);
        assert_eq!(g2.vehicles.len(), g.vehicles.len() + into.len() - removed.len());
        if let Some(v) = swapped {
            let now = g2.vehicles.iter().find(|x| x.id == v.id).unwrap();
            assert_eq!((now.name.as_str(), now.place.as_str(), now.built, now.colour.as_deref()), (b.name.as_str(), v.place.as_str(), false, Some(b.kits[0].colour.as_str())));
        }
        assert!(removed.iter().all(|id| !g2.vehicles.iter().any(|v| v.id == *id)));
        for x in &into {
            let new: Vec<_> = g2.vehicles.iter().filter(|v| v.garage.as_deref() == Some(x.id.as_str()) && !g.vehicles.iter().any(|o| o.id == v.id)).collect();
            assert_eq!(new.len(), 1, "{}", x.label);
            assert_eq!((new[0].name.as_str(), new[0].built, new[0].remove_blocker.as_deref()), (a.name.as_str(), false, None));
        }
        // the vehicles that were left alone read as before, and so does the rest of the save
        for v in g.vehicles.iter().filter(|v| Some(v.id.as_str()) != swapped.map(|s| s.id.as_str()) && !removed.contains(&v.id)) {
            let now = g2.vehicles.iter().find(|x| x.id == v.id && x.plate == v.plate && x.name == v.name).unwrap();
            assert_eq!((now.place.as_str(), now.built, &now.remove_blocker), (v.place.as_str(), v.built, &v.remove_blocker));
        }
        let rest = |s: &EditorState| {
            let mut v = serde_json::to_value(s).unwrap();
            for k in ["garage", "sections", "jsavSize", "jsav_size"] {
                v.as_object_mut().unwrap().remove(k);
            }
            v
        };
        assert_eq!(rest(&st), rest(&st2));
        eprintln!("jsav {} → {} bytes; vehicles {} → {}", o.jsav.len(), edited.len(), g.vehicles.len(), g2.vehicles.len());
        if let Ok(out) = std::env::var("FURRVI_TEST_OUT") {
            std::fs::write(out, &sealed).unwrap();
        }
    }

    /// A Montagne on a real save (FURRVI_TEST_SAVE) swapped to the Police Montagne: sealed, opened again and read
    /// back as a finished police car with the same place, plate and trunk. FURRVI_TEST_OUT keeps the result.
    #[test]
    fn live_police_swap() {
        let Ok(p) = std::env::var("FURRVI_TEST_SAVE") else { return };
        let cipher = SaveCipher::from_exe(Path::new(&std::env::var("FURRVI_TEST_EXE").unwrap())).unwrap();
        let keys = SignKeys::find(&[PathBuf::from(std::env::var("FURRVI_TEST_KEYS").unwrap())]).unwrap();
        let data = std::fs::read(&p).unwrap();
        let o = open(&cipher, Some(&keys), &data).unwrap();
        let st = state("SARC", 1, &data, Some(&save_game_header(&data)), &o, Ok(&keys)).unwrap();
        let Some(v) = st.garage.vehicles.iter().find(|v| v.model == "montagne") else { return };
        let cat = garage::choices();
        let pm = cat.models.iter().find(|m| m.name == "Police Montagne").unwrap();
        let req = EditRequest {
            garage: garage::GarageEdits { swaps: vec![garage::Swap { vehicle: v.id.clone(), model: pm.hash.clone(), kit: pm.kits[0].preset.clone() }], ..Default::default() },
            ..Default::default()
        };
        let (edited, log) = apply(&o.jsav, &req).unwrap();
        eprintln!("{}", log.join("\n"));
        let sealed = seal(&cipher, &keys, &o.header, &edited).unwrap();
        let back = open(&cipher, Some(&keys), &sealed).unwrap();
        assert_eq!(back.tag_ok, Some(true));
        let st2 = state("SARC", 1, &sealed, Some(&save_game_header(&sealed)), &back, Ok(&keys)).unwrap();
        assert!(st2.can_write && st2.garage.blocker.is_none());
        let now = st2.garage.vehicles.iter().find(|x| x.id == v.id).unwrap();
        assert_eq!((now.name.as_str(), now.plate.as_str(), now.place.as_str(), now.built, &now.remove_blocker), ("Police Montagne", v.plate.as_str(), v.place.as_str(), true, &v.remove_blocker));
        assert_eq!(st2.garage.vehicles.len(), st.garage.vehicles.len());
        eprintln!("{} {} → {} {} at {}", v.name, v.plate, now.name, now.plate, now.place);
        if let Ok(out) = std::env::var("FURRVI_TEST_OUT") {
            std::fs::write(out, &sealed).unwrap();
        }
    }

    /// Research aid: writes every section of the saves in FURRVI_DUMP_SAVES (`;`-separated paths to `0` files) as
    /// text into FURRVI_DUMP_DIR/<n>/<id>.json. Skipped when the variable isn't set.
    #[test]
    fn dump_sections() {
        let Ok(list) = std::env::var("FURRVI_DUMP_SAVES") else { return };
        let out = PathBuf::from(std::env::var("FURRVI_DUMP_DIR").unwrap());
        let cipher = SaveCipher::from_exe(Path::new(&std::env::var("FURRVI_TEST_EXE").unwrap())).unwrap();
        for (n, p) in list.split(';').filter(|s| !s.is_empty()).enumerate() {
            let data = std::fs::read(p).unwrap();
            let o = open(&cipher, None, &data).unwrap();
            let j = Jsav::load(&o.jsav).unwrap();
            let dir = out.join(n.to_string());
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("source.txt"), p).unwrap();
            for id in j.ids().collect::<Vec<_>>() {
                std::fs::write(dir.join(format!("{id:08x}.json")), section_text(&o.jsav, &format!("{id:08x}")).unwrap()).unwrap();
            }
        }
    }

    /// The mod shop on a real save (FURRVI_TEST_SAVE): every performance group of every built vehicle takes
    /// another option, the save is sealed and opened again, and the options read back fitted.
    #[test]
    fn live_mod_shop() {
        let Ok(p) = std::env::var("FURRVI_TEST_SAVE") else { return };
        let cipher = SaveCipher::from_exe(Path::new(&std::env::var("FURRVI_TEST_EXE").unwrap())).unwrap();
        let keys = SignKeys::find(&[PathBuf::from(std::env::var("FURRVI_TEST_KEYS").unwrap())]).unwrap();
        let data = std::fs::read(&p).unwrap();
        let o = open(&cipher, Some(&keys), &data).unwrap();
        let st = state("SARC", 1, &data, Some(&save_game_header(&data)), &o, Ok(&keys)).unwrap();
        let mut edits = Vec::new();
        for v in st.garage.vehicles.iter().filter(|v| !v.id.is_empty()) {
            for s in v.mods.iter().filter(|s| s.kind == "performance") {
                let to = s.options.iter().rev().find(|o| o.part != s.current).unwrap();
                edits.push(garage::ModEdit { vehicle: v.id.clone(), group: s.group, part: to.part.clone() });
            }
            eprintln!("{} ({}): {} part groups, {} performance", v.name, v.plate, v.mods.len(), v.mods.iter().filter(|s| s.kind == "performance").count());
        }
        if edits.is_empty() {
            eprintln!("no built vehicle with a mod list in this save");
            return;
        }
        let req = EditRequest { garage: garage::GarageEdits { mods: edits.clone(), ..Default::default() }, ..Default::default() };
        let (edited, log) = apply(&o.jsav, &req).unwrap();
        eprintln!("{}", log.join("\n"));
        assert_eq!(log.iter().filter(|l| l.starts_with("Garage:")).count(), edits.len());
        let sealed = seal(&cipher, &keys, &o.header, &edited).unwrap();
        let back = open(&cipher, Some(&keys), &sealed).unwrap();
        assert_eq!((back.jsav == edited, back.tag_ok), (true, Some(true)));
        let st2 = state("SARC", 2, &sealed, Some(&save_game_header(&sealed)), &back, Ok(&keys)).unwrap();
        assert!(st2.can_write && st2.garage.blocker.is_none());
        assert_eq!(st2.garage.vehicles.len(), st.garage.vehicles.len());
        for e in &edits {
            let v = st2.garage.vehicles.iter().find(|v| v.id == e.vehicle).unwrap();
            assert_eq!(v.mods.iter().find(|s| s.group == e.group).map(|s| s.current.as_str()), Some(e.part.as_str()), "{}", v.name);
            let was = st.garage.vehicles.iter().find(|x| x.id == e.vehicle).unwrap();
            assert_eq!((&v.plate, &v.place, v.built), (&was.plate, &was.place, true));
        }
    }

    /// Opens a real save (path in FURRVI_TEST_SAVE, keys beside it), rewrites it unchanged and edited, and
    /// checks every step reads back. Skipped when the variable isn't set.
    #[test]
    fn live_round_trip() {
        let Ok(p) = std::env::var("FURRVI_TEST_SAVE") else { return };
        let exe = std::env::var("FURRVI_TEST_EXE").unwrap();
        let keys_dir = PathBuf::from(std::env::var("FURRVI_TEST_KEYS").unwrap());
        let cipher = SaveCipher::from_exe(Path::new(&exe)).unwrap();
        let keys = SignKeys::find(&[keys_dir]).unwrap();
        let data = std::fs::read(&p).unwrap();
        let blob1 = std::fs::read(Path::new(&p).with_file_name("1")).unwrap();
        assert_eq!(save_game_header(&data), blob1, "Save Game Header recipe");
        let o = open(&cipher, Some(&keys), &data).unwrap();
        assert_eq!(o.tag_ok, Some(true));
        let mut j = Jsav::load(&o.jsav).unwrap();
        assert_eq!(j.rebuild(), o.jsav, "JSAV rebuild of an unchanged save");
        let st = state("SARC", 1, &data, Some(&blob1), &o, Ok(&keys)).unwrap();
        eprintln!("{}", serde_json::to_string_pretty(&serde_json::json!({"bank": st.bank, "savings": st.savings, "cash": st.cash, "world": st.world, "ammo": st.ammo.len(), "consumables": st.consumables.len(), "can_write": st.can_write, "blocker": st.write_blocker})).unwrap());
        assert!(st.can_write);
        let sealed = seal(&cipher, &keys, &o.header, &o.jsav).unwrap();
        let back = open(&cipher, Some(&keys), &sealed).unwrap();
        assert_eq!(back.jsav, o.jsav);
        assert_eq!(back.tag_ok, Some(true));
        let req = EditRequest { bank_tier: Some(4), bank: Some(2_000_000), savings: Some(2_000_000), cash: vec![CashEdit { character: 1, value: 20_000 }], hour: Some(12), minute: Some(0), health: Some(250.0), armour_full: true, ammo_full: true, consumables_full: true, ..Default::default() };
        let (edited, log) = apply(&o.jsav, &req).unwrap();
        eprintln!("{}", log.join("\n"));
        let sealed = seal(&cipher, &keys, &o.header, &edited).unwrap();
        let back = open(&cipher, Some(&keys), &sealed).unwrap();
        assert_eq!(back.jsav, edited);
        let st2 = state("SARC", 2, &sealed, Some(&save_game_header(&sealed)), &back, Ok(&keys)).unwrap();
        let bank = st2.bank.unwrap();
        assert_eq!((bank.value, bank.limit), (2_000_000, 2_000_000));
        assert_eq!(st2.savings.unwrap().value, 2_000_000);
        assert_eq!(st2.cash.iter().find(|c| c.character == 1).unwrap().value, 20_000);
        assert_eq!(st2.world.unwrap().hour, 12);
    }
}

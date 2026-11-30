//! Read-only inspection of GTA VI story saves (`SARC00xx` slots) on the Xbox build.
//!
//! A slot's data blob (`v<N>\0`) is an `ASAV` container: a 0x170-byte header, then a payload that
//! is `XOR(keystream, LZ4(JSAV) ‖ pad ‖ MAC[32])`. The keystream comes from a table-driven,
//! AES-shaped block function in `game_scarlett_master.exe` 1.0.2.1, run in counter mode from a
//! fixed seed. The algorithm, table RVAs and reference vector follow the MIT-licensed OpenRAGE
//! notes (`or-io/src/gta6/save_crypto.rs`); the tables themselves are read from the user's own
//! executable, never shipped. The header checksum at +0x160 is RAGE joaat over *signed* bytes
//! with seed `0x4BF672ED` (the game's `0x144dd1900`, `movsx`), with that field zeroed.
//!
//! Money follows the PS5 JSAV layout: `currency_cash` rows under a money box under an account
//! (`bank_checking`, `bank_savings`, or a character's wallet). See
//! `docs/save-format-research.md`. Nothing here writes a file.

use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub const ASAV_HEADER: usize = 0x170;
pub const CHECKSUM_SEED: u32 = 0x4BF6_72ED;
pub const MAC_LEN: usize = 32;
const KEY_BLOB_RVA: u32 = 0x066F_C060;
const KEY_BLOB_LEN: usize = 0x10F4;
const KEY_MAGIC: u32 = 0x57AA_38AA;
const IV_RVA: u32 = 0x062F_DA90;
const INIT_TABLES_RVA: u32 = 0x060C_0BE0;
const T_TABLE_RVAS: [u32; 16] = [
    0x60C_2FE0, 0x60C_43E0, 0x60C_1BE0, 0x60C_57E0, 0x60C_53E0, 0x60C_3FE0, 0x60C_2BE0, 0x60C_27E0,
    0x60C_4FE0, 0x60C_23E0, 0x60C_3BE0, 0x60C_37E0, 0x60C_33E0, 0x60C_1FE0, 0x60C_4BE0, 0x60C_47E0,
];
/// The keystream block the 1.0.2.1 seed must give; any other build is refused.
const REFERENCE_BLOCK: [u8; 16] = [0x89, 0xA9, 0x5E, 0xD1, 0x64, 0xB3, 0x8E, 0x9D, 0x4B, 0x3E, 0x97, 0xB2, 0xD2, 0xF5, 0x20, 0xAD];
/// Refuse to inflate past this (real saves decode to under 2 MB).
const DECOMPRESS_CAP: usize = 1 << 25;

const SEC_INVENTORY: u32 = 0xd3f5_9a5e;
const SEC_LEDGER: u32 = 0x6296_c122;
const K_INVENTORIES: &str = "$0x789bdd41";
const K_LISTS: [&str; 5] = ["$0xfc8f2620", "$0x6ebbccb1", "$0xc500ddf4", "$0x9098d12e", "$0x1085013f"];
const K_PARENT_GUIDS: &str = "$0xd558e4da";
const K_GUID: &str = "$0xb4bfeab1";
const K_PARENT: &str = "$0xc5730137";
const K_ITEM: &str = "$0xbe8e255c";
const K_QTY: &str = "$0xe3fead7a";
const LEDGER_CHECKING: &str = "$0x1e1e8a08";
const LEDGER_SAVINGS: &str = "$0xf4a14422";
const K_BALANCE: &str = "$0x818f6f6d";

/// RAGE joaat of a name (unsigned bytes), as item and account ids are hashed.
pub fn joaat(name: &str) -> u32 {
    let mut h: u32 = 0;
    for &c in name.as_bytes() {
        h = h.wrapping_add(c as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// The game's header hash: joaat over signed bytes, starting from `seed`.
pub fn signed_joaat(bytes: &[u8], seed: u32) -> u32 {
    let mut h = seed;
    for &c in bytes {
        h = h.wrapping_add(c as i8 as i32 as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_mul(9);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// The checksum an ASAV header must carry at +0x160.
pub fn asav_checksum(header: &[u8]) -> u32 {
    let mut h = header[..ASAV_HEADER].to_vec();
    h[0x160..0x164].fill(0);
    signed_joaat(&h, CHECKSUM_SEED)
}

/// The story-save keystream of one game build.
pub struct SaveCipher {
    init: [[u8; 256]; 16],
    t: [[u32; 256]; 16],
    rk: [u32; 60],
    sbox: [[u8; 256]; 16],
    seed: [u8; 16],
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}

impl SaveCipher {
    /// Reads only the tables it needs from `game_scarlett_master.exe` and checks the reference block.
    pub fn from_exe(path: &Path) -> Result<Self, String> {
        let mut f = std::fs::File::open(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
        let mut head = vec![0u8; 0x1000];
        f.read_exact(&mut head).map_err(|_| "The game executable is too short.".to_string())?;
        if &head[..2] != b"MZ" {
            return Err("The game executable is not a PE image.".into());
        }
        let pe = u32_at(&head, 0x3C) as usize;
        if pe + 0x18 > head.len() || &head[pe..pe + 4] != b"PE\0\0" {
            return Err("The game executable is not a PE image.".into());
        }
        let count = u16_at(&head, pe + 6) as usize;
        let table = pe + 0x18 + u16_at(&head, pe + 0x14) as usize;
        if table + count * 40 > head.len() {
            return Err("The game executable's section table is unreadable.".into());
        }
        let sections: Vec<(u32, u32, u32)> = (0..count)
            .map(|i| {
                let s = table + i * 40;
                let vsize = u32_at(&head, s + 8);
                let va = u32_at(&head, s + 12);
                let raw_size = u32_at(&head, s + 16);
                let raw = u32_at(&head, s + 20);
                (va, vsize.max(raw_size), raw)
            })
            .collect();
        let mut read = |rva: u32, len: usize| -> Result<Vec<u8>, String> {
            let (va, _, raw) = sections.iter().copied().find(|(va, size, _)| *va <= rva && rva < va + size).ok_or_else(|| format!("RVA {rva:#X} is in no section: not game build 1.0.2.1."))?;
            f.seek(SeekFrom::Start((rva - va + raw) as u64)).map_err(|e| e.to_string())?;
            let mut buf = vec![0u8; len];
            f.read_exact(&mut buf).map_err(|_| "The game executable ends early: not game build 1.0.2.1.".to_string())?;
            Ok(buf)
        };
        let mut init = [[0u8; 256]; 16];
        for (i, t) in init.iter_mut().enumerate() {
            t.copy_from_slice(&read(INIT_TABLES_RVA + i as u32 * 0x100, 0x100)?);
        }
        let mut t = [[0u32; 256]; 16];
        for (i, tab) in t.iter_mut().enumerate() {
            let b = read(T_TABLE_RVAS[i], 0x400)?;
            for (j, w) in tab.iter_mut().enumerate() {
                *w = u32_at(&b, j * 4);
            }
        }
        let blob = read(KEY_BLOB_RVA, KEY_BLOB_LEN)?;
        if u32_at(&blob, 0) != KEY_MAGIC {
            return Err("The save key was not found where game build 1.0.2.1 keeps it.".into());
        }
        let mut rk = [0u32; 60];
        for (i, w) in rk.iter_mut().enumerate() {
            *w = u32_at(&blob, 4 + i * 4);
        }
        let mut sbox = [[0u8; 256]; 16];
        for (i, s) in sbox.iter_mut().enumerate() {
            s.copy_from_slice(&blob[244 + i * 256..244 + (i + 1) * 256]);
        }
        let seed: [u8; 16] = read(IV_RVA, 16)?.try_into().unwrap();
        let c = Self { init, t, rk, sbox, seed };
        if c.block(&c.seed) != REFERENCE_BLOCK {
            return Err("This game executable is not build 1.0.2.1: its save cipher does not match, so saves are not read.".into());
        }
        Ok(c)
    }

    fn block(&self, c: &[u8; 16]) -> [u8; 16] {
        let (t, i, rk) = (&self.t, &self.init, &self.rk);
        let word = |k: usize| (i[k][c[k] as usize] as u32) << 24 | (i[k + 1][c[k + 1] as usize] as u32) << 16 | (i[k + 2][c[k + 2] as usize] as u32) << 8 | i[k + 3][c[k + 3] as usize] as u32;
        let (mut s0, mut s1, mut s2, mut s3) = (word(0) ^ rk[0], word(4) ^ rk[1], word(8) ^ rk[2], word(12) ^ rk[3]);
        let b = |x: u32, sh: u32| ((x >> sh) & 255) as usize;
        let (mut a, mut bb, mut d, mut e);
        let mut ki = 4;
        let mut rounds = 0;
        loop {
            a = t[0][b(s1, 16)] ^ t[1][b(s2, 8)] ^ t[2][b(s0, 24)] ^ t[3][b(s3, 0)] ^ rk[ki];
            bb = t[4][b(s3, 8)] ^ t[5][b(s2, 16)] ^ t[6][b(s1, 24)] ^ t[7][b(s0, 0)] ^ rk[ki + 1];
            d = t[8][b(s3, 16)] ^ t[9][b(s0, 8)] ^ t[10][b(s2, 24)] ^ t[11][b(s1, 0)] ^ rk[ki + 2];
            e = t[12][b(s1, 8)] ^ t[13][b(s0, 16)] ^ t[14][b(s3, 24)] ^ t[15][b(s2, 0)] ^ rk[ki + 3];
            rounds += 2;
            if rounds == 14 {
                break;
            }
            s0 = t[0][b(bb, 16)] ^ t[1][b(d, 8)] ^ t[2][b(a, 24)] ^ t[3][b(e, 0)] ^ rk[ki + 4];
            s1 = t[4][b(e, 8)] ^ t[5][b(d, 16)] ^ t[6][b(bb, 24)] ^ t[7][b(a, 0)] ^ rk[ki + 5];
            s2 = t[9][b(a, 8)] ^ t[8][b(e, 16)] ^ t[10][b(d, 24)] ^ t[11][b(bb, 0)] ^ rk[ki + 6];
            s3 = t[13][b(a, 16)] ^ t[12][b(bb, 8)] ^ t[14][b(e, 24)] ^ t[15][b(d, 0)] ^ rk[ki + 7];
            ki += 8;
        }
        let s = &self.sbox;
        [
            s[0][b(a, 24)], s[1][b(bb, 16)], s[2][b(d, 8)], s[3][b(e, 0)],
            s[4][b(bb, 24)], s[5][b(d, 16)], s[6][b(e, 8)], s[7][b(a, 0)],
            s[8][b(d, 24)], s[9][b(e, 16)], s[10][b(a, 8)], s[11][b(bb, 0)],
            s[12][b(e, 24)], s[13][b(a, 16)], s[14][b(bb, 8)], s[15][b(d, 0)],
        ]
    }

    /// Counter-mode XOR from the fixed seed: decrypts (and would encrypt) a payload.
    pub fn crypt(&self, data: &[u8]) -> Vec<u8> {
        let mut ctr = self.seed;
        let mut out = Vec::with_capacity(data.len());
        for chunk in data.chunks(16) {
            let k = self.block(&ctr);
            for byte in ctr.iter_mut().rev() {
                *byte = byte.wrapping_add(1);
                if *byte != 0 {
                    break;
                }
            }
            out.extend(chunk.iter().zip(k).map(|(x, y)| x ^ y));
        }
        out
    }
}

/// LZ4 block decoding as the game's decompressor does it, including its one quirk: a match
/// offset of 0 yields zero bytes. (A hand-rolled decoder rather than a crate for that reason.)
pub fn lz4_decompress(src: &[u8], cap: usize) -> Result<Vec<u8>, String> {
    let bad = |what: &str| format!("The save's compressed data is damaged ({what}).");
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    let ext = |i: &mut usize, mut n: usize| -> Result<usize, String> {
        loop {
            let x = *src.get(*i).ok_or_else(|| bad("length"))?;
            *i += 1;
            n += x as usize;
            if x != 255 {
                return Ok(n);
            }
        }
    };
    while i < src.len() {
        let token = src[i];
        i += 1;
        let mut lit = (token >> 4) as usize;
        if lit == 15 {
            lit = ext(&mut i, lit)?;
        }
        let lits = src.get(i..i + lit).ok_or_else(|| bad("literals"))?;
        out.extend_from_slice(lits);
        i += lit;
        if i >= src.len() {
            break;
        }
        if i + 2 > src.len() {
            return Err(bad("offset"));
        }
        let off = u16_at(src, i) as usize;
        i += 2;
        let mut len = (token & 15) as usize;
        if len == 15 {
            len = ext(&mut i, len)?;
        }
        len += 4;
        if out.len() + len > cap {
            return Err(bad("too large"));
        }
        if off == 0 {
            out.resize(out.len() + len, 0);
        } else {
            let start = out.len().checked_sub(off).ok_or_else(|| bad("offset"))?;
            for k in 0..len {
                let b = out[start + k];
                out.push(b);
            }
        }
    }
    Ok(out)
}

/// The sections of a decompressed `JSAV`: (id, JSON text).
pub fn jsav_sections(b: &[u8]) -> Result<Vec<(u32, &[u8])>, String> {
    if b.len() < 16 || &b[..4] != b"JSAV" {
        return Err("The decrypted save is not a JSAV container.".into());
    }
    let version = u32_at(b, 4);
    if version != 3 {
        return Err(format!("JSAV version {version} is not known (only 3 is)."));
    }
    let n = u32_at(b, 8) as usize + u32_at(b, 12) as usize;
    if 16 + n * 20 > b.len() {
        return Err("The JSAV section table is truncated.".into());
    }
    (0..n)
        .map(|k| {
            let e = 16 + k * 20;
            let (id, off, size) = (u32_at(b, e), u32_at(b, e + 12) as usize, u32_at(b, e + 16) as usize);
            b.get(off..off + size).map(|s| (id, s)).ok_or_else(|| format!("JSAV section {id:#x} lies outside the file."))
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CharacterMoney {
    /// 1 or 2: the inventory's place in the save. Which protagonist is which is not confirmed.
    pub character: u32,
    pub checking: i64,
    pub savings: i64,
    pub cash: i64,
    /// How many money rows (stacks) sit under checking.
    pub checking_stacks: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveInspection {
    pub slot: String,
    pub revision: u32,
    pub title: String,
    pub slot_name: String,
    /// RFC 3339, from the header's save time.
    pub saved_at: Option<String>,
    pub completion: f32,
    /// The header checksum recomputes to what the file carries.
    pub checksum_ok: bool,
    pub characters: Vec<CharacterMoney>,
    pub checking_total: i64,
    pub savings_total: i64,
    pub ledger_checking: Option<i64>,
    pub ledger_savings: Option<i64>,
}

fn data_of(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        Value::Object(o) => o.get("$data").and_then(|d| d.as_array()).map(|a| a.as_slice()).unwrap_or(&[]),
        _ => &[],
    }
}
fn int(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_u64().map(|u| u as i64))
}
fn find_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(o) => o.get(key).or_else(|| o.values().find_map(|x| find_key(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find_key(x, key)),
        _ => None,
    }
}

/// Money per character from the inventory section's JSON.
pub fn money(inventory: &Value) -> Vec<CharacterMoney> {
    let (checking, savings, cash_item) = (joaat("bank_checking"), joaat("bank_savings"), joaat("currency_cash"));
    let Some(invs) = find_key(inventory, K_INVENTORIES).and_then(|v| v.as_array()) else { return vec![] };
    invs.iter()
        .take(2)
        .enumerate()
        .map(|(n, inv)| {
            let parents: Vec<i64> = inv.get(K_PARENT_GUIDS).map(data_of).unwrap_or(&[]).iter().filter_map(int).collect();
            // guid -> (item id, parent guid)
            let mut rows: HashMap<i64, (u32, Option<i64>)> = HashMap::new();
            let mut cash_rows: Vec<(Option<i64>, i64)> = Vec::new();
            for key in K_LISTS {
                let Some(list) = inv.get(key) else { continue };
                let col = |k: &str| list.get(k).map(data_of).unwrap_or(&[]);
                let (g, p, it, q) = (col(K_GUID), col(K_PARENT), col(K_ITEM), col(K_QTY));
                for r in 0..g.len() {
                    let (Some(guid), Some(item)) = (int(&g[r]), it.get(r).and_then(int)) else { continue };
                    let parent = p.get(r).and_then(int).and_then(|i| usize::try_from(i).ok()).and_then(|i| parents.get(i).copied());
                    let item = item as u32;
                    rows.insert(guid, (item, parent));
                    if item == cash_item {
                        cash_rows.push((parent, q.get(r).and_then(int).unwrap_or(0)));
                    }
                }
            }
            let mut m = CharacterMoney { character: n as u32 + 1, checking: 0, savings: 0, cash: 0, checking_stacks: 0 };
            for (box_guid, qty) in cash_rows {
                let account = box_guid.and_then(|b| rows.get(&b)).and_then(|(_, p)| *p).and_then(|a| rows.get(&a)).map(|(item, _)| *item);
                match account {
                    Some(a) if a == checking => {
                        m.checking += qty;
                        m.checking_stacks += 1;
                    }
                    Some(a) if a == savings => m.savings += qty,
                    // A character's wallet (its account id differs per character).
                    Some(_) => m.cash += qty,
                    None => {}
                }
            }
            m
        })
        .collect()
}

/// The balance of the last entry of a ledger list in the ledger section.
pub fn last_balance(ledger: &Value, list: &str) -> Option<i64> {
    data_of(find_key(ledger, list)?).last()?.get(K_BALANCE).and_then(int)
}

fn utf16z(b: &[u8]) -> String {
    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&w)
}

/// Inspects one story save's data blob. Reads only; `bytes` is the content of `v<N>\0`.
pub fn inspect_bytes(cipher: &SaveCipher, bytes: &[u8], slot: &str, revision: u32) -> Result<SaveInspection, String> {
    if bytes.len() < ASAV_HEADER + MAC_LEN + 1 || &bytes[..4] != b"ASAV" {
        return Err(format!("{slot} is not an ASAV save."));
    }
    let checksum_ok = asav_checksum(bytes) == u32_at(bytes, 0x160);
    let time = u32_at(bytes, 0x20);
    let stored = u32_at(bytes, 0x18);
    let base = SaveInspection {
        slot: slot.into(),
        revision,
        title: utf16z(&bytes[0x28..0x128]),
        slot_name: String::from_utf8_lossy(&bytes[0x128..0x150]).trim_end_matches('\0').to_string(),
        saved_at: chrono::DateTime::from_timestamp(time as i64, 0).map(|t| t.to_rfc3339()),
        completion: f32::from_le_bytes(bytes[0x158..0x15C].try_into().unwrap()),
        checksum_ok,
        characters: vec![],
        checking_total: 0,
        savings_total: 0,
        ledger_checking: None,
        ledger_savings: None,
    };
    if stored == 0 {
        return Err(format!("{slot} is not a story save (its payload is stored plain)."));
    }
    let plain = cipher.crypt(&bytes[ASAV_HEADER..]);
    let body = &plain[..plain.len() - MAC_LEN];
    let pad = *body.last().unwrap() as usize;
    if !(1..=16).contains(&pad) || body.len() < pad || body[body.len() - pad..].iter().any(|&b| b as usize != pad) {
        return Err(format!("{slot} did not decrypt cleanly: wrong game build, or the file is damaged."));
    }
    let jsav = lz4_decompress(&body[..body.len() - pad], DECOMPRESS_CAP)?;
    let sections = jsav_sections(&jsav)?;
    let parse = |id: u32| -> Option<Value> { sections.iter().find(|(i, _)| *i == id).and_then(|(_, s)| serde_json::from_slice(s).ok()) };
    let characters = parse(SEC_INVENTORY).map(|v| money(&v)).unwrap_or_default();
    let ledger = parse(SEC_LEDGER);
    Ok(SaveInspection {
        checking_total: characters.iter().map(|c| c.checking).sum(),
        savings_total: characters.iter().map(|c| c.savings).sum(),
        ledger_checking: ledger.as_ref().and_then(|l| last_balance(l, LEDGER_CHECKING)),
        ledger_savings: ledger.as_ref().and_then(|l| last_balance(l, LEDGER_SAVINGS)),
        characters,
        ..base
    })
}

/// Inspects the newest revision of a `SARC00xx` slot folder.
pub fn inspect_slot(cipher: &SaveCipher, slot_dir: &Path) -> Result<SaveInspection, String> {
    let slot = slot_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if !slot.starts_with("SARC") {
        return Err(format!("{slot} is not a story save slot."));
    }
    let revision = std::fs::read_dir(slot_dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.path().join("manifest").is_file())
        .filter_map(|e| e.file_name().to_string_lossy().strip_prefix('v').and_then(|n| n.parse::<u32>().ok()))
        .max()
        .ok_or_else(|| format!("{slot} has no saved revision."))?;
    let bytes = std::fs::read(slot_dir.join(format!("v{revision}")).join("0")).map_err(|e| format!("Could not read {slot}: {e}"))?;
    inspect_bytes(cipher, &bytes, &slot, revision)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hashes_match_the_game() {
        assert_eq!(joaat("bank_checking"), 0x33D9_3B8C);
        assert_eq!(joaat("currency_cash"), 0x7C40_7083);
        // Signed bytes differ from unsigned ones only past 0x7F.
        assert_ne!(signed_joaat(&[0x80], 0), signed_joaat(&[0x00], 0));
    }

    #[test]
    fn lz4_decodes_literals_matches_and_zero_offsets() {
        // "abcd" then a 4-byte match at offset 4, then a zero-offset match of 4, then literal "x".
        let src = [0x40, b'a', b'b', b'c', b'd', 4, 0, 0x00, 0, 0, 0x10, b'x'];
        assert_eq!(lz4_decompress(&src, 1 << 10).unwrap(), b"abcdabcd\0\0\0\0x".to_vec());
        assert!(lz4_decompress(&[0x40, b'a'], 1 << 10).is_err(), "truncated literals");
        assert!(lz4_decompress(&[0x10, b'a', 9, 0], 1 << 10).is_err(), "offset before the start");
    }

    #[test]
    fn jsav_table_and_money_tree() {
        let inv = json!({"$0x7a47cb05": {"$0xd3f59a5e": {"$0x789bdd41": [
            {
                // parent guids: checking account, its box, the wallet account, the wallet's box
                "$0xd558e4da": {"$data": [10, 11, 20, 23]},
                "$0xfc8f2620": {
                    "$0xb4bfeab1": {"$data": [10, 11, 12, 13, 20, 23, 22]},
                    "$0xc5730137": {"$data": [-1, 0, 1, 1, -1, 2, 2]},
                    "$0xbe8e255c": {"$data": [joaat("bank_checking"), 0x33894998u32, joaat("currency_cash"), joaat("currency_cash"), 0x48c58e62u32, 0x1234u32, joaat("currency_cash")]},
                    "$0xe3fead7a": {"$data": [1, 1, 85000, 1500000, 1, 1, 777]}
                },
                // money rows can sit in a sublist too
                "$0x1085013f": {
                    "$0xb4bfeab1": {"$data": [30, 31]},
                    "$0xc5730137": {"$data": [3, 3]},
                    "$0xbe8e255c": {"$data": [joaat("currency_cash"), 7]},
                    "$0xe3fead7a": {"$data": [1900, 1]}
                }
            },
            {"$0xfc8f2620": {"$0xb4bfeab1": {"$content": "int64_array"}}}
        ]}}});
        // Row 22 hangs straight off the wallet account (no box), so it is not money: ignored.
        let m = money(&inv);
        assert_eq!(m[0], CharacterMoney { character: 1, checking: 1_585_000, savings: 0, cash: 1900, checking_stacks: 2 });
        assert_eq!(m[1].checking + m[1].cash, 0);

        let ledger = json!({"x": {"$0x1e1e8a08": [{"$0x818f6f6d": 5}, {"$0x818f6f6d": 999870769}]}});
        assert_eq!(last_balance(&ledger, LEDGER_CHECKING), Some(999_870_769));
        assert_eq!(last_balance(&ledger, LEDGER_SAVINGS), None);

        let text = br#"{"a":1}"#;
        let mut j = b"JSAV".to_vec();
        j.extend(3u32.to_le_bytes());
        j.extend(1u32.to_le_bytes());
        j.extend(0u32.to_le_bytes());
        j.extend([0xd3f59a5eu32, 1, 0, 36, text.len() as u32].iter().flat_map(|v| v.to_le_bytes()));
        j.extend(text);
        assert_eq!(jsav_sections(&j).unwrap(), vec![(0xd3f59a5e, &text[..])]);
        j[4] = 2;
        assert!(jsav_sections(&j).is_err());
    }

    /// Real slots, copied first (the player's files are only read to copy them), checked against
    /// the values read by the research decoder (docs/save-format-research.md).
    #[test]
    fn live_inspects_copies_of_mid_and_high() {
        let root = Path::new(r"C:\Users\dev\Downloads\GTA");
        let exe = root.join(crate::paths::PACKAGE_REL).join("game_scarlett_master.exe");
        let runs = root.join(r"victory-dev-v2\runs");
        let user = r"data\7952987A\saves\0009000000000001\00000000-0000-0000-0000-00007952987a\SARC0015~f3ad35e1a05a7da0";
        let mid = runs.join("fox-strong3-impressed-3436-sm-20261127-010748-873").join(user);
        let high = runs.join("trustno1-nvidia-1080p-sm-trainer-20261127-085159-106").join(user);
        if !exe.is_file() || !mid.is_dir() || !high.is_dir() {
            return;
        }
        let cipher = SaveCipher::from_exe(&exe).expect("1.0.2.1 cipher");
        let t = tempfile::tempdir().unwrap();
        for (name, src) in [("mid", &mid), ("high", &high)] {
            let copy = t.path().join(name).join("SARC0015~f3ad35e1a05a7da0");
            crate::saves::copy_dir(src, &copy).unwrap();
            let r = inspect_slot(&cipher, &copy).unwrap();
            eprintln!("{name}: {r:?}");
            assert!(r.checksum_ok, "{name} header checksum");
            assert_eq!(r.slot_name, "SARC0015");
            assert!(r.title.contains("Autosave"), "{name} title {}", r.title);
            assert!((r.completion - 70.29).abs() < 0.5, "{name} completion {}", r.completion);
            // Boxes 3 and 4 hold $356,175 + $999,499,999; box 2 holds the change (HIGH: $14,595).
            assert!(r.checking_total > 999_499_999 + 356_175 && r.checking_total < 999_499_999 + 356_175 + 85_000, "{name} checking {}", r.checking_total);
            assert_eq!(r.ledger_checking, Some(r.checking_total), "{name}: the ledger agrees with the boxes");
            assert_eq!(r.savings_total, 1_000_000, "{name} savings");
            assert_eq!(r.ledger_savings, Some(600_000), "{name} savings ledger");
            if name == "high" {
                assert_eq!(r.checking_total, 999_870_769, "HIGH checking");
            }
        }
    }
}

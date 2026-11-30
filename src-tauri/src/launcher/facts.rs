//! Cached file facts: SHA-256 of executables and "does this binary mention X" scans.
//! Cached by (size, modified time) so re-planning a launch stays cheap.

use once_cell::sync::Lazy;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

type Stamp = (u64, SystemTime);

static SHA: Lazy<Mutex<HashMap<PathBuf, (Stamp, String)>>> = Lazy::new(Default::default);
static CONTAINS: Lazy<Mutex<HashMap<(PathBuf, String), (Stamp, bool)>>> = Lazy::new(Default::default);

fn stamp(path: &Path) -> Result<Stamp, String> {
    let m = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
}

/// Upper-case hex SHA-256, like PowerShell's Get-FileHash.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let st = stamp(path)?;
    if let Some((s, h)) = SHA.lock().unwrap().get(path) {
        if *s == st {
            return Ok(h.clone());
        }
    }
    let f = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut r = BufReader::with_capacity(1 << 20, f);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let hex: String = hasher.finalize().iter().map(|b| format!("{b:02X}")).collect();
    SHA.lock().unwrap().insert(path.to_path_buf(), (st, hex.clone()));
    Ok(hex)
}

fn find(hay: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

/// For each needle: whether the file contains it as ASCII bytes. Streams the file once.
pub fn file_contains(path: &Path, needles: &[&str]) -> Result<Vec<bool>, String> {
    let st = stamp(path)?;
    let mut out = vec![None; needles.len()];
    {
        let cache = CONTAINS.lock().unwrap();
        for (i, n) in needles.iter().enumerate() {
            if let Some((s, v)) = cache.get(&(path.to_path_buf(), n.to_string())) {
                if *s == st {
                    out[i] = Some(*v);
                }
            }
        }
    }
    if out.iter().all(Option::is_some) {
        return Ok(out.into_iter().map(Option::unwrap).collect());
    }
    let longest = needles.iter().map(|n| n.len()).max().unwrap_or(0);
    let mut found = vec![false; needles.len()];
    let f = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut r = BufReader::with_capacity(1 << 20, f);
    let mut carry: Vec<u8> = Vec::new();
    let mut buf = vec![0u8; 4 << 20];
    loop {
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        carry.extend_from_slice(&buf[..n]);
        for (i, needle) in needles.iter().enumerate() {
            if !found[i] && find(&carry, needle.as_bytes()) {
                found[i] = true;
            }
        }
        if found.iter().all(|&f| f) {
            break;
        }
        let keep = longest.saturating_sub(1).min(carry.len());
        carry.drain(..carry.len() - keep);
    }
    let mut cache = CONTAINS.lock().unwrap();
    for (i, n) in needles.iter().enumerate() {
        cache.insert((path.to_path_buf(), n.to_string()), (st, found[i]));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha_matches_known_vector() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.bin");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(sha256_file(&p).unwrap(), "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD");
    }

    #[test]
    fn contains_across_chunk_edges() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("b.bin");
        let mut data = vec![0u8; (4 << 20) - 3];
        data.extend_from_slice(b"FURRVI_OSD");
        std::fs::write(&p, &data).unwrap();
        assert_eq!(file_contains(&p, &["FURRVI_OSD", "Object spooner"]).unwrap(), vec![true, false]);
    }
}

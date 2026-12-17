//! The account session (Supabase's access and refresh tokens), kept beside the launcher's settings in its config
//! folder (%APPDATA%\com.furrvi.launcher\session-<key>.bin), encrypted for this Windows user with DPAPI.
//!
//! Why not the webview's local storage: the settings folder is what every update already keeps (the setup never
//! deletes it unless someone ticks "delete app data" while uninstalling by hand), so a session here survives
//! launcher updates and reinstalls exactly as the settings do, and DPAPI keeps it unreadable to other Windows users
//! or on another PC. supabase-js reads and writes it through these three commands (src/lib/supabase.ts).

use std::path::PathBuf;
use tauri::Manager;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

/// Extra entropy so other programs using DPAPI for this user can't decrypt it by guessing the purpose.
const ENTROPY: &[u8] = b"furrvi-launcher-session-v1";

fn path(app: &tauri::AppHandle, key: &str) -> Result<PathBuf, String> {
    // supabase-js keys look like "furrvi-auth" (maybe "-code-verifier", "-user"): keep a safe file name
    let name: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(64).collect();
    if name.is_empty() {
        return Err("empty session key".into());
    }
    // the same folder as the rest of the launcher's settings (a preview run's FURRVI_CONFIG_DIR included), so a
    // preview session never shares (and never rotates away) the player's real one
    let dir = app.state::<crate::commands::AppState>().config_dir.clone();
    Ok(dir.join(format!("session-{name}.bin")))
}

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }
}

/// Copies DPAPI's output and frees it.
unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
    let _ = LocalFree(Some(HLOCAL(out.pbData as *mut _)));
    v
}

fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    let (input, entropy) = (blob(plain), blob(ENTROPY));
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: the blobs point at live slices for the call; DPAPI allocates `out`, which `take` frees.
    unsafe {
        CryptProtectData(&input, None, Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).map_err(|e| e.to_string())?;
        Ok(take(out))
    }
}

fn unprotect(sealed: &[u8]) -> Result<Vec<u8>, String> {
    let (input, entropy) = (blob(sealed), blob(ENTROPY));
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: as in `protect`.
    unsafe {
        CryptUnprotectData(&input, None, Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).map_err(|e| e.to_string())?;
        Ok(take(out))
    }
}

/// The saved value, or None when there is none (or it can't be read: another user's, or damaged).
#[tauri::command]
pub fn session_get(app: tauri::AppHandle, key: String) -> Result<Option<String>, String> {
    let p = path(&app, &key)?;
    let Ok(sealed) = std::fs::read(&p) else { return Ok(None) };
    match unprotect(&sealed).ok().and_then(|v| String::from_utf8(v).ok()) {
        Some(s) => Ok(Some(s)),
        None => {
            eprintln!("session: {} could not be decrypted; signing in again", p.display());
            Ok(None)
        }
    }
}

#[tauri::command]
pub fn session_set(app: tauri::AppHandle, key: String, value: String) -> Result<(), String> {
    let p = path(&app, &key)?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let sealed = protect(value.as_bytes())?;
    // written beside it, then swapped in, so a crash mid-write never leaves half a session
    let tmp = p.with_extension("bin.tmp");
    std::fs::write(&tmp, sealed).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn session_clear(app: tauri::AppHandle, key: String) -> Result<(), String> {
    let p = path(&app, &key)?;
    match std::fs::remove_file(&p) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_and_unprotects() {
        let sealed = protect(b"{\"access_token\":\"x\"}").unwrap();
        assert_ne!(sealed, b"{\"access_token\":\"x\"}");
        assert_eq!(unprotect(&sealed).unwrap(), b"{\"access_token\":\"x\"}");
        assert!(unprotect(b"not dpapi").is_err());
    }
}

//! Linux support (2026-11-29): the launcher running under Wine or Proton.
//!
//! - Wine is detected from `ntdll.dll`'s `wine_get_version` export (Proton is Wine too).
//! - Wine and Proton have no Windows PowerShell 5.1, which runs the MID / HIGH launch scripts and
//!   the emote installer. PowerShell 7 (`pwsh.exe`) installed into the prefix runs them, so under
//!   Wine the launcher uses it and a launch preflight says how to get it.
//! - The launcher's own Direct3D 12 probe often fails under Wine (Wine's D3D12 is not VKD3D-Proton),
//!   so the hardware rules warn instead of failing there.
//!
//! `FURRVI_FORCE_LINUX=1` makes a Windows PC behave as Wine for testing.

use std::path::PathBuf;
use std::sync::OnceLock;

/// The Wine version when the launcher runs under Wine or Proton.
pub fn wine_version() -> Option<String> {
    static WINE: OnceLock<Option<String>> = OnceLock::new();
    WINE.get_or_init(|| {
        if std::env::var("FURRVI_FORCE_LINUX").is_ok_and(|v| v == "1") {
            return Some("test".into());
        }
        detect()
    })
    .clone()
}

pub fn on_linux() -> bool {
    wine_version().is_some()
}

#[cfg(windows)]
fn detect() -> Option<String> {
    use windows::core::{s, w};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    // SAFETY: ntdll is always loaded; `wine_get_version` (Wine only) takes nothing and returns a
    // static NUL-terminated string.
    unsafe {
        let ntdll = GetModuleHandleW(w!("ntdll.dll")).ok()?;
        let f = GetProcAddress(ntdll, s!("wine_get_version"))?;
        let get: extern "C" fn() -> *const std::ffi::c_char = std::mem::transmute(f);
        let p = get();
        (!p.is_null()).then(|| std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned())
    }
}

#[cfg(not(windows))]
fn detect() -> Option<String> {
    None
}

/// PowerShell 7 (`pwsh.exe`): Program Files, then PATH.
pub fn pwsh_exe() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    for key in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Some(pf) = std::env::var_os(key).map(PathBuf::from) {
            for v in ["7", "7-preview", "6"] {
                candidates.push(pf.join("PowerShell").join(v).join("pwsh.exe"));
            }
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&path).map(|d| d.join("pwsh.exe")));
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// What a Linux player runs to get PowerShell 7 into the prefix the launcher uses.
pub const PWSH_HELP: &str = "Install PowerShell 7 into this Wine/Proton prefix: `winetricks -q powershell` \
(for Proton: `protontricks <appid> powershell`), or run the PowerShell 7 x64 .msi from \
github.com/PowerShell/PowerShell/releases with `wine msiexec /i`. Then restart FurrVI.";

#[cfg(test)]
mod tests {
    #[test]
    fn this_pc_is_not_wine() {
        // the test machine runs real Windows
        if std::env::var("FURRVI_FORCE_LINUX").is_err() {
            assert!(super::detect().is_none());
        }
    }
}

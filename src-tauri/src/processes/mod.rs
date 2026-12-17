//! Game process discovery and (user-confirmed) termination.

use crate::config::Tier;
use serde::Serialize;

/// Game host names the tier launchers run (current names first, then the older ones).
pub const GAME_PROCESS_NAMES: [&str; 9] = ["furrvi-mid", "furrvi-high", "furrvi-custom", "darner", "larp", "vodka", "kelvarok-engine", "victory-fox-strong3-rt", "victory-trustno1-nvidia"];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameProcess {
    pub pid: u32,
    pub name: String,
    pub path: Option<String>,
    pub tier: Option<Tier>,
}

/// Which tier a running host belongs to, from its image path (both use the same exe name).
pub fn tier_from_path(path: &str) -> Option<Tier> {
    let p = path.to_lowercase().replace('/', "\\");
    if p.contains("trustno1-victory-nvidia") {
        Some(Tier::High)
    } else if p.contains("cool_fox-release\\strong3") {
        Some(Tier::Mid)
    } else {
        None
    }
}

pub fn is_game_name(exe: &str) -> bool {
    let base = exe.trim_end_matches(".exe").trim_end_matches(".EXE");
    GAME_PROCESS_NAMES.iter().any(|n| base.eq_ignore_ascii_case(n))
}

#[cfg(windows)]
pub fn list_game_processes() -> Vec<GameProcess> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let end = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                let name = String::from_utf16_lossy(&e.szExeFile[..end]);
                if is_game_name(&name) {
                    let path = image_path(e.th32ProcessID);
                    let tier = path.as_deref().and_then(tier_from_path);
                    out.push(GameProcess { pid: e.th32ProcessID, name, path, tier });
                }
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// Names of every running process (`name.exe`).
#[cfg(windows)]
pub fn process_names() -> Vec<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let end = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                out.push(String::from_utf16_lossy(&e.szExeFile[..end]));
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

#[cfg(not(windows))]
pub fn process_names() -> Vec<String> {
    vec![]
}

#[cfg(windows)]
fn image_path(pid: u32) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::*;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Terminates the given game processes. Only called after the user confirmed in the UI, and
/// only for pids that are still game processes now.
#[cfg(windows)]
pub fn terminate(pids: &[u32]) -> Vec<(u32, Result<(), String>)> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::*;
    let live: Vec<u32> = list_game_processes().into_iter().map(|p| p.pid).collect();
    pids.iter()
        .map(|&pid| {
            if !live.contains(&pid) {
                return (pid, Err("not a running game process".to_string()));
            }
            let r = unsafe {
                match OpenProcess(PROCESS_TERMINATE, false, pid) {
                    Ok(h) => {
                        let r = TerminateProcess(h, 1).map_err(|e| e.to_string());
                        let _ = CloseHandle(h);
                        r
                    }
                    Err(e) => Err(e.to_string()),
                }
            };
            (pid, r)
        })
        .collect()
}

#[cfg(not(windows))]
pub fn list_game_processes() -> Vec<GameProcess> {
    vec![]
}
#[cfg(not(windows))]
pub fn terminate(pids: &[u32]) -> Vec<(u32, Result<(), String>)> {
    pids.iter().map(|&p| (p, Err("unsupported".into()))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_tiers() {
        assert!(is_game_name("furrvi-mid.exe"));
        assert!(is_game_name("FURRVI-HIGH.EXE"));
        assert!(is_game_name("victory-fox-strong3-rt.exe"));
        assert!(is_game_name("VICTORY-TRUSTNO1-NVIDIA.EXE"));
        assert!(!is_game_name("victory.exe"));
        assert_eq!(tier_from_path(r"C:\G\cool_fox-release\strong3\victory-fox-strong3-rt.exe"), Some(Tier::Mid));
        assert_eq!(tier_from_path(r"C:\G\victory-dev-v2\trustno1-victory-nvidia\target\release\victory-fox-strong3-rt.exe"), Some(Tier::High));
        assert_eq!(tier_from_path(r"C:\x\victory-fox-strong3-rt.exe"), None);
        assert_eq!(tier_from_path(r"C:\G\cool_fox-release\strong3\furrvi-mid.exe"), Some(Tier::Mid));
        assert_eq!(tier_from_path(r"C:\G\victory-dev-v2\trustno1-victory-nvidia\target\release\furrvi-high.exe"), Some(Tier::High));
    }

    #[test]
    fn listing_works() {
        // Read-only: any running host must be found with its tier.
        for p in list_game_processes() {
            eprintln!("running: {} pid {} tier {:?}", p.name, p.pid, p.tier);
            if p.name.eq_ignore_ascii_case("furrvi-high.exe") {
                assert_eq!(p.tier, Some(Tier::High));
            }
            if p.name.eq_ignore_ascii_case("furrvi-mid.exe") {
                assert_eq!(p.tier, Some(Tier::Mid));
            }
        }
    }

    #[test]
    fn terminate_refuses_non_game_pids() {
        let me = std::process::id();
        let r = terminate(&[me]);
        assert!(r[0].1.is_err(), "the test process is not a game process");
    }
}

/// Whether this process runs elevated (as administrator).
#[cfg(windows)]
pub fn is_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut TOKEN_ELEVATION as *mut core::ffi::c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    true
}

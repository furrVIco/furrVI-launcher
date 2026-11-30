//! "Launch on Windows startup": a per-user `HKCU\...\Run` value named FurrVI. No admin rights;
//! turning it off deletes only that value.

pub const VALUE_NAME: &str = "FurrVI";
#[cfg(windows)]
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

pub fn command_line(exe: &std::path::Path) -> String {
    format!("\"{}\"", exe.display())
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
pub fn get() -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let (k, v) = (wide(RUN_KEY), wide(VALUE_NAME));
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size))
    };
    if r.is_err() {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

#[cfg(windows)]
pub fn set(enabled: bool, exe: &std::path::Path) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    let (k, v) = (wide(RUN_KEY), wide(VALUE_NAME));
    unsafe {
        if enabled {
            let data = wide(&command_line(exe));
            RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), REG_SZ.0, Some(data.as_ptr() as *const _), (data.len() * 2) as u32)
                .ok()
                .map_err(|e| format!("Could not add FurrVI to Windows startup: {e}"))
        } else {
            let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()));
            // Already absent is fine.
            if r.is_err() && r.0 != 2 {
                return Err(format!("Could not remove FurrVI from Windows startup: {}", r.0));
            }
            Ok(())
        }
    }
}

#[cfg(not(windows))]
pub fn get() -> Option<String> {
    None
}
#[cfg(not(windows))]
pub fn set(_: bool, _: &std::path::Path) -> Result<(), String> {
    Err("unsupported".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn quoted_command_line() {
        assert_eq!(super::command_line(std::path::Path::new(r"C:\A B\FurrVI.exe")), r#""C:\A B\FurrVI.exe""#);
    }
}

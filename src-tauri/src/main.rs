// Release builds run without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod single_instance {
    use std::ffi::c_void;
    use std::ptr;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexW(
            attributes: *const c_void,
            initial_owner: i32,
            name: *const u16,
        ) -> *mut c_void;
        fn GetLastError() -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            window: *mut c_void,
            text: *const u16,
            caption: *const u16,
            kind: u32,
        ) -> i32;
    }

    pub struct Guard(*mut c_void);
    impl Drop for Guard {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    pub fn acquire() -> Option<Guard> {
        unsafe {
            let name = wide("Local\\FurrVI.Launcher.SingleInstance.v1");
            let handle = CreateMutexW(ptr::null(), 0, name.as_ptr());
            let error = GetLastError();
            if handle.is_null() || error == 183 {
                if !handle.is_null() {
                    CloseHandle(handle);
                }
                let message = if error == 183 {
                    "FurrVI is already open. Please close the running launcher before opening another one."
                } else {
                    "FurrVI could not check whether another launcher is open. Please try again."
                };
                MessageBoxW(
                    ptr::null_mut(),
                    wide(message).as_ptr(),
                    wide("FurrVI Launcher").as_ptr(),
                    0x30,
                );
                return None;
            }
            Some(Guard(handle))
        }
    }
}

#[cfg(windows)]
mod elevation {
    use std::env;
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> *mut c_void;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            window: *mut c_void,
            text: *const u16,
            caption: *const u16,
            kind: u32,
        ) -> i32;
    }

    fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
        value.as_ref().encode_wide().chain([0]).collect()
    }

    fn quote(arg: impl AsRef<OsStr>) -> String {
        let text = arg.as_ref().to_string_lossy();
        if !text.is_empty()
            && !text.contains(' ')
            && !text.contains('\t')
            && !text.contains('\n')
            && !text.contains('\r')
            && !text.contains('"')
        {
            return text.into_owned();
        }
        let mut out = String::from("\"");
        let mut slashes = 0usize;
        for ch in text.chars() {
            if ch == '\\' {
                slashes += 1;
                continue;
            }
            if ch == '"' {
                out.push_str(&"\\".repeat(slashes * 2 + 1));
                out.push('"');
            } else {
                out.push_str(&"\\".repeat(slashes));
                out.push(ch);
            }
            slashes = 0;
        }
        out.push_str(&"\\".repeat(slashes * 2));
        out.push('"');
        out
    }

    fn command_line() -> String {
        env::args_os()
            .skip(1)
            .map(quote)
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn fail(message: &str) -> bool {
        unsafe {
            MessageBoxW(
                ptr::null_mut(),
                wide(message).as_ptr(),
                wide("FurrVI Launcher").as_ptr(),
                0x30,
            );
        }
        false
    }

    /// Start an elevated copy when this process is not already elevated. Returns true only when the
    /// current process may keep going; a successful hand-off exits this unelevated process so the
    /// elevated copy can take the single-instance mutex.
    pub fn continue_elevated() -> bool {
        if furrvi_launcher_lib::processes::is_elevated() {
            return true;
        }
        let Ok(exe) = env::current_exe() else {
            return fail(
                "FurrVI could not find its own executable to request administrator rights.",
            );
        };
        let empty = [0u16];
        let file = wide(&exe);
        let parameters = wide(command_line());
        let directory = exe.parent().map(wide).unwrap_or_else(|| empty.to_vec());
        let status = unsafe {
            ShellExecuteW(
                ptr::null_mut(),
                wide("runas").as_ptr(),
                file.as_ptr(),
                parameters.as_ptr(),
                directory.as_ptr(),
                1,
            )
        } as usize;
        if status > 32 {
            return false;
        }
        fail(&format!(
            "FurrVI needs administrator rights for NVIDIA settings, emotes and game setup, but Windows did not start an elevated copy (code {status}). Accept the administrator prompt and open FurrVI again."
        ))
    }

    #[cfg(test)]
    mod tests {
        use super::quote;

        #[test]
        fn quoted_arguments_keep_spaces_and_quotes() {
            assert_eq!(quote("plain"), "plain");
            assert_eq!(quote("with space"), "\"with space\"");
            assert_eq!(quote("a\"b"), "\"a\\\"b\"");
            assert_eq!(quote("a\\\"b c"), "\"a\\\\\\\"b c\"");
        }
    }
}

fn main() {
    // Do this before the single-instance mutex: an unelevated parent (VILauncher, for example) can
    // start an asInvoker exe, which then hands off to an elevated copy of itself.
    #[cfg(windows)]
    if !elevation::continue_elevated() {
        return;
    }

    #[cfg(windows)]
    let _instance = match single_instance::acquire() {
        Some(guard) => guard,
        None => return,
    };
    furrvi_launcher_lib::run()
}

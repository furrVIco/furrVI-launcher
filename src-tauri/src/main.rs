// Release builds run without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod single_instance {
    use std::ffi::c_void;
    use std::ptr;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexW(attributes: *const c_void, initial_owner: i32, name: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(window: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }

    pub struct Guard(*mut c_void);
    impl Drop for Guard {
        fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
    }

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

    pub fn acquire() -> Option<Guard> {
        unsafe {
            let name = wide("Local\\FurrVI.Launcher.SingleInstance.v1");
            let handle = CreateMutexW(ptr::null(), 0, name.as_ptr());
            let error = GetLastError();
            if handle.is_null() || error == 183 {
                if !handle.is_null() { CloseHandle(handle); }
                let message = if error == 183 {
                    "FurrVI is already open. Please close the running launcher before opening another one."
                } else {
                    "FurrVI could not check whether another launcher is open. Please try again."
                };
                MessageBoxW(ptr::null_mut(), wide(message).as_ptr(), wide("FurrVI Launcher").as_ptr(), 0x30);
                return None;
            }
            Some(Guard(handle))
        }
    }
}

fn main() {
    #[cfg(windows)]
    let _instance = match single_instance::acquire() { Some(guard) => guard, None => return };
    furrvi_launcher_lib::run()
}

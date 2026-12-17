//! Read-only NVIDIA Driver Settings (DRS) profile inspection through NVAPI.
//!
//! Unlike checking for an exported `.nip` file, this asks the active driver database which
//! profile is associated with each executable and reads that profile's effective overrides.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmoothMotionProfile {
    pub tier: String,
    pub executable: String,
    pub profile_name: Option<String>,
    pub state: String,
    pub smooth_motion_enabled: Option<bool>,
    pub dx12_allowed: Option<bool>,
    pub debug_bars_disabled: Option<bool>,
    pub note: String,
    pub diagnostics: Vec<String>,
}

/// Every build's game executable, by the key FurrVI uses for it: MAX is Darner (darner.exe), ASTRA is larp (larp.exe).
pub const BUILD_EXES: [(&str, &str); 6] = [("mid", "furrvi-mid.exe"), ("high", "furrvi-high.exe"), ("custom", "furrvi-custom.exe"), ("max", "darner.exe"), ("astra", "larp.exe"), ("vodka", "vodka.exe")];

/// The executable of a build key, if FurrVI knows it.
pub fn build_exe(key: &str) -> Option<&'static str> {
    BUILD_EXES.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, e)| *e)
}

#[cfg(not(windows))]
pub fn inspect_profiles() -> Vec<SmoothMotionProfile> {
    BUILD_EXES
        .into_iter()
        .map(|(tier, executable)| SmoothMotionProfile {
            tier: tier.into(), executable: executable.into(), profile_name: None,
            state: "unavailable".into(), smooth_motion_enabled: None, dx12_allowed: None,
            debug_bars_disabled: None, note: "NVIDIA driver profile inspection is available on Windows only.".into(), diagnostics: vec![],
        })
        .collect()
}

/// Smooth Motion settings (IDs as NVIDIA Profile Inspector Revamped names them).
pub const SM_ENABLE: u32 = 0xB0D3_84C0;
/// DX12 | DX11 | Vulkan.
pub const SM_APIS_ALL: u32 = 7;
pub const SM_APIS: u32 = 0xB0CC_0875;
pub const SM_DEBUG_BARS: u32 = 2_954_595_074;
/// "Shader disk cache maximum size" (NVIDIA Control Panel: Shader Cache Size), in MB; 0xFFFFFFFF is Unlimited.
pub const SHADER_CACHE_SIZE: u32 = 0x00AC_8497;
pub const SHADER_CACHE_UNLIMITED: u32 = 0xFFFF_FFFF;

/// The driver's shader disk cache limit as the global settings have it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShaderCacheSize {
    /// MB, or 0xFFFFFFFF for Unlimited; None when the driver didn't say.
    pub mb: Option<u32>,
    /// The driver's own default (not a value set in the Control Panel or by FurrVI).
    pub is_default: bool,
}

/// Below this the driver drops pipelines warmed earlier to make room (its default is a few GB).
pub const SHADER_CACHE_ENOUGH_MB: u32 = 10 * 1024;

/// Part of pre-compiling: an NVIDIA driver whose shader disk cache is limited to less than 10 GB (or off) is
/// set to Unlimited, so the warmed pipelines stay. Says what it found and did, in one line.
pub fn ensure_shader_cache() -> String {
    let now = match shader_cache_size() {
        Ok(s) => s,
        Err(e) if e.contains("nvapi64.dll") || e.contains("NVAPI") => return "Driver shader cache: no NVIDIA driver, left as it is.".into(),
        Err(e) => return format!("Driver shader cache: not checked ({e})."),
    };
    let fine = |mb: u32| mb == SHADER_CACHE_UNLIMITED || mb >= SHADER_CACHE_ENOUGH_MB;
    match now.mb {
        Some(mb) if fine(mb) => format!("Driver shader cache: {} already.", if mb == SHADER_CACHE_UNLIMITED { "Unlimited".to_string() } else { format!("{} GB", mb / 1024) }),
        _ => match set_shader_cache_size(SHADER_CACHE_UNLIMITED) {
            Ok(()) => format!(
                "Driver shader cache: raised to Unlimited (was {}).",
                match now.mb { Some(0) => "off".to_string(), Some(mb) => format!("{mb} MB"), None => "the driver default".to_string() }
            ),
            Err(e) => format!("Driver shader cache: could not raise it to Unlimited ({e}). Set NVIDIA Control Panel → Shader Cache Size → Unlimited."),
        },
    }
}

#[cfg(not(windows))]
pub fn shader_cache_size() -> Result<ShaderCacheSize, String> {
    Err("NVIDIA driver settings are available on Windows only.".into())
}
#[cfg(not(windows))]
pub fn set_up_smooth_motion(_tier: &str, _exe: &str, _enable: Option<bool>) -> Result<(), String> {
    Err("NVIDIA driver settings are available on Windows only.".into())
}
#[cfg(not(windows))]
pub fn set_shader_cache_size(_mb: u32) -> Result<(), String> {
    Err("NVIDIA driver settings are available on Windows only.".into())
}

#[cfg(windows)]
mod windows_drs {
    use super::SmoothMotionProfile;
    use std::ffi::{c_char, c_void};
    use std::mem::{size_of, transmute};
    use std::ptr;

    type NvStatus = i32;
    type Handle = *mut c_void;
    type QueryInterface = unsafe extern "system" fn(u32) -> *mut c_void;
    type Initialize = unsafe extern "C" fn() -> NvStatus;
    type Unload = unsafe extern "C" fn() -> NvStatus;
    type CreateSession = unsafe extern "C" fn(*mut Handle) -> NvStatus;
    type DestroySession = unsafe extern "C" fn(Handle) -> NvStatus;
    type LoadSettings = unsafe extern "C" fn(Handle) -> NvStatus;
    type FindApplication = unsafe extern "C" fn(Handle, *const u16, *mut Handle, *mut ApplicationV4) -> NvStatus;
    type GetProfileInfo = unsafe extern "C" fn(Handle, Handle, *mut ProfileV1) -> NvStatus;
    type GetSetting = unsafe extern "C" fn(Handle, Handle, u32, *mut SettingV1) -> NvStatus;
    type EnumIds = unsafe extern "C" fn(*mut u32, *mut u32) -> NvStatus;
    type GetName = unsafe extern "C" fn(u32, *mut u16) -> NvStatus;
    type EnumSettings = unsafe extern "C" fn(Handle, Handle, u32, *mut u32, *mut SettingV1) -> NvStatus;
    type GetBaseProfile = unsafe extern "C" fn(Handle, *mut Handle) -> NvStatus;
    type SetSetting = unsafe extern "C" fn(Handle, Handle, *mut SettingV1) -> NvStatus;
    type SaveSettings = unsafe extern "C" fn(Handle) -> NvStatus;
    type FindProfileByName = unsafe extern "C" fn(Handle, *const u16, *mut Handle) -> NvStatus;
    type CreateProfile = unsafe extern "C" fn(Handle, *mut ProfileV1, *mut Handle) -> NvStatus;
    type CreateApplication = unsafe extern "C" fn(Handle, Handle, *mut ApplicationV4) -> NvStatus;

    #[repr(C)]
    struct ApplicationV4 {
        version: u32,
        is_predefined: u32,
        app_name: [u16; 2048],
        user_friendly_name: [u16; 2048],
        launcher: [u16; 2048],
        file_in_folder: [u16; 2048],
        flags: u32,
        command_line: [u16; 2048],
    }

    #[repr(C)]
    struct ProfileV1 {
        version: u32,
        profile_name: [u16; 2048],
        gpu_support: u32,
        is_predefined: u32,
        num_apps: u32,
        num_settings: u32,
    }

    #[repr(C)]
    union SettingValue {
        dword: u32,
        bytes: [u8; 4100],
    }

    #[repr(C)]
    struct SettingV1 {
        version: u32,
        setting_name: [u16; 2048],
        setting_id: u32,
        setting_type: u32,
        setting_location: u32,
        is_current_predefined: u32,
        is_predefined_valid: u32,
        predefined: SettingValue,
        current: SettingValue,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
        fn FreeLibrary(module: *mut c_void) -> i32;
    }

    struct NvSession {
        module: *mut c_void,
        session: Handle,
        unload: Unload,
        destroy: DestroySession,
    }

    impl Drop for NvSession {
        fn drop(&mut self) {
            unsafe {
                if !self.session.is_null() { (self.destroy)(self.session); }
                (self.unload)();
                FreeLibrary(self.module);
            }
        }
    }

    unsafe fn function<T: Copy>(query: QueryInterface, id: u32) -> Result<T, String> {
        let address = query(id);
        if address.is_null() { return Err(format!("NVAPI function 0x{id:08X} is unavailable.")); }
        Ok(std::mem::transmute_copy::<*mut c_void, T>(&address))
    }

    fn version<T>(revision: u32) -> u32 { (size_of::<T>() as u32) | (revision << 16) }

    fn wide(text: &str) -> [u16; 2048] {
        let mut result = [0u16; 2048];
        for (slot, value) in result.iter_mut().zip(text.encode_utf16()) { *slot = value; }
        result
    }

    fn from_wide(text: &[u16]) -> String {
        String::from_utf16_lossy(&text[..text.iter().position(|v| *v == 0).unwrap_or(text.len())])
    }

    unsafe fn start() -> Result<(NvSession, QueryInterface, Initialize, CreateSession, LoadSettings, FindApplication, GetProfileInfo, GetSetting), String> {
        let dll = wide_dll("nvapi64.dll");
        let module = LoadLibraryW(dll.as_ptr());
        if module.is_null() { return Err("NVIDIA NVAPI driver library (nvapi64.dll) was not found.".into()); }
        let exported = GetProcAddress(module, b"nvapi_QueryInterface\0".as_ptr().cast());
        if exported.is_null() { FreeLibrary(module); return Err("The NVIDIA driver does not expose NVAPI.".into()); }
        let query: QueryInterface = transmute(exported);
        let init: Initialize = match function(query, 0x0150e828) { Ok(v) => v, Err(e) => { FreeLibrary(module); return Err(e); } };
        let unload: Unload = match function(query, 0xd22bdd7e) { Ok(v) => v, Err(e) => { FreeLibrary(module); return Err(e); } };
        let create: CreateSession = match function(query, 0x0694d52e) { Ok(v) => v, Err(e) => { FreeLibrary(module); return Err(e); } };
        let destroy: DestroySession = match function(query, 0xdad9cff8) { Ok(v) => v, Err(e) => { FreeLibrary(module); return Err(e); } };
        let load: LoadSettings = match function(query, 0x375dbd6b) { Ok(v) => v, Err(e) => { FreeLibrary(module); return Err(e); } };
        let find: FindApplication = match function(query, 0xeee566b2) { Ok(v) => v, Err(e) => { FreeLibrary(module); return Err(e); } };
        let profile_info: GetProfileInfo = match function(query, 0x61cd6fd6) { Ok(v) => v, Err(e) => { FreeLibrary(module); return Err(e); } };
        let get_setting: GetSetting = match function(query, 0x73bf8338) { Ok(v) => v, Err(e) => { FreeLibrary(module); return Err(e); } };
        let init_status = init();
        if init_status != 0 { FreeLibrary(module); return Err(format!("NVIDIA NVAPI initialization failed ({init_status}).")); }
        let mut session = ptr::null_mut();
        let create_status = create(&mut session);
        if create_status != 0 { unload(); FreeLibrary(module); return Err(format!("Could not open the NVIDIA driver profile database ({create_status}).")); }
        let guard = NvSession { module, session, unload, destroy };
        let load_status = load(session);
        if load_status != 0 { drop(guard); return Err(format!("Could not load the active NVIDIA driver profiles ({load_status}).")); }
        Ok((guard, query, init, create, load, find, profile_info, get_setting))
    }

    fn wide_dll(name: &str) -> Vec<u16> { name.encode_utf16().chain([0]).collect() }

    unsafe fn setting(session: Handle, profile: Handle, get: GetSetting, id: u32, diagnostics: &mut Vec<String>) -> Result<(bool, u32), String> {
        let mut value: SettingV1 = std::mem::zeroed();
        value.version = version::<SettingV1>(1);
        let status = get(session, profile, id, &mut value);
        diagnostics.push(format!("GetSetting id={id} status={status} type={} location={} current_raw=0x{:08X} predefined_raw=0x{:08X} current_predefined={} predefined_valid={}", value.setting_type, value.setting_location, value.current.dword, value.predefined.dword, value.is_current_predefined, value.is_predefined_valid));
        if status != 0 { return Err(format!("setting lookup returned {status}")); }
        if value.setting_type != 0 { return Err("setting is not a DWORD".into()); }
        let dword = value.current.dword != 0;
        // DRS returns the effective value as well as its source. Inherited values can still be
        // correctly active for this app, so readiness must follow the value, not require an override.
        Ok((dword, value.setting_location))
    }

    unsafe fn inspect_one(session: Handle, find: FindApplication, profile_info: GetProfileInfo, get: GetSetting, query: QueryInterface, tier: &str, exe: &str) -> SmoothMotionProfile {
        let mut result = SmoothMotionProfile { tier: tier.into(), executable: exe.into(), profile_name: None, state: "missing-profile".into(), smooth_motion_enabled: None, dx12_allowed: None, debug_bars_disabled: None, note: format!("No NVIDIA driver profile is associated with {exe}."), diagnostics: vec![] };
        let mut profile = ptr::null_mut();
        let mut application: ApplicationV4 = std::mem::zeroed();
        application.version = version::<ApplicationV4>(4);
        let app_name = wide(exe);
        let status = find(session, app_name.as_ptr(), &mut profile, &mut application);
        result.diagnostics.push(format!("FindApplication exe={exe} status={status}"));
        if status != 0 { return result; }
        let mut info: ProfileV1 = std::mem::zeroed();
        info.version = version::<ProfileV1>(1);
        let info_status = profile_info(session, profile, &mut info);
        if info_status == 0 { result.profile_name = Some(from_wide(&info.profile_name)); }
        result.diagnostics.push(format!("GetProfileInfo status={info_status} name={:?}", result.profile_name));
        let target = 2966652096u32;
        match function::<EnumIds>(query, 0xf020614a) {
            Ok(enumerate) => {
                let mut ids = vec![0u32; 65536];
                let mut count = ids.len() as u32;
                let status = enumerate(ids.as_mut_ptr(), &mut count);
                let found = status == 0 && ids[..(count as usize).min(ids.len())].contains(&target);
                result.diagnostics.push(format!("EnumAvailableSettingIds status={status} count={count} target_present={}", if status == 0 { found.to_string() } else { "unknown".into() }));
            }
            Err(e) => result.diagnostics.push(format!("EnumAvailableSettingIds unavailable: {e}")),
        }
        match function::<GetName>(query, 0xd61cbe6e) {
            Ok(get_name) => { let mut name = [0u16; 2048]; let status = get_name(target, name.as_mut_ptr()); result.diagnostics.push(format!("GetSettingNameFromId id={target} status={status} name={:?}", if status == 0 { Some(from_wide(&name)) } else { None })); }
            Err(e) => result.diagnostics.push(format!("GetSettingNameFromId unavailable: {e}")),
        }
        let mut enumerated_smooth = None;
        match function::<EnumSettings>(query, 0xae3039da) {
            Ok(enumerate) => {
                // NVPI requests the complete profile in one call. The driver's startIndex
                // behaviour can omit hidden entries when iterating one setting at a time.
                let mut items: Vec<SettingV1> = (0..512).map(|_| std::mem::zeroed()).collect();
                items[0].version = version::<SettingV1>(1);
                let mut count = items.len() as u32;
                let status = enumerate(session, profile, 0, &mut count, items.as_mut_ptr());
                result.diagnostics.push(format!("EnumSettings batch status={status} count={count}"));
                if status == 0 && count <= items.len() as u32 {
                    for item in items.iter().take(count as usize) {
                        result.diagnostics.push(format!("EnumSettings id={} type={} location={} current=0x{:08X} predefined={} predefined_valid={}", item.setting_id, item.setting_type, item.setting_location, item.current.dword, item.is_current_predefined, item.is_predefined_valid));
                        if item.setting_id == target && item.setting_type == 0 && item.is_current_predefined == 0 {
                            enumerated_smooth = Some((item.current.dword != 0, item.setting_location));
                        }
                    }
                }
            }
            Err(e) => result.diagnostics.push(format!("EnumSettings unavailable: {e}")),
        }
        result.state = "incomplete".into();
        let smooth = setting(session, profile, get, 2966652096, &mut result.diagnostics);
        let apis = setting(session, profile, get, 2966161525, &mut result.diagnostics);
        let bars = setting(session, profile, get, 2954595074, &mut result.diagnostics);
        let mut inherited_setting = false;
        if let Ok((enabled, location)) = smooth { result.smooth_motion_enabled = Some(enabled); inherited_setting |= location != 0; }
        else if let Some((enabled, location)) = enumerated_smooth { result.smooth_motion_enabled = Some(enabled); inherited_setting |= location != 0; result.diagnostics.push("Smooth Motion read from profile enumeration".into()); }
        if let Ok((allowed, location)) = apis { result.dx12_allowed = Some(allowed); inherited_setting |= location != 0; }
        if let Ok((raw_enabled, location)) = bars { result.debug_bars_disabled = Some(!raw_enabled); inherited_setting |= location != 0; }
        // Newer drivers (616 seen 2026-12-01) have no separate enable: they drop 0xB0D384C0, and the API mask
        // (0xB0CC0875, nonzero) is what switches Smooth Motion on for the program.
        if result.smooth_motion_enabled.is_none() {
            if let Some(allowed) = result.dx12_allowed {
                result.smooth_motion_enabled = Some(allowed);
                result.diagnostics.push("No separate Smooth Motion enable on this driver: the API mask decides".into());
            }
        }
        let ready = result.smooth_motion_enabled == Some(true)
            && result.dx12_allowed == Some(true)
            && result.debug_bars_disabled == Some(true);
        if ready {
            result.state = "ready".into();
            result.note = if inherited_setting {
                "The active NVIDIA driver profile is associated with this exe. Effective settings match: Smooth Motion on, DX12 allowed, and debug bars off; at least one value is inherited from NVIDIA's global/default profile.".into()
            } else {
                "The active NVIDIA driver profile is associated with this exe and has Smooth Motion on, DX12 allowed, and debug bars off.".into()
            };
        } else {
            let mut missing = Vec::new();
            if result.smooth_motion_enabled == Some(false) { missing.push("Smooth Motion is disabled"); }
            if result.smooth_motion_enabled.is_none() { missing.push("Smooth Motion status is unknown (driver lookup failed)"); }
            if result.dx12_allowed == Some(false) { missing.push("DX12 is not allowed"); }
            if result.dx12_allowed.is_none() { missing.push("DX12 status is unknown"); }
            if result.debug_bars_disabled == Some(false) { missing.push("debug bars are enabled"); }
            if result.debug_bars_disabled.is_none() { missing.push("debug bars status is unknown"); }
            result.note = format!("{}; check the profile in NVIDIA Profile Inspector to confirm.", missing.join(", "));
        }
        result.diagnostics.push(format!("Conclusion state={} smooth={:?} dx12={:?} bars_disabled={:?}: {}", result.state, result.smooth_motion_enabled, result.dx12_allowed, result.debug_bars_disabled, result.note));
        result
    }

    /// Every setting ID this driver lists, with its name where it has one.
    pub fn available_settings() -> Result<Vec<(u32, String)>, String> {
        unsafe {
            let (guard, query, ..) = start()?;
            let enum_ids: EnumIds = function(query, 0xf020_614a)?;
            let get_name: GetName = function(query, 0xd61c_be6e)?;
            let mut ids = vec![0u32; 4096];
            let mut count = ids.len() as u32;
            let status = enum_ids(ids.as_mut_ptr(), &mut count);
            if status != 0 { return Err(format!("EnumAvailableSettingIds {status}")); }
            let mut out = Vec::new();
            for &id in &ids[..count as usize] {
                let mut name = [0u16; 2048];
                let st = get_name(id, name.as_mut_ptr());
                out.push((id, if st == 0 { from_wide(&name) } else { String::new() }));
            }
            drop(guard);
            Ok(out)
        }
    }

    /// The shader disk cache limit in the base profile (where the Control Panel's global settings go).
    pub fn shader_cache_size() -> Result<super::ShaderCacheSize, String> {
        unsafe {
            let (guard, query, _init, _create, _load, _find, _info, get) = start()?;
            let base_fn: GetBaseProfile = function(query, 0xDA84_66A0)?;
            let mut base = ptr::null_mut();
            let st = base_fn(guard.session, &mut base);
            if st != 0 { return Err(format!("Could not open the NVIDIA global profile ({st}).")); }
            let mut value: SettingV1 = std::mem::zeroed();
            value.version = version::<SettingV1>(1);
            let st = get(guard.session, base, super::SHADER_CACHE_SIZE, &mut value);
            // -160 (SETTING_NOT_FOUND): never set anywhere, the driver's default applies
            if st == -160 { return Ok(super::ShaderCacheSize { mb: None, is_default: true }); }
            if st != 0 { return Err(format!("Could not read the shader cache size ({st}).")); }
            Ok(super::ShaderCacheSize { mb: Some(value.current.dword), is_default: value.is_current_predefined != 0 })
        }
    }

    /// FurrVI's Smooth Motion profile for one build's executable, written straight into the driver (no NVIDIA
    /// Profile Inspector needed): "FurrVI <TIER> - Smooth Motion No Edge Bars" with every API allowed and the debug
    /// bars off; `enable` also sets Smooth Motion itself on or off (None leaves it as it is). Creates the profile
    /// and attaches the executable when missing. Saving needs administrator rights.
    pub fn set_up_smooth_motion(tier: &str, exe: &str, enable: Option<bool>) -> Result<(), String> {
        unsafe {
            let (guard, query, _init, _create, _load, find_app, ..) = start()?;
            let by_name: FindProfileByName = function(query, 0x7E4A_9A0B)?;
            let create_profile: CreateProfile = function(query, 0xCC17_6068)?;
            let create_app: CreateApplication = function(query, 0x4347_A9DE)?;
            let set: SetSetting = function(query, 0x577D_D202)?;
            let save: SaveSettings = function(query, 0xFCBC_7E14)?;
            let session = guard.session;
            let mut profile = ptr::null_mut();
            // the executable already in a profile: that one (the driver allows an executable in one profile only)
            let mut app: ApplicationV4 = std::mem::zeroed();
            app.version = version::<ApplicationV4>(4);
            let exe_w = wide(exe);
            if find_app(session, exe_w.as_ptr(), &mut profile, &mut app) != 0 {
                profile = ptr::null_mut();
                let name = wide(&format!("FurrVI {} - Smooth Motion No Edge Bars", tier.to_uppercase()));
                if by_name(session, name.as_ptr(), &mut profile) != 0 {
                    let mut p: ProfileV1 = std::mem::zeroed();
                    p.version = version::<ProfileV1>(1);
                    p.profile_name = name;
                    let st = create_profile(session, &mut p, &mut profile);
                    if st != 0 { return Err(format!("Could not create the NVIDIA profile ({st}).")); }
                }
                let mut a: ApplicationV4 = std::mem::zeroed();
                a.version = version::<ApplicationV4>(4);
                a.app_name = exe_w;
                let st = create_app(session, profile, &mut a);
                if st != 0 { return Err(format!("Could not add {exe} to the NVIDIA profile ({st}).")); }
            }
            let mut values = vec![(super::SM_APIS, super::SM_APIS_ALL), (super::SM_DEBUG_BARS, 0)];
            if let Some(on) = enable { values.push((super::SM_ENABLE, on as u32)); }
            for (id, v) in values {
                let mut value: SettingV1 = std::mem::zeroed();
                value.version = version::<SettingV1>(1);
                value.setting_id = id;
                value.setting_type = 0;
                value.current.dword = v;
                let st = set(session, profile, &mut value);
                // drivers without a separate Smooth Motion switch (the API mask decides) don't know SM_ENABLE
                if st != 0 && id == super::SM_ENABLE { continue; }
                if st != 0 { return Err(format!("The NVIDIA driver refused setting 0x{id:08X} ({st}).")); }
            }
            let st = save(session);
            if st != 0 {
                return Err(if st == -137 { "Saving NVIDIA settings needs administrator rights.".into() } else { format!("Could not save the NVIDIA settings ({st}).") });
            }
            Ok(())
        }
    }

    /// Every profile's settings in an ID range (read only): (setting id, value, profile name) for diagnosing which
    /// settings a driver uses (e.g. Smooth Motion's, whose ID moved between drivers).
    pub fn settings_in_range(lo: u32, hi: u32) -> Result<Vec<(u32, u32, String)>, String> {
        type NumProfiles = unsafe extern "C" fn(Handle, *mut u32) -> NvStatus;
        type EnumProfiles = unsafe extern "C" fn(Handle, u32, *mut Handle) -> NvStatus;
        unsafe {
            let (guard, query, _init, _create, _load, _find, info, _get) = start()?;
            let num: NumProfiles = function(query, 0x1DAE_4FBC)?;
            let enum_p: EnumProfiles = function(query, 0xBC37_1EE0)?;
            let enum_s: EnumSettings = function(query, 0xAE3039DA)?;
            let mut n = 0u32;
            if num(guard.session, &mut n) != 0 { return Err("NumProfiles".into()); }
            let mut out = Vec::new();
            for i in 0..n {
                let mut prof = ptr::null_mut();
                if enum_p(guard.session, i, &mut prof) != 0 { continue; }
                let mut pi: ProfileV1 = std::mem::zeroed();
                pi.version = version::<ProfileV1>(1);
                let name = if info(guard.session, prof, &mut pi) == 0 { from_wide(&pi.profile_name) } else { String::new() };
                let mut start = 0u32;
                loop {
                    let mut items: Vec<SettingV1> = (0..32).map(|_| { let mut v: SettingV1 = std::mem::zeroed(); v.version = version::<SettingV1>(1); v }).collect();
                    let mut count = 32u32;
                    let st = enum_s(guard.session, prof, start, &mut count, items.as_mut_ptr());
                    if st != 0 || count == 0 { break; }
                    for it in &items[..count as usize] {
                        if (lo..=hi).contains(&it.setting_id) { out.push((it.setting_id, it.current.dword, name.clone())); }
                    }
                    start += count;
                    if count < 32 { break; }
                }
            }
            Ok(out)
        }
    }

    /// A DWORD setting of the base (global) profile: Some((value, is_driver_default)), None when not set anywhere.
    pub fn base_setting(id: u32) -> Result<Option<(u32, bool)>, String> {
        unsafe {
            let (guard, query, _init, _create, _load, _find, _info, get) = start()?;
            let base_fn: GetBaseProfile = function(query, 0xDA84_66A0)?;
            let mut base = ptr::null_mut();
            let st = base_fn(guard.session, &mut base);
            if st != 0 { return Err(format!("base profile {st}")); }
            let mut value: SettingV1 = std::mem::zeroed();
            value.version = version::<SettingV1>(1);
            let st = get(guard.session, base, id, &mut value);
            if st == -160 { return Ok(None); }
            if st != 0 { return Err(format!("GetSetting {st}")); }
            Ok(Some((value.current.dword, value.is_current_predefined != 0)))
        }
    }

    /// Sets the shader disk cache limit in the base profile and saves it (needs administrator rights).
    pub fn set_shader_cache_size(mb: u32) -> Result<(), String> {
        unsafe {
            let (guard, query, ..) = start()?;
            let base_fn: GetBaseProfile = function(query, 0xDA84_66A0)?;
            let set: SetSetting = function(query, 0x577D_D202)?;
            let save: SaveSettings = function(query, 0xFCBC_7E14)?;
            let mut base = ptr::null_mut();
            let st = base_fn(guard.session, &mut base);
            if st != 0 { return Err(format!("Could not open the NVIDIA global profile ({st}).")); }
            let mut value: SettingV1 = std::mem::zeroed();
            value.version = version::<SettingV1>(1);
            value.setting_id = super::SHADER_CACHE_SIZE;
            value.setting_type = 0;
            value.current.dword = mb;
            let st = set(guard.session, base, &mut value);
            if st != 0 { return Err(format!("The NVIDIA driver refused the shader cache size ({st}).")); }
            let st = save(guard.session);
            if st != 0 {
                return Err(if st == -137 { "Saving NVIDIA settings needs administrator rights.".into() } else { format!("Could not save the NVIDIA settings ({st}).") });
            }
            Ok(())
        }
    }

    pub fn inspect_profiles() -> Vec<SmoothMotionProfile> {
        unsafe {
            match start() {
                Ok((guard, query, _init, _create, _load, find, info, get)) => {
                    let session = guard.session;
                    super::BUILD_EXES.iter().map(|(tier, exe)| inspect_one(session, find, info, get, query, tier, exe)).collect()
                }
                Err(error) => super::BUILD_EXES.into_iter().map(|(tier, exe)| SmoothMotionProfile {
                    tier: tier.into(), executable: exe.into(), profile_name: None,
                    state: "unavailable".into(), smooth_motion_enabled: None, dx12_allowed: None,
                    debug_bars_disabled: None, note: error.clone(), diagnostics: vec![format!("NVAPI initialization/session error: {error}")],
                }).collect(),
            }
        }
    }
}

#[cfg(windows)]
pub use windows_drs::{available_settings, base_setting, settings_in_range, inspect_profiles, set_shader_cache_size, set_up_smooth_motion, shader_cache_size};

#[cfg(all(test, windows))]
mod tests {
    /// Lists the driver's settings: `cargo test --lib live_list_settings -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_set_up_custom_smooth_motion() {
        eprintln!("{:?}", super::set_up_smooth_motion("custom", "furrvi-custom.exe", None));
        live_smooth_motion_profiles();
    }

    #[test]
    #[ignore]
    fn live_victory_profiles() {
        let all = super::settings_in_range(0, u32::MAX).unwrap();
        for (id, v, p) in all.iter().filter(|(_, _, p)| { let p = p.to_lowercase(); p.contains("victory") || p.contains("furrvi") || p.contains("red dead") }) {
            eprintln!("{p}: 0x{id:08X} = {v} (0x{v:08X})");
        }
    }

    #[test]
    #[ignore]
    fn live_b0_settings() {
        let all = super::settings_in_range(0xB000_0000, 0xB0FF_FFFF).unwrap();
        let mut by: std::collections::BTreeMap<u32, (usize, std::collections::BTreeSet<u32>, Vec<String>)> = Default::default();
        for (id, v, p) in all {
            let e = by.entry(id).or_default();
            e.0 += 1;
            e.1.insert(v);
            if e.2.len() < 4 { e.2.push(p); }
        }
        for (id, (n, vals, ps)) in by { eprintln!("0x{id:08X} in {n} profiles, values {vals:?}, e.g. {ps:?}"); }
    }

    #[test]
    #[ignore]
    fn live_base_smooth_motion() {
        for (n, id) in [("SM enable", super::SM_ENABLE), ("SM APIs", super::SM_APIS), ("SM debug bars", super::SM_DEBUG_BARS)] {
            eprintln!("base {n} 0x{id:08X}: {:?}", super::base_setting(id));
        }
    }

    #[test]
    #[ignore]
    fn live_smooth_motion_profiles() {
        for p in super::inspect_profiles() {
            eprintln!("{} {} state={} profile={:?} sm={:?} dx12={:?} bars_off={:?}", p.tier, p.executable, p.state, p.profile_name, p.smooth_motion_enabled, p.dx12_allowed, p.debug_bars_disabled);
            if std::env::var_os("FURRVI_DRS_DIAG").is_some() {
                for d in &p.diagnostics { eprintln!("    {d}"); }
            }
        }
    }

    #[test]
    #[ignore]
    fn live_shader_cache_size() {
        eprintln!("{:?}", super::shader_cache_size());
    }

    #[test]
    #[ignore]
    fn live_list_settings() {
        for (id, name) in super::available_settings().unwrap() {
            eprintln!("0x{id:08X} {id} {name}");
        }
    }

}

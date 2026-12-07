//! Windows detection: DXGI for adapters/VRAM, D3D12 feature queries for SM 6.6, mesh shaders
//! and ReBAR (GPU upload heaps), CPUID + processor topology for the CPU, and the memory APIs.

use super::*;
use std::ffi::c_void;
use std::mem::size_of;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::Win32::System::SystemInformation::*;

pub fn detect() -> HardwareReport {
    let mut errors = Vec::new();
    let gpus = match gpus() {
        Ok(g) => g,
        Err(e) => {
            errors.push(format!("GPU detection failed: {e}"));
            vec![]
        }
    };
    // The game runs on the adapter with the most dedicated memory (the discrete card).
    let gpu = gpus.iter().max_by_key(|g| g.dedicated_vram_mb.unwrap_or(0)).cloned();
    if gpu.is_none() && errors.is_empty() {
        errors.push("No hardware GPU adapter was reported by DXGI.".into());
    }
    HardwareReport {
        gpu,
        gpus,
        cpu: cpu(&mut errors),
        memory: memory(),
        os: os(),
        detected_at: chrono::Local::now().to_rfc3339(),
        errors,
    }
}

fn wide_to_string(w: &[u16]) -> String {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..end]).trim().to_string()
}

fn gpus() -> windows::core::Result<Vec<GpuInfo>> {
    let mut out = Vec::new();
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                continue;
            }
            // Microsoft Basic Render Driver
            if desc.VendorId == 0x1414 {
                continue;
            }
            let name = wide_to_string(&desc.Description);
            let vendor = GpuVendor::from_pci(desc.VendorId);
            let (is_rtx, rtx_generation) =
                if vendor == GpuVendor::Nvidia { parse_rtx(&name) } else { (false, None) };
            let driver_version = adapter.CheckInterfaceSupport(&IDXGIDevice::IID).ok().map(|v| {
                let v = v as u64;
                format!("{}.{}.{}.{}", (v >> 48) & 0xffff, (v >> 32) & 0xffff, (v >> 16) & 0xffff, v & 0xffff)
            });
            let mut info = GpuInfo {
                name,
                vendor,
                vendor_id: desc.VendorId,
                device_id: desc.DeviceId,
                dedicated_vram_mb: Some((desc.DedicatedVideoMemory as u64) / (1024 * 1024)).filter(|&v| v > 0),
                is_rtx,
                rtx_generation,
                d3d12: None,
                highest_shader_model: None,
                shader_model_6_6: None,
                mesh_shaders: None,
                resizable_bar: RebarStatus::Unknown,
                driver_version,
            };
            d3d12_features(&adapter, &mut info);
            out.push(info);
        }
    }
    Ok(out)
}

unsafe fn d3d12_features(adapter: &IDXGIAdapter1, info: &mut GpuInfo) {
    let mut device: Option<ID3D12Device> = None;
    if D3D12CreateDevice(adapter, D3D_FEATURE_LEVEL_12_0, &mut device).is_err() {
        info.d3d12 = Some(false);
        info.shader_model_6_6 = Some(false);
        info.mesh_shaders = Some(false);
        return;
    }
    let Some(device) = device else { return };
    info.d3d12 = Some(true);

    // Ask for the newest model first; older runtimes reject unknown values with E_INVALIDARG.
    for raw in [0x69, 0x68, 0x67, 0x66, 0x65, 0x64, 0x63, 0x62, 0x61, 0x60, 0x51] {
        let mut sm = D3D12_FEATURE_DATA_SHADER_MODEL { HighestShaderModel: D3D_SHADER_MODEL(raw) };
        let ok = device
            .CheckFeatureSupport(
                D3D12_FEATURE_SHADER_MODEL,
                &mut sm as *mut _ as *mut c_void,
                size_of::<D3D12_FEATURE_DATA_SHADER_MODEL>() as u32,
            )
            .is_ok();
        if ok {
            let v = sm.HighestShaderModel.0;
            info.highest_shader_model = Some(format!("{}.{}", v >> 4, v & 0xf));
            info.shader_model_6_6 = Some(v >= 0x66);
            break;
        }
    }

    let mut o7 = D3D12_FEATURE_DATA_D3D12_OPTIONS7::default();
    if device
        .CheckFeatureSupport(
            D3D12_FEATURE_D3D12_OPTIONS7,
            &mut o7 as *mut _ as *mut c_void,
            size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS7>() as u32,
        )
        .is_ok()
    {
        info.mesh_shaders = Some(o7.MeshShaderTier != D3D12_MESH_SHADER_TIER_NOT_SUPPORTED);
    }

    let mut o16 = D3D12_FEATURE_DATA_D3D12_OPTIONS16::default();
    if device
        .CheckFeatureSupport(
            D3D12_FEATURE_D3D12_OPTIONS16,
            &mut o16 as *mut _ as *mut c_void,
            size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS16>() as u32,
        )
        .is_ok()
    {
        info.resizable_bar =
            if o16.GPUUploadHeapSupported.as_bool() { RebarStatus::Enabled } else { RebarStatus::NotReported };
    }
}

fn cpu_brand() -> (String, String) {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::__cpuid;
        let v = __cpuid(0);
        let mut vendor = Vec::with_capacity(12);
        for r in [v.ebx, v.edx, v.ecx] {
            vendor.extend_from_slice(&r.to_le_bytes());
        }
        let vendor = String::from_utf8_lossy(&vendor).trim().to_string();
        let max_ext = __cpuid(0x8000_0000).eax;
        let mut brand = Vec::with_capacity(48);
        if max_ext >= 0x8000_0004 {
            for leaf in 0x8000_0002u32..=0x8000_0004 {
                let r = __cpuid(leaf);
                for x in [r.eax, r.ebx, r.ecx, r.edx] {
                    brand.extend_from_slice(&x.to_le_bytes());
                }
            }
        }
        let brand = String::from_utf8_lossy(&brand).trim_matches(char::from(0)).trim().to_string();
        (if brand.is_empty() { "Unknown".into() } else { brand }, vendor)
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        ("Unknown".into(), "Unknown".into())
    }
}

fn cpu(errors: &mut Vec<String>) -> CpuInfo {
    let (name, vendor) = cpu_brand();
    #[cfg(target_arch = "x86_64")]
    let avx2 = Some(std::arch::is_x86_feature_detected!("avx2"));
    #[cfg(not(target_arch = "x86_64"))]
    let avx2 = None;

    let topo = topology();
    if topo.is_none() {
        errors.push("CPU topology could not be read.".into());
    }
    let (physical, logical, l3) = topo.unwrap_or((0, 0, 0));
    let logical = if logical > 0 {
        Some(logical)
    } else {
        std::thread::available_parallelism().ok().map(|n| n.get() as u32)
    };
    let is_amd = vendor == "AuthenticAMD";
    let (ccd_count, ccd_source) = if is_amd && l3 > 0 {
        (Some(l3), Some("L3 cache topology".to_string()))
    } else if is_amd && known_dual_ccd_model(&name) {
        (Some(2), Some("model list".to_string()))
    } else {
        (None, None)
    };
    let dual_ccd_ryzen = is_amd && name.to_uppercase().contains("RYZEN") && ccd_count.unwrap_or(0) >= 2;
    CpuInfo {
        name,
        vendor,
        logical_cores: logical,
        physical_cores: Some(physical).filter(|&p| p > 0),
        avx2,
        l3_caches: Some(l3).filter(|&n| n > 0),
        ccd_count,
        ccd_source,
        dual_ccd_ryzen,
    }
}

/// (physical cores, logical processors, L3 caches)
fn topology() -> Option<(u32, u32, u32)> {
    unsafe {
        let mut len = 0u32;
        let _ = GetLogicalProcessorInformationEx(RelationAll, None, &mut len);
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        GetLogicalProcessorInformationEx(
            RelationAll,
            Some(buf.as_mut_ptr() as *mut SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX),
            &mut len,
        )
        .ok()?;
        let (mut cores, mut logical, mut l3) = (0u32, 0u32, 0u32);
        let mut off = 0usize;
        while off + 8 <= len as usize {
            let rec = &*(buf.as_ptr().add(off) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX);
            if rec.Size == 0 {
                break;
            }
            if rec.Relationship == RelationProcessorCore {
                cores += 1;
                let p = &rec.Anonymous.Processor;
                let masks = std::slice::from_raw_parts(p.GroupMask.as_ptr(), p.GroupCount as usize);
                logical += masks.iter().map(|m| m.Mask.count_ones()).sum::<u32>();
            } else if rec.Relationship == RelationCache && rec.Anonymous.Cache.Level == 3 {
                l3 += 1;
            }
            off += rec.Size as usize;
        }
        Some((cores, logical, l3))
    }
}

fn memory() -> MemoryInfo {
    unsafe {
        let mut st = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let (visible, available) = if GlobalMemoryStatusEx(&mut st).is_ok() {
            (Some(st.ullTotalPhys / (1024 * 1024)), Some(st.ullAvailPhys / (1024 * 1024)))
        } else {
            (None, None)
        };
        let mut kb = 0u64;
        let installed = if GetPhysicallyInstalledSystemMemory(&mut kb).is_ok() && kb > 0 { Some(kb / 1024) } else { None };
        let (speed_mts, rated_mts) = ram_speeds();
        MemoryInfo { installed_mb: installed, visible_mb: visible, available_mb: available, speed_mts, rated_mts }
    }
}

/// The memory's configured and rated speeds from the firmware's SMBIOS table ([`smbios_ram_speeds`]).
fn ram_speeds() -> (Option<u32>, Option<u32>) {
    unsafe {
        let len = GetSystemFirmwareTable(RSMB, 0, None);
        if len == 0 || len > 1 << 20 {
            return (None, None);
        }
        let mut buf = vec![0u8; len as usize];
        let got = GetSystemFirmwareTable(RSMB, 0, Some(&mut buf));
        if got == 0 || got > len {
            return (None, None);
        }
        buf.truncate(got as usize);
        smbios_ram_speeds(&buf)
    }
}

fn reg_string(name: &str) -> Option<String> {
    let key: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\0".encode_utf16().collect();
    let val: Vec<u16> = format!("{name}\0").encode_utf16().collect();
    let mut buf = vec![0u16; 256];
    let mut size = (buf.len() * 2) as u32;
    unsafe {
        let r = RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(key.as_ptr()),
            PCWSTR(val.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut c_void),
            Some(&mut size),
        );
        if r.is_err() {
            return None;
        }
    }
    Some(wide_to_string(&buf))
}

fn os() -> OsInfo {
    let build = reg_string("CurrentBuildNumber").and_then(|b| b.parse::<u32>().ok());
    let display = reg_string("DisplayVersion");
    let family = match build {
        Some(b) if b >= 22000 => "Windows 11",
        Some(b) if b >= 10240 => "Windows 10",
        Some(_) => "Windows (older than 10)",
        None => "Windows",
    };
    let x64 = unsafe {
        let mut si = SYSTEM_INFO::default();
        GetNativeSystemInfo(&mut si);
        Some(si.Anonymous.Anonymous.wProcessorArchitecture == PROCESSOR_ARCHITECTURE_AMD64)
    };
    let name = match display {
        Some(d) if !d.is_empty() => format!("{family} {d}"),
        _ => family.to_string(),
    };
    let wine = crate::platform::wine_version();
    let name = match &wine {
        Some(v) => format!("Linux (Wine {v})"),
        None => name,
    };
    OsInfo { name, build, x64, wine }
}

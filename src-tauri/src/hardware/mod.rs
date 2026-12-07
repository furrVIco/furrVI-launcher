//! Hardware detection. Every field that cannot be read reliably is `None` (shown as Unknown);
//! nothing is guessed from a product name except where the field says so (`*_source`).

pub mod rules;
#[cfg(windows)]
mod win;

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Other,
}

impl GpuVendor {
    pub fn from_pci(id: u32) -> Self {
        match id {
            0x10DE => GpuVendor::Nvidia,
            0x1002 | 0x1022 => GpuVendor::Amd,
            0x8086 => GpuVendor::Intel,
            _ => GpuVendor::Other,
        }
    }
}

/// Resizable BAR as far as D3D12 tells us. D3D12 reports GPU upload heaps only when ReBAR is
/// active *and* the OS/driver support the query, so `false` cannot be read as "off".
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RebarStatus {
    Enabled,
    NotReported,
    Unknown,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub name: String,
    pub vendor: GpuVendor,
    pub vendor_id: u32,
    pub device_id: u32,
    pub dedicated_vram_mb: Option<u64>,
    /// From the adapter name (NVIDIA "RTX" product line).
    pub is_rtx: bool,
    /// 20 / 30 / 40 / 50 from the model number, when it parses.
    pub rtx_generation: Option<u32>,
    pub d3d12: Option<bool>,
    pub highest_shader_model: Option<String>,
    pub shader_model_6_6: Option<bool>,
    pub mesh_shaders: Option<bool>,
    pub resizable_bar: RebarStatus,
    pub driver_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CpuInfo {
    pub name: String,
    pub vendor: String,
    pub logical_cores: Option<u32>,
    pub physical_cores: Option<u32>,
    pub avx2: Option<bool>,
    /// Count of separate L3 caches (one per CCD on Zen).
    pub l3_caches: Option<u32>,
    /// CCDs: AMD only, from L3 topology (falls back to the model list).
    pub ccd_count: Option<u32>,
    pub ccd_source: Option<String>,
    pub dual_ccd_ryzen: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MemoryInfo {
    pub installed_mb: Option<u64>,
    pub visible_mb: Option<u64>,
    pub available_mb: Option<u64>,
    /// The speed the memory runs at, in MT/s (the firmware's SMBIOS memory devices: the slowest populated one's
    /// configured speed). Below `rated_mts` means the BIOS's XMP / DOCP / EXPO profile is off.
    pub speed_mts: Option<u32>,
    /// The fastest speed the modules are rated for, in MT/s (SMBIOS: the highest populated device's speed).
    pub rated_mts: Option<u32>,
}

/// From a raw SMBIOS table (`GetSystemFirmwareTable` 'RSMB': an 8-byte header, then the structures), the memory's
/// configured speed (the slowest populated device) and rated speed (the fastest), in MT/s. Type 17 structures:
/// size at 0x0C (0 = empty slot), speed at 0x15, configured speed at 0x20, 0xFFFF pointing at the 32-bit fields
/// at 0x54 / 0x58.
pub fn smbios_ram_speeds(raw: &[u8]) -> (Option<u32>, Option<u32>) {
    let word = |b: &[u8], at: usize| b.get(at..at + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u32);
    let dword = |b: &[u8], at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let speed = |b: &[u8], at: usize, ext: usize| match word(b, at) {
        Some(0xFFFF) => dword(b, ext).filter(|v| *v > 0),
        Some(v) if v > 0 => Some(v),
        _ => None,
    };
    let (mut configured, mut rated): (Option<u32>, Option<u32>) = (None, None);
    let mut at = 8usize;
    while at + 4 <= raw.len() {
        let (kind, len) = (raw[at], raw[at + 1] as usize);
        if len < 4 || at + len > raw.len() {
            break;
        }
        let s = &raw[at..at + len];
        if kind == 17 && word(s, 0x0C).is_some_and(|size| size != 0) {
            if let Some(v) = speed(s, 0x15, 0x54) {
                rated = Some(rated.map_or(v, |r| r.max(v)));
            }
            if let Some(v) = speed(s, 0x20, 0x58) {
                configured = Some(configured.map_or(v, |c| c.min(v)));
            }
        }
        if kind == 127 {
            break;
        }
        // the strings after the formatted part end with two zero bytes
        let mut end = at + len;
        while end + 1 < raw.len() && !(raw[end] == 0 && raw[end + 1] == 0) {
            end += 1;
        }
        at = end + 2;
    }
    (configured, rated)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OsInfo {
    pub name: String,
    pub build: Option<u32>,
    pub x64: Option<bool>,
    /// The Wine version when the launcher runs on Linux (Wine or Proton).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wine: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HardwareReport {
    pub gpu: Option<GpuInfo>,
    pub gpus: Vec<GpuInfo>,
    pub cpu: CpuInfo,
    pub memory: MemoryInfo,
    pub os: OsInfo,
    pub detected_at: String,
    pub errors: Vec<String>,
}

pub fn parse_rtx(name: &str) -> (bool, Option<u32>) {
    let upper = name.to_uppercase();
    let Some(pos) = upper.find("RTX") else { return (false, None) };
    // Workstation names ("RTX A4000", "RTX 6000 Ada") are RTX but have no consumer generation.
    let rest = upper[pos + 3..].trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let gen = if digits.len() == 4 {
        digits[..2].parse::<u32>().ok().filter(|g| matches!(g, 20 | 30 | 40 | 50))
    } else {
        None
    };
    (true, gen)
}

/// Known two-CCD desktop Ryzen models (5900X/5950X, 7900X/7950X, 9900X/9950X and X3D variants).
pub fn known_dual_ccd_model(name: &str) -> bool {
    let n = name.to_uppercase();
    if !n.contains("RYZEN") {
        return false;
    }
    ["5900X", "5950X", "7900X", "7950X", "9900X", "9950X", "7900", "5900"]
        .iter()
        .any(|m| n.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w.starts_with(m)))
        && !n.contains("HX") // mobile parts differ
}

pub fn detect() -> HardwareReport {
    #[cfg(windows)]
    {
        win::detect()
    }
    #[cfg(not(windows))]
    {
        HardwareReport {
            gpu: None,
            gpus: vec![],
            cpu: CpuInfo {
                name: "Unknown".into(),
                vendor: "Unknown".into(),
                logical_cores: None,
                physical_cores: None,
                avx2: None,
                l3_caches: None,
                ccd_count: None,
                ccd_source: None,
                dual_ccd_ryzen: false,
            },
            memory: MemoryInfo { installed_mb: None, visible_mb: None, available_mb: None, speed_mts: None, rated_mts: None },
            os: OsInfo { name: std::env::consts::OS.into(), build: None, x64: None, wine: None },
            detected_at: chrono::Local::now().to_rfc3339(),
            errors: vec!["Hardware detection is only implemented for Windows.".into()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A type 17 structure (0x5C bytes) with its strings' end.
    fn mem_device(size_mb: u16, speed: u16, configured: u16) -> Vec<u8> {
        let mut s = vec![0u8; 0x5C];
        s[0] = 17;
        s[1] = 0x5C;
        s[0x0C..0x0E].copy_from_slice(&size_mb.to_le_bytes());
        s[0x15..0x17].copy_from_slice(&speed.to_le_bytes());
        s[0x20..0x22].copy_from_slice(&configured.to_le_bytes());
        s.extend_from_slice(b"DIMM\0\0");
        s
    }

    #[test]
    fn smbios_ram_speed() {
        let mut raw = vec![0u8; 8];
        raw.extend(mem_device(16384, 3200, 2133));
        raw.extend(mem_device(0, 0, 0)); // empty slot
        raw.extend(mem_device(16384, 3200, 2133));
        raw.extend([127, 4, 0, 0, 0, 0]);
        assert_eq!(smbios_ram_speeds(&raw), (Some(2133), Some(3200)));
        let mut xmp = vec![0u8; 8];
        xmp.extend(mem_device(16384, 3200, 3200));
        assert_eq!(smbios_ram_speeds(&xmp), (Some(3200), Some(3200)));
        assert_eq!(smbios_ram_speeds(&[0u8; 8]), (None, None));
        assert_eq!(smbios_ram_speeds(&[1, 2, 3]), (None, None));
    }

    #[test]
    fn rtx_parsing() {
        assert_eq!(parse_rtx("NVIDIA GeForce RTX 4090"), (true, Some(40)));
        assert_eq!(parse_rtx("NVIDIA GeForce RTX 5070 Ti"), (true, Some(50)));
        assert_eq!(parse_rtx("NVIDIA GeForce RTX 2060 SUPER"), (true, Some(20)));
        assert_eq!(parse_rtx("NVIDIA RTX A4000"), (true, None));
        assert_eq!(parse_rtx("NVIDIA GeForce GTX 1080 Ti"), (false, None));
        assert_eq!(parse_rtx("AMD Radeon RX 7900 XTX"), (false, None));
    }

    #[test]
    fn dual_ccd_models() {
        assert!(known_dual_ccd_model("AMD Ryzen 9 7950X 16-Core Processor"));
        assert!(known_dual_ccd_model("AMD Ryzen 9 7950X3D 16-Core Processor"));
        assert!(known_dual_ccd_model("AMD Ryzen 9 5900X 12-Core Processor"));
        assert!(!known_dual_ccd_model("AMD Ryzen 7 7800X3D 8-Core Processor"));
        assert!(!known_dual_ccd_model("13th Gen Intel(R) Core(TM) i9-13900K"));
    }

    #[test]
    fn vendor_ids() {
        assert_eq!(GpuVendor::from_pci(0x10DE), GpuVendor::Nvidia);
        assert_eq!(GpuVendor::from_pci(0x1002), GpuVendor::Amd);
        assert_eq!(GpuVendor::from_pci(0x8086), GpuVendor::Intel);
        assert_eq!(GpuVendor::from_pci(0x1414), GpuVendor::Other);
    }

    #[cfg(windows)]
    #[test]
    fn live_detection_returns_real_values() {
        let r = detect();
        assert!(!r.cpu.name.is_empty() && r.cpu.name != "Unknown", "cpu name: {:?}", r.cpu.name);
        assert!(r.cpu.logical_cores.unwrap_or(0) > 0);
        assert!(r.memory.visible_mb.unwrap_or(0) > 0);
        assert!(r.cpu.avx2.is_some());
        eprintln!("{}", serde_json::to_string_pretty(&r).unwrap());
    }
}

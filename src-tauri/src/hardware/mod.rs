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
    /// The shader model was queried with the same Agility SDK version as Windows 10 HIGH.
    pub shader_model_from_agility: bool,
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

impl OsInfo {
    fn high_uses_agility(&self) -> bool {
        cfg!(feature = "win10")
            && self.wine.is_none()
            && self.build.is_some_and(|build| (10240..22000).contains(&build))
    }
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
            memory: MemoryInfo { installed_mb: None, visible_mb: None, available_mb: None },
            os: OsInfo { name: std::env::consts::OS.into(), build: None, x64: None, wine: None },
            detected_at: chrono::Local::now().to_rfc3339(),
            errors: vec!["Hardware detection is only implemented for Windows.".into()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

//! Hardware rules from the brief (§6) and LAUNCHER-SPEC §3/§4: minimum requirements, tier
//! recommendation, capability gates and automatic tuning values.

use super::{HardwareReport, RebarStatus};
use crate::config::{CcdPlacement, HardwareOverrides, RebarWindows, Tier, TuningMode};
use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
    Unknown,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RequirementCheck {
    pub id: String,
    pub label: String,
    pub status: CheckStatus,
    pub detail: String,
}

fn req(id: &str, label: &str, status: CheckStatus, detail: impl Into<String>) -> RequirementCheck {
    RequirementCheck { id: id.into(), label: label.into(), status, detail: detail.into() }
}

fn tri(v: Option<bool>) -> CheckStatus {
    match v {
        Some(true) => CheckStatus::Pass,
        Some(false) => CheckStatus::Fail,
        None => CheckStatus::Unknown,
    }
}

pub fn vram_gb(hw: &HardwareReport) -> Option<f64> {
    hw.gpu.as_ref()?.dedicated_vram_mb.map(|mb| mb as f64 / 1024.0)
}

/// Under Wine / Proton the launcher's own D3D12 probe runs on Wine's D3D12, not on the VKD3D-Proton the game
/// uses, so a "no" or "unknown" there is only a warning.
const LINUX_GPU_NOTE: &str = "Linux: Wine's D3D12 didn't report this. The game needs Proton with VKD3D-Proton (GE-Proton or Proton 9+), which handles it.";

fn linux_soft(linux: bool, status: CheckStatus, detail: String) -> (CheckStatus, String) {
    if linux && matches!(status, CheckStatus::Fail | CheckStatus::Unknown) {
        (CheckStatus::Warn, format!("{detail}. {LINUX_GPU_NOTE}"))
    } else {
        (status, detail)
    }
}

pub fn requirements(hw: &HardwareReport) -> Vec<RequirementCheck> {
    let mut out = Vec::new();
    let linux = hw.os.wine.is_some();
    if linux {
        out.push(req("os", "Windows 10/11 x64 (or Linux via Wine/Proton)", CheckStatus::Pass, hw.os.name.clone()));
    }
    let os_ok = match (hw.os.build, hw.os.x64) {
        (Some(b), Some(true)) if b >= 10240 => CheckStatus::Pass,
        (Some(_), Some(false)) => CheckStatus::Fail,
        (Some(b), _) if b < 10240 => CheckStatus::Fail,
        _ => CheckStatus::Unknown,
    };
    if !linux {
        out.push(req("os", "Windows 10/11 x64", os_ok, hw.os.name.clone()));
    }
    out.push(req(
        "avx2",
        "CPU with AVX2",
        tri(hw.cpu.avx2),
        match hw.cpu.avx2 {
            Some(true) => "AVX2 supported",
            Some(false) => "AVX2 not supported by this CPU",
            None => "Could not be detected",
        },
    ));
    let gpu = hw.gpu.as_ref();
    let (s, d) = linux_soft(linux, tri(gpu.and_then(|g| g.d3d12)), gpu.map(|g| g.name.clone()).unwrap_or_else(|| "No GPU detected".into()));
    out.push(req("d3d12", "Direct3D 12 GPU", s, d));
    let (s, d) = linux_soft(
        linux,
        tri(gpu.and_then(|g| g.shader_model_6_6)),
        gpu.and_then(|g| g.highest_shader_model.clone())
            .map(|s| format!("Highest supported: {s}"))
            .unwrap_or_else(|| "Could not be detected".into()),
    );
    let (s, d) = if gpu.is_some_and(|g| g.shader_model_from_agility) {
        (s, format!("{d} with the HIGH D3D12 Agility SDK. MID needs Windows 11."))
    } else if hw.os.high_uses_agility() {
        let status = if s == CheckStatus::Pass { s } else { CheckStatus::Warn };
        (status, format!("{d} with Windows Direct3D 12. HIGH uses the D3D12 Agility SDK. MID needs Windows 11."))
    } else {
        (s, d)
    };
    out.push(req("sm66", "Shader Model 6.6", s, d));
    let (s, d) = linux_soft(
        linux,
        tri(gpu.and_then(|g| g.mesh_shaders)),
        match gpu.and_then(|g| g.mesh_shaders) {
            Some(true) => "Supported",
            Some(false) => "Not supported",
            None => "Could not be detected",
        }
        .to_string(),
    );
    out.push(req("mesh", "Mesh shaders", s, d));
    let vram = vram_gb(hw);
    out.push(req(
        "vram",
        "8 GB VRAM",
        match vram {
            Some(v) if v >= 7.5 => CheckStatus::Pass,
            Some(_) => CheckStatus::Fail,
            None => CheckStatus::Unknown,
        },
        vram.map(|v| format!("{v:.0} GB dedicated")).unwrap_or_else(|| "Could not be detected".into()),
    ));
    let ram_mb = hw.memory.installed_mb.or(hw.memory.visible_mb);
    out.push(match ram_mb {
        Some(mb) if mb as f64 / 1024.0 >= 31.0 => req("ram", "32 GB RAM", CheckStatus::Pass, format!("{} GB installed", (mb as f64 / 1024.0).round())),
        Some(mb) => req(
            "ram",
            "32 GB RAM",
            CheckStatus::Warn,
            format!("{} GB installed. Below 32 GB the game pages heavily (16 GB systems stutter).", (mb as f64 / 1024.0).round()),
        ),
        None => req("ram", "32 GB RAM", CheckStatus::Unknown, "Could not be detected"),
    });
    out
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    /// HIGH tier and DLSS need an RTX card (detected, or confirmed by the user when unknown).
    pub rtx: bool,
    pub rtx_source: String,
    pub high_allowed: bool,
    pub dlss: bool,
    /// NVIDIA Smooth Motion: RTX 40 and 50 series (Windows only: NVIDIA's driver profiles).
    pub smooth_motion: bool,
    pub meets_minimum: bool,
    /// Running on Linux through Wine / Proton.
    pub linux: bool,
}

pub fn capabilities(hw: &HardwareReport, ov: &HardwareOverrides) -> Capabilities {
    let gpu = hw.gpu.as_ref();
    let (rtx, rtx_source) = match gpu {
        Some(g) if g.is_rtx => (true, "detected".to_string()),
        // A definite non-RTX card cannot be overridden into HIGH.
        Some(g) if g.vendor != super::GpuVendor::Nvidia || g.name.to_uppercase().contains("GTX") => {
            (false, "detected".to_string())
        }
        Some(_) | None => match ov.assume_rtx {
            Some(true) => (true, "confirmed manually (detection unknown)".to_string()),
            _ => (false, "unknown".to_string()),
        },
    };
    let gen = gpu.and_then(|g| g.rtx_generation);
    let linux = hw.os.wine.is_some();
    let smooth_motion = rtx && matches!(gen, Some(40) | Some(50)) && !linux;
    let meets_minimum = !requirements(hw).iter().any(|c| c.status == CheckStatus::Fail);
    Capabilities { rtx, rtx_source, high_allowed: rtx, dlss: rtx, smooth_motion, meets_minimum, linux }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    pub tier: Tier,
    pub reasons: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn recommend(hw: &HardwareReport, ov: &HardwareOverrides) -> Recommendation {
    let caps = capabilities(hw, ov);
    let mut reasons = Vec::new();
    let mut warnings = Vec::new();
    let gpu_name = hw.gpu.as_ref().map(|g| g.name.clone()).unwrap_or_else(|| "your GPU".into());
    let tier = if caps.high_allowed {
        reasons.push(format!("{gpu_name} is an RTX card: HIGH gets DLSS and NVIDIA scene lighting (correct nights, reflections)."));
        if caps.smooth_motion {
            reasons.push("RTX 40/50 series: NVIDIA Smooth Motion is available.".into());
        }
        Tier::High
    } else {
        if caps.rtx_source == "unknown" {
            reasons.push("The GPU could not be confirmed as RTX, so HIGH stays locked. Confirm it in Hardware if it is.".into());
        } else {
            reasons.push(format!("{gpu_name} is not an RTX card. HIGH needs RTX for DLSS; MID runs on any D3D12 GPU with mesh shaders."));
        }
        Tier::Mid
    };
    if hw.cpu.dual_ccd_ryzen {
        reasons.push("Two-CCD Ryzen detected: MID's CCD placement applies.".into());
    }
    for c in requirements(hw) {
        match c.status {
            CheckStatus::Fail => warnings.push(format!("{} not met: {}", c.label, c.detail)),
            CheckStatus::Warn => warnings.push(c.detail.clone()),
            CheckStatus::Unknown => warnings.push(format!("{}: could not be detected.", c.label)),
            CheckStatus::Pass => {}
        }
    }
    Recommendation { tier, reasons, warnings }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AutoTuning {
    pub texture_room_percent_mid: u32,
    pub texture_room_percent_high: u32,
    pub texture_reason: String,
    pub ccd: CcdPlacement,
    pub ccd_reason: String,
    pub lane_core: bool,
    pub lane_core_reason: String,
    /// `mb = 0` means off.
    pub rebar_windows: RebarWindows,
    pub rebar_reason: String,
    pub card_steps_mb: u32,
    pub card_steps_reason: String,
}

pub fn texture_room(vram_gb: Option<f64>, tier: Tier) -> (u32, String) {
    match vram_gb {
        Some(v) if v >= 23.0 => (if tier == Tier::High { 94 } else { 88 }, format!("{v:.0} GB VRAM: MID 88 / HIGH 94")),
        Some(v) if v >= 15.5 => (80, format!("{v:.0} GB VRAM: 80")),
        Some(v) if v >= 11.5 => (70, format!("{v:.0} GB VRAM: 70")),
        Some(v) => (60, format!("{v:.0} GB VRAM: 60")),
        // Unknown VRAM: keep the tier launcher's own value rather than guessing lower.
        None => (if tier == Tier::High { 94 } else { 88 }, "VRAM unknown: the launcher's own value".into()),
    }
}

pub fn auto_tuning(hw: &HardwareReport) -> AutoTuning {
    let vram = vram_gb(hw);
    let (tmid, treason) = texture_room(vram, Tier::Mid);
    let (thigh, _) = texture_room(vram, Tier::High);

    let (ccd, ccd_reason) = if hw.cpu.dual_ccd_ryzen {
        (CcdPlacement::Far, format!("{} has {} CCDs: far placement", hw.cpu.name, hw.cpu.ccd_count.unwrap_or(2)))
    } else if hw.cpu.ccd_count.is_none() && hw.cpu.vendor == "AuthenticAMD" {
        (CcdPlacement::Off, "CCD count unknown: off".into())
    } else {
        (CcdPlacement::Off, "Single-CCD or non-Ryzen CPU: off".into())
    };

    let (lane_core, lane_core_reason) = match hw.cpu.physical_cores {
        Some(c) if c >= 8 => (true, format!("{c} cores: on")),
        Some(c) => (false, format!("{c} cores: off (needs 8+)")),
        None => (false, "Core count unknown: off".into()),
    };

    let rebar_on = hw.gpu.as_ref().map(|g| g.resizable_bar) == Some(RebarStatus::Enabled);
    let (rebar_windows, rebar_reason) = match (rebar_on, vram) {
        (true, Some(v)) if v >= 15.5 => (RebarWindows { mb: 1024, pct: 95 }, "Resizable BAR on and 16 GB+ VRAM: 1024 MB / 95%".to_string()),
        (true, _) => (RebarWindows { mb: 0, pct: 0 }, "Resizable BAR on but under 16 GB VRAM: off".into()),
        (false, _) => (RebarWindows { mb: 0, pct: 0 }, "Resizable BAR not reported as active: off".into()),
    };

    let (card_steps_mb, card_steps_reason) = match vram {
        Some(v) if v < 10.0 => (8, format!("{v:.0} GB card: 8 MB")),
        Some(_) => (16, "16 MB (the heavy-scene stall fix)".to_string()),
        None => (16, "VRAM unknown: 16 MB".to_string()),
    };

    AutoTuning {
        texture_room_percent_mid: tmid,
        texture_room_percent_high: thigh,
        texture_reason: treason,
        ccd,
        ccd_reason,
        lane_core,
        lane_core_reason,
        rebar_windows,
        rebar_reason,
        card_steps_mb,
        card_steps_reason,
    }
}

/// The values the user wants: automatic unless Manual mode holds an override.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EffectiveTuning {
    pub texture_room_percent: u32,
    pub ccd: CcdPlacement,
    pub lane_core: bool,
    pub rebar_windows: RebarWindows,
    pub card_steps_mb: u32,
}

pub fn effective_tuning(auto: &AutoTuning, ov: &HardwareOverrides, tier: Tier) -> EffectiveTuning {
    let manual = ov.mode == TuningMode::Manual;
    let pick = |o: Option<u32>, a: u32| if manual { o.unwrap_or(a) } else { a };
    EffectiveTuning {
        texture_room_percent: match tier {
            Tier::Mid => pick(ov.texture_room_percent_mid, auto.texture_room_percent_mid),
            Tier::High => pick(ov.texture_room_percent_high, auto.texture_room_percent_high),
        },
        ccd: if manual { ov.ccd.unwrap_or(auto.ccd) } else { auto.ccd },
        lane_core: if manual { ov.lane_core.unwrap_or(auto.lane_core) } else { auto.lane_core },
        rebar_windows: if manual { ov.rebar_windows.unwrap_or(auto.rebar_windows) } else { auto.rebar_windows },
        card_steps_mb: pick(ov.card_steps_mb, auto.card_steps_mb),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::hardware::*;

    #[cfg(feature = "win10")]
    #[test]
    fn windows_10_shader_check_prefers_the_agility_result() {
        let mut hw = dev_pc();
        hw.os.build = Some(19045);
        let gpu = hw.gpu.as_mut().unwrap();
        gpu.highest_shader_model = Some("6.5".into());
        gpu.shader_model_6_6 = Some(false);

        let check = |hw: &HardwareReport| requirements(hw).into_iter().find(|c| c.id == "sm66").unwrap();
        let fallback = check(&hw);
        assert_eq!(fallback.status, CheckStatus::Warn);
        assert!(fallback.detail.starts_with("Highest supported: 6.5 with Windows Direct3D 12"));

        let gpu = hw.gpu.as_mut().unwrap();
        gpu.highest_shader_model = Some("6.9".into());
        gpu.shader_model_6_6 = Some(true);
        gpu.shader_model_from_agility = true;
        let agility = check(&hw);
        assert_eq!(agility.status, CheckStatus::Pass);
        assert!(agility.detail.starts_with("Highest supported: 6.9 with the HIGH D3D12 Agility SDK"));
    }

    /// The Linux player's screen (RTX 3070 Ti under Wine): Wine's D3D12 said no, which must not read as
    /// "not met" or block anything, and Smooth Motion (Windows driver profiles) is not offered.
    #[test]
    fn wine_gpu_probe_warns_instead_of_failing() {
        let mut h = hw("NVIDIA GeForce RTX 3070 Ti", 0x10DE, 8, RebarStatus::Unknown, "AMD Ryzen 7 7800X3D 8-Core Processor", 8, 96);
        let g = h.gpu.as_mut().unwrap();
        g.d3d12 = Some(false);
        g.shader_model_6_6 = None;
        g.highest_shader_model = None;
        g.mesh_shaders = Some(false);
        h.os.wine = Some("9.0".into());
        h.os.name = "Linux (Wine 9.0)".into();
        let r = requirements(&h);
        for id in ["d3d12", "sm66", "mesh"] {
            let c = r.iter().find(|c| c.id == id).unwrap();
            assert_eq!(c.status, CheckStatus::Warn, "{id}: {}", c.detail);
            assert!(c.detail.contains("VKD3D-Proton"));
        }
        assert_eq!(r.iter().find(|c| c.id == "os").unwrap().status, CheckStatus::Pass);
        let caps = capabilities(&h, &HardwareOverrides::default());
        assert!(caps.meets_minimum && caps.linux && caps.high_allowed && !caps.smooth_motion);
        // the same answers on Windows are real failures
        h.os.wine = None;
        assert_eq!(requirements(&h).iter().find(|c| c.id == "d3d12").unwrap().status, CheckStatus::Fail);
    }

    pub fn hw(gpu_name: &str, vendor: u32, vram_gb: u64, rebar: RebarStatus, cpu: &str, cores: u32, l3: u32) -> HardwareReport {
        let (is_rtx, rtx_generation) = if vendor == 0x10DE { parse_rtx(gpu_name) } else { (false, None) };
        let amd = cpu.contains("AMD");
        HardwareReport {
            gpu: Some(GpuInfo {
                name: gpu_name.into(),
                vendor: GpuVendor::from_pci(vendor),
                vendor_id: vendor,
                device_id: 0,
                dedicated_vram_mb: Some(vram_gb * 1024 - 100),
                is_rtx,
                rtx_generation,
                d3d12: Some(true),
                highest_shader_model: Some("6.8".into()),
                shader_model_6_6: Some(true),
                shader_model_from_agility: false,
                mesh_shaders: Some(true),
                resizable_bar: rebar,
                driver_version: None,
            }),
            gpus: vec![],
            cpu: CpuInfo {
                name: cpu.into(),
                vendor: if amd { "AuthenticAMD".into() } else { "GenuineIntel".into() },
                logical_cores: Some(cores * 2),
                physical_cores: Some(cores),
                avx2: Some(true),
                l3_caches: Some(l3),
                ccd_count: if amd { Some(l3) } else { None },
                ccd_source: None,
                dual_ccd_ryzen: amd && l3 >= 2,
            },
            memory: MemoryInfo { installed_mb: Some(64 * 1024), visible_mb: Some(63 * 1024), available_mb: Some(40 * 1024) },
            os: OsInfo { name: "Windows 11".into(), build: Some(26200), x64: Some(true), wine: None },
            detected_at: String::new(),
            errors: vec![],
        }
    }

    pub fn dev_pc() -> HardwareReport {
        hw("NVIDIA GeForce RTX 4090", 0x10DE, 24, RebarStatus::Enabled, "AMD Ryzen 9 7950X 16-Core Processor", 16, 2)
    }

    #[test]
    fn texture_brackets() {
        assert_eq!(texture_room(Some(23.99), Tier::Mid).0, 88);
        assert_eq!(texture_room(Some(23.99), Tier::High).0, 94);
        assert_eq!(texture_room(Some(16.0), Tier::Mid).0, 80);
        assert_eq!(texture_room(Some(15.9), Tier::High).0, 80);
        assert_eq!(texture_room(Some(12.0), Tier::Mid).0, 70);
        assert_eq!(texture_room(Some(10.0), Tier::Mid).0, 60);
        assert_eq!(texture_room(Some(8.0), Tier::Mid).0, 60);
        assert_eq!(texture_room(None, Tier::Mid).0, 88);
    }

    #[test]
    fn dev_pc_auto_values_match_launcher() {
        let a = auto_tuning(&dev_pc());
        assert_eq!(a.texture_room_percent_mid, 88);
        assert_eq!(a.texture_room_percent_high, 94);
        assert_eq!(a.ccd, CcdPlacement::Far);
        assert!(a.lane_core);
        assert_eq!(a.rebar_windows, RebarWindows { mb: 1024, pct: 95 });
        assert_eq!(a.card_steps_mb, 16);
    }

    #[test]
    fn small_cpu_and_card_rules() {
        let h = hw("AMD Radeon RX 7600", 0x1002, 8, RebarStatus::Enabled, "AMD Ryzen 5 7600 6-Core Processor", 6, 1);
        let a = auto_tuning(&h);
        assert_eq!(a.ccd, CcdPlacement::Off);
        assert!(!a.lane_core);
        assert_eq!(a.rebar_windows.mb, 0, "ReBAR needs 16 GB+");
        assert_eq!(a.card_steps_mb, 8);
        assert_eq!(a.texture_room_percent_mid, 60);
        let h = hw("AMD Radeon RX 7800 XT", 0x1002, 16, RebarStatus::NotReported, "13th Gen Intel(R) Core(TM) i7-13700K", 8, 1);
        let a = auto_tuning(&h);
        assert_eq!(a.rebar_windows.mb, 0, "ReBAR not reported");
        assert!(a.lane_core);
        assert_eq!(a.ccd, CcdPlacement::Off);
    }

    #[test]
    fn recommendations() {
        let ov = HardwareOverrides::default();
        assert_eq!(recommend(&dev_pc(), &ov).tier, Tier::High);
        let caps = capabilities(&dev_pc(), &ov);
        assert!(caps.high_allowed && caps.dlss && caps.smooth_motion && caps.meets_minimum);

        let rtx30 = hw("NVIDIA GeForce RTX 3080", 0x10DE, 10, RebarStatus::Enabled, "AMD Ryzen 7 5800X", 8, 1);
        let c = capabilities(&rtx30, &ov);
        assert!(c.high_allowed && c.dlss && !c.smooth_motion);

        let amd = hw("AMD Radeon RX 7900 XTX", 0x1002, 24, RebarStatus::Enabled, "AMD Ryzen 9 7950X", 16, 2);
        assert_eq!(recommend(&amd, &ov).tier, Tier::Mid);
        let c = capabilities(&amd, &HardwareOverrides { assume_rtx: Some(true), ..Default::default() });
        assert!(!c.high_allowed, "a detected non-RTX card cannot be overridden into HIGH");

        let gtx = hw("NVIDIA GeForce GTX 1080 Ti", 0x10DE, 11, RebarStatus::Unknown, "Intel", 8, 1);
        assert!(!capabilities(&gtx, &HardwareOverrides { assume_rtx: Some(true), ..Default::default() }).high_allowed);
    }

    #[test]
    fn unknown_gpu_needs_manual_confirmation() {
        let mut h = dev_pc();
        h.gpu = None;
        let ov = HardwareOverrides::default();
        assert!(!capabilities(&h, &ov).high_allowed);
        assert_eq!(recommend(&h, &ov).tier, Tier::Mid);
        let ov = HardwareOverrides { assume_rtx: Some(true), ..Default::default() };
        assert!(capabilities(&h, &ov).high_allowed);
    }

    #[test]
    fn requirements_flag_low_ram_and_missing_features() {
        let mut h = dev_pc();
        h.memory.installed_mb = Some(16 * 1024);
        let r = requirements(&h);
        assert_eq!(r.iter().find(|c| c.id == "ram").unwrap().status, CheckStatus::Warn);
        h.gpu.as_mut().unwrap().mesh_shaders = Some(false);
        h.cpu.avx2 = None;
        let r = requirements(&h);
        assert_eq!(r.iter().find(|c| c.id == "mesh").unwrap().status, CheckStatus::Fail);
        assert_eq!(r.iter().find(|c| c.id == "avx2").unwrap().status, CheckStatus::Unknown);
        assert!(!capabilities(&h, &HardwareOverrides::default()).meets_minimum);
    }

    #[test]
    fn manual_overrides_only_apply_in_manual_mode() {
        let a = auto_tuning(&dev_pc());
        let mut ov = HardwareOverrides { texture_room_percent_mid: Some(70), lane_core: Some(false), ..Default::default() };
        let e = effective_tuning(&a, &ov, Tier::Mid);
        assert_eq!(e.texture_room_percent, 88);
        assert!(e.lane_core);
        ov.mode = TuningMode::Manual;
        let e = effective_tuning(&a, &ov, Tier::Mid);
        assert_eq!(e.texture_room_percent, 70);
        assert!(!e.lane_core);
        assert_eq!(e.card_steps_mb, 16);
        assert_eq!(effective_tuning(&a, &ov, Tier::High).texture_room_percent, 94);
    }
}

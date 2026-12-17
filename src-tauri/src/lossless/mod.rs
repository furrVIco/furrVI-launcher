//! Lossless Scaling: start it with the game and give it a FurrVI profile per game exe.
//!
//! Lossless Scaling keeps its settings in `%LOCALAPPDATA%\Lossless Scaling\Settings.xml`
//! (`GameProfiles/Profile`, serialized from `UI.Profile`). A profile's `Path` holds the game's exe
//! or process name; with `AutoScale` on, Lossless Scaling starts scaling that window by itself
//! after `AutoScaleDelay` seconds. A running Lossless Scaling writes its in-memory settings back,
//! so FurrVI only edits the file while it is closed.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const PROCESS: &str = "LosslessScaling";
/// The FurrVI profiles: one per game exe, so each build gets the same options.
pub const GAME_EXES: [&str; 4] = ["furrvi-mid.exe", "furrvi-high.exe", "furrvi-custom.exe", "vodka.exe"];
const TITLE_PREFIX: &str = "FurrVI ";
const REQUIRED: [&str; 3] = ["LosslessScaling.exe", "LosslessScaling.dll", "Lossless.dll"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct LosslessPrefs {
    pub exe: Option<String>,
    pub start_with_game: bool,
    pub auto_scale: bool,
    pub auto_scale_delay: u32,
    /// Off, LS1, FSR, NIS, SGSR, BicubicCAS, Anime4K, XBR, SharpBilinear, Integer, Nearest.
    pub scaling_type: String,
    /// Off, LSFG3, LSFG2, LSFG1.
    pub frame_generation: String,
    /// LSFG 3: FIXED or ADAPTIVE.
    pub lsfg_mode: String,
    pub lsfg_multiplier: f32,
    pub lsfg_target: f32,
    /// 25..=100.
    pub flow_scale: u32,
    /// BALANCED or PERFORMANCE.
    pub lsfg_size: String,
    /// 0..=10.
    pub sharpness: u32,
    pub draw_fps: bool,
}

impl Default for LosslessPrefs {
    fn default() -> Self {
        Self {
            exe: None,
            start_with_game: false,
            auto_scale: true,
            auto_scale_delay: 10,
            scaling_type: "Off".into(),
            frame_generation: "LSFG3".into(),
            lsfg_mode: "FIXED".into(),
            lsfg_multiplier: 2.0,
            lsfg_target: 120.0,
            flow_scale: 75,
            lsfg_size: "BALANCED".into(),
            sharpness: 5,
            draw_fps: true,
        }
    }
}

const SCALING: [&str; 11] = ["Off", "LS1", "FSR", "NIS", "SGSR", "BicubicCAS", "Anime4K", "XBR", "SharpBilinear", "Integer", "Nearest"];
const FRAMEGEN: [&str; 4] = ["Off", "LSFG3", "LSFG2", "LSFG1"];

impl LosslessPrefs {
    /// Keeps every value inside what Lossless Scaling accepts.
    pub fn sanitize(&mut self) {
        let pick = |v: &mut String, ok: &[&str], d: &str| {
            if !ok.contains(&v.as_str()) {
                *v = d.into();
            }
        };
        pick(&mut self.scaling_type, &SCALING, "Off");
        pick(&mut self.frame_generation, &FRAMEGEN, "LSFG3");
        pick(&mut self.lsfg_mode, &["FIXED", "ADAPTIVE"], "FIXED");
        pick(&mut self.lsfg_size, &["BALANCED", "PERFORMANCE"], "BALANCED");
        self.lsfg_multiplier = if self.lsfg_multiplier.is_finite() { self.lsfg_multiplier.clamp(2.0, 20.0).round() } else { 2.0 };
        self.lsfg_target = if self.lsfg_target.is_finite() { self.lsfg_target.clamp(30.0, 480.0).round() } else { 120.0 };
        self.flow_scale = self.flow_scale.clamp(25, 100);
        self.sharpness = self.sharpness.min(10);
        self.auto_scale_delay = self.auto_scale_delay.min(120);
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LosslessStatus {
    pub exe: Option<String>,
    pub valid: bool,
    pub message: String,
    pub running: bool,
    pub settings: String,
    pub profiles_written: bool,
}

pub fn settings_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    base.join("Lossless Scaling").join("Settings.xml")
}

/// `LosslessScaling.exe` with its own DLLs beside it (the app folder, Steam or standalone).
pub fn validate(exe: &Path) -> Result<(), String> {
    let name_ok = exe.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("LosslessScaling.exe"));
    if !name_ok {
        return Err("Pick LosslessScaling.exe.".into());
    }
    let dir = exe.parent().ok_or("Pick LosslessScaling.exe.")?;
    let missing: Vec<&str> = REQUIRED.iter().copied().filter(|f| !dir.join(f).is_file()).collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("{} is missing {} next to LosslessScaling.exe.", dir.display(), missing.join(", ")))
    }
}

pub fn is_running() -> bool {
    crate::processes::process_names().iter().any(|n| n.trim_end_matches(".exe").eq_ignore_ascii_case(PROCESS))
}

pub fn status(p: &LosslessPrefs) -> LosslessStatus {
    let (valid, message) = match &p.exe {
        None => (false, "Not located yet.".to_string()),
        Some(e) => match validate(Path::new(e)) {
            Ok(()) => (true, "Ready.".to_string()),
            Err(m) => (false, m),
        },
    };
    let settings = settings_path();
    let profiles_written = std::fs::read_to_string(&settings).map(|s| s.contains(&format!("<Title>{TITLE_PREFIX}"))).unwrap_or(false);
    LosslessStatus { exe: p.exe.clone(), valid, message, running: is_running(), settings: settings.display().to_string(), profiles_written }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn set_tag(block: &str, tag: &str, value: &str) -> String {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    match (block.find(&open), block.find(&close)) {
        (Some(a), Some(b)) if b > a => format!("{}{}{}", &block[..a + open.len()], xml_escape(value), &block[b..]),
        _ => block.to_string(),
    }
}

/// The `<Profile>` blocks inside `GameProfiles`, with their byte ranges.
fn profiles(xml: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(a) = xml[from..].find("<Profile>").map(|i| i + from) {
        let Some(b) = xml[a..].find("</Profile>").map(|i| i + a + "</Profile>".len()) else { break };
        out.push((a, b));
        from = b;
    }
    out
}

/// Settings text with the FurrVI profiles (re)written from `p`; other profiles are untouched.
pub fn with_profiles(xml: &str, p: &LosslessPrefs) -> Result<String, String> {
    let blocks = profiles(xml);
    let template = blocks
        .iter()
        .map(|&(a, b)| &xml[a..b])
        .find(|b| b.contains("<Title>Default</Title>"))
        .or_else(|| blocks.first().map(|&(a, b)| &xml[a..b]))
        .ok_or("Lossless Scaling's settings have no profile to copy. Open Lossless Scaling once, then try again.")?
        .to_string();
    // Drop earlier FurrVI profiles (with their leading indentation and line break).
    let mut kept = String::with_capacity(xml.len());
    let mut last = 0;
    for &(a, b) in &blocks {
        if xml[a..b].contains(&format!("<Title>{TITLE_PREFIX}")) {
            let start = xml[..a].rfind('\n').map(|i| i + 1).unwrap_or(a);
            let end = xml[b..].find('\n').map(|i| b + i + 1).unwrap_or(b);
            kept.push_str(&xml[last..start]);
            last = end;
        }
    }
    kept.push_str(&xml[last..]);

    let indent = "    ";
    let nl = if xml.contains("\r\n") { "\r\n" } else { "\n" };
    let mut add = String::new();
    for exe in GAME_EXES {
        let mut b = template.clone();
        let title = format!("{TITLE_PREFIX}{}", exe.trim_end_matches(".exe").trim_start_matches("furrvi-").to_uppercase());
        b = set_tag(&b, "Title", &title);
        b = if b.contains("<Path>") {
            set_tag(&b, "Path", exe)
        } else {
            b.replacen(&format!("<Title>{}</Title>", xml_escape(&title)), &format!("<Title>{}</Title>{nl}      <Path>{exe}</Path>", xml_escape(&title)), 1)
        };
        for (tag, v) in [
            ("AutoScale", p.auto_scale.to_string()),
            ("AutoScaleDelay", p.auto_scale_delay.to_string()),
            ("ScalingType", p.scaling_type.clone()),
            ("FrameGeneration", p.frame_generation.clone()),
            ("LSFG3Mode1", p.lsfg_mode.clone()),
            ("LSFG3Multiplier", format!("{}", p.lsfg_multiplier)),
            ("LSFG3Target", format!("{}", p.lsfg_target)),
            ("LSFGFlowScale", p.flow_scale.to_string()),
            ("LSFGSize", p.lsfg_size.clone()),
            ("Sharpness", p.sharpness.to_string()),
            ("DrawFps", p.draw_fps.to_string()),
        ] {
            b = set_tag(&b, tag, &v);
        }
        add.push_str(indent);
        add.push_str(&b);
        add.push_str(nl);
    }
    let at = kept.find("  </GameProfiles>").ok_or("Lossless Scaling's settings have no GameProfiles list.")?;
    Ok(format!("{}{}{}", &kept[..at], add, &kept[at..]))
}

/// Writes the FurrVI profiles (Lossless Scaling must be closed). The first write keeps a backup.
pub fn write_profiles(p: &LosslessPrefs) -> Result<(), String> {
    if is_running() {
        return Err("Lossless Scaling is open: close it first, it overwrites its settings file.".into());
    }
    let path = settings_path();
    let xml = std::fs::read_to_string(&path)
        .map_err(|_| format!("{} was not found. Open Lossless Scaling once so it creates its settings.", path.display()))?;
    let backup = path.with_extension("xml.furrvi-backup");
    if !backup.exists() {
        std::fs::copy(&path, &backup).map_err(|e| format!("Could not back up {}: {e}", path.display()))?;
    }
    let xml = xml.trim_start_matches('\u{feff}');
    std::fs::write(&path, with_profiles(xml, p)?).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

/// With the game starting: write the profiles and start Lossless Scaling, unless it already runs
/// (then its current profiles are used as they are). Never fails the game launch.
pub fn start_with_game(p: &LosslessPrefs) -> Option<String> {
    let exe = p.exe.as_deref().filter(|_| p.start_with_game)?;
    if validate(Path::new(exe)).is_err() {
        return Some("Lossless Scaling not started: the located LosslessScaling.exe is gone or incomplete.".into());
    }
    if is_running() {
        return Some("Lossless Scaling is already open; it keeps the profiles it has.".into());
    }
    let note = write_profiles(p).err();
    let started = std::process::Command::new(exe).current_dir(Path::new(exe).parent().unwrap()).spawn();
    Some(match (started, note) {
        (Ok(_), None) => "Lossless Scaling started with the FurrVI profiles.".into(),
        (Ok(_), Some(n)) => format!("Lossless Scaling started; profiles not updated: {n}"),
        (Err(e), _) => format!("Lossless Scaling could not start: {e}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTINGS: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<Settings>\r\n  <Hotkey>S</Hotkey>\r\n  <GameProfiles>\r\n    <Profile>\r\n      <Title>Default</Title>\r\n      <AutoScale>false</AutoScale>\r\n      <AutoScaleDelay>0</AutoScaleDelay>\r\n      <ScalingType>XBR</ScalingType>\r\n      <LSFG3Mode1>ADAPTIVE</LSFG3Mode1>\r\n      <LSFG3Multiplier>4</LSFG3Multiplier>\r\n      <LSFG3Target>120</LSFG3Target>\r\n      <LSFGFlowScale>100</LSFGFlowScale>\r\n      <LSFGSize>BALANCED</LSFGSize>\r\n      <Sharpness>10</Sharpness>\r\n      <FrameGeneration>LSFG2</FrameGeneration>\r\n      <DrawFps>true</DrawFps>\r\n    </Profile>\r\n    <Profile>\r\n      <Title>Elden Ring</Title>\r\n      <Path>eldenring.exe</Path>\r\n      <AutoScale>true</AutoScale>\r\n    </Profile>\r\n  </GameProfiles>\r\n</Settings>";

    #[test]
    fn writes_one_profile_per_game_exe_and_keeps_the_rest() {
        let mut p = LosslessPrefs::default();
        p.frame_generation = "LSFG3".into();
        p.lsfg_multiplier = 3.0;
        p.scaling_type = "FSR".into();
        let out = with_profiles(SETTINGS, &p).unwrap();
        for exe in GAME_EXES {
            assert!(out.contains(&format!("<Path>{exe}</Path>")), "{exe}");
        }
        assert!(out.contains("<Title>FurrVI HIGH</Title>") && out.contains("<Title>FurrVI MID</Title>") && out.contains("<Title>FurrVI CUSTOM</Title>") && out.contains("<Title>FurrVI VODKA</Title>"));
        assert!(out.contains("<Title>Default</Title>\r\n      <AutoScale>false</AutoScale>"), "Default profile untouched");
        assert!(out.contains("<Title>Elden Ring</Title>"), "other profiles kept");
        let furrvi = &out[out.find("FurrVI HIGH").unwrap()..];
        let furrvi = &furrvi[..furrvi.find("</Profile>").unwrap()];
        for want in ["<AutoScale>true</AutoScale>", "<AutoScaleDelay>10</AutoScaleDelay>", "<ScalingType>FSR</ScalingType>", "<FrameGeneration>LSFG3</FrameGeneration>", "<LSFG3Multiplier>3</LSFG3Multiplier>", "<LSFG3Mode1>FIXED</LSFG3Mode1>"] {
            assert!(furrvi.contains(want), "{want}");
        }
        // Rewriting replaces the FurrVI profiles instead of adding more.
        let again = with_profiles(&out, &p).unwrap();
        assert_eq!(again.matches("<Title>FurrVI HIGH</Title>").count(), 1);
        assert_eq!(again, out);
        assert!(!again.contains("\r\r") && again.ends_with("</Settings>"));
    }

    #[test]
    fn sanitize_and_validate() {
        let mut p = LosslessPrefs { scaling_type: "Bogus".into(), lsfg_multiplier: 99.0, flow_scale: 5, ..Default::default() };
        p.sanitize();
        assert_eq!((p.scaling_type.as_str(), p.lsfg_multiplier, p.flow_scale), ("Off", 20.0, 25));
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("LosslessScaling.exe");
        std::fs::write(&exe, b"x").unwrap();
        assert!(validate(&exe).unwrap_err().contains("Lossless.dll"));
        for f in REQUIRED {
            std::fs::write(t.path().join(f), b"x").unwrap();
        }
        assert!(validate(&exe).is_ok());
        assert!(validate(&t.path().join("other.exe")).is_err());
    }

    /// The real settings file of this PC parses and gets the profiles (not written).
    #[test]
    fn live_settings_file() {
        let Ok(xml) = std::fs::read_to_string(settings_path()) else { return };
        let out = with_profiles(xml.trim_start_matches('\u{feff}'), &LosslessPrefs::default()).unwrap();
        assert_eq!(out.matches("<Title>FurrVI ").count(), GAME_EXES.len());
        let real = Path::new(r"C:\Users\dev\Downloads\GTA\scaling\extracted\Lossless.Scaling.v3.2.1\game\LosslessScaling.exe");
        if real.is_file() {
            assert!(validate(real).is_ok());
        }
    }
}

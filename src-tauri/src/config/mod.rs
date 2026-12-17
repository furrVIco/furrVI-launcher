//! Versioned, migration-friendly configuration stored in the Windows app-data folder.
//!
//! User choices live here. Automatically detected values (hardware, auto tuning) are never
//! stored as settings: they are recomputed from detection so a hardware change is picked up,
//! and `HardwareOverrides` only holds what the user changed on purpose.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const CONFIG_VERSION: u32 = 1;
pub const CONFIG_FILE: &str = "config.json";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    #[default]
    Mid,
    High,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Resolution {
    #[serde(rename = "720p")]
    R720,
    #[default]
    #[serde(rename = "1080p")]
    R1080,
    #[serde(rename = "1440p")]
    R1440,
    /// Any size the player typed: kept in `GraphicsSettings::custom_resolution` ("WIDTHxHEIGHT").
    #[serde(rename = "custom")]
    Custom,
}

impl Resolution {
    /// The fixed size of a preset, or None for Custom (see `GraphicsSettings::display_mode`).
    pub fn preset(self) -> Option<&'static str> {
        match self {
            Resolution::R720 => Some("1280x720"),
            Resolution::R1080 => Some("1920x1080"),
            Resolution::R1440 => Some("2560x1440"),
            Resolution::Custom => None,
        }
    }
}

/// The game's window (2026-12-01): `VICTORY_WINDOW_MODE` for HIGH, `-WindowMode` for custom builds (the frozen
/// MID executable has only its window). Borderless: a frameless window over the whole screen; Fullscreen: that,
/// with the screen switched to the game's resolution while the game is in front.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum WindowMode {
    #[default]
    Windowed,
    Borderless,
    Fullscreen,
}

impl WindowMode {
    pub fn cli(self) -> &'static str {
        match self {
            WindowMode::Windowed => "windowed",
            WindowMode::Borderless => "borderless",
            WindowMode::Fullscreen => "fullscreen",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            WindowMode::Windowed => "Windowed",
            WindowMode::Borderless => "Borderless",
            WindowMode::Fullscreen => "Fullscreen",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ConsoleProfile {
    #[default]
    SeriesS,
    SeriesX,
}

impl ConsoleProfile {
    pub fn cli(self) -> &'static str {
        match self {
            ConsoleProfile::SeriesS => "series-s",
            ConsoleProfile::SeriesX => "series-x",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Upscaler {
    FsrOff,
    #[default]
    FsrQuality,
    FsrBalanced,
    FsrPerformance,
    DlssQuality,
    DlssBalanced,
    DlssPerformance,
    /// HIGH with DLSS switched off (the host's `--dlss off`: the title's own picture, no DLSS).
    DlssOff,
}

impl Upscaler {
    pub fn is_dlss(self) -> bool {
        matches!(self, Upscaler::DlssQuality | Upscaler::DlssBalanced | Upscaler::DlssPerformance | Upscaler::DlssOff)
    }
    pub fn label(self) -> &'static str {
        match self {
            Upscaler::FsrOff => "FSR off",
            Upscaler::FsrQuality => "FSR Quality",
            Upscaler::FsrBalanced => "FSR Balanced",
            Upscaler::FsrPerformance => "FSR Performance",
            Upscaler::DlssQuality => "DLSS Quality",
            Upscaler::DlssBalanced => "DLSS Balanced",
            Upscaler::DlssPerformance => "DLSS Performance",
            Upscaler::DlssOff => "DLSS off",
        }
    }
    /// The quality word the HIGH host takes (`--dlss quality`, `VICTORY_MENU_DLSS`).
    pub fn dlss_mode(self) -> Option<&'static str> {
        match self {
            Upscaler::DlssQuality => Some("quality"),
            Upscaler::DlssBalanced => Some("balanced"),
            Upscaler::DlssPerformance => Some("performance"),
            Upscaler::DlssOff => Some("off"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum AmbientMode {
    #[default]
    Constant,
    Estimate,
    Off,
}

impl AmbientMode {
    pub fn flag(self) -> &'static str {
        match self {
            AmbientMode::Constant => "Constant",
            AmbientMode::Estimate => "Estimate",
            AmbientMode::Off => "Off",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum BakeSources {
    Off,
    Count,
    #[default]
    Upload,
}

impl BakeSources {
    pub fn flag(self) -> &'static str {
        match self {
            BakeSources::Off => "Off",
            BakeSources::Count => "Count",
            BakeSources::Upload => "Upload",
        }
    }
    /// `VICTORY_BAKE_SOURCES` value used by the launchers (`count` / `1`; Off = unset).
    pub fn env(self) -> Option<&'static str> {
        match self {
            BakeSources::Off => None,
            BakeSources::Count => Some("count"),
            BakeSources::Upload => Some("1"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GraphicsSettings {
    pub resolution: Resolution,
    /// The size used when `resolution` is Custom: "WIDTHxHEIGHT", written into the game's settings for each run.
    #[serde(default = "default_custom_resolution")]
    pub custom_resolution: String,
    /// HIGH and custom builds (see [`WindowMode`]).
    #[serde(default)]
    pub window_mode: WindowMode,
    pub console: ConsoleProfile,
    pub upscaler: Upscaler,
    pub frame_generation: bool,
    pub smooth_motion: bool,
    pub ray_tracing: bool,
    pub ambient_mode: AmbientMode,
    /// MID minimum fill (`-AmbientFloor`). Not used by the HIGH host.
    pub ambient_floor: f64,
    /// HIGH scene-lighting strength for Estimate (`VICTORY_AMBIENT=0.8`).
    pub ambient_strength: f64,
    pub bake_sources: BakeSources,
    /// MID only (`VICTORY_SUBMIT_FRAMES`).
    pub frames_in_flight: u8,
    /// MID only: the game's `fsrQuality` level 0-4 (`-FsrQuality`, written into settings.xml).
    #[serde(default = "default_fsr_quality")]
    pub fsr_quality: u8,
    /// MID only: the game's `fsrSharpen` 0-1 (`-FsrSharpen`).
    #[serde(default = "default_fsr_sharpen")]
    pub fsr_sharpen: f64,
    /// HIGH only: pass `-MouseLook` to the launcher script.
    #[serde(default)]
    pub mouse_look: bool,
    /// HIGH only: `-MouseSensitivity` value (0.1–2.0).
    #[serde(default = "default_mouse_sensitivity")]
    pub mouse_sensitivity: f64,
}

fn default_fsr_quality() -> u8 {
    2
}

fn default_custom_resolution() -> String {
    "1920x1080".into()
}

/// "WIDTHxHEIGHT" as the player typed it, kept to a size a game can take: 320–7680 × 240–4320.
fn sanitize_resolution(s: &str) -> String {
    let parsed = s.trim().to_ascii_lowercase().split_once('x').and_then(|(w, h)| Some((w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?)));
    match parsed {
        Some((w, h)) => format!("{}x{}", w.clamp(320, 7680), h.clamp(240, 4320)),
        None => default_custom_resolution(),
    }
}

fn default_fsr_sharpen() -> f64 {
    0.45
}

fn default_mouse_sensitivity() -> f64 {
    1.0
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self::mid_default()
    }
}

impl GraphicsSettings {
    pub fn mid_default() -> Self {
        Self {
            resolution: Resolution::R1080,
            custom_resolution: default_custom_resolution(),
            window_mode: WindowMode::Windowed,
            console: ConsoleProfile::SeriesS,
            upscaler: Upscaler::FsrQuality,
            frame_generation: false,
            smooth_motion: true,
            ray_tracing: false,
            ambient_mode: AmbientMode::Constant,
            ambient_floor: 0.28,
            ambient_strength: 0.8,
            bake_sources: BakeSources::Upload,
            frames_in_flight: 2,
            fsr_quality: 2,
            fsr_sharpen: 0.45,
            mouse_look: false,
            mouse_sensitivity: 1.0,
        }
    }
    pub fn high_default() -> Self {
        Self {
            resolution: Resolution::R1080,
            custom_resolution: default_custom_resolution(),
            window_mode: WindowMode::Windowed,
            console: ConsoleProfile::SeriesS,
            upscaler: Upscaler::DlssQuality,
            frame_generation: false,
            smooth_motion: true,
            ray_tracing: false,
            ambient_mode: AmbientMode::Estimate,
            ambient_floor: 0.42,
            ambient_strength: 0.8,
            bake_sources: BakeSources::Upload,
            frames_in_flight: 2,
            fsr_quality: 2,
            fsr_sharpen: 0.45,
            mouse_look: false,
            mouse_sensitivity: 1.0,
        }
    }
    pub fn defaults_for(tier: Tier) -> Self {
        match tier {
            Tier::Mid => Self::mid_default(),
            Tier::High => Self::high_default(),
        }
    }
    /// The size written into the game's settings for this build: the preset's, or the custom one.
    pub fn display_mode(&self) -> String {
        match self.resolution.preset() {
            Some(size) => size.to_string(),
            None => self.custom_resolution.clone(),
        }
    }
    /// Clamp values that arrive from the UI or an older file.
    pub fn sanitize(&mut self) {
        self.custom_resolution = sanitize_resolution(&self.custom_resolution);
        if !self.ambient_floor.is_finite() {
            self.ambient_floor = 0.28;
        }
        self.ambient_floor = (self.ambient_floor.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        if !self.ambient_strength.is_finite() {
            self.ambient_strength = 0.8;
        }
        self.ambient_strength = (self.ambient_strength.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        self.frames_in_flight = self.frames_in_flight.clamp(1, 2);
        self.fsr_quality = self.fsr_quality.min(4);
        if !self.fsr_sharpen.is_finite() {
            self.fsr_sharpen = 0.45;
        }
        self.fsr_sharpen = (self.fsr_sharpen.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        if !self.mouse_sensitivity.is_finite() {
            self.mouse_sensitivity = 1.0;
        }
        self.mouse_sensitivity = (self.mouse_sensitivity.clamp(0.1, 2.0) * 10.0).round() / 10.0;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GraphicsConfigs {
    pub mid: GraphicsSettings,
    pub high: GraphicsSettings,
    /// Custom builds (2026-12-01; before, they took MID's): resolution, window, FSR, console.
    pub custom: GraphicsSettings,
}

impl Default for GraphicsConfigs {
    fn default() -> Self {
        Self { mid: GraphicsSettings::mid_default(), high: GraphicsSettings::high_default(), custom: GraphicsSettings::mid_default() }
    }
}

impl GraphicsConfigs {
    pub fn for_tier(&self, tier: Tier) -> &GraphicsSettings {
        match tier {
            Tier::Mid => &self.mid,
            Tier::High => &self.high,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TuningMode {
    #[default]
    Auto,
    Manual,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CcdPlacement {
    Far,
    Off,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RebarWindows {
    pub mb: u32,
    pub pct: u32,
}

/// Only values the user changed. `None` = follow the automatic rule.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct HardwareOverrides {
    pub mode: TuningMode,
    pub texture_room_percent_mid: Option<u32>,
    pub texture_room_percent_high: Option<u32>,
    pub ccd: Option<CcdPlacement>,
    pub lane_core: Option<bool>,
    /// `Some(None)` is not representable in JSON cleanly, so "off" is `mb = 0`.
    pub rebar_windows: Option<RebarWindows>,
    pub card_steps_mb: Option<u32>,
    /// Manual answer when GPU detection could not tell whether the card is RTX.
    /// Ignored when detection gave a definite answer.
    pub assume_rtx: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TrainerPrefs {
    /// `-FpsCounter On|Off` on both tier launchers (their default is On).
    pub fps_counter: bool,
    /// `-Trainer On|Off`: Off plays the original executable with no mod menu injected.
    pub enabled: bool,
    /// Trainer features turned on by themselves after the game has loaded.
    pub on_start: StartCommands,
}

/// Queued into `<package>\shvi\trainer_cmd.txt` at launch; the trainer reads that file, runs
/// `wait <ms>` and then each feature line.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct StartCommands {
    pub enabled: bool,
    /// Seconds after the trainer starts (it starts with the game, before the story loads).
    pub delay_secs: u32,
    pub god: bool,
    pub never_wanted: bool,
    pub clear_weather: bool,
    /// 0..=23, or none to leave the time alone.
    pub hour: Option<u32>,
}

impl Default for StartCommands {
    fn default() -> Self {
        Self { enabled: false, delay_secs: 60, god: false, never_wanted: false, clear_weather: false, hour: None }
    }
}

impl StartCommands {
    /// The command file text, or `None` when nothing is asked for.
    pub fn file_text(&self) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let mut lines = Vec::new();
        if self.god {
            lines.push("player.god on".to_string());
        }
        if self.never_wanted {
            lines.push("player.neverwanted on".to_string());
        }
        if self.clear_weather {
            lines.push("weather.clear".to_string());
        }
        if let Some(h) = self.hour {
            lines.push(format!("time.hour {}", h.min(23)));
        }
        if lines.is_empty() {
            return None;
        }
        let mut text = format!("# FurrVI launcher: start-of-game trainer settings\r\nwait {}\r\n", self.delay_secs.clamp(5, 600) * 1000);
        for l in lines {
            text.push_str(&l);
            text.push_str("\r\n");
        }
        Some(text)
    }
}

impl Default for TrainerPrefs {
    fn default() -> Self {
        Self { fps_counter: true, enabled: true, on_start: StartCommands::default() }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Default: the launcher's own violet and art.
    #[default]
    Night,
    /// Midnight Blue.
    Midnight,
    Obsidian,
    Arctic,
    Gold,
    Vice,
    Emerald,
    Crimson,
    Luxembourg,
    /// Arctic Frost.
    Frost,
    /// Midnight Black.
    Black,
    /// OG: the FurrVI GT-R livery.
    Og,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum StartupBehavior {
    #[default]
    Home,
    LastScreen,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum MinimizeBehavior {
    #[default]
    StayOpen,
    MinimizeOnLaunch,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppPrefs {
    pub theme: Theme,
    pub startup: StartupBehavior,
    pub minimize: MinimizeBehavior,
    pub last_screen: Option<String>,
    /// Home cards hidden with Archive ("high", "max", "astra", "potato"); their files and settings stay.
    pub archived: Vec<String>,
    /// Themes made from the player's own pictures (the picture is kept in <config>\themes\<id>.txt).
    pub custom_themes: Vec<CustomTheme>,
    /// The custom theme in use (its picture behind the window, on the Default colours), if any.
    pub custom_theme: Option<String>,
    pub reduce_motion: bool,
    /// The launcher's language: "en", "fr", "es", "ar", "pt-BR", "ckb", "de", "lb", "it" or "ru" (empty: not chosen yet, English).
    /// Kept as text so a language added later never makes an older config unreadable.
    pub language: String,
    /// Discord Rich Presence switched off (it's on unless the player turns it off).
    pub discord_presence_off: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomTheme {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PathsConfig {
    pub gta_root: Option<String>,
    pub package_dir: Option<String>,
    pub furrvi_dir: Option<String>,
    /// Where builds live (chosen in setup). Custom builds are cloned into `<builds>\custom`.
    pub builds_dir: Option<String>,
    /// A MID / HIGH build folder the user located (a setup installed it, or it was unzipped by hand).
    pub mid_build: Option<String>,
    pub high_build: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LastLaunch {
    pub tier: Tier,
    pub at: String,
    pub summary: String,
    pub run_dir: Option<String>,
    pub log_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub version: u32,
    pub onboarding_complete: bool,
    pub paths: PathsConfig,
    pub selected_tier: Tier,
    pub graphics: GraphicsConfigs,
    pub hardware_overrides: HardwareOverrides,
    pub trainer: TrainerPrefs,
    pub app: AppPrefs,
    pub last_launch: Option<LastLaunch>,
    /// Builds cloned from GitHub by the custom-build card. Owned by the backend.
    pub custom_builds: Vec<CustomBuild>,
    pub lossless: crate::lossless::LosslessPrefs,
    /// Kick and Rumble chat handed to the chaos mod.
    pub chat_bridge: crate::chatbridge::ChatBridgePrefs,
    /// The player's keyboard binds for MID and HIGH (FurrVI translates them while the game is in front).
    pub keybinds: crate::keybinds::KeybindsPrefs,
    /// The game's graphics options and the host's switches per tier, beyond the basic settings.
    pub advanced: crate::advanced::AdvancedConfigs,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CustomBuild {
    pub id: String,
    pub name: String,
    pub url: String,
    /// Folder the repository is cloned into.
    pub dir: String,
    pub added_at: String,
    /// Branch from a `.../tree/<branch>` link; the default branch when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The build's own settings chosen behind the card's gear (variable → value).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub settings: std::collections::BTreeMap<String, String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            onboarding_complete: false,
            paths: PathsConfig::default(),
            selected_tier: Tier::Mid,
            graphics: GraphicsConfigs::default(),
            hardware_overrides: HardwareOverrides::default(),
            trainer: TrainerPrefs::default(),
            app: AppPrefs::default(),
            last_launch: None,
            custom_builds: Vec::new(),
            lossless: crate::lossless::LosslessPrefs::default(),
            chat_bridge: Default::default(),
            keybinds: Default::default(),
            advanced: Default::default(),
        }
    }
}

impl AppConfig {
    pub fn sanitize(&mut self) {
        self.keybinds.sanitize();
        self.version = CONFIG_VERSION;
        self.lossless.sanitize();
        self.chat_bridge.sanitize();
        self.graphics.mid.sanitize();
        self.graphics.high.sanitize();
        self.advanced.sanitize();
        // HIGH is DLSS-only in its launcher; MID uses the game's FSR.
        let o = &mut self.hardware_overrides;
        if let Some(v) = o.texture_room_percent_mid.as_mut() {
            *v = (*v).clamp(40, 95);
        }
        if let Some(v) = o.texture_room_percent_high.as_mut() {
            *v = (*v).clamp(40, 95);
        }
        if let Some(v) = o.card_steps_mb.as_mut() {
            *v = (*v).clamp(4, 64);
        }
        if let Some(r) = o.rebar_windows.as_mut() {
            r.mb = r.mb.min(4096);
            r.pct = r.pct.min(100);
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoadOutcome {
    /// What happened when reading the file, for the splash screen and Settings.
    pub status: LoadStatus,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum LoadStatus {
    Fresh,
    Loaded,
    Migrated,
    RecoveredFromCorrupt,
}

/// Upgrade an older document to the current schema. Each step only adds or renames fields so
/// nothing the user set is dropped.
pub fn migrate(mut doc: Value) -> (AppConfig, bool) {
    let from = doc.get("version").and_then(Value::as_u64).unwrap_or(0) as u32;
    let mut migrated = false;
    if from == 0 {
        // v0 (pre-release drafts): `tier` instead of `selectedTier`, flat `gameRoot`.
        if let Some(obj) = doc.as_object_mut() {
            if let Some(t) = obj.remove("tier") {
                obj.entry("selectedTier").or_insert(t);
            }
            if let Some(r) = obj.remove("gameRoot") {
                let paths = obj.entry("paths").or_insert_with(|| Value::Object(Default::default()));
                if let Some(p) = paths.as_object_mut() {
                    p.entry("gtaRoot").or_insert(r);
                }
            }
        }
        migrated = true;
    }
    let mut cfg: AppConfig = serde_json::from_value(doc).unwrap_or_default();
    if from > CONFIG_VERSION {
        // Written by a newer launcher: keep what parses, but say so.
        migrated = true;
    }
    cfg.sanitize();
    (cfg, migrated)
}

pub struct ConfigStore {
    pub dir: PathBuf,
}

impl ConfigStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(CONFIG_FILE)
    }

    pub fn load(&self) -> (AppConfig, LoadOutcome) {
        let path = self.path();
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(_) => return (AppConfig::default(), LoadOutcome { status: LoadStatus::Fresh, message: None }),
        };
        match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
            Ok(doc) if doc.is_object() => {
                let (cfg, migrated) = migrate(doc);
                let status = if migrated { LoadStatus::Migrated } else { LoadStatus::Loaded };
                (cfg, LoadOutcome { status, message: None })
            }
            _ => {
                // Keep the unreadable file for the user; never overwrite it silently.
                let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
                let backup = self.dir.join(format!("config.corrupt-{stamp}.json"));
                let _ = fs::copy(&path, &backup);
                (
                    AppConfig::default(),
                    LoadOutcome {
                        status: LoadStatus::RecoveredFromCorrupt,
                        message: Some(format!(
                            "The settings file could not be read. A copy was kept at {} and defaults are in use.",
                            backup.display()
                        )),
                    },
                )
            }
        }
    }

    /// Atomic save: write a temp file next to the target, then replace.
    pub fn save(&self, cfg: &AppConfig) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| format!("Cannot create {}: {e}", self.dir.display()))?;
        let mut cfg = cfg.clone();
        cfg.sanitize();
        let json = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
        let tmp = self.dir.join(format!("{CONFIG_FILE}.tmp"));
        {
            let mut f = fs::File::create(&tmp).map_err(|e| format!("Cannot write {}: {e}", tmp.display()))?;
            f.write_all(json.as_bytes()).map_err(|e| e.to_string())?;
            f.sync_all().ok();
        }
        replace_file(&tmp, &self.path())
    }
}

fn replace_file(from: &Path, to: &Path) -> Result<(), String> {
    fs::rename(from, to).map_err(|e| format!("Cannot save {}: {e}", to.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn start_commands_file() {
        let mut s = StartCommands::default();
        assert_eq!(s.file_text(), None, "off by default");
        s.enabled = true;
        assert_eq!(s.file_text(), None, "nothing chosen");
        s.god = true;
        s.hour = Some(30);
        s.delay_secs = 45;
        assert_eq!(s.file_text().unwrap(), "# FurrVI launcher: start-of-game trainer settings\r\nwait 45000\r\nplayer.god on\r\ntime.hour 23\r\n");
        // Older configs without the field load with it off.
        let t: TrainerPrefs = serde_json::from_value(json!({ "fpsCounter": false })).unwrap();
        assert!(t.enabled && !t.on_start.enabled);
    }

    #[test]
    fn defaults_match_brief() {
        let m = GraphicsSettings::mid_default();
        assert_eq!(m.resolution, Resolution::R1080);
        assert_eq!(m.console, ConsoleProfile::SeriesS);
        assert_eq!(m.upscaler, Upscaler::FsrQuality);
        assert!(!m.frame_generation && m.smooth_motion && !m.ray_tracing);
        assert_eq!(m.ambient_mode, AmbientMode::Constant);
        assert_eq!(m.ambient_floor, 0.28);
        assert_eq!(m.bake_sources, BakeSources::Upload);
        assert_eq!(m.frames_in_flight, 2);

        let h = GraphicsSettings::high_default();
        assert_eq!(h.upscaler, Upscaler::DlssQuality);
        assert_eq!(h.ambient_mode, AmbientMode::Estimate);
        assert_eq!(h.ambient_strength, 0.8);
        assert_eq!(h.bake_sources, BakeSources::Upload);
        assert!(!h.frame_generation && h.smooth_motion && !h.ray_tracing);
    }

    #[test]
    fn roundtrip_and_persist() {
        let t = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(t.path());
        let (mut cfg, out) = store.load();
        assert_eq!(out.status, LoadStatus::Fresh);
        cfg.onboarding_complete = true;
        cfg.selected_tier = Tier::High;
        cfg.graphics.mid.ambient_floor = 0.5;
        cfg.graphics.high.resolution = Resolution::R1440;
        cfg.hardware_overrides.lane_core = Some(false);
        store.save(&cfg).unwrap();
        let (back, out) = store.load();
        assert_eq!(out.status, LoadStatus::Loaded);
        assert_eq!(back, cfg);
        let raw: Value = serde_json::from_str(&fs::read_to_string(store.path()).unwrap()).unwrap();
        assert_eq!(raw["version"], CONFIG_VERSION);
        assert_eq!(raw["graphics"]["high"]["resolution"], "1440p");
    }

    #[test]
    fn custom_resolution() {
        let mut g = GraphicsSettings::high_default();
        g.resolution = Resolution::Custom;
        g.custom_resolution = " 2560X1080 ".into();
        g.sanitize();
        assert_eq!(g.custom_resolution, "2560x1080");
        assert_eq!(g.display_mode(), "2560x1080");
        g.custom_resolution = "99999x1".into();
        g.sanitize();
        assert_eq!(g.custom_resolution, "7680x240", "kept to what a game can take");
        g.custom_resolution = "not a size".into();
        g.sanitize();
        assert_eq!(g.custom_resolution, "1920x1080", "a broken size goes back to 1080p");
        g.resolution = Resolution::R1440;
        assert_eq!(g.display_mode(), "2560x1440", "a preset ignores the custom size");
        // an older file without the fields loads with the defaults
        let g: GraphicsSettings = serde_json::from_value(json!({"resolution": "720p"})).unwrap();
        assert_eq!(g.custom_resolution, "1920x1080");
        assert_eq!(g.display_mode(), "1280x720");
    }

    #[test]
    fn missing_fields_take_defaults() {
        let (cfg, migrated) = migrate(json!({"version": 1, "selectedTier": "high"}));
        assert!(!migrated);
        assert_eq!(cfg.selected_tier, Tier::High);
        assert_eq!(cfg.graphics.mid, GraphicsSettings::mid_default());
    }

    #[test]
    fn migrates_v0() {
        let (cfg, migrated) = migrate(json!({"tier": "high", "gameRoot": "D:\\GTA"}));
        assert!(migrated);
        assert_eq!(cfg.selected_tier, Tier::High);
        assert_eq!(cfg.paths.gta_root.as_deref(), Some("D:\\GTA"));
        assert_eq!(cfg.version, CONFIG_VERSION);
    }

    #[test]
    fn corrupt_file_is_kept_and_defaults_used() {
        let t = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(t.path());
        fs::write(store.path(), "{not json").unwrap();
        let (cfg, out) = store.load();
        assert_eq!(out.status, LoadStatus::RecoveredFromCorrupt);
        assert_eq!(cfg, AppConfig::default());
        let kept = fs::read_dir(t.path()).unwrap().filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().starts_with("config.corrupt-"));
        assert!(kept);
    }

    #[test]
    fn sanitize_clamps() {
        let mut g = GraphicsSettings::mid_default();
        g.ambient_floor = 3.0;
        g.frames_in_flight = 9;
        g.sanitize();
        assert_eq!(g.ambient_floor, 1.0);
        assert_eq!(g.frames_in_flight, 2);
        g.ambient_floor = f64::NAN;
        g.sanitize();
        assert_eq!(g.ambient_floor, 0.28);
    }
}

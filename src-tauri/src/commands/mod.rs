//! Tauri command surface. Every command returns `Result<T, String>` with a message meant for
//! the user; types mirror `src/types/api.ts`.

use crate::config::{AppConfig, ConfigStore, LastLaunch, LoadOutcome, Tier};
use crate::hardware::{self, rules, HardwareReport};
use crate::launcher::{self, runner, LaunchPlan, PlanInput};
use crate::monitoring;
use crate::paths::{self, InstallLayout, PackageValidation};
use crate::processes::{self, GameProcess};
use crate::trainer;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::State;

pub const MANIFEST: &str = include_str!("../../../resources/manifest.json");

pub struct AppState {
    pub store: ConfigStore,
    pub cfg: Mutex<AppConfig>,
    pub load: LoadOutcome,
    pub hw: Mutex<Option<HardwareReport>>,
    pub launch: Mutex<Option<runner::RunningLaunch>>,
    pub logs_dir: PathBuf,
    pub config_dir: PathBuf,
    pub custom_jobs: Mutex<std::collections::HashMap<String, crate::custom::Job>>,
    /// MID / HIGH build downloads (see `tierbuild`).
    pub tier_jobs: Mutex<std::collections::HashMap<Tier, crate::tierbuild::Job>>,
    /// Shader pre-compiles by build ("mid", "high", "custom:<id>").
    pub shader_jobs: Mutex<std::collections::HashMap<String, crate::shaders::Job>>,
    pub chat: std::sync::Arc<crate::chatbridge::Bridge>,
    /// What Play started last, so Tools' Restart starts the same build again.
    pub last_start: Mutex<Option<LastStart>>,
}

/// The build a Play started: MID / HIGH, an ASTRA / POTATO card, MAX, VODKA, KELVAROK, or a custom build (its id).
#[derive(Debug, Clone, PartialEq)]
pub enum LastStart {
    Tier(Tier),
    Larp(crate::astra::Edition),
    Max,
    Vodka,
    Kelvarok,
    Custom(String),
}

impl AppState {
    pub fn set_last_start(&self, s: LastStart) {
        *self.last_start.lock().unwrap() = Some(s);
    }
}

impl AppState {
    pub fn new(config_dir: PathBuf) -> Self {
        let store = ConfigStore::new(&config_dir);
        let (cfg, load) = store.load();
        Self {
            store,
            cfg: Mutex::new(cfg),
            load,
            hw: Mutex::new(None),
            launch: Mutex::new(None),
            logs_dir: config_dir.join("logs"),
            custom_jobs: Mutex::new(std::collections::HashMap::new()),
            tier_jobs: Mutex::new(std::collections::HashMap::new()),
            shader_jobs: Mutex::new(std::collections::HashMap::new()),
            chat: Default::default(),
            last_start: Mutex::new(None),
            config_dir,
        }
    }

    pub fn layout(&self) -> InstallLayout {
        let cfg = self.cfg.lock().unwrap();
        layout_from(&cfg)
    }

    pub(crate) fn hardware(&self) -> HardwareReport {
        let mut hw = self.hw.lock().unwrap();
        hw.get_or_insert_with(hardware::detect).clone()
    }

    fn launcher_busy(&self) -> bool {
        self.launch.lock().unwrap().as_ref().map(|l| l.is_running()).unwrap_or(false)
    }

    /// A shader pre-compile is running (the game waits for it: both would fight over the CPU and the cache).
    fn compiling_shaders(&self) -> bool {
        self.shader_jobs.lock().unwrap().values().any(|j| j.lock().unwrap().step == crate::shaders::Step::Running)
    }
}

pub fn layout_from(cfg: &AppConfig) -> InstallLayout {
    let root = cfg
        .paths
        .gta_root
        .as_deref()
        .map(PathBuf::from)
        .or_else(|| paths::detect_root(None))
        .unwrap_or_else(|| {
            std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join(r"Downloads\GTA")
        });
    InstallLayout::with_overrides(root, cfg.paths.furrvi_dir.as_deref().map(PathBuf::from), cfg.paths.package_dir.as_deref().map(PathBuf::from))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutInfo {
    pub gta_root: String,
    pub furrvi_dir: String,
    pub package_dir: String,
    pub mid_launcher: String,
    pub high_launcher: String,
    pub runs_dir: String,
    pub package: PackageValidation,
}

fn layout_info(l: &InstallLayout) -> LayoutInfo {
    LayoutInfo {
        gta_root: l.gta_root.display().to_string(),
        furrvi_dir: l.furrvi_dir.display().to_string(),
        package_dir: l.package_dir.display().to_string(),
        mid_launcher: l.mid_launcher().display().to_string(),
        high_launcher: l.high_launcher().display().to_string(),
        runs_dir: l.runs_dir().display().to_string(),
        package: paths::validate_package(&l.package_dir),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub config: AppConfig,
    pub load: LoadOutcome,
    pub config_path: String,
    pub logs_dir: String,
    pub app_version: String,
    pub manifest: serde_json::Value,
    pub detected_root: Option<String>,
    pub layout: LayoutInfo,
}

#[tauri::command]
pub fn bootstrap(state: State<AppState>, app: tauri::AppHandle) -> Bootstrap {
    let cfg = state.cfg.lock().unwrap().clone();
    let detected_root = paths::detect_root(cfg.paths.gta_root.as_deref().map(Path::new)).map(|p| p.display().to_string());
    Bootstrap {
        layout: layout_info(&layout_from(&cfg)),
        config: cfg,
        load: state.load.clone(),
        config_path: state.store.path().display().to_string(),
        logs_dir: state.logs_dir.display().to_string(),
        app_version: app.package_info().version.to_string(),
        manifest: serde_json::from_str(MANIFEST).unwrap_or_default(),
        detected_root,
    }
}

#[tauri::command]
pub fn get_layout(state: State<AppState>) -> LayoutInfo {
    layout_info(&state.layout())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareSummary {
    pub report: HardwareReport,
    pub requirements: Vec<rules::RequirementCheck>,
    pub capabilities: rules::Capabilities,
    pub recommendation: rules::Recommendation,
    pub auto: rules::AutoTuning,
}

#[tauri::command]
pub async fn detect_hardware(state: State<'_, AppState>, force: bool) -> Result<HardwareSummary, String> {
    if force || state.hw.lock().unwrap().is_none() {
        let report = tauri::async_runtime::spawn_blocking(hardware::detect).await.map_err(|e| e.to_string())?;
        *state.hw.lock().unwrap() = Some(report);
    }
    let report = state.hardware();
    let ov = state.cfg.lock().unwrap().hardware_overrides.clone();
    Ok(HardwareSummary {
        requirements: rules::requirements(&report),
        capabilities: rules::capabilities(&report, &ov),
        recommendation: rules::recommend(&report, &ov),
        auto: rules::auto_tuning(&report),
        report,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallCheck {
    pub root: Option<String>,
    pub package: PackageValidation,
    pub mid_launcher: bool,
    pub high_launcher: bool,
    pub furrvi_dir: bool,
}

/// Validate a folder picked by the user: the GTA root itself, or anything inside it.
#[tauri::command]
pub fn validate_install(path: String) -> InstallCheck {
    let p = PathBuf::from(&path);
    let root = paths::root_from_selection(&p);
    let layout = InstallLayout::from_root(root.clone().unwrap_or_else(|| p.clone()));
    // A package folder outside the known layout can still be checked on its own.
    let package = if root.is_some() { paths::validate_package(&layout.package_dir) } else { paths::validate_package(&p) };
    InstallCheck {
        root: root.map(|r| r.display().to_string()),
        mid_launcher: layout.mid_launcher().is_file(),
        high_launcher: layout.high_launcher().is_file(),
        furrvi_dir: layout.furrvi_dir.join("Sync-Trainer.ps1").is_file(),
        package,
    }
}

#[tauri::command]
pub fn auto_detect_install(state: State<AppState>) -> Option<InstallCheck> {
    let configured = state.cfg.lock().unwrap().paths.gta_root.clone();
    paths::detect_root(configured.as_deref().map(Path::new)).map(|r| validate_install(r.display().to_string()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyCheck {
    pub id: String,
    pub label: String,
    pub path: String,
    pub ok: bool,
    pub required_for: String,
}

#[tauri::command]
pub fn check_dependencies(state: State<AppState>) -> Vec<DependencyCheck> {
    let l = state.layout();
    let ps = launcher::powershell_exe();
    let ps_ok = Path::new(&ps).is_file() || ps == "powershell.exe";
    let mut v = vec![DependencyCheck { id: "powershell".into(), label: "Windows PowerShell".into(), path: ps, ok: ps_ok, required_for: "MID, HIGH".into() }];
    let mut add = |id: &str, label: &str, p: PathBuf, for_: &str| {
        v.push(DependencyCheck { id: id.into(), label: label.into(), ok: p.exists(), path: p.display().to_string(), required_for: for_.into() });
    };
    add("mid-script", "MID launcher", l.mid_launcher(), "MID");
    let frozen = launcher::probe::ScriptProbe::read(&l.mid_launcher())
        .ok()
        .and_then(|p| p.var("frozen").map(PathBuf::from))
        .unwrap_or_else(|| l.mid_frozen_exe());
    add("mid-exe", "Frozen MID executable", frozen, "MID");
    add("high-script", "HIGH launcher", l.high_launcher(), "HIGH");
    add("high-exe", "HIGH host (victory-fox-strong3-rt.exe)", l.high_exe(), "HIGH");
    add("streamline", "DLSS / Streamline", l.streamline_dir().join("sl.interposer.dll"), "HIGH");
    add("paths-ps1", "FurrVI paths.ps1", l.paths_script(), "MID, HIGH");
    add("sync-trainer", "FurrVI Sync-Trainer.ps1", l.sync_trainer_script(), "MID, HIGH");
    add("viper", "Viper patcher", l.viper_exe(), "Trainer");
    add("dist-asi", "Trainer (dist ASI)", l.dist_asi(), "Trainer");
    add("dist-dll", "Trainer (dist DLL)", l.dist_dll(), "Trainer");
    add("shvi-core", "SHVI core", l.shvi_core(), "MID, HIGH");
    add("runs", "Runs folder", l.runs_dir(), "Monitoring");
    v
}

/// The saved settings as the backend has them (a start can take over choices from HIGH's F1 menu).
#[tauri::command]
pub fn config_get(state: State<AppState>) -> AppConfig {
    state.cfg.lock().unwrap().clone()
}

#[tauri::command]
pub fn save_config(state: State<AppState>, config: AppConfig) -> Result<AppConfig, String> {
    let mut c = config;
    c.sanitize();
    // The last launch is owned by the backend.
    let mut guard = state.cfg.lock().unwrap();
    c.last_launch = guard.last_launch.clone().or(c.last_launch);
    c.custom_builds = guard.custom_builds.clone();
    // located build folders are owned by the backend (Locate / Delete)
    c.paths.mid_build = guard.paths.mid_build.clone();
    c.paths.high_build = guard.paths.high_build.clone();
    state.store.save(&c)?;
    crate::keybinds::update(&c.keybinds);
    *guard = c.clone();
    Ok(c)
}

/// Kick / Rumble chat bridge: what each reader is doing and where messages go.
#[tauri::command]
pub fn chat_bridge_status(state: State<AppState>) -> crate::chatbridge::BridgeStatus {
    state.chat.status()
}

fn plan_for(state: &AppState, tier: Tier) -> LaunchPlan {
    let cfg = state.cfg.lock().unwrap().clone();
    let layout = layout_from(&cfg);
    let hw = state.hardware();
    let running = processes::list_game_processes();
    let busy = state.launcher_busy();
    let input = PlanInput { layout: &layout, cfg: &cfg, hw: Some(&hw), running: &running, launcher_busy: busy };
    // a build the launcher downloaded starts through its own script; else the original tier scripts
    let mut plan = match crate::tierbuild::downloaded(&cfg, tier) {
        Some(dir) => crate::tierbuild::plan(tier, &input, &dir),
        None => launcher::build_plan(tier, &input),
    };
    // A player's PC without this build: one plain reason (download it, or the card can't run HIGH), not the
    // developer's script and tool paths the original scripts check
    let player = layout.dev_sync_script().is_none() && crate::tierbuild::downloaded(&cfg, tier).is_none();
    if player && matches!(tier, Tier::Mid | Tier::High) && !crate::tierbuild::status(&cfg, &layout, tier, None).installed {
        let keep: Vec<_> = plan.checks.drain(..).filter(|c| matches!(c.id.as_str(), "single-instance" | "launcher-idle" | "package" | "rtx")).collect();
        let high_ok = tier != Tier::High || rules::capabilities(&hw, &cfg.hardware_overrides).high_allowed;
        let job = state.tier_jobs.lock().unwrap().get(&tier).map(|j| j.lock().unwrap().clone());
        let name = crate::tierbuild::tier_name(tier).to_uppercase();
        let detail = match &job {
            Some(j) if !matches!(j.step, crate::tierbuild::JobStep::Done | crate::tierbuild::JobStep::Failed) => format!("Downloading {name}… {}", j.message),
            Some(j) if j.step == crate::tierbuild::JobStep::Failed => format!("The {name} download failed: {}. Press Download in Settings → Game builds to try again.", j.message),
            _ if !high_ok => "HIGH needs an NVIDIA RTX card, so it isn't downloaded on this PC. Play MID or ASTRA instead.".to_string(),
            _ => format!("{name} isn't downloaded yet. It downloads by itself; or press Download in Settings → Game builds."),
        };
        plan.checks = keep;
        plan.checks.push(launcher::check("build-installed", &format!("{name} build"), false, true, detail));
        plan = launcher::finish(plan);
    }
    with_advanced(&mut plan, &effective_advanced(&cfg, tier), &state.config_dir, tier);
    with_linux(&mut plan);
    plan
}

/// Linux (Wine / Proton): the scripts need PowerShell 7 in the prefix, and learn from FURRVI_LINUX that
/// the Windows-only extras (FPS overlay, window title) are skipped.
fn with_linux(plan: &mut LaunchPlan) {
    if !crate::platform::on_linux() {
        return;
    }
    let pwsh = crate::platform::pwsh_exe();
    let label = "PowerShell 7 in the Wine/Proton prefix".to_string();
    plan.checks.push(launcher::PreflightCheck {
        id: "linux-pwsh".into(),
        label: label.clone(),
        ok: pwsh.is_some(),
        blocking: true,
        detail: pwsh.as_ref().map_or_else(|| crate::platform::PWSH_HELP.to_string(), |p| p.display().to_string()),
    });
    if pwsh.is_none() {
        plan.ready = false;
        plan.blockers.push(format!("{label}: {}", crate::platform::PWSH_HELP));
    }
    plan.env.push(launcher::EnvVar { name: "FURRVI_LINUX".into(), value: "1".into() });
}

/// The advanced settings (Graphics page): `-SettingsFile <config>\furrvi-settings-<tier>.json` when the
/// build's script takes it. An older build starts without them, with a note.
/// The settings file a start passes: the Build settings, plus for HIGH the Graphics page's Window
/// (`VICTORY_WINDOW_MODE`; HIGH's `play` clears every other variable it inherits, so it goes in the file the
/// script writes into victory-settings.txt). A Window value set by hand in Build settings wins.
fn effective_advanced(cfg: &crate::config::AppConfig, tier: Tier) -> crate::advanced::AdvancedSettings {
    let mut adv = cfg.advanced.for_tier(tier).clone();
    if tier == Tier::High {
        adv.env.entry("VICTORY_WINDOW_MODE".into()).or_insert_with(|| cfg.graphics.high.window_mode.cli().into());
    }
    adv
}

fn with_advanced(plan: &mut LaunchPlan, adv: &crate::advanced::AdvancedSettings, config_dir: &std::path::Path, tier: Tier) {
    if adv.is_empty() {
        return;
    }
    let takes = crate::advanced::script_takes_settings(std::path::Path::new(&plan.script));
    plan.checks.push(launcher::PreflightCheck {
        id: "advanced-settings".into(),
        label: format!("Advanced settings ({} changed)", adv.count()),
        ok: takes,
        blocking: false,
        detail: if takes { "passed to the build".into() } else { "this build's script does not take them: update the build".into() },
    });
    if takes {
        plan.args.push("-SettingsFile".into());
        plan.args.push(crate::advanced::settings_path(config_dir, tier).display().to_string());
        plan.launcher_command = launcher::display_command(&plan.program, &plan.args);
    }
}

#[tauri::command]
pub async fn launch_plan(state: State<'_, AppState>, tier: Tier) -> Result<LaunchPlan, String> {
    Ok(plan_for(&state, tier))
}

#[tauri::command]
pub async fn launch_game(state: State<'_, AppState>, tier: Tier) -> Result<runner::LaunchSnapshot, String> {
    start(&state, tier)
}

/// Queues the start-of-game trainer settings next to the trainer (appended, so an unread file
/// from another tool keeps its lines). Only when the trainer is injected.
pub(crate) fn queue_start_commands(state: &AppState) {
    let (trainer, package) = {
        let cfg = state.cfg.lock().unwrap();
        (cfg.trainer.clone(), layout_from(&cfg).package_dir)
    };
    if !trainer.enabled {
        return;
    }
    let Some(text) = trainer.on_start.file_text() else { return };
    let path = package.join(r"shvi\trainer_cmd.txt");
    let r = std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()));
    if let Err(e) = r {
        eprintln!("FurrVI: start-of-game trainer settings not queued ({}): {e}", path.display());
    }
}

/// The launcher's settings every launch record carries (see `launches`).
pub(crate) fn record_common(rec: &mut crate::launches::LaunchRecord, state: &AppState, cfg: &crate::config::AppConfig) {
    rec.add_value("Trainer", &cfg.trainer);
    rec.add_value("Lossless Scaling", &cfg.lossless);
    rec.add_value("Hardware overrides", &cfg.hardware_overrides);
    rec.add_value("This PC", &state.hardware());
}

fn record_tier_launch(state: &AppState, tier: Tier, plan: &LaunchPlan) {
    let cfg = state.cfg.lock().unwrap().clone();
    let (t, label) = match tier {
        Tier::Mid => ("mid", "MID"),
        Tier::High => ("high", "HIGH"),
    };
    let mut rec = crate::launches::LaunchRecord::new(t, label, plan.launcher_command.clone());
    rec.add("Script parameters", crate::launches::script_params(&plan.args));
    rec.add("Environment set by the launcher", plan.env.iter().map(|e| (e.name.clone(), e.value.clone())).collect());
    rec.add(
        "How each setting was applied",
        plan.settings.iter().map(|s| (s.key.clone(), format!("{} ({:?}){}", s.effective, s.status, if s.note.is_empty() { String::new() } else { format!(" — {}", s.note) }))).collect(),
    );
    if let Some(g) = &plan.game_command {
        rec.add("Game command", vec![("command".into(), g.clone())]);
    }
    rec.add_value("Graphics (launcher)", match tier {
        Tier::Mid => &cfg.graphics.mid,
        Tier::High => &cfg.graphics.high,
    });
    let adv = cfg.advanced.for_tier(tier);
    rec.add("Game settings.xml changes (Build settings)", adv.game.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    rec.add("Host switches (Build settings)", adv.env.iter().map(|(k, v)| (k.clone(), if v.is_empty() { "(off)".into() } else { v.clone() })).collect());
    if let Some(dir) = crate::tierbuild::downloaded(&cfg, tier) {
        rec.add("Build", vec![("downloaded build".into(), dir.display().to_string())]);
    }
    record_common(&mut rec, state, &cfg);
    crate::launches::save(&state.config_dir, &rec);
}

fn record_custom_launch(state: &AppState, cfg: &crate::config::AppConfig, b: &crate::config::CustomBuild, cmd: &str, args: &[String], staged: Option<&trainer::SyncResult>) {
    let mut rec = crate::launches::LaunchRecord::new("custom", &b.name, cmd.to_string());
    rec.add("Script parameters", crate::launches::script_params(args));
    let mut build: Vec<(String, String)> = vec![
        ("name".into(), b.name.clone()),
        ("repository".into(), b.url.clone()),
        ("branch".into(), b.branch.clone().unwrap_or_else(|| "(default)".into())),
        ("folder".into(), b.dir.clone()),
    ];
    if let Some(e) = crate::custom::find_exe(Path::new(&b.dir)) {
        build.push(("executable".into(), e.display().to_string()));
    }
    rec.add("Custom build", build);
    rec.add("Build settings (gear)", b.settings.iter().map(|(k, v)| (k.clone(), if v.is_empty() { "(off)".into() } else { v.clone() })).collect());
    rec.add_value("Graphics (Custom)", &cfg.graphics.custom);
    if let Some(s) = staged {
        rec.add("Trainer staging (launcher's own copy)", vec![("command".into(), s.command.clone()), ("ok".into(), s.ok.to_string())]);
    }
    record_common(&mut rec, state, cfg);
    crate::launches::save(&state.config_dir, &rec);
}

fn menu_sync_path(state: &AppState) -> PathBuf {
    state.config_dir.join("high-menu-sync.json")
}

/// HIGH's F1 menu saves console, DLSS and frame generation in victory-settings.txt, and the build's script writes
/// the launcher's choices there at every start. What differs from the launcher's last start was changed in F1:
/// take it over into the HIGH graphics settings, so the next start keeps it instead of resetting it.
fn adopt_high_menu(state: &AppState) {
    let downloaded = crate::tierbuild::downloaded(&state.cfg.lock().unwrap(), Tier::High).is_some();
    let Some(menu) = downloaded.then(high_play_home).flatten().and_then(|h| std::fs::read_to_string(h.join("victory-settings.txt")).ok()) else {
        return;
    };
    let last: launcher::high::MenuSync = std::fs::read_to_string(menu_sync_path(state)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut cfg = state.cfg.lock().unwrap();
    let changed = launcher::high::adopt_menu_choices(&mut cfg.graphics.high, &menu, &last);
    if !changed.is_empty() {
        eprintln!("FurrVI: took over from HIGH's F1 menu: {}", changed.join(", "));
        let _ = state.store.save(&cfg);
    }
}

fn start(state: &AppState, tier: Tier) -> Result<runner::LaunchSnapshot, String> {
    if state.compiling_shaders() {
        return Err("Shaders are being pre-compiled. Wait for it to finish, or stop it, then play.".into());
    }
    if tier == Tier::High {
        adopt_high_menu(state);
    }
    let plan = plan_for(state, tier);
    // a downloaded build: put the FurrVI menu and the emote pack into the game first
    let staged = {
        let cfg = state.cfg.lock().unwrap().clone();
        (plan.ready && crate::tierbuild::downloaded(&cfg, tier).is_some()).then(|| (layout_from(&cfg).package_dir, cfg.trainer.enabled))
    };
    if let Some((game, trainer)) = staged {
        for note in crate::tierbuild::stage_furrvi(&game, trainer) {
            eprintln!("FurrVI: {note}");
        }
    }
    if plan.args.iter().any(|a| a == "-SettingsFile") {
        let adv = effective_advanced(&state.cfg.lock().unwrap(), tier);
        crate::advanced::write(&state.config_dir, tier, &adv).map_err(|e| format!("advanced settings not written: {e}"))?;
    }
    let running = runner::spawn(&plan, &state.logs_dir)?;
    state.set_last_start(LastStart::Tier(tier));
    record_tier_launch(state, tier, &plan);
    if tier == Tier::High {
        let sync = launcher::high::MenuSync::of(&state.cfg.lock().unwrap().graphics.high);
        let _ = std::fs::write(menu_sync_path(state), serde_json::to_string(&sync).unwrap_or_default());
    }
    queue_start_commands(state);
    let lossless = state.cfg.lock().unwrap().lossless.clone();
    if let Some(note) = crate::lossless::start_with_game(&lossless) {
        eprintln!("FurrVI: {note}");
    }
    let snap = running.snapshot();
    *state.launch.lock().unwrap() = Some(running);
    let mut cfg = state.cfg.lock().unwrap();
    cfg.selected_tier = tier;
    let g = cfg.graphics.for_tier(tier).clone();
    cfg.last_launch = Some(LastLaunch {
        tier,
        at: snap.started_at.clone(),
        summary: format!(
            "{} · {} · {} · ambient {}",
            match tier {
                Tier::Mid => "MID",
                Tier::High => "HIGH",
            },
            g.display_mode(),
            g.upscaler.label(),
            g.ambient_mode.flag()
        ),
        run_dir: None,
        log_path: Some(snap.capture_log.clone()),
    });
    let _ = state.store.save(&cfg);
    Ok(snap)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatus {
    pub launch: Option<runner::LaunchSnapshot>,
    pub processes: Vec<GameProcess>,
    pub running: bool,
}

#[tauri::command]
pub fn launch_status(state: State<AppState>) -> RuntimeStatus {
    let launch = state.launch.lock().unwrap().as_ref().map(|l| l.snapshot());
    if let Some(s) = &launch {
        if let Some(dir) = &s.run_dir {
            let mut cfg = state.cfg.lock().unwrap();
            if let Some(last) = cfg.last_launch.as_mut() {
                if last.run_dir.as_deref() != Some(dir.as_str()) {
                    last.run_dir = Some(dir.clone());
                    let _ = state.store.save(&cfg);
                }
            }
        }
    }
    let processes = processes::list_game_processes();
    RuntimeStatus { running: !processes.is_empty(), launch, processes }
}

fn require_confirmed(confirmed: bool) -> Result<(), String> {
    if confirmed {
        Ok(())
    } else {
        Err("Closing the game needs your confirmation.".into())
    }
}

#[tauri::command]
pub fn close_game(confirmed: bool) -> Result<Vec<String>, String> {
    require_confirmed(confirmed)?;
    let procs = processes::list_game_processes();
    if procs.is_empty() {
        return Ok(vec!["No game process was running.".into()]);
    }
    let pids: Vec<u32> = procs.iter().map(|p| p.pid).collect();
    let res = processes::terminate(&pids);
    let msgs: Vec<String> = res
        .iter()
        .map(|(pid, r)| match r {
            Ok(()) => format!("Closed pid {pid}."),
            Err(e) => format!("Could not close pid {pid}: {e}"),
        })
        .collect();
    if res.iter().any(|(_, r)| r.is_err()) {
        return Err(msgs.join("\n"));
    }
    Ok(msgs)
}

#[tauri::command]
pub async fn restart_game(state: State<'_, AppState>, confirmed: bool, tier: Tier) -> Result<Option<runner::LaunchSnapshot>, String> {
    require_confirmed(confirmed)?;
    // the build that is running (or ran last): a launcher started after the game only knows it by its process
    let again = state.last_start.lock().unwrap().clone().unwrap_or_else(|| {
        let running = processes::list_game_processes();
        if running.iter().any(|p| p.name.eq_ignore_ascii_case("darner.exe")) {
            LastStart::Max
        } else if running.iter().any(|p| p.name.to_ascii_lowercase().starts_with("vodka")) {
            LastStart::Vodka
        } else if running.iter().any(|p| p.name.to_ascii_lowercase().starts_with("kelvarok")) {
            LastStart::Kelvarok
        } else {
            LastStart::Tier(tier)
        }
    });
    if !processes::list_game_processes().is_empty() {
        close_game(true)?;
    }
    // Wait for the game and its launcher script to finish (the script exits after the game).
    for _ in 0..60 {
        if processes::list_game_processes().is_empty() && !state.launcher_busy() {
            break;
        }
        tokio_sleep(500).await;
    }
    if !processes::list_game_processes().is_empty() {
        return Err("The game did not close within 30 seconds; not starting a second copy.".into());
    }
    match again {
        LastStart::Tier(t) => start(&state, t).map(Some),
        LastStart::Larp(ed) => crate::astra::launch_edition(state.inner(), ed, None).await.map(|_| None),
        LastStart::Max => crate::darner::darner_launch(state).await.map(|_| None),
        LastStart::Vodka => crate::vodka::vodka_launch(state).await.map(|_| None),
        LastStart::Kelvarok => crate::kelvarok::kelvarok_launch(state).await.map(|_| None),
        LastStart::Custom(id) => custom_launch(state, id).await.map(|_| None),
    }
}

async fn tokio_sleep(ms: u64) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(std::time::Duration::from_millis(ms))).await;
}

#[tauri::command]
pub async fn trainer_status(state: State<'_, AppState>) -> Result<trainer::TrainerStatus, String> {
    let layout = state.layout();
    tauri::async_runtime::spawn_blocking(move || trainer::status(&layout)).await.map_err(|e| e.to_string())
}

/// The Twitch channel the chaos mod reads votes from (`[mod] twitch_channel` in the package's viper.toml).
#[tauri::command]
pub fn twitch_channel_get(state: State<AppState>) -> Option<String> {
    let text = std::fs::read_to_string(state.layout().package_viper_toml()).ok()?;
    trainer::twitch_channel(text.trim_start_matches('\u{feff}'))
}

/// The stream delay the chaos mod waits for on each chat vote (`[mod] vote_delay_secs`), 0 when not set.
#[tauri::command]
pub fn vote_delay_get(state: State<AppState>) -> u32 {
    std::fs::read_to_string(state.layout().package_viper_toml())
        .ok()
        .and_then(|t| trainer::mod_setting(t.trim_start_matches('\u{feff}'), "vote_delay_secs"))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

#[tauri::command]
pub fn vote_delay_set(state: State<AppState>, secs: u32) -> Result<u32, String> {
    trainer::set_vote_delay(&state.layout(), secs)
}

#[tauri::command]
pub fn twitch_channel_set(state: State<AppState>, channel: String) -> Result<Option<String>, String> {
    trainer::set_twitch_channel(&state.layout(), &channel)
}

#[tauri::command]
pub fn trainer_set_key(state: State<AppState>, key: String) -> Result<trainer::KeyChange, String> {
    if !processes::list_game_processes().is_empty() {
        return Err("Close the game first: viper.toml is read when the game starts.".into());
    }
    trainer::set_menu_key(&state.layout(), &key)
}

#[tauri::command]
pub async fn trainer_sync(state: State<'_, AppState>, confirmed: bool) -> Result<trainer::SyncResult, String> {
    if !confirmed {
        return Err("Staging the trainer needs your confirmation.".into());
    }
    let layout = state.layout();
    let viper = crate::tierbuild::build_viper(&state.cfg.lock().unwrap());
    tauri::async_runtime::spawn_blocking(move || trainer::sync(&layout, viper)).await.map_err(|e| e.to_string())?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorResponse {
    pub chunk: Option<monitoring::MonitorChunk>,
    pub source: String,
    pub summary: monitoring::PerfSummary,
    /// What frame generators add on top of the rendered rate.
    pub on_screen: monitoring::OnScreen,
}

/// Finds the log to watch: the run folder of the current launch (MID), the capture log of the
/// current launch (HIGH prints the host log to its console), else the newest run of the tier.
fn resolve_log(state: &AppState, tier: Tier) -> (Option<PathBuf>, String) {
    // A running custom build is followed whichever tier tab is selected.
    if processes::list_game_processes().iter().any(|p| p.name.eq_ignore_ascii_case("furrvi-custom.exe")) {
        if let Some(p) = latest_custom_log(state) {
            return (Some(p), "running custom build".into());
        }
    }
    if let Some(l) = state.launch.lock().unwrap().as_ref() {
        let s = l.snapshot();
        if s.tier == tier {
            if let Some(d) = s.run_dir {
                return (Some(PathBuf::from(d).join("runtime.log")), "current launch (runtime.log)".into());
            }
            if tier == Tier::High {
                if let Some(p) = high_play_log(&state.layout()) {
                    return (Some(p), "current launch (host play log)".into());
                }
                return (Some(PathBuf::from(s.capture_log)), "current launch (console capture)".into());
            }
        }
    }
    let (p, source) = latest_log(&state.layout(), &state.logs_dir, tier);
    // MAX, ASTRA, POTATO and VODKA write their own logs: the newest of all is the game played last (or running now)
    let others = [
        (newest_max_log(), "latest MAX play log"),
        (newest_astra_log(state, crate::astra::Edition::Astra), "latest ASTRA play log"),
        (newest_astra_log(state, crate::astra::Edition::Potato), "latest POTATO play log"),
        (newest_vodka_log(state), "latest VODKA play log"),
    ];
    let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let mut best = (p.clone(), source, p.as_deref().and_then(mtime));
    for (o, label) in others {
        if let Some(o) = o {
            let t = mtime(&o);
            if t > best.2 {
                best = (Some(o), label.to_string(), t);
            }
        }
    }
    (best.0, best.1)
}

/// MAX's (Darner's) newest play log: `<darner home>\logs\darner-play-*.log`.
fn newest_max_log() -> Option<PathBuf> {
    crate::report::logs_in(&crate::darner::home().join("logs"), "darner-play-").into_iter().next()
}

/// ASTRA's or POTATO's (larp's) newest play log, `<root>\logs\<astra|potato>-*.log`; pre-compile runs are left out.
fn newest_astra_log(state: &AppState, ed: crate::astra::Edition) -> Option<PathBuf> {
    larp_play_logs(state, ed).into_iter().next()
}

/// A larp card's play logs, newest first (pre-compile runs left out).
fn larp_play_logs(state: &AppState, ed: crate::astra::Edition) -> Vec<PathBuf> {
    let cfg = state.cfg.lock().unwrap().clone();
    let root = crate::astra::resolved(&crate::astra::load(&state.config_dir, ed), &cfg, ed).root;
    let pre = format!("{}-precompile", ed.key());
    crate::report::logs_in(&root.join("logs"), &format!("{}-", ed.key()))
        .into_iter()
        .filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&pre)))
        .collect()
}

/// VODKA's play logs, newest first: `<root>\logs\vodka-*.log` (the VODKA card's folder).
fn vodka_play_logs(state: &AppState) -> Vec<PathBuf> {
    let cfg = state.cfg.lock().unwrap().clone();
    let root = crate::vodka::resolved(&crate::vodka::load(&state.config_dir), &cfg).root;
    crate::report::logs_in(&root.join("logs"), "vodka-")
}

/// VODKA's newest play log.
fn newest_vodka_log(state: &AppState) -> Option<PathBuf> {
    vodka_play_logs(state).into_iter().next()
}

/// Which build wrote a log, from its name: "max", "astra", "potato", "vodka", or None for MID / HIGH / custom builds.
fn log_build(log: &Path) -> Option<&'static str> {
    let name = log.file_name()?.to_string_lossy().to_ascii_lowercase();
    if name.starts_with("darner-play-") {
        Some("max")
    } else if name.starts_with("astra-") {
        Some("astra")
    } else if name.starts_with("potato-") {
        Some("potato")
    } else if name.starts_with("vodka-") {
        Some("vodka")
    } else {
        None
    }
}

/// Whether the driver has Smooth Motion on for a build's executable (read at most every 30 s).
fn driver_smooth_motion(build: &str) -> bool {
    static CACHE: once_cell::sync::Lazy<std::sync::Mutex<Option<(std::time::Instant, Vec<crate::nvidia_drs::SmoothMotionProfile>)>>> = once_cell::sync::Lazy::new(Default::default);
    let mut c = CACHE.lock().unwrap();
    if c.as_ref().is_none_or(|(t, _)| t.elapsed() > std::time::Duration::from_secs(30)) {
        *c = Some((std::time::Instant::now(), crate::nvidia_drs::inspect_profiles()));
    }
    c.as_ref().is_some_and(|(_, v)| v.iter().any(|p| p.tier.eq_ignore_ascii_case(build) && p.smooth_motion_enabled == Some(true)))
}

/// Whether a running custom build is stalling the GPU badly enough to freeze the desktop.
#[tauri::command]
pub fn custom_stall_status(state: State<AppState>) -> monitoring::StallReport {
    if !processes::list_game_processes().iter().any(|p| p.name.eq_ignore_ascii_case("furrvi-custom.exe")) {
        return monitoring::StallReport::default();
    }
    latest_custom_log(&state).map(|p| monitoring::stall_report(&p, chrono::Utc::now())).unwrap_or_default()
}

/// Newest `runtime-*.log` of any custom build.
fn latest_custom_log(state: &AppState) -> Option<PathBuf> {
    let builds = state.cfg.lock().unwrap().custom_builds.clone();
    builds
        .iter()
        .filter_map(|b| std::fs::read_dir(crate::custom::logs_dir(b)).ok())
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("runtime-"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p)
}

/// The newest log of a tier when no launch from this session is being followed.
fn latest_log(layout: &InstallLayout, logs_dir: &Path, tier: Tier) -> (Option<PathBuf>, String) {
    match tier {
        Tier::Mid => {
            let prefix = launcher::probe::ScriptProbe::read(&layout.mid_launcher())
                .ok()
                .and_then(|p| p.run_prefix)
                .unwrap_or_else(|| "fox-strong3-impressed-3436-sm-".into());
            let dev = monitoring::latest_run(&layout.runs_dir(), &prefix).map(|d| d.join("runtime.log"));
            match newest([dev, player_logs(Tier::Mid).into_iter().next()]) {
                Some(p) => (Some(p), "latest MID run".into()),
                None => (monitoring::latest_capture(logs_dir, "mid"), "latest MID capture".into()),
            }
        }
        Tier::High => match high_play_log(layout) {
            Some(p) => (Some(p), "latest HIGH play log".into()),
            None => (monitoring::latest_capture(logs_dir, "high"), "latest HIGH capture".into()),
        },
    }
}

/// The newest of some log files (by last write).
fn newest(paths: impl IntoIterator<Item = Option<PathBuf>>) -> Option<PathBuf> {
    paths
        .into_iter()
        .flatten()
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p)
}

/// The host logs of the MID / HIGH builds the launcher installed, newest first: they live in the player's own
/// folder (`Launch-FurrVI.ps1`), not in the developer's run folders. MID: `%LOCALAPPDATA%\FurrVI\mid\logs\runtime-*.log`;
/// HIGH: `%LOCALAPPDATA%\FurrVI\high\profile\victory\logs\play-*.log`.
fn player_logs(tier: Tier) -> Vec<PathBuf> {
    let Some(base) = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("FurrVI")) else { return vec![] };
    match tier {
        Tier::Mid => crate::report::logs_in(&base.join(r"mid\logs"), "runtime-"),
        Tier::High => crate::report::logs_in(&base.join(r"high\profile\victory\logs"), "play-"),
    }
}

/// When a file was made (its last write when Windows can't tell).
fn created(p: &Path) -> Option<std::time::SystemTime> {
    let m = std::fs::metadata(p).ok()?;
    m.created().or_else(|_| m.modified()).ok()
}

/// The HIGH host writes its frame lines to `<$run>\profile\victory\logs\play-*.log`, not the console.
/// Every run FurrVI can report on, newest first: MID runs (`runtime.log`), HIGH play logs, MAX, ASTRA and VODKA
/// play logs and each custom build's runtime logs (up to 15 of each).
fn all_runs(state: &AppState) -> Vec<crate::report::RunInfo> {
    use crate::report::{info, logs_in};
    let layout = state.layout();
    let mut out = Vec::new();
    let prefix = launcher::probe::ScriptProbe::read(&layout.mid_launcher()).ok().and_then(|p| p.run_prefix).unwrap_or_else(|| "fox-strong3-impressed-3436-sm-".into());
    let mut mid: Vec<PathBuf> = std::fs::read_dir(layout.runs_dir())
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_name().to_string_lossy().strip_prefix(prefix.as_str()).and_then(|r| r.chars().next()).is_some_and(|c| c.is_ascii_digit()))
                .map(|e| e.path().join("runtime.log"))
                .filter(|p| p.is_file())
                .collect()
        })
        .unwrap_or_default();
    mid.sort();
    mid.reverse();
    out.extend(mid.into_iter().take(15).map(|p| info(&p, "mid", "MID")));
    if let Some(dir) = launcher::probe::ScriptProbe::read(&layout.high_launcher()).ok().and_then(|p| p.var("run").map(|r| Path::new(r).join(r"profile\victory\logs"))) {
        out.extend(logs_in(&dir, "play-").into_iter().take(15).map(|p| info(&p, "high", "HIGH")));
    }
    // the builds the launcher installed log into the player's own folder
    for (tier, key, label) in [(Tier::Mid, "mid", "MID"), (Tier::High, "high", "HIGH")] {
        let logs = player_logs(tier);
        // a start whose game never wrote its own log (it closed or was killed right away) still shows up, through
        // the launcher's capture of that start's console
        let newest_host = logs.iter().map(|p| p.as_path()).chain(out.iter().filter(|r| r.tier == key).map(|r| Path::new(&r.path))).filter_map(created).max();
        if let Some(cap) = monitoring::latest_capture(&state.logs_dir, key) {
            let late = match (created(&cap), newest_host) {
                (Some(c), Some(h)) => c > h + std::time::Duration::from_secs(60),
                (Some(_), None) => true,
                _ => false,
            };
            if late {
                out.push(info(&cap, key, &format!("{label} (launcher capture)")));
            }
        }
        out.extend(logs.into_iter().take(15).map(|p| info(&p, key, label)));
    }
    // MAX (Darner), ASTRA / POTATO (larp) and VODKA write their own play logs
    out.extend(crate::report::logs_in(&crate::darner::home().join("logs"), "darner-play-").into_iter().take(15).map(|p| info(&p, "max", "MAX")));
    for ed in crate::astra::Edition::ALL {
        out.extend(larp_play_logs(state, ed).into_iter().take(15).map(|p| info(&p, ed.key(), ed.label())));
    }
    out.extend(vodka_play_logs(state).into_iter().take(15).map(|p| info(&p, "vodka", "VODKA")));
    let builds = state.cfg.lock().unwrap().custom_builds.clone();
    for b in &builds {
        out.extend(logs_in(&crate::custom::logs_dir(b), "runtime-").into_iter().take(15).map(|p| info(&p, "custom", &b.name)));
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|r| seen.insert(r.path.to_ascii_lowercase()));
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

/// The Run page's list: the newest runs of every build.
#[tauri::command]
pub async fn runs_list(state: State<'_, AppState>) -> Result<Vec<crate::report::RunInfo>, String> {
    Ok(all_runs(&state))
}

/// A report for one listed run (only paths `runs_list` gives are read).
#[tauri::command]
pub async fn run_report(state: State<'_, AppState>, path: String) -> Result<crate::report::Report, String> {
    let all = all_runs(&state);
    let run = all.iter().find(|r| r.path == path).cloned().ok_or("That run is not in FurrVI's list.")?;
    let cfg_dir = state.config_dir.clone();
    tauri::async_runtime::spawn_blocking(move || crate::report::build(&run, &all, Some(&cfg_dir))).await.map_err(|e| e.to_string())?
}

/// Saves an exported report where the player chose (an .html file only).
#[tauri::command]
pub fn save_report_html(path: String, html: String) -> Result<String, String> {
    let p = PathBuf::from(&path);
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm")) {
        return Err("Reports are saved as .html files.".into());
    }
    std::fs::write(&p, html).map_err(|e| format!("Could not save {}: {e}", p.display()))?;
    Ok(p.display().to_string())
}

fn high_play_log(layout: &crate::paths::InstallLayout) -> Option<PathBuf> {
    let dev = launcher::probe::ScriptProbe::read(&layout.high_launcher())
        .ok()
        .and_then(|probe| monitoring::latest_play_log(&Path::new(probe.var("run")?).join(r"profile\victory\logs")));
    newest([dev, player_logs(Tier::High).into_iter().next()])
}

#[tauri::command]
pub fn monitor_poll(state: State<AppState>, tier: Tier, path: Option<String>, offset: Option<u64>) -> MonitorResponse {
    let (p, source) = match path {
        Some(p) => (Some(PathBuf::from(p)), "selected".to_string()),
        None => resolve_log(&state, tier),
    };
    let on_screen = on_screen_for(&state, tier, p.as_deref());
    let chunk = p.map(|p| monitoring::poll(&p, offset, 40));
    let summary = monitoring::summarize(chunk.as_ref().map(|c| c.samples.as_slice()).unwrap_or(&[]));
    MonitorResponse { chunk, source, summary, on_screen }
}

static FRAMEGEN_SCANS: once_cell::sync::Lazy<std::sync::Mutex<std::collections::HashMap<PathBuf, monitoring::FrameGenScan>>> = once_cell::sync::Lazy::new(Default::default);

/// The frame generators on top of the rendered rate for the log being watched.
fn on_screen_for(state: &AppState, tier: Tier, log: Option<&Path>) -> monitoring::OnScreen {
    let fg = log
        .map(|p| {
            let mut scans = FRAMEGEN_SCANS.lock().unwrap();
            let next = monitoring::scan_framegen(p, scans.get(p).unwrap_or(&Default::default()));
            scans.insert(p.to_path_buf(), next.clone());
            next
        })
        .unwrap_or_default();
    let (sm_setting, lossless, ov) = {
        let cfg = state.cfg.lock().unwrap();
        let g = if tier == Tier::High { &cfg.graphics.high } else { &cfg.graphics.mid };
        (g.smooth_motion, cfg.lossless.clone(), cfg.hardware_overrides.clone())
    };
    // MAX and ASTRA have no Graphics switch for it: the driver profile of their executable says
    let sm_setting = match log.and_then(log_build) {
        Some(build) => driver_smooth_motion(build),
        None => sm_setting,
    };
    // Smooth Motion runs only on cards that have it (RTX 40/50).
    let sm_card = state.hw.lock().unwrap().as_ref().map(|r| rules::capabilities(r, &ov).smooth_motion).unwrap_or(false);
    monitoring::on_screen(
        &fg,
        sm_setting && sm_card,
        crate::lossless::is_running().then(|| monitoring::LosslessNow {
            frame_generation: &lossless.frame_generation,
            mode: &lossless.lsfg_mode,
            multiplier: lossless.lsfg_multiplier,
            target: lossless.lsfg_target,
        }),
    )
}

#[derive(Serialize)]
pub struct LogRef {
    pub path: String,
    pub source: String,
}

#[tauri::command]
pub fn current_log_path(state: State<AppState>, tier: Tier) -> Option<LogRef> {
    let (p, source) = resolve_log(&state, tier);
    p.map(|p| LogRef { path: p.display().to_string(), source })
}

/// Opens a folder in Explorer, or selects a file in it. Only existing paths are opened.
#[tauri::command]
pub fn open_path(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(format!("{path} does not exist."));
    }
    let mut cmd = std::process::Command::new("explorer.exe");
    if p.is_dir() {
        cmd.arg(&p);
    } else {
        cmd.arg(format!("/select,{}", p.display()));
    }
    cmd.spawn().map(|_| ()).map_err(|e| format!("Could not open Explorer: {e}"))
}

/// Closes and reopens the launcher (Settings → Language: Save and restart).
#[tauri::command]
pub fn restart_launcher(app: tauri::AppHandle) {
    app.restart();
}

/// Where a custom theme's picture lives: `<config>\themes\<id>.txt`, the picture as a data URL (the launcher shrinks
/// it to WebP before saving). Ids are short and plain, so a name can never reach outside that folder.
fn custom_theme_file(config_dir: &Path, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || id.len() > 40 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Unknown theme".into());
    }
    Ok(config_dir.join("themes").join(format!("{id}.txt")))
}

/// Saves a custom theme's picture (Settings → Themes → Upload image).
#[tauri::command]
pub fn custom_theme_save(state: State<AppState>, id: String, image: String) -> Result<(), String> {
    if !image.starts_with("data:image/") || image.len() > 24 * 1024 * 1024 {
        return Err("That picture can't be used".into());
    }
    let file = custom_theme_file(&state.config_dir, &id)?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&file, image).map_err(|e| e.to_string())
}

/// A custom theme's picture as a data URL (None when the file is gone).
#[tauri::command]
pub fn custom_theme_read(state: State<AppState>, id: String) -> Result<Option<String>, String> {
    let file = custom_theme_file(&state.config_dir, &id)?;
    Ok(std::fs::read_to_string(file).ok())
}

/// Deletes a custom theme's picture (its ⋯ menu → Delete).
#[tauri::command]
pub fn custom_theme_delete(state: State<AppState>, id: String) -> Result<(), String> {
    let file = custom_theme_file(&state.config_dir, &id)?;
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// The bytes of a picture the player picked for a theme (the file dialog gives a path, the webview shrinks it to
/// WebP before `custom_theme_save` keeps it). Only image extensions are read.
#[tauri::command]
pub fn read_image_bytes(path: String) -> Result<tauri::ipc::Response, String> {
    let ext = Path::new(&path).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp") {
        return Err("Not a picture (PNG, JPG, WebP, GIF or BMP)".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    Ok(tauri::ipc::Response::new(bytes))
}

/// Opens one of the launcher’s fixed, user-requested product links in the default browser.
#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    const ALLOWED: [&str; 3] = [
        "https://github.com/Orbmu2k/nvidiaProfileInspector",
        "https://store.steampowered.com/app/993090/Lossless_Scaling/",
        // the sidebar's "Join us on Discord"
        "https://discord.gg/furrVI",
    ];
    // Multiplayer's Tailscale setup: the download page, the machines (share) page and Tailscale's sign-in links
    const TAILSCALE: [&str; 3] = ["https://tailscale.com/download/windows", "https://login.tailscale.com/admin/machines", "https://login.tailscale.com/admin/users"];
    let ts_login = url.starts_with("https://login.tailscale.com/a/") && url[30..].chars().all(|c| c.is_ascii_alphanumeric());
    if !ALLOWED.contains(&url.as_str()) && !TAILSCALE.contains(&url.as_str()) && !ts_login {
        return Err("This external link is not on FurrVI’s allowlist.".into());
    }
    std::process::Command::new("explorer.exe")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open the link: {e}"))
}

const NVPI_EXE_NAMES: [&str; 2] = ["nvidiaProfileInspector.exe", "NVPI-R.exe"];

fn search_nvpi(root: &Path, depth: usize, budget: &mut usize) -> Option<PathBuf> {
    for exe in NVPI_EXE_NAMES {
        let candidate = root.join(exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if depth == 0 || *budget == 0 {
        return None;
    }
    // Folders that look like NVPI first, so a deep copy is found before the budget runs out.
    let mut entries: Vec<_> = std::fs::read_dir(root).ok()?.flatten().collect();
    entries.sort_by_key(|e| {
        let n = e.file_name().to_string_lossy().to_ascii_lowercase();
        !(n.contains("nvpi") || n.contains("inspector") || n.contains("revamped"))
    });
    for entry in entries {
        *budget -= 1;
        if *budget == 0 {
            return None;
        }
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name.starts_with('.')
            || matches!(
                name.as_str(),
                "node_modules" | "target" | "windowsapps" | "$recycle.bin" | "windows" | "programdata" | "system volume information" | "steamlibrary" | "steamapps"
            )
            || name.starts_with("found.")
        {
            continue;
        }
        if let Some(found) = search_nvpi(&path, depth - 1, budget) {
            return Some(found);
        }
    }
    None
}

fn find_nvpi_executable() -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        roots.extend([
            profile.join(r"Downloads\GTA"),
            profile.join("Downloads"),
            profile.join("Desktop"),
            profile.join("Documents"),
        ]);
    }
    for key in ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(path) = std::env::var_os(key).map(PathBuf::from) {
            roots.push(path.clone());
            if key == "LOCALAPPDATA" {
                roots.push(path.join("Programs"));
            }
        }
    }
    // NVIDIA Profile Inspector is often a portable archive extracted anywhere on a secondary
    // disk, so include each mounted drive after the likely user and program folders.
    for letter in b'C'..=b'Z' {
        let drive = PathBuf::from(format!("{}:\\", letter as char));
        if drive.is_dir() {
            roots.extend([
                drive.clone(),
                drive.join("Downloads"),
                drive.join("Tools"),
                drive.join("Apps"),
                drive.join("Programs"),
                drive.join("NVIDIA Profile Inspector"),
                drive.join("Games"),
            ]);
        }
    }
    roots.dedup();
    let deep: Vec<PathBuf> = std::env::var_os("USERPROFILE").map(PathBuf::from).map(|p| vec![p.join(r"Downloads\GTA"), p.join("Downloads")]).unwrap_or_default();
    for root in roots {
        let mut budget = 15_000;
        // Portable copies sit deep in download folders (e.g. GTA\...\NVPI-R\NVPI Revamped App).
        let depth = if deep.contains(&root) { 6 } else { 3 };
        if let Some(path) = search_nvpi(&root, depth, &mut budget) {
            return Some(path);
        }
    }
    None
}

fn valid_nvpi_path(path: &Path) -> bool {
    path.is_file()
        && path.file_name().is_some_and(|name| NVPI_EXE_NAMES.iter().any(|exe| name.to_string_lossy().eq_ignore_ascii_case(exe)))
}

fn saved_nvpi_path(state: &AppState) -> Option<PathBuf> {
    let path_file = state.store.path().parent()?.join("nvidia-profile-inspector.path");
    let path = PathBuf::from(std::fs::read_to_string(path_file).ok()?.trim());
    valid_nvpi_path(&path).then_some(path)
}

/// Returns NVIDIA Profile Inspector's saved or automatically detected executable path.
#[tauri::command]
pub async fn nvidia_profile_inspector_path(state: State<'_, AppState>) -> Result<Option<String>, String> {
    if let Some(path) = saved_nvpi_path(&state) {
        return Ok(Some(path.display().to_string()));
    }
    let path = tauri::async_runtime::spawn_blocking(find_nvpi_executable).await.map_err(|e| e.to_string())?;
    Ok(path.map(|path| path.display().to_string()))
}

/// Saves a user-selected portable NVPI executable for reliable detection on future launches.
#[tauri::command]
pub fn set_nvidia_profile_inspector_path(state: State<AppState>, path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    if !valid_nvpi_path(&path) {
        return Err(format!("Select {0} or {1}.", NVPI_EXE_NAMES[0], NVPI_EXE_NAMES[1]));
    }
    let file = state.store.path().parent().ok_or_else(|| "Could not find FurrVI's configuration folder.".to_string())?.join("nvidia-profile-inspector.path");
    std::fs::write(&file, path.display().to_string()).map_err(|e| format!("Could not save the NVPI location: {e}"))
}

/// Launches the saved or automatically detected NVIDIA Profile Inspector executable.
#[tauri::command]
pub fn open_nvidia_profile_inspector(path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    if !valid_nvpi_path(&path) {
        return Err("The NVIDIA Profile Inspector executable is missing or invalid. Use Locate to choose it again.".into());
    }
    std::process::Command::new(&path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not launch {}: {e}", path.display()))
}

/// FurrVI's Smooth Motion preset as an NVIDIA Profile Inspector import: per build exe, Smooth
/// Motion on/off, all APIs (DX12, DX11, Vulkan) and the debug bars off (no edge flicker).
pub fn smooth_motion_nip(on: bool) -> String {
    smooth_motion_nip_for(on, &crate::nvidia_drs::BUILD_EXES)
}

/// The preset for some builds: (key, executable) pairs.
pub fn smooth_motion_nip_for(on: bool, builds: &[(&str, &str)]) -> String {
    let profile = |tier: &str, exe: &str| {
        format!(
            "  <Profile>\r\n    <ProfileName>FurrVI {tier} - Smooth Motion No Edge Bars</ProfileName>\r\n    <Executeables>\r\n      <string>{exe}</string>\r\n    </Executeables>\r\n    <Settings>\r\n{}    </Settings>\r\n  </Profile>\r\n",
            [(crate::nvidia_drs::SM_ENABLE, on as u32), (crate::nvidia_drs::SM_APIS, crate::nvidia_drs::SM_APIS_ALL), (crate::nvidia_drs::SM_DEBUG_BARS, 0)]
                .iter()
                .map(|(id, v)| format!("      <ProfileSetting>\r\n        <SettingNameInfo />\r\n        <SettingID>{id}</SettingID>\r\n        <SettingValue>{v}</SettingValue>\r\n        <ValueType>Dword</ValueType>\r\n      </ProfileSetting>\r\n"))
                .collect::<String>()
        )
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-16\"?>\r\n<ArrayOfProfile>\r\n{}</ArrayOfProfile>\r\n",
        builds.iter().map(|(key, exe)| profile(&key.to_uppercase(), exe)).collect::<String>()
    )
}

/// Imports the preset through NVPI (Windows asks for administrator rights once), waits for it,
/// then reads the driver profiles back so the result shows what the driver kept.
#[tauri::command]
pub async fn nvpi_apply_preset(state: State<'_, AppState>, on: bool, builds: Option<Vec<String>>) -> Result<Vec<crate::nvidia_drs::SmoothMotionProfile>, String> {
    let builds = chosen_builds(builds)?;
    let nvpi = match saved_nvpi_path(&state) {
        Some(p) => p,
        None => tauri::async_runtime::spawn_blocking(find_nvpi_executable).await.map_err(|e| e.to_string())?.ok_or("NVIDIA Profile Inspector was not found. Use Locate.")?,
    };
    let dir = state.config_dir.join("nvpi");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let names: Vec<&str> = builds.iter().map(|(k, _)| *k).collect();
    let nip = dir.join(format!("FurrVI-SmoothMotion-{}-{}.nip", names.join("-").to_uppercase(), if on { "ON" } else { "OFF" }));
    let text = smooth_motion_nip_for(on, &builds);
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    std::fs::write(&nip, bytes).map_err(|e| format!("Could not write {}: {e}", nip.display()))?;
    run_nvpi_import(nvpi, nip).await?;
    Ok(crate::nvidia_drs::inspect_profiles())
}

/// Smooth Motion set up without NVIDIA Profile Inspector: FurrVI's profile for MID, HIGH and custom builds
/// written straight into the driver: Smooth Motion on, every API allowed, edge bars off.
#[tauri::command]
pub async fn smooth_motion_set_up_direct(builds: Option<Vec<String>>) -> Result<Vec<crate::nvidia_drs::SmoothMotionProfile>, String> {
    let builds = chosen_builds(builds)?;
    tauri::async_runtime::spawn_blocking(move || {
        for (tier, exe) in builds {
            crate::nvidia_drs::set_up_smooth_motion(tier, exe, Some(true))?;
        }
        Ok::<_, String>(crate::nvidia_drs::inspect_profiles())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The builds a Smooth Motion preset is for: the ones named (high, max, astra, custom, mid), or every build.
fn chosen_builds(builds: Option<Vec<String>>) -> Result<Vec<(&'static str, &'static str)>, String> {
    let Some(names) = builds.filter(|b| !b.is_empty()) else { return Ok(crate::nvidia_drs::BUILD_EXES.to_vec()) };
    names
        .iter()
        .map(|n| crate::nvidia_drs::BUILD_EXES.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).copied().ok_or_else(|| format!("Unknown build: {n}")))
        .collect()
}

/// Merges a .nip into the driver through NVPI, silently, and waits for it (30 s at most).
async fn run_nvpi_import(nvpi: PathBuf, nip: PathBuf) -> Result<(), String> {
    let args = format!("-silentImport -mergeImport \"{}\"", nip.display());
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        // NVPI's manifest asks for administrator rights; ShellExecute shows the prompt.
        let status = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg(format!(
                "$p = Start-Process -FilePath '{}' -ArgumentList '{}' -PassThru -WindowStyle Hidden; if (-not $p.WaitForExit(30000)) {{ exit 2 }}",
                nvpi.display().to_string().replace('\'', "''"),
                args.replace('\'', "''")
            ))
            .status()
            .map_err(|e| e.to_string())?;
        match status.code() {
            Some(0) => Ok(()),
            Some(2) => Err("NVIDIA Profile Inspector did not finish within 30 s.".into()),
            _ => Err("NVIDIA Profile Inspector did not run (was the administrator prompt declined?).".into()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

fn read_nip(path: &str, targets: &[String]) -> Result<crate::nip::NipPreview, String> {
    let p = Path::new(path);
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("nip")) {
        return Err("Pick a .nip file (an NVIDIA Profile Inspector export).".into());
    }
    let bytes = std::fs::read(p).map_err(|e| format!("Could not read {}: {e}", p.display()))?;
    crate::nip::parse(&crate::nip::decode(&bytes)?, targets)
}

/// What a player's .nip would change, read and checked but not applied.
#[tauri::command]
pub fn nvpi_preview_import(path: String, targets: Option<Vec<String>>) -> Result<crate::nip::NipPreview, String> {
    read_nip(&path, &targets.unwrap_or_default())
}

/// Applies a player's .nip: the checked profiles are written out in FurrVI's own form (FurrVI's game
/// executables only, into FurrVI's profiles), merged through NVPI, and the driver is read back.
#[tauri::command]
pub async fn nvpi_import_profile(state: State<'_, AppState>, path: String, targets: Option<Vec<String>>) -> Result<Vec<crate::nvidia_drs::SmoothMotionProfile>, String> {
    let profiles = read_nip(&path, &targets.unwrap_or_default())?.profiles;
    if profiles.is_empty() {
        return Err("Nothing in this file is for a FurrVI build. Pick which build its settings should go to.".into());
    }
    let nvpi = match saved_nvpi_path(&state) {
        Some(p) => p,
        None => tauri::async_runtime::spawn_blocking(find_nvpi_executable).await.map_err(|e| e.to_string())?.ok_or("NVIDIA Profile Inspector was not found. Use Locate.")?,
    };
    let dir = state.config_dir.join("nvpi");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // kept, so what was applied can be looked at later
    let nip = dir.join(format!("FurrVI-imported-{}.nip", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    std::fs::write(&nip, crate::nip::render(&profiles)).map_err(|e| format!("Could not write {}: {e}", nip.display()))?;
    run_nvpi_import(nvpi, nip).await?;
    Ok(crate::nvidia_drs::inspect_profiles())
}

/// Whether FurrVI runs with administrator rights (some actions need them).
#[tauri::command]
pub fn is_elevated() -> bool {
    crate::processes::is_elevated()
}

/// Reads the active driver profiles for the MID and HIGH executables without changing them.
#[tauri::command]
pub fn nvidia_smooth_motion_status(state: State<AppState>) -> Result<Vec<crate::nvidia_drs::SmoothMotionProfile>, String> {
    use std::io::Write;
    let profiles = crate::nvidia_drs::inspect_profiles();
    std::fs::create_dir_all(&state.logs_dir).map_err(|e| format!("Could not create diagnostic log folder: {e}"))?;
    let path = state.logs_dir.join("smooth-motion-diagnostics.log");
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    writeln!(file, "\n=== {} Graphics profile check ===", chrono::Local::now().to_rfc3339()).map_err(|e| e.to_string())?;
    for profile in &profiles {
        writeln!(file, "{} {}", profile.tier, profile.executable).map_err(|e| e.to_string())?;
        for line in &profile.diagnostics { writeln!(file, "  {line}").map_err(|e| e.to_string())?; }
    }
    Ok(profiles)
}

#[tauri::command]
pub fn logs_folder(state: State<AppState>, tier: Tier) -> String {
    match resolve_log(&state, tier).0.and_then(|p| p.parent().map(Path::to_path_buf)) {
        Some(d) if d.is_dir() => d.display().to_string(),
        _ => state.layout().runs_dir().display().to_string(),
    }
}

/// Whether FurrVI starts with Windows (and whether the entry points at this executable).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Autostart {
    pub enabled: bool,
    pub current_exe: bool,
}

#[tauri::command]
pub fn get_autostart() -> Autostart {
    let exe = std::env::current_exe().ok();
    match crate::autostart::get() {
        Some(v) => Autostart { enabled: true, current_exe: exe.map(|e| v == crate::autostart::command_line(&e)).unwrap_or(false) },
        None => Autostart { enabled: false, current_exe: false },
    }
}

#[tauri::command]
pub fn set_autostart(enabled: bool) -> Result<Autostart, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    crate::autostart::set(enabled, &exe)?;
    Ok(get_autostart())
}

// ---- saves ---------------------------------------------------------------------------------

/// MID's seed run `data` folder (`$runsDir\<-SeedRun default>\data`), copied into every MID run.
fn mid_seed_data(layout: &InstallLayout) -> Option<PathBuf> {
    let p = launcher::probe::ScriptProbe::read(&layout.mid_launcher()).ok()?;
    let runs = p.var("runsDir").map(PathBuf::from).unwrap_or_else(|| layout.runs_dir());
    let seed = p.param("SeedRun")?.default.clone()?;
    Some(runs.join(seed).join("data"))
}

/// HIGH plays straight from `$run\data`.
fn high_data(layout: &InstallLayout) -> Option<PathBuf> {
    let p = launcher::probe::ScriptProbe::read(&layout.high_launcher()).ok()?;
    Some(PathBuf::from(p.var("run")?).join("data"))
}

/// Where an installed MID / HIGH build (setup or Download) keeps the player's data: its
/// `Launch-FurrVI.ps1` plays from `%LOCALAPPDATA%\FurrVI\<tier>\data` directly.
fn player_data(tier: Tier) -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
    Some(base.join("FurrVI").join(crate::tierbuild::tier_name(tier)).join("data"))
}

/// The save folder of a tier: the installed build's when there is one, else the developer scripts'.
fn tier_save_data(state: &AppState, tier: Tier) -> Option<PathBuf> {
    let cfg = state.cfg.lock().unwrap().clone();
    if crate::tierbuild::downloaded(&cfg, tier).is_some() {
        return player_data(tier);
    }
    let layout = state.layout();
    match tier {
        Tier::Mid => mid_seed_data(&layout),
        Tier::High => high_data(&layout),
    }
}

fn save_target(state: &AppState, target: &str) -> Result<(PathBuf, String), String> {
    match target {
        "mid" => tier_save_data(state, Tier::Mid).map(|d| (d, "MID".into())).ok_or_else(|| "No MID build is installed.".into()),
        "high" => tier_save_data(state, Tier::High).map(|d| (d, "HIGH".into())).ok_or_else(|| "No HIGH build is installed.".into()),
        // MAX (Darner), ASTRA (larp) and VODKA play from their own data folders, which carry over between sessions
        "max" => Ok((crate::darner::home().join("data"), "MAX".into())),
        "astra" => Ok((astra_save_data(state, crate::astra::Edition::Astra), "ASTRA".into())),
        "potato" => Ok((astra_save_data(state, crate::astra::Edition::Potato), "POTATO".into())),
        "vodka" => {
            let cfg = state.cfg.lock().unwrap().clone();
            Ok((crate::vodka::resolved(&crate::vodka::load(&state.config_dir), &cfg).data, "VODKA".into()))
        }
        t => {
            let id = t.strip_prefix("custom:").ok_or("Unknown save target.")?;
            let cfg = state.cfg.lock().unwrap();
            let b = cfg.custom_builds.iter().find(|b| b.id == id).ok_or("Unknown custom build.")?;
            Ok((crate::custom::data_dir(b), b.name.clone()))
        }
    }
}

/// ASTRA's (or POTATO's) save folder: <its cache/saves/logs folder>\data (LARP_DATA_DIR).
fn astra_save_data(state: &AppState, ed: crate::astra::Edition) -> PathBuf {
    let cfg = state.cfg.lock().unwrap().clone();
    crate::astra::resolved(&crate::astra::load(&state.config_dir, ed), &cfg, ed).root.join("data")
}

/// A save location's data folder, including the read-only "last MID session" as a source.
fn save_source(state: &AppState, id: &str) -> Result<PathBuf, String> {
    if id == "mid-latest" {
        let layout = state.layout();
        let prefix = launcher::probe::ScriptProbe::read(&layout.mid_launcher()).ok().and_then(|p| p.run_prefix).unwrap_or_else(|| "fox-strong3-impressed-3436-sm-".into());
        return monitoring::latest_run(&layout.runs_dir(), &prefix).map(|r| r.join("data")).ok_or_else(|| "No MID session found.".into());
    }
    save_target(state, id).map(|(d, _)| d)
}

fn saves_unlocked(state: &AppState) -> Result<(), String> {
    if !processes::list_game_processes().is_empty() || state.launcher_busy() {
        return Err("Close the game first: it writes its saves while it runs.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn saves_backups(state: State<AppState>) -> Vec<crate::saves::SaveBackup> {
    crate::saves::list_backups(&state.config_dir.join("save-backups"))
}

#[tauri::command]
pub fn saves_backup(state: State<AppState>, target: String) -> Result<String, String> {
    let (data, _) = save_target(&state, &target)?;
    crate::saves::backup(&data, &state.config_dir.join("save-backups"), &target)
}

#[tauri::command]
pub fn saves_copy_slot(state: State<AppState>, source: String, slot: String, target: String) -> Result<crate::saves::ImportResult, String> {
    saves_unlocked(&state)?;
    let from = save_source(&state, &source)?;
    let (to, _) = save_target(&state, &target)?;
    crate::saves::copy_slot(&from, &slot, &to, &state.config_dir.join("save-backups"), &target)
}

#[tauri::command]
pub fn saves_remove_slot(state: State<AppState>, target: String, slot: String) -> Result<String, String> {
    saves_unlocked(&state)?;
    let (data, _) = save_target(&state, &target)?;
    crate::saves::remove_slot(&data, &slot, &state.config_dir.join("save-backups"), &target)
}

/// Reads one story save slot (read only): money, ledger balances and header facts. The save cipher
/// comes from the package's own `game_scarlett_master.exe` and only build 1.0.2.1 is accepted.
#[tauri::command]
pub async fn saves_inspect(state: State<'_, AppState>, location: String, slot: String) -> Result<crate::saves::inspect::SaveInspection, String> {
    let data = save_source(&state, &location)?;
    let exe = state.layout().package_dir.join("game_scarlett_master.exe");
    tauri::async_runtime::spawn_blocking(move || {
        let dir = crate::saves::slot_path(&data, &slot)?;
        let cipher = crate::saves::inspect::SaveCipher::from_exe(&exe)?;
        crate::saves::inspect::inspect_slot(&cipher, &dir)
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---- save editor -----------------------------------------------------------------------------

struct EditorSlot {
    dir: PathBuf,
    revision: u32,
    data: Vec<u8>,
    blob1: Option<Vec<u8>>,
    cipher: crate::saves::inspect::SaveCipher,
    keys: Result<crate::saves::edit::SignKeys, String>,
}

fn editor_slot(state: &AppState, location: &str, slot: &str) -> Result<(PathBuf, impl FnOnce() -> Result<EditorSlot, String>), String> {
    let data_dir = save_source(state, location)?;
    let package = state.layout().package_dir;
    let key_dirs = vec![package.clone(), state.config_dir.clone()];
    let slot = slot.to_string();
    let dd = data_dir.clone();
    Ok((data_dir, move || {
        let dir = crate::saves::slot_path(&dd, &slot)?;
        let revision = crate::saves::edit::latest_revision(&dir)?;
        let v = dir.join(format!("v{revision}"));
        let data = std::fs::read(v.join("0")).map_err(|e| format!("Could not read the save: {e}"))?;
        let blob1 = std::fs::read(v.join("1")).ok();
        let cipher = crate::saves::inspect::SaveCipher::from_exe(&package.join("game_scarlett_master.exe"))?;
        let keys = crate::saves::edit::SignKeys::find(&key_dirs);
        Ok(EditorSlot { dir, revision, data, blob1, cipher, keys })
    }))
}

/// Opens a story save for the editor: money, world, inventory and whether it can be written.
#[tauri::command]
pub async fn saves_editor_open(state: State<'_, AppState>, location: String, slot: String) -> Result<crate::saves::edit::EditorState, String> {
    let (_, load) = editor_slot(&state, &location, &slot)?;
    tauri::async_runtime::spawn_blocking(move || {
        let s = load()?;
        let o = crate::saves::edit::open(&s.cipher, s.keys.as_ref().ok(), &s.data)?;
        crate::saves::edit::state(&slot, s.revision, &s.data, s.blob1.as_deref(), &o, s.keys.as_ref().map_err(|e| e.clone()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// One section's JSON text (Advanced view).
#[tauri::command]
pub async fn saves_editor_section(state: State<'_, AppState>, location: String, slot: String, section: String) -> Result<String, String> {
    let (_, load) = editor_slot(&state, &location, &slot)?;
    tauri::async_runtime::spawn_blocking(move || {
        let s = load()?;
        let o = crate::saves::edit::open(&s.cipher, None, &s.data)?;
        crate::saves::edit::section_text(&o.jsav, &section)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What the save editor's garage can add or swap to: road vehicle models and the kits the game defines for them.
#[tauri::command]
pub fn saves_garage_catalog() -> crate::saves::edit::garage::Catalog {
    crate::saves::edit::garage::choices()
}

/// Stats of one save matching a name, a hash or (empty) every stat that isn't zero.
#[tauri::command]
pub async fn saves_editor_stats(state: State<'_, AppState>, location: String, slot: String, query: String, owner: Option<i64>) -> Result<crate::saves::edit::extra::StatPage, String> {
    let (_, load) = editor_slot(&state, &location, &slot)?;
    tauri::async_runtime::spawn_blocking(move || {
        let s = load()?;
        let o = crate::saves::edit::open(&s.cipher, None, &s.data)?;
        crate::saves::edit::extra::stat_rows(&o.jsav, &query, owner, 400)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePlace {
    pub slot: String,
    pub label: String,
    pub character: u32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Where each story save of a build loads in: places to send a save to.
#[tauri::command]
pub async fn saves_editor_places(state: State<'_, AppState>, location: String) -> Result<Vec<SavePlace>, String> {
    let data_dir = save_source(&state, &location)?;
    let exe = state.layout().package_dir.join("game_scarlett_master.exe");
    tauri::async_runtime::spawn_blocking(move || {
        use crate::saves::edit;
        let cipher = crate::saves::inspect::SaveCipher::from_exe(&exe)?;
        let Some(container) = crate::saves::find_container(&data_dir) else { return Ok(vec![]) };
        let mut out = Vec::new();
        for s in crate::saves::list_slots(&container).into_iter().filter(|s| s.kind == "save") {
            let Ok(dir) = crate::saves::slot_path(&data_dir, &s.folder) else { continue };
            let Ok(rev) = edit::latest_revision(&dir) else { continue };
            let Ok(data) = std::fs::read(dir.join(format!("v{rev}")).join("0")) else { continue };
            let Ok(o) = edit::open(&cipher, None, &data) else { continue };
            let Ok(j) = edit::Jsav::load(&o.jsav) else { continue };
            let Ok(p) = edit::extra::position(&j) else { continue };
            out.push(SavePlace { slot: s.folder.clone(), label: s.label.clone(), character: p.character, x: p.x, y: p.y, z: p.z });
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveEditResult {
    pub revision: u32,
    pub backup: String,
    pub changes: Vec<String>,
}

/// Applies edits to a story save: backs the build's saves up, rewrites the slot as the game writes it (signed,
/// checked by reading it back) and commits it as the slot's next revision.
#[tauri::command]
pub async fn saves_editor_apply(state: State<'_, AppState>, location: String, slot: String, edits: crate::saves::edit::EditRequest) -> Result<SaveEditResult, String> {
    saves_unlocked(&state)?;
    let (data_dir, load) = editor_slot(&state, &location, &slot)?;
    let backups = state.config_dir.join("save-backups");
    tauri::async_runtime::spawn_blocking(move || {
        use crate::saves::edit;
        let s = load()?;
        let keys = s.keys.map_err(|e| e.to_string())?;
        let o = edit::open(&s.cipher, Some(&keys), &s.data)?;
        let st = edit::state(&slot, s.revision, &s.data, s.blob1.as_deref(), &o, Ok(&keys))?;
        if let Some(why) = st.write_blocker {
            return Err(why);
        }
        let (jsav, changes) = edit::apply(&o.jsav, &edits)?;
        if changes.is_empty() {
            return Err("Nothing to change: the save already holds these values.".into());
        }
        let sealed = edit::seal(&s.cipher, &keys, &o.header, &jsav)?;
        let back = edit::open(&s.cipher, Some(&keys), &sealed)?;
        if back.jsav != jsav || back.tag_ok != Some(true) {
            return Err("Internal error: the rewritten save did not read back; nothing was written.".into());
        }
        let backup = crate::saves::backup(&data_dir, &backups, &location)?;
        let revision = edit::commit(&s.dir, &sealed)?;
        Ok(SaveEditResult { revision, backup, changes })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Puts a FurrVI backup back into a build (its current saves are backed up first).
#[tauri::command]
pub fn saves_restore(state: State<AppState>, backup: String, target: String) -> Result<crate::saves::ImportResult, String> {
    saves_unlocked(&state)?;
    let root = state.config_dir.join("save-backups");
    let dir = root.join(&backup);
    if backup.contains(['\\', '/']) || backup.contains("..") || !dir.is_dir() {
        return Err("Unknown backup.".into());
    }
    let (data, _) = save_target(&state, &target)?;
    crate::saves::import(&dir, &data, &root, &target)
}

#[tauri::command]
pub fn saves_list(state: State<AppState>) -> Vec<crate::saves::SaveLocation> {
    use crate::saves::location;
    let layout = state.layout();
    let cfg = state.cfg.lock().unwrap().clone();
    let mut v = Vec::new();
    // an installed MID / HIGH build (setup or Download) plays from %LOCALAPPDATA%\FurrVI\<tier>\data
    let installed = |t: Tier| crate::tierbuild::downloaded(&cfg, t).is_some();
    if installed(Tier::Mid) {
        if let Some(d) = player_data(Tier::Mid) {
            v.push(location("mid", "MID", "MID plays from this folder directly, so its progress carries over between sessions.", &d, true));
        }
    } else {
        if let Some(d) = mid_seed_data(&layout) {
            v.push(location("mid", "MID", "MID copies this seed save into every new run, so it is the save MID starts from. Progress made in a MID session stays in that run's folder.", &d, true));
        }
        let prefix = launcher::probe::ScriptProbe::read(&layout.mid_launcher()).ok().and_then(|p| p.run_prefix).unwrap_or_else(|| "fox-strong3-impressed-3436-sm-".into());
        if let Some(run) = monitoring::latest_run(&layout.runs_dir(), &prefix) {
            v.push(location("mid-latest", "Last MID session", "Your progress from the latest MID session. Copy it to MID to continue from it next time.", &run.join("data"), false));
        }
    }
    let high = if installed(Tier::High) { player_data(Tier::High) } else { high_data(&layout) };
    if let Some(d) = high {
        v.push(location("high", "HIGH", "HIGH plays from this folder directly, so its progress carries over between sessions.", &d, true));
    }
    let max = crate::darner::home().join("data");
    if max.is_dir() {
        v.push(location("max", "MAX", "MAX plays from this folder directly, so its progress carries over between sessions.", &max, true));
    }
    let astra = astra_save_data(&state, crate::astra::Edition::Astra);
    if astra.is_dir() {
        v.push(location("astra", "ASTRA", "ASTRA plays from this folder directly; its first start copies MAX's save here.", &astra, true));
    }
    let potato = astra_save_data(&state, crate::astra::Edition::Potato);
    if potato.is_dir() {
        v.push(location("potato", "POTATO", "POTATO plays from this folder directly; its first start copies ASTRA's save here (else MAX's).", &potato, true));
    }
    let vodka = crate::vodka::resolved(&crate::vodka::load(&state.config_dir), &cfg).data;
    if vodka.is_dir() {
        v.push(location("vodka", "VODKA", "VODKA plays from this folder directly, so its progress carries over between sessions.", &vodka, true));
    }
    for b in state.cfg.lock().unwrap().custom_builds.iter() {
        v.push(location(&format!("custom:{}", b.id), &b.name, "Starts from MID's save on its first launch, then keeps its own progress.", &crate::custom::data_dir(b), true));
    }
    v
}

#[tauri::command]
pub fn saves_import(state: State<AppState>, source: String, target: String) -> Result<crate::saves::ImportResult, String> {
    if !processes::list_game_processes().is_empty() || state.launcher_busy() {
        return Err("Close the game first: it writes its saves while it runs.".into());
    }
    let (data, _) = save_target(&state, &target)?;
    crate::saves::import(Path::new(&source), &data, &state.config_dir.join("save-backups"), &target)
}

// ---- custom builds -------------------------------------------------------------------------

fn custom_statuses(state: &AppState) -> Vec<crate::custom::CustomStatus> {
    let builds = state.cfg.lock().unwrap().custom_builds.clone();
    let jobs = state.custom_jobs.lock().unwrap();
    builds.iter().map(|b| crate::custom::status(b, jobs.get(&b.id))).collect()
}

#[tauri::command]
pub fn custom_list(state: State<AppState>) -> Vec<crate::custom::CustomStatus> {
    custom_statuses(&state)
}

// ---- shader pre-compiling -----------------------------------------------------------------

/// A build shaders can be pre-compiled for, and how that stands.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShaderTarget {
    /// "mid", "high" or "custom:<id>"
    pub key: String,
    pub label: String,
    /// Installed (or built) and its host has the `shaders` command.
    pub supported: bool,
    pub reason: Option<String>,
    pub job: Option<crate::shaders::JobState>,
    pub last: Option<crate::shaders::Marker>,
    /// The last pre-compile was for this very build (not an older version).
    pub current: bool,
}

fn tier_runtime(cfg: &crate::config::AppConfig, tier: Tier) -> Option<PathBuf> {
    crate::tierbuild::downloaded(cfg, tier).map(|d| d.join("bin").join(format!("furrvi-{}.exe", crate::tierbuild::tier_name(tier))))
}

/// Where HIGH's `play` keeps its logs and the F1 menu's settings (Launch-FurrVI.ps1 points LOCALAPPDATA there).
fn high_play_home() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("FurrVI").join("high").join("profile").join("victory"))
}

fn shader_target(state: &AppState, key: &str) -> Result<(String, Option<PathBuf>, Option<String>), String> {
    let cfg = state.cfg.lock().unwrap().clone();
    // MID / HIGH: the host the Play button starts: a downloaded build's, else the tier's own launch script's
    // (a developer's or modified build); its script must take -DryRun (the start's settings without starting)
    let tier_host = |tier: Tier| -> (Option<PathBuf>, Option<String>) {
        if let Some(r) = tier_runtime(&cfg, tier) {
            return (Some(r), None);
        }
        let plan = plan_for(state, tier);
        let host = plan.host_exe.map(PathBuf::from);
        let dry = std::fs::read_to_string(&plan.script).map(|t| t.contains("$DryRun")).unwrap_or(false);
        let why = (host.is_some() && !dry).then(|| "This build's launch script has no -DryRun switch, which pre-compiling needs (the start's settings without starting).".to_string());
        (host, why)
    };
    let mut script_reason = None;
    let (label, runtime) = match key {
        "mid" => {
            let (r, why) = tier_host(Tier::Mid);
            script_reason = why;
            ("FurrVI MID".to_string(), r)
        }
        "high" => {
            let (r, why) = tier_host(Tier::High);
            script_reason = why;
            ("FurrVI HIGH".to_string(), r)
        }
        crate::darner::SHADER_KEY => {
            let p = crate::darner::load(&state.config_dir);
            let (exe, _, _) = crate::darner::resolved(&p, &crate::darner::found(&cfg));
            ("furrVI MAX".to_string(), exe.is_file().then_some(exe))
        }
        crate::astra::SHADER_KEY | crate::astra::POTATO_KEY => {
            let ed = crate::astra::Edition::of(Some(key));
            let r = crate::astra::resolved(&crate::astra::load(&state.config_dir, ed), &cfg, ed);
            (format!("furrVI {}", ed.label()), r.exe.is_file().then_some(r.exe))
        }
        crate::vodka::KEY => {
            let p = crate::vodka::load(&state.config_dir);
            let r = crate::vodka::resolved(&p, &cfg);
            ("furrVI VODKA".to_string(), r.exe.is_file().then_some(r.exe))
        }
        k => {
            let id = k.strip_prefix("custom:").ok_or("Unknown build.")?;
            let b = cfg.custom_builds.iter().find(|b| b.id == id).ok_or("Unknown custom build.")?;
            (b.name.clone(), crate::custom::find_exe(Path::new(&b.dir)))
        }
    };
    let reason = match &runtime {
        None if key == crate::darner::SHADER_KEY => Some("darner.exe not found. Set it in the furrVI MAX card's ⋯ → Options.".to_string()),
        None if key == crate::astra::SHADER_KEY => Some("larp.exe not found. Build larp in GTA\\larp, or set it in the ASTRA card's ⋯ → Locate.".to_string()),
        // larp has no `shaders` command: its pre-compile is the start's pipeline warm-up (LARP_PRECOMPILE)
        None if key == crate::astra::POTATO_KEY => Some("POTATO is not downloaded yet: select its card on Home and press Download.".to_string()),
        None if key == crate::vodka::KEY => Some("vodka.exe not found. Download VODKA from its card, or set it in the card's ⋯ → Options.".to_string()),
        Some(r) if (key == crate::astra::SHADER_KEY || key == crate::astra::POTATO_KEY || key == crate::vodka::KEY) && r.is_file() => None,
        None if key.starts_with("custom:") => Some("Not built yet.".to_string()),
        None => Some("Not installed. Download it from the Launch page first.".to_string()),
        Some(r) if !r.is_file() => Some(format!("{} is missing.", r.display())),
        Some(_) if script_reason.is_some() => script_reason,
        Some(r) if !crate::shaders::supports(r) => Some("This build has no shader pre-compiler (its host lacks the `shaders` command).".to_string()),
        Some(_) => None,
    };
    Ok((label, runtime, reason))
}

/// MID, HIGH and every custom build, with whether shaders can be pre-compiled and the last pre-compile.
#[tauri::command]
pub async fn shader_targets(state: State<'_, AppState>) -> Result<Vec<ShaderTarget>, String> {
    // MID is not offered on the Launch page any more: HIGH, MAX, ASTRA and VODKA (and custom builds)
    let mut keys = vec![
        "high".to_string(),
        crate::darner::SHADER_KEY.to_string(),
        crate::astra::SHADER_KEY.to_string(),
        crate::astra::POTATO_KEY.to_string(),
        crate::vodka::KEY.to_string(),
    ];
    keys.extend(state.cfg.lock().unwrap().custom_builds.iter().map(|b| format!("custom:{}", b.id)));
    let mut out = Vec::new();
    for key in keys {
        let (label, runtime, reason) = shader_target(&state, &key)?;
        let last = crate::shaders::read_marker(&state.config_dir, &key);
        let current = match (&last, &runtime) {
            (Some(m), Some(r)) => crate::shaders::is_current(m, r),
            _ => false,
        };
        let job = state.shader_jobs.lock().unwrap().get(&key).map(|j| j.lock().unwrap().clone());
        out.push(ShaderTarget { key, label, supported: reason.is_none(), reason, job, last, current });
    }
    Ok(out)
}

/// Pre-compiles one build's shaders in the background (below-normal priority). `jobs`: worker threads, 0 = all cores.
#[tauri::command]
pub async fn shader_start(state: State<'_, AppState>, key: String, jobs: Option<u32>, all_pipelines: Option<bool>) -> Result<(), String> {
    let all_pipelines = all_pipelines.unwrap_or(false);
    if all_pipelines && key != crate::darner::SHADER_KEY {
        return Err("Full pipeline precompile requires furrVI MAX.".into());
    }
    if let Some(p) = processes::list_game_processes().first() {
        return Err(format!("{} is running (pid {}). Close the game first.", p.name, p.pid));
    }
    if state.launcher_busy() {
        return Err("A launch is in progress.".into());
    }
    if state.compiling_shaders() {
        return Err("Shaders are already being pre-compiled. One build at a time.".into());
    }
    let (_, runtime, reason) = shader_target(&state, &key)?;
    if let Some(r) = reason {
        return Err(r);
    }
    let runtime = runtime.ok_or("No host executable.")?;
    if key == crate::astra::SHADER_KEY || key == crate::astra::POTATO_KEY {
        let (cmd, log, exe) = crate::astra::precompile_command(&state, crate::astra::Edition::of(Some(&key)))?;

        let job = crate::shaders::start_larp(cmd, &key, &state.config_dir, log, exe)?;
        state.shader_jobs.lock().unwrap().insert(key, job.clone());
        let driver = tauri::async_runtime::spawn_blocking(crate::nvidia_drs::ensure_shader_cache).await.unwrap_or_else(|e| format!("Driver shader cache: not checked ({e})."));
        job.lock().unwrap().driver = Some(driver);
        return Ok(());
    }
    if key == crate::vodka::KEY {
        // VODKA is larp's fork: its start with LARP_PRECOMPILE=1 makes the listed pipelines and exits
        let cfg = state.cfg.lock().unwrap().clone();
        let p = crate::vodka::load(&state.config_dir);
        let r = crate::vodka::resolved(&p, &cfg);
        let paths = crate::vodka::Paths {
            game_dir: r.game.parent().map(Path::to_path_buf).unwrap_or_default(),
            cache: r.cache.clone(),
            data: r.data.clone(),
            shader_replace: None,
            dlss: None,
            fsr: None,
            streamline: None,
            mnk_bindings: None,
        };
        let mut cmd = std::process::Command::new(&r.exe);
        cmd.args(crate::vodka::run_args(&r.game, &p.console, false)).current_dir(r.exe.parent().map(Path::to_path_buf).unwrap_or_default());
        for (k, _) in std::env::vars_os() {
            let k = k.to_string_lossy().to_string();
            if k.starts_with("LARP_") {
                cmd.env_remove(k);
            }
        }
        for (k, v) in crate::vodka::larp_env(&p, &paths) {
            cmd.env(k, v);
        }
        cmd.env("LARP_PRECOMPILE", "1");
        let log = state.logs_dir.join(format!("shaders-{}-{}.log", key, chrono::Local::now().format("%Y%m%d-%H%M%S")));
        let job = crate::shaders::start_larp(cmd, &key, &state.config_dir, log, r.exe)?;
        state.shader_jobs.lock().unwrap().insert(key, job.clone());
        let driver = tauri::async_runtime::spawn_blocking(crate::nvidia_drs::ensure_shader_cache).await.unwrap_or_else(|e| format!("Driver shader cache: not checked ({e})."));
        job.lock().unwrap().driver = Some(driver);
        return Ok(());
    }
    let jobs = jobs.unwrap_or(0).min(256);
    let req = match key.as_str() {
        "mid" | "high" => {
            let tier = if key == "mid" { Tier::Mid } else { Tier::High };
            if state.tier_jobs.lock().unwrap().get(&tier).is_some_and(|j| {
                !matches!(j.lock().unwrap().step, crate::tierbuild::JobStep::Done | crate::tierbuild::JobStep::Failed)
            }) {
                return Err("This build is being downloaded or updated. Pre-compile after that.".into());
            }
            let plan = plan_for(&state, tier);
            let (script, script_args) = crate::shaders::split_args(&plan.args).ok_or("The build's launch command has no script.")?;
            crate::shaders::Request {
                script,
                script_args,
                runtime,
                // a developer's HIGH script points LOCALAPPDATA at its own run profile: the wrapper reads it there
                play_home: if tier != Tier::High {
                    None
                } else if crate::tierbuild::downloaded(&state.cfg.lock().unwrap(), tier).is_some() {
                    high_play_home()
                } else {
                    Some(PathBuf::from("auto"))
                },
                env: plan.env.iter().map(|e| (e.name.clone(), e.value.clone())).collect(),
                jobs,
            }
        }
        crate::darner::SHADER_KEY => {
            let (_, game_dir, cache) = crate::darner::shader_request(&state)?;
            let scripts = state.config_dir.join("scripts");
            std::fs::create_dir_all(&scripts).map_err(|e| e.to_string())?;
            let script = scripts.join("Darner-Env.ps1");
            std::fs::write(&script, crate::darner::ENV_SCRIPT).map_err(|e| e.to_string())?;
            let cache = cache.display().to_string();
            crate::shaders::Request {
                script,
                script_args: vec!["-GameDir".into(), game_dir.display().to_string(), "-CacheDir".into(), cache.clone()],
                runtime,
                play_home: None,
                env: vec![("DARNER_CACHE_DIR".into(), cache)],
                jobs,
            }
        }
        k => {
            let id = k.strip_prefix("custom:").unwrap_or_default();
            if state.custom_jobs.lock().unwrap().get(id).is_some_and(|j| {
                matches!(j.lock().unwrap().step, crate::custom::Step::Tools | crate::custom::Step::Cloning | crate::custom::Step::Building)
            }) {
                return Err("This build is being built. Pre-compile after that.".into());
            }
            let b = find_custom(&state, id)?;
            let cfg = state.cfg.lock().unwrap().clone();
            let layout = layout_from(&cfg);
            let input = crate::custom::LaunchInput { build: &b, cfg: &cfg, layout: &layout, seed_data: None, script_dir: &state.config_dir.join("scripts") };
            let (_, args) = crate::custom::prepare(&input)?;
            let (script, script_args) = crate::shaders::split_args(&args).ok_or("The build's launch command has no script.")?;
            crate::shaders::Request { script, script_args, runtime, play_home: None, env: vec![], jobs }
        }
    };
    let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    let log = state.logs_dir.join(format!("shaders-{safe}-{}.log", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    let job = crate::shaders::start(req, &key, &state.config_dir, log, all_pipelines)?;
    state.shader_jobs.lock().unwrap().insert(key, job.clone());
    // the third part of the one button: the driver keeps what is warmed (beside the run; a few ms)
    let driver = tauri::async_runtime::spawn_blocking(crate::nvidia_drs::ensure_shader_cache).await.unwrap_or_else(|e| format!("Driver shader cache: not checked ({e})."));
    job.lock().unwrap().driver = Some(driver);
    Ok(())
}

/// The pre-compile jobs of this session (running or finished), by build key: cheap, for the title bar.
#[tauri::command]
pub fn shader_jobs(state: State<AppState>) -> Vec<(String, crate::shaders::JobState)> {
    let mut v: Vec<(String, crate::shaders::JobState)> =
        state.shader_jobs.lock().unwrap().iter().map(|(k, j)| (k.clone(), j.lock().unwrap().clone())).collect();
    v.sort_by(|a, b| b.1.started_at.cmp(&a.1.started_at));
    v
}

#[tauri::command]
pub fn shader_stop(state: State<AppState>, key: String) -> Result<(), String> {
    if let Some(j) = state.shader_jobs.lock().unwrap().get(&key) {
        crate::shaders::stop(j);
    }
    Ok(())
}

/// Whether a folder plays as it is (a ready-made victory.exe or a larp release): adding it needs no build tools.
#[tauri::command]
pub fn custom_ready(dir: String) -> bool {
    let p = PathBuf::from(dir.trim().trim_matches('"'));
    p.is_absolute() && crate::custom::ready_to_run(&p).is_some()
}

/// What building a custom build needs on this PC (Rust, the C++ build tools, git) and what is there.
#[tauri::command]
pub async fn custom_tools() -> Result<crate::custom::toolchain::Tools, String> {
    tauri::async_runtime::spawn_blocking(crate::custom::toolchain::check).await.map_err(|e| e.to_string())
}

fn start_custom_job(state: &AppState, b: &crate::config::CustomBuild, install_tools: bool) {
    let log = state.logs_dir.join(format!("custom-{}-{}.log", b.id, chrono::Local::now().format("%Y%m%d-%H%M%S")));
    let _ = std::fs::create_dir_all(&state.logs_dir);
    let job = crate::custom::start_install(b, log, install_tools);
    state.custom_jobs.lock().unwrap().insert(b.id.clone(), job);
}

/// What this custom build lets the player change (read from its source), and the current choices.
#[tauri::command]
pub async fn custom_settings(state: State<'_, AppState>, id: String) -> Result<crate::custom::settings::BuildSettings, String> {
    let b = state.cfg.lock().unwrap().custom_builds.iter().find(|b| b.id == id).cloned().ok_or("Unknown custom build.")?;
    let (source, flags_read, settings) = tauri::async_runtime::spawn_blocking({
        let dir = PathBuf::from(&b.dir);
        move || crate::custom::settings::detect(&dir)
    })
    .await
    .map_err(|e| e.to_string())?;
    let values = crate::custom::settings::sanitize(&b.settings, &settings);
    Ok(crate::custom::settings::BuildSettings { source: source.map(|p| p.display().to_string()), flags_read, settings, values })
}

/// Saves the gear choices; only variables and values the build itself offers are kept.
#[tauri::command]
pub fn custom_save_settings(state: State<AppState>, id: String, values: std::collections::BTreeMap<String, String>) -> Result<(), String> {
    let dir = state.cfg.lock().unwrap().custom_builds.iter().find(|b| b.id == id).map(|b| b.dir.clone()).ok_or("Unknown custom build.")?;
    let (_, _, settings) = crate::custom::settings::detect(Path::new(&dir));
    let clean = crate::custom::settings::sanitize(&values, &settings);
    let mut cfg = state.cfg.lock().unwrap();
    let b = cfg.custom_builds.iter_mut().find(|b| b.id == id).ok_or("Unknown custom build.")?;
    b.settings = clean;
    let snapshot = cfg.clone();
    state.store.save(&snapshot)
}

#[tauri::command]
pub fn custom_add(state: State<AppState>, url: String, parent: Option<String>, name: Option<String>, install_tools: Option<bool>) -> Result<crate::custom::CustomStatus, String> {
    // A fork's source already on this PC (a folder instead of a GitHub link): built where it is.
    // ...or a ready-to-run larp release (Larp\bin\larp.exe) or VIctory fork (victory.exe, no source): nothing to
    // build, it plays as it is
    let typed_dir = PathBuf::from(url.trim().trim_matches('"'));
    let release = (typed_dir.is_absolute() && crate::custom::ready_to_run(&typed_dir).is_some()).then_some(typed_dir);
    if let Some(dir) = crate::custom::local_source(&url).or(release) {
        if !crate::custom::has_source(&dir) && crate::custom::ready_to_run(&dir).is_none() {
            std::fs::write(dir.join(crate::custom::SOURCE_MARKER), "local folder added in FurrVI\n").map_err(|e| format!("Could not mark {}: {e}", dir.display()))?;
        }
        let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "build".into());
        let b = crate::config::CustomBuild {
            id: format!("{}-{}", folder.to_lowercase(), chrono::Local::now().format("%Y%m%d%H%M%S")),
            name: name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| folder.clone()),
            url: dir.display().to_string(),
            dir: dir.display().to_string(),
            added_at: chrono::Local::now().to_rfc3339(),
            branch: None,
            settings: Default::default(),
        };
        {
            let mut cfg = state.cfg.lock().unwrap();
            if cfg.custom_builds.iter().any(|x| Path::new(&x.dir) == dir) {
                return Err("That build is already in the list.".into());
            }
            cfg.custom_builds.push(b.clone());
            state.store.save(&cfg)?;
        }
        start_custom_job(&state, &b, install_tools.unwrap_or(false));
        return Ok(crate::custom::status(&b, state.custom_jobs.lock().unwrap().get(&b.id)));
    }
    let typed = url.trim().trim_matches('"');
    if !typed.starts_with("https://") && Path::new(typed).is_absolute() {
        // larp.exe on its own, outside a release's Larp\bin
        if Path::new(typed).join("larp.exe").is_file() {
            return Err(format!("{typed} holds larp.exe but isn't a larp release's Larp folder: pick the folder with bin\\larp.exe in it (the one with configure.cmd)."));
        }
        return Err(format!("{typed} isn't a build FurrVI knows: pick a folder with victory.exe in it (a ready-made build), a larp release's Larp folder (bin\\larp.exe), or a VIctory fork's source (a workspace Cargo.toml and apps\\victory)."));
    }
    let (owner, repo, branch) = crate::custom::parse_github_ref(&url)?;
    // Default: `<builds folder>\custom`, created on first use.
    let parent = match parent.filter(|p| !p.trim().is_empty()) {
        Some(p) => PathBuf::from(p),
        None => {
            let builds = state.cfg.lock().unwrap().paths.builds_dir.clone().ok_or("Choose a builds folder first (Settings → Paths).")?;
            let d = PathBuf::from(builds).join("custom");
            std::fs::create_dir_all(&d).map_err(|e| format!("Could not create {}: {e}", d.display()))?;
            d
        }
    };
    if !parent.is_dir() {
        return Err(format!("{} is not a folder.", parent.display()));
    }
    let dir = parent.join(&repo);
    if dir.exists() && !crate::custom::has_source(&dir) && std::fs::read_dir(&dir).map(|mut d| d.next().is_some()).unwrap_or(false) {
        return Err(format!("{} already exists and is not a git checkout. Pick another folder.", dir.display()));
    }
    let b = crate::config::CustomBuild {
        id: format!("{}-{}", repo.to_lowercase(), chrono::Local::now().format("%Y%m%d%H%M%S")),
        name: name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| format!("{owner}/{repo}")),
        url: format!("https://github.com/{owner}/{repo}"),
        dir: dir.display().to_string(),
        added_at: chrono::Local::now().to_rfc3339(),
        branch,
        settings: Default::default(),
    };
    {
        let mut cfg = state.cfg.lock().unwrap();
        if cfg.custom_builds.iter().any(|x| Path::new(&x.dir) == dir) {
            return Err("That build is already in the list.".into());
        }
        cfg.custom_builds.push(b.clone());
        state.store.save(&cfg)?;
    }
    start_custom_job(&state, &b, install_tools.unwrap_or(false));
    Ok(crate::custom::status(&b, state.custom_jobs.lock().unwrap().get(&b.id)))
}

fn find_custom(state: &AppState, id: &str) -> Result<crate::config::CustomBuild, String> {
    state.cfg.lock().unwrap().custom_builds.iter().find(|b| b.id == id).cloned().ok_or_else(|| "Unknown custom build.".into())
}

#[tauri::command]
pub fn custom_rebuild(state: State<AppState>, id: String, install_tools: Option<bool>) -> Result<(), String> {
    let b = find_custom(&state, &id)?;
    if let Some(j) = state.custom_jobs.lock().unwrap().get(&id) {
        let s = j.lock().unwrap().step.clone();
        if matches!(s, crate::custom::Step::Tools | crate::custom::Step::Cloning | crate::custom::Step::Building) {
            return Err("This build is already being installed.".into());
        }
    }
    start_custom_job(&state, &b, install_tools.unwrap_or(false));
    Ok(())
}

/// Renames a custom build in FurrVI's list (the nickname only: its folder, branch and id stay).
#[tauri::command]
pub fn custom_rename(state: State<AppState>, id: String, name: String) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("The name can't be empty.".into());
    }
    if name.chars().count() > 60 {
        return Err("Keep the name under 60 characters.".into());
    }
    let mut cfg = state.cfg.lock().unwrap();
    let b = cfg.custom_builds.iter_mut().find(|b| b.id == id).ok_or("Unknown custom build.")?;
    b.name = name.to_string();
    let snapshot = cfg.clone();
    state.store.save(&snapshot)
}

/// Deletes the build: its folder (source and built host) and its `<name>-furrvi` folder (saves, logs, settings),
/// then takes it off FurrVI's list. A folder that doesn't look like a build FurrVI made is left alone (only the
/// list entry goes). `delete_files: false` only takes it off the list. Returns what was done.
#[tauri::command]
pub async fn custom_remove(state: State<'_, AppState>, id: String, delete_files: Option<bool>) -> Result<String, String> {
    let b = find_custom(&state, &id)?;
    if let Some(j) = state.custom_jobs.lock().unwrap().get(&id) {
        if matches!(j.lock().unwrap().step, crate::custom::Step::Tools | crate::custom::Step::Cloning | crate::custom::Step::Building) {
            return Err("This build is being installed. Wait for it to finish first.".into());
        }
    }
    let mut done = String::new();
    if delete_files.unwrap_or(true) {
        if processes::list_game_processes().iter().any(|p| p.name.to_lowercase().starts_with("furrvi-custom")) {
            return Err("This build is running. Close the game first.".into());
        }
        let bb = b.clone();
        done = tauri::async_runtime::spawn_blocking(move || crate::custom::delete_files(&bb)).await.map_err(|e| e.to_string())??;
    }
    let mut cfg = state.cfg.lock().unwrap();
    cfg.custom_builds.retain(|b| b.id != id);
    state.store.save(&cfg)?;
    state.custom_jobs.lock().unwrap().remove(&id);
    Ok(if done.is_empty() { format!("{} was taken off the list; its files stay on disk.", b.name) } else { done })
}

#[tauri::command]
pub async fn custom_launch(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let b = find_custom(&state, &id)?;
    state.set_last_start(LastStart::Custom(id.clone()));
    let running = processes::list_game_processes();
    if let Some(p) = running.first() {
        return Err(format!("{} is running (pid {}). Close it first.", p.name, p.pid));
    }
    if state.launcher_busy() {
        return Err("A launch is already in progress.".into());
    }
    if state.compiling_shaders() {
        return Err("Shaders are being pre-compiled. Wait for it to finish, or stop it, then play.".into());
    }
    // larp's source: plays with ASTRA's settings (and its menu set-up), from this build's larp.exe and its own folder
    if crate::custom::is_larp(Path::new(&b.dir)) {
        let exe = crate::custom::find_exe(Path::new(&b.dir)).ok_or("Build it first: there is no target\\release\\larp.exe yet.")?;
        // a release keeps using its own cache, data and logs (its shaders stay compiled); a source build plays
        // from the folder beside it (larp refuses those inside its source tree)
        let root = if crate::custom::larp_release(Path::new(&b.dir)).is_some() { PathBuf::from(&b.dir) } else { crate::custom::work_dir(&b) };
        let release = crate::custom::larp_release(Path::new(&b.dir)).is_some();
        let vodka = crate::custom::is_vodka(&exe);
        let larp = crate::astra::LarpBuild { exe, root, release, vodka };
        return crate::astra::launch(state.inner(), Some(&larp)).await;
    }
    let cfg = state.cfg.lock().unwrap().clone();
    let layout = layout_from(&cfg);
    // A player's install has no Sync-Trainer.ps1 (the developer's script): stage the menu from the copy this
    // launcher carries and patch the game with an installed MID / HIGH build's viper.exe, like "Stage trainer now".
    let mut staged = None;
    if cfg.trainer.enabled && layout.dev_sync_script().is_none() {
        let (l, viper) = (layout.clone(), crate::tierbuild::build_viper(&cfg));
        let r = tauri::async_runtime::spawn_blocking(move || trainer::sync(&l, viper)).await.map_err(|e| e.to_string())??;
        if !layout.package_viper().is_file() {
            return Err(format!(
                "The FurrVI menu could not be patched into the game ({}). Install MID or HIGH once (FurrVI uses its patcher), or turn the Mod menu off on the Mods page to play this build without it.",
                r.output.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("no game_scarlett_master.viper")
            ));
        }
        staged = Some(r);
    }
    let input = crate::custom::LaunchInput { build: &b, cfg: &cfg, layout: &layout, seed_data: mid_seed_data(&layout), script_dir: &state.config_dir.join("scripts") };
    let out = state.logs_dir.join(format!("custom-{}-launch-{}.log", b.id, chrono::Local::now().format("%Y%m%d-%H%M%S")));
    let (_, args) = crate::custom::prepare(&input)?;
    let cmd = crate::custom::launch(&input, &out)?;
    record_custom_launch(&state, &cfg, &b, &cmd, &args, staged.as_ref());
    queue_start_commands(&state);
    if let Some(note) = crate::lossless::start_with_game(&cfg.lossless) {
        eprintln!("FurrVI: {note}");
    }
    Ok(cmd)
}

// ---- Lossless Scaling ----------------------------------------------------------------------

#[tauri::command]
pub fn lossless_status(state: State<AppState>) -> crate::lossless::LosslessStatus {
    crate::lossless::status(&state.cfg.lock().unwrap().lossless)
}

/// Checks a picked LosslessScaling.exe (its DLLs must be beside it).
#[tauri::command]
pub fn lossless_validate(path: String) -> Result<(), String> {
    crate::lossless::validate(Path::new(&path))
}

#[tauri::command]
pub fn lossless_write_profiles(state: State<AppState>) -> Result<crate::lossless::LosslessStatus, String> {
    let p = state.cfg.lock().unwrap().lossless.clone();
    crate::lossless::write_profiles(&p)?;
    Ok(crate::lossless::status(&p))
}

/// Starts Lossless Scaling now (with the profiles written first when it is closed).
#[tauri::command]
pub fn lossless_start(state: State<AppState>) -> Result<String, String> {
    let mut p = state.cfg.lock().unwrap().lossless.clone();
    p.start_with_game = true;
    crate::lossless::start_with_game(&p).ok_or_else(|| "Locate LosslessScaling.exe first.".into())
}

// ---- DLSS unlock (HIGH host folder) --------------------------------------------------------

fn high_host_dir(state: &AppState) -> Result<PathBuf, String> {
    let layout = state.layout();
    let host = launcher::probe::ScriptProbe::read(&layout.high_launcher())
        .ok()
        .and_then(|p| p.var("hostExe").map(PathBuf::from))
        .unwrap_or_else(|| layout.high_exe());
    host.parent().filter(|d| d.is_dir()).map(Path::to_path_buf).ok_or_else(|| format!("The HIGH host folder for {} was not found.", host.display()))
}

#[tauri::command]
pub fn dlss_unlock_status(state: State<AppState>) -> Result<crate::dlss_unlock::UnlockStatus, String> {
    Ok(crate::dlss_unlock::status(&high_host_dir(&state)?))
}

#[tauri::command]
pub fn dlss_unlock_install(state: State<AppState>, source: String) -> Result<crate::dlss_unlock::UnlockStatus, String> {
    if !processes::list_game_processes().is_empty() {
        return Err("Close the game first.".into());
    }
    let dir = high_host_dir(&state)?;
    crate::dlss_unlock::install(Path::new(&source), &dir)?;
    Ok(crate::dlss_unlock::status(&dir))
}

#[tauri::command]
pub fn dlss_unlock_remove(state: State<AppState>) -> Result<crate::dlss_unlock::UnlockStatus, String> {
    if !processes::list_game_processes().is_empty() {
        return Err("Close the game first.".into());
    }
    let dir = high_host_dir(&state)?;
    crate::dlss_unlock::remove(&dir)?;
    Ok(crate::dlss_unlock::status(&dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_export_writes_html_only() {
        let d = tempfile::tempdir().unwrap();
        let html = d.path().join("r.html");
        assert!(save_report_html(html.display().to_string(), "<html>ok</html>".into()).is_ok());
        assert_eq!(std::fs::read_to_string(&html).unwrap(), "<html>ok</html>");
        assert!(save_report_html(d.path().join("r.txt").display().to_string(), "x".into()).is_err());
        assert!(!d.path().join("r.txt").exists());
        // every theme name the settings offer loads
        for t in ["night", "midnight", "obsidian", "arctic", "gold", "vice", "emerald", "crimson", "luxembourg", "frost", "black", "og"] {
            assert!(serde_json::from_str::<crate::config::Theme>(&format!("\"{t}\"")).is_ok(), "{t}");
        }
    }

    #[test]
    fn vodka_tables() {
        // a VODKA log is VODKA's, so the Graphics switch is not read for it
        assert_eq!(log_build(Path::new("vodka-20261217-120000-rt1.log")), Some("vodka"));
        assert_eq!(log_build(Path::new("astra-20261217-120000-rt0.log")), Some("astra"));
        assert_eq!(log_build(Path::new("runtime.log")), None);
        let t = tempfile::tempdir().unwrap();
        let state = AppState::new(t.path().to_path_buf());
        // the saves page and the shader page know the VODKA card
        let (data, label) = save_target(&state, "vodka").unwrap();
        assert_eq!(label, "VODKA");
        let cfg = state.cfg.lock().unwrap().clone();
        assert_eq!(data, crate::vodka::resolved(&crate::vodka::load(t.path()), &cfg).data);
        assert_eq!(shader_target(&state, crate::vodka::KEY).unwrap().0, "furrVI VODKA");
    }

    #[test]
    fn live_save_locations() {
        let root = Path::new(r"C:\Users\dev\Downloads\GTA");
        if !root.join(paths::MID_LAUNCHER_REL).is_file() {
            return;
        }
        let layout = InstallLayout::from_root(root);
        for (name, data) in [("MID seed", mid_seed_data(&layout)), ("HIGH", high_data(&layout))] {
            let data = data.unwrap_or_else(|| panic!("{name} data folder"));
            let c = crate::saves::find_container(&data).unwrap_or_else(|| panic!("{name}: no save container in {}", data.display()));
            let slots = crate::saves::list_slots(&c);
            eprintln!("{name}: {} -> {:?}", c.display(), slots.iter().map(|s| format!("{} v{}", s.label, s.revision)).collect::<Vec<_>>());
            assert!(slots.iter().any(|s| s.kind == "save"), "{name} has no save slots");
        }
        let host = launcher::probe::ScriptProbe::read(&layout.high_launcher()).unwrap();
        let dir = PathBuf::from(host.var("hostExe").unwrap()).parent().unwrap().to_path_buf();
        eprintln!("DLSS unlock target: {} -> {:?}", dir.display(), crate::dlss_unlock::status(&dir).installed.is_some());
    }

    /// Real save folders, copied first so nothing of the player's is touched: import the last MID
    /// session into (a copy of) HIGH and check slots, revisions and the backup.
    #[test]
    fn live_save_import_on_copies() {
        let root = Path::new(r"C:\Users\dev\Downloads\GTA");
        if !root.join(paths::MID_LAUNCHER_REL).is_file() {
            return;
        }
        let layout = InstallLayout::from_root(root);
        let prefix = launcher::probe::ScriptProbe::read(&layout.mid_launcher()).unwrap().run_prefix.unwrap();
        let mid_run = monitoring::latest_run(&layout.runs_dir(), &prefix).unwrap().join("data");
        let high = high_data(&layout).unwrap();
        let t = tempfile::tempdir().unwrap();
        let (src, dst) = (t.path().join("mid-data"), t.path().join("high-data"));
        crate::saves::copy_dir(&crate::saves::find_container(&mid_run).unwrap(), &src.join(r"7952987A\saves\0009000000000001\00000000-0000-0000-0000-00007952987a")).unwrap();
        crate::saves::copy_dir(&high, &dst).unwrap();

        let rev = |data: &Path, kind: &str| {
            crate::saves::list_slots(&crate::saves::find_container(data).unwrap()).into_iter().filter(|s| s.folder.starts_with(kind)).map(|s| (s.folder, s.revision)).collect::<Vec<_>>()
        };
        let (mid_slots, high_before) = (rev(&src, "SARC"), rev(&dst, "SARC"));
        // Import from the `7952987A` level, like a user picking that folder.
        let r = crate::saves::import(&src.join("7952987A"), &dst, &t.path().join("backups"), "high").unwrap();
        eprintln!("copied {:?}\nMID {:?}\nHIGH before {:?}\nHIGH after {:?}", r.copied, mid_slots, high_before, rev(&dst, "SARC"));
        assert_eq!(rev(&dst, "SARC"), mid_slots, "HIGH now has MID's save slots");
        let backup = PathBuf::from(r.backup.unwrap());
        assert_eq!(rev(&backup, "SARC"), high_before, "the old HIGH saves are in the backup");
        assert!(dst.join(r"7952987A\storage\settings").is_dir(), "non-save data is untouched");
    }

    /// Follows the Tools readout on the real install: `current_log_path` then `monitor_poll`.
    #[test]
    fn live_tools_readout_sources() {
        let root = Path::new(r"C:\Users\dev\Downloads\GTA");
        if !root.join(paths::MID_LAUNCHER_REL).is_file() {
            return;
        }
        let layout = InstallLayout::from_root(root);
        let logs = std::env::temp_dir();

        let (mid, src) = latest_log(&layout, &logs, Tier::Mid);
        let mid = mid.expect("a MID run log");
        assert!(mid.ends_with("runtime.log") && !mid.to_string_lossy().contains("noshade"), "{}", mid.display());
        let first = monitoring::poll(&mid, None, 40);
        let s = monitoring::summarize(&first.samples);
        eprintln!("MID {src}: {} -> {s:?}", mid.display());
        assert!(s.latest_fps.is_some(), "the MID readout would show --");
        // The UI polls again from the returned offset; that must not error or rewind.
        let next = monitoring::poll(&mid, Some(first.offset), 40);
        assert!(next.offset >= first.offset);

        let (high, src) = latest_log(&layout, &logs, Tier::High);
        let high = high.expect("a HIGH log");
        eprintln!("HIGH {src}: {} -> {:?}", high.display(), monitoring::summarize(&monitoring::poll(&high, None, 40).samples));
        let name = high.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("play-") && high.to_string_lossy().contains(r"profile\victory\logs"), "HIGH must read the host play log, got {}", high.display());
    }
}

#[cfg(test)]
mod nvpi_tests {
    #[test]
    fn live_finds_nvpi_r() {
        let exe = std::path::Path::new(r"C:\Users\dev\Downloads\GTA\cool_fox-release\backups\20261126-strong3-best\NVPI-R\NVPI Revamped App\NVPI-R.exe");
        if !exe.is_file() {
            return;
        }
        let t = std::time::Instant::now();
        let found = super::find_nvpi_executable();
        eprintln!("found {found:?} in {:?}", t.elapsed());
        assert!(found.is_some());
    }
}

// ---- MID / HIGH builds from GitHub (tierbuild) ----

fn tier_status(state: &AppState, tier: Tier) -> crate::tierbuild::TierBuildStatus {
    let cfg = state.cfg.lock().unwrap().clone();
    let jobs = state.tier_jobs.lock().unwrap();
    crate::tierbuild::status(&cfg, &layout_from(&cfg), tier, jobs.get(&tier))
}

/// Both tiers: installed or not, where, which version, and any download in progress.
#[tauri::command]
pub fn tier_builds(state: State<AppState>) -> Vec<crate::tierbuild::TierBuildStatus> {
    [Tier::Mid, Tier::High].into_iter().map(|t| tier_status(&state, t)).collect()
}

/// The latest release on the tier's GitHub repository.
#[tauri::command]
pub async fn tier_build_check(tier: Tier) -> Result<crate::tierbuild::Release, String> {
    tauri::async_runtime::spawn_blocking(move || crate::tierbuild::latest_release(tier)).await.map_err(|e| e.to_string())?
}

/// Is a newer FurrVI launcher released? (GitHub, furrVIco/furrVI-launcher)
#[tauri::command]
pub async fn launcher_update_check(app: tauri::AppHandle) -> Result<crate::selfupdate::LauncherUpdate, String> {
    let current = app.package_info().version.to_string();
    tauri::async_runtime::spawn_blocking(move || crate::selfupdate::check(&current)).await.map_err(|e| e.to_string())?
}

/// Updates the launcher, after the player said yes: downloads and checks the latest setup, starts it
/// (progress bar only; it starts FurrVI again when done) and closes this launcher so it can be replaced.
/// Settings, builds and saves are not in the install folder and stay.
#[tauri::command]
pub async fn launcher_update_install(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if !processes::list_game_processes().is_empty() || state.launcher_busy() {
        return Err("Close the game first, then update the launcher.".into());
    }
    let current = app.package_info().version.to_string();
    let setup = tauri::async_runtime::spawn_blocking(move || -> Result<PathBuf, String> {
        let u = crate::selfupdate::check(&current)?;
        if !u.newer {
            return Err(format!("FurrVI {current} is already the latest launcher."));
        }
        crate::selfupdate::download(&u, &crate::selfupdate::download_dir())
    })
    .await
    .map_err(|e| e.to_string())??;
    crate::selfupdate::run_installer(&setup)?;
    app.exit(0);
    Ok(())
}

/// A graphics preset file the user picked to import (checked by the page). JSON only, at most 256 KB.
#[tauri::command]
pub fn preset_read(path: String) -> Result<String, String> {
    let p = std::path::Path::new(&path);
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
        return Err("Pick a .json preset file.".into());
    }
    let meta = std::fs::metadata(p).map_err(|e| format!("Cannot read {path}: {e}"))?;
    if meta.len() > 256 * 1024 {
        return Err("That file is too large to be a graphics preset.".into());
    }
    std::fs::read_to_string(p).map_err(|e| format!("Cannot read {path}: {e}"))
}

/// Writes an exported graphics preset where the user chose in the save dialog.
#[tauri::command]
pub fn preset_write(path: String, text: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
        return Err("Presets are saved as .json files.".into());
    }
    if text.len() > 256 * 1024 || serde_json::from_str::<serde_json::Value>(&text).is_err() {
        return Err("That is not a graphics preset.".into());
    }
    std::fs::write(p, text).map_err(|e| format!("Cannot write {path}: {e}"))
}

/// Downloads (or updates to) the latest release in the background; poll `tier_builds`.
#[tauri::command]
pub fn tier_build_install(state: State<AppState>, tier: Tier) -> Result<crate::tierbuild::TierBuildStatus, String> {
    {
        let jobs = state.tier_jobs.lock().unwrap();
        if let Some(j) = jobs.get(&tier) {
            let step = j.lock().unwrap().step;
            if !matches!(step, crate::tierbuild::JobStep::Done | crate::tierbuild::JobStep::Failed) {
                return Err("A download for this build is already running.".into());
            }
        }
    }
    let cfg = state.cfg.lock().unwrap().clone();
    let job = crate::tierbuild::start_install(&cfg, tier)?;
    state.tier_jobs.lock().unwrap().insert(tier, job);
    Ok(tier_status(&state, tier))
}

/// Players' MID and HIGH builds keep themselves current: a missing build is downloaded and an older one updated
/// to the latest release (HIGH only on a card that can run it), with no button to press. Never on the developer's
/// PC (FurrVI-dev beside FurrVI), whose builds are its own, nor while a game runs. The tiers it started.
#[tauri::command]
pub async fn tier_builds_auto(state: State<'_, AppState>) -> Result<Vec<Tier>, String> {
    let cfg = state.cfg.lock().unwrap().clone();
    let layout = layout_from(&cfg);
    if layout.dev_sync_script().is_some() || !processes::list_game_processes().is_empty() {
        return Ok(vec![]);
    }
    let high_ok = rules::capabilities(&state.hardware(), &cfg.hardware_overrides).high_allowed;
    let mut started = Vec::new();
    for tier in [Tier::Mid, Tier::High] {
        if tier == Tier::High && !high_ok {
            continue;
        }
        let s = tier_status(&state, tier);
        let busy = s.job.as_ref().is_some_and(|j| !matches!(j.step, crate::tierbuild::JobStep::Done | crate::tierbuild::JobStep::Failed));
        // the original scripts on this PC, or a download already going: left alone
        if s.source == "local" || busy {
            continue;
        }
        let Ok(Ok(latest)) = tauri::async_runtime::spawn_blocking(move || crate::tierbuild::latest_release(tier)).await else { continue };
        if s.installed && s.version.as_deref() == Some(latest.tag.as_str()) {
            continue;
        }
        if tier_build_install(state.clone(), tier).is_ok() {
            started.push(tier);
        }
    }
    Ok(started)
}

/// Deletes a downloaded build (confirmed in the UI first).
#[tauri::command]
pub fn tier_build_delete(state: State<AppState>, tier: Tier, confirmed: bool) -> Result<crate::tierbuild::TierBuildStatus, String> {
    if !confirmed {
        return Err("Deleting a build needs your confirmation.".into());
    }
    let cfg = state.cfg.lock().unwrap().clone();
    crate::tierbuild::delete(&cfg, tier)?;
    state.tier_jobs.lock().unwrap().remove(&tier);
    // a located folder that is gone is forgotten
    {
        let mut c = state.cfg.lock().unwrap();
        match tier {
            Tier::Mid => c.paths.mid_build = None,
            Tier::High => c.paths.high_build = None,
        }
        let _ = state.store.save(&c);
    }
    Ok(tier_status(&state, tier))
}

/// Points the tier at a build folder the user picked (a MID / HIGH setup installed it, or it was
/// unzipped by hand), after checking it is a complete build of that tier.
#[tauri::command]
pub fn tier_build_locate(state: State<AppState>, tier: Tier, path: String) -> Result<crate::tierbuild::TierBuildStatus, String> {
    let (dir, _) = crate::tierbuild::validate(tier, Path::new(&path))?;
    {
        let mut c = state.cfg.lock().unwrap();
        let v = Some(dir.display().to_string());
        match tier {
            Tier::Mid => c.paths.mid_build = v,
            Tier::High => c.paths.high_build = v,
        }
        state.store.save(&c)?;
    }
    Ok(tier_status(&state, tier))
}

#[cfg(test)]
mod runs_live {
    /// What the Run page lists on this PC. `cargo test --lib live_runs_list -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_runs_list() {
        let t = tempfile::tempdir().unwrap();
        let state = super::AppState::new(t.path().to_path_buf());
        for r in super::all_runs(&state).iter().take(12) {
            eprintln!("{} | {} | {}", r.label, r.modified.as_deref().unwrap_or("-"), r.path);
        }
    }
}

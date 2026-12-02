//! HIGH adapter: `victory-dev-v2\Launch-TrustNo1-1080p-SM-Trainer.ps1`.
//!
//! The script takes no parameters. It sets the HIGH lighting environment itself, rewrites its
//! menu/DLSS/frame-generation/display settings in `victory-settings.txt` on every launch, and
//! runs `victory-fox-strong3-rt.exe play <viper> --series-s --dlss quality --no-framegen-ready`.
//! It refuses to launch unless the patched `.viper` carries the FurrVI markers.

use super::facts;
use super::probe::{ParamEffect, ScriptProbe};
use super::*;
use crate::config::Tier;
use crate::hardware::rules;

pub const HOST_ARGS: [&str; 6] = ["play", "$title", "--series-s", "--dlss", "quality", "--no-framegen-ready"];
/// Same command with the DLSS mode taken from the script's -Dlss parameter (default quality).
pub const HOST_ARGS_PARAM: [&str; 6] = ["play", "$title", "--series-s", "--dlss", "$Dlss", "--no-framegen-ready"];
/// Console and frame generation from the script's -Console / -FrameGen parameters too.
pub const HOST_ARGS_PARAM2: [&str; 6] = ["play", "$title", "\"--$Console\"", "--dlss", "$Dlss", "$frameGenFlag"];
/// The same with the console flag only for Series S: the host knows `--series-s` alone, Series X is its default
/// (`--series-x` made it refuse to start).
pub const HOST_ARGS_PARAM3: [&str; 6] = ["play", "$title", "$consoleFlag", "--dlss", "$Dlss", "$frameGenFlag"];
pub const VIPER_MARKERS: [&str; 3] = ["FurrVI", "Remove clothing", "Object spooner"];

pub fn plan(input: &PlanInput) -> LaunchPlan {
    plan_with(input, &input.layout.high_launcher())
}

/// The plan for a given launch script: the developer's (`plan`) or a downloaded build's (`tierbuild::plan`, which
/// keeps only the arguments: each is passed only when that script declares the parameter).
pub fn plan_with(input: &PlanInput, script: &Path) -> LaunchPlan {
    let layout = input.layout;
    let script = script.to_path_buf();
    let probe = ScriptProbe::read(&script).ok();
    let empty = ScriptProbe::default();
    let p = probe.as_ref().unwrap_or(&empty);
    let g = &input.cfg.graphics.high;
    let program = powershell_exe();
    let mut args = base_args(&script);
    let mut settings = Vec::new();
    // HIGH passes nothing through the environment (`play` clears it); kept for the plan's shape
    let env: Vec<EnvVar> = Vec::new();
    let mut checks = common_checks(input, &script, probe.as_ref());

    let host = p.var("hostExe").map(PathBuf::from).unwrap_or_else(|| layout.high_exe());
    let host_reads = |var: &str| -> Option<bool> { facts::file_contains(&host, &[var]).ok().map(|v| v[0]) };

    // Command-line flags the script passes to the host.
    let arg_after = |flag: &str| p.host_args.iter().position(|a| a == flag).and_then(|i| p.host_args.get(i + 1)).cloned();
    let up_req = g.upscaler.dlss_mode().map(|m| m.to_string()).unwrap_or_else(|| g.upscaler.label().to_string());
    // DLSS off needs a script whose -Dlss takes 'off' (FurrVI 2026-12-01); an older one keeps its own value.
    let takes_off = std::fs::read_to_string(&script).map(|t| t.contains("'performance','off'")).unwrap_or(false);
    match g.upscaler.dlss_mode().filter(|m| *m != "off" || takes_off) {
        Some(mode) if p.param_effect("Dlss") == ParamEffect::Effective => {
            args.push("-Dlss".into());
            args.push(mode.into());
            settings.push(applied_param("upscaler", "Upscaler (DLSS)", "Dlss", mode, "--dlss and VICTORY_MENU_DLSS"));
        }
        _ => {
            // Without the parameter (or with a non-DLSS choice) the script's own value applies.
            let script_default = p.param("Dlss").and_then(|d| d.default.clone());
            let dlss_eff = arg_after("--dlss")
                .filter(|v| !v.starts_with('$'))
                .or(script_default)
                .or_else(|| p.fixed_settings.get("VICTORY_MENU_DLSS").cloned().filter(|v| !v.starts_with('$')))
                .unwrap_or_else(|| "quality".into());
            settings.push(fixed(
                "upscaler",
                "Upscaler (DLSS)",
                up_req,
                dlss_eff.clone(),
                "--dlss + victory-settings.txt",
                format!("The HIGH launcher runs DLSS {dlss_eff} (via Streamline); HIGH has no FSR path."),
            ));
        }
    }

    // Parameters found while the env closure borrows `settings`; merged right after.
    let mut pending: Vec<(&str, String)> = Vec::new();
    let mut settings_pre: Vec<SettingApplication> = Vec::new();
    let mut envset = |key: &str, label: &str, var: &str, desired: Option<String>, requested: String| {
        // HIGH's `play` clears every VICTORY_* variable it inherits (but its folders and log), so a value passed that
        // way never reaches the game: report what the script fixes, and never claim an environment value applied.
        let (s, e) = resolve_env(p, host_reads(var), EnvRequest { key, label, var, desired, requested: requested.clone() });
        settings.push(if e.is_some() {
            unsupported(key, label, requested, "the build's own", &format!("This HIGH build's script doesn't take this setting ({var} as a variable would be cleared by `play`); update the build."))
        } else {
            s
        });
    };
    let mode = g.resolution.display_mode();
    if p.param_effect("DisplayMode") == ParamEffect::Effective {
        pending.push(("-DisplayMode", mode.to_string()));
        settings_pre.push(applied_param("resolution", "Resolution", "DisplayMode", mode, "VICTORY_DISPLAY_MODE"));
    } else {
        envset("resolution", "Resolution", "VICTORY_DISPLAY_MODE", Some(mode.into()), mode.into());
    }
    // Window: windowed / borderless / fullscreen, the host's VICTORY_WINDOW_MODE. Not an environment variable:
    // `play` clears those; it goes in the -SettingsFile the script writes into victory-settings.txt.
    {
        let label = g.window_mode.label();
        let takes = crate::advanced::script_takes_settings(&script);
        settings_pre.push(match (takes, host_reads("VICTORY_WINDOW_MODE")) {
            (false, _) => unsupported("windowMode", "Window", label.into(), "Windowed", "This build's launch script takes no settings file; update the build."),
            (true, Some(false)) => unsupported("windowMode", "Window", label.into(), "Windowed", "This HIGH build is older than the Window setting; update it."),
            (true, _) => SettingApplication {
                key: "windowMode".into(),
                label: "Window".into(),
                requested: label.into(),
                effective: label.into(),
                status: ApplyStatus::Applied,
                via: Some("-SettingsFile VICTORY_WINDOW_MODE".into()),
                matches: true,
                note: format!("VICTORY_WINDOW_MODE={} in the settings file.", g.window_mode.cli()),
            },
        });
    }

    let auto = input.hw.map(rules::auto_tuning);
    if let Some(a) = &auto {
        let t = rules::effective_tuning(a, &input.cfg.hardware_overrides, Tier::High);
        let tex = t.texture_room_percent.clamp(40, 95).to_string();
        if p.param_effect("TextureRoomPercent") == ParamEffect::Effective {
            pending.push(("-TextureRoomPercent", tex.clone()));
            settings_pre.push(applied_param("textureRoom", "Texture memory", "TextureRoomPercent", &tex, "VICTORY_TEXTURE_ROOM_PERCENT"));
        } else {
            envset("textureRoom", "Texture memory", "VICTORY_TEXTURE_ROOM_PERCENT", Some(tex.clone()), tex);
        }
    }
    for (flag, value) in pending {
        args.push(flag.into());
        args.push(value);
    }
    settings.extend(settings_pre);

    // Mouse look: a switch plus its sensitivity, passed only when on.
    if p.param_effect("MouseLook") == ParamEffect::Effective {
        let sens = format!("{:.1}", g.mouse_sensitivity);
        if g.mouse_look {
            args.push("-MouseLook".into());
            if p.param_effect("MouseSensitivity") == ParamEffect::Effective {
                args.push("-MouseSensitivity".into());
                args.push(sens.clone());
            }
        }
        let shown = if g.mouse_look { format!("On · {sens}") } else { "Off".into() };
        settings.push(SettingApplication {
            key: "mouseLook".into(),
            label: "Mouse look".into(),
            requested: shown.clone(),
            effective: shown,
            status: ApplyStatus::Applied,
            via: Some("-MouseLook -MouseSensitivity".into()),
            matches: true,
            note: if g.mouse_look { format!("Passed as -MouseLook -MouseSensitivity {sens}.") } else { "Not passed; the launcher keeps mouse look off.".into() },
        });
    }

    // Console profile and frame generation (-Console / -FrameGen).
    if p.param_effect("Console") == ParamEffect::Effective {
        args.push("-Console".into());
        args.push(g.console.cli().into());
        settings.push(applied_param("console", "Console profile", "Console", g.console.cli(), "--series-s/-x and VICTORY_MENU_CONSOLE"));
    }
    if p.param_effect("FrameGen") == ParamEffect::Effective {
        let fg = if g.frame_generation { "On" } else { "Off" };
        args.push("-FrameGen".into());
        args.push(fg.into());
        settings.push(applied_param("frameGeneration", "Frame generation", "FrameGen", fg, "--no-framegen-ready and VICTORY_MENU_FRAMEGEN"));
    }

    // Mod menu (trainer) injection.
    let trainer = if input.cfg.trainer.enabled { "On" } else { "Off" };
    if p.param_effect("Trainer") == ParamEffect::Effective {
        args.push("-Trainer".into());
        args.push(trainer.into());
        settings.push(applied_param("trainer", "Mod menu", "Trainer", trainer, "the .viper with FurrVI, or the original executable without ScriptHook"));
    } else if !input.cfg.trainer.enabled {
        settings.push(unsupported("trainer", "Mod menu", "Off".into(), "On", "This HIGH launcher has no -Trainer parameter, so the mod menu is always injected."));
    }

    // Ray tracing: the title's BVH builder (real indirect light, about half the frame rate).
    let rt = if g.ray_tracing { "On" } else { "Off" };
    if p.param_effect("RayTracing") == ParamEffect::Effective {
        args.push("-RayTracing".into());
        args.push(rt.into());
        settings.push(applied_param("rayTracing", "Ray tracing", "RayTracing", rt, "VICTORY_BVH_BUILDER"));
    } else if g.ray_tracing {
        settings.push(unsupported("rayTracing", "Ray tracing", "On".into(), "Off", "This HIGH launcher has no -RayTracing parameter."));
    }

    // FPS counter overlay.
    if p.param_effect("FpsCounter") == ParamEffect::Effective {
        let fps = if input.cfg.trainer.fps_counter { "On" } else { "Off" };
        args.push("-FpsCounter".into());
        args.push(fps.into());
        settings.push(applied_param("fpsCounter", "FPS counter", "FpsCounter", fps, "displayed-FPS overlay"));
    }
    let caps = input.hw.map(|h| rules::capabilities(h, &input.cfg.hardware_overrides));
    let exe = host.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "furrvi-high.exe".into());
    settings.push(smooth_motion(&exe, caps.as_ref().map(|c| c.smooth_motion).unwrap_or(false)));

    // ---- HIGH-specific checks -------------------------------------------------------------
    let rtx = caps.as_ref().map(|c| c.high_allowed).unwrap_or(false);
    checks.push(check(
        "rtx",
        "Supported NVIDIA RTX GPU",
        rtx,
        true,
        match (&caps, input.hw.and_then(|h| h.gpu.as_ref())) {
            (Some(c), Some(gpu)) if c.high_allowed => format!("{} ({})", gpu.name, c.rtx_source),
            (_, Some(gpu)) => format!("{} is not a supported RTX GPU. HIGH is RTX-only.", gpu.name),
            _ => "GPU not detected. HIGH is RTX-only.".into(),
        },
    ));
    checks.push(file_check("host-exe", "HIGH host executable", &host, true));
    let args_ok = p.host_args == HOST_ARGS || p.host_args == HOST_ARGS_PARAM || p.host_args == HOST_ARGS_PARAM2 || p.host_args == HOST_ARGS_PARAM3;
    checks.push(check(
        "host-args",
        "Launch arguments unchanged",
        args_ok,
        false,
        if args_ok { "play <viper> <console> --dlss <mode> [--no-framegen-ready]".to_string() } else { format!("The script now passes: {}", p.host_args.join(" ")) },
    ));
    let streamline = p.var("streamline").map(PathBuf::from).unwrap_or_else(|| layout.streamline_dir());
    checks.push(file_check("streamline", "DLSS (Streamline sl.interposer.dll)", &streamline.join("sl.interposer.dll"), true));
    if let Some(run) = p.var("run") {
        checks.push(file_check("run-profile", "TrustNo1 run profile", &Path::new(run).join("profile"), true));
        checks.push(file_check("run-data", "TrustNo1 run data", &Path::new(run).join("data"), true));
    }
    checks.push(file_check("viper-exe", "Viper patcher", &layout.viper_exe(), true));
    checks.push(file_check("shvi-core", "SHVI core", &layout.shvi_core(), true));
    checks.push(file_check("paths-ps1", "FurrVI paths.ps1", &layout.paths_script(), true));
    checks.push(file_check("sync-trainer", "FurrVI Sync-Trainer.ps1", &layout.sync_trainer_script(), true));
    let viper = layout.package_viper();
    if viper.is_file() {
        let found = facts::file_contains(&viper, &VIPER_MARKERS).unwrap_or_default();
        let all = found.len() == VIPER_MARKERS.len() && found.iter().all(|&f| f);
        checks.push(check(
            "viper-markers",
            "Patched .viper has FurrVI",
            all,
            false,
            if all {
                "FurrVI, Remove clothing and Object spooner present.".to_string()
            } else {
                "Markers missing now; the launcher re-stages the trainer and refuses to start if they are still missing.".to_string()
            },
        ));
    }

    let title = p.var("title").unwrap_or("<package>\\game_scarlett_master.viper").to_string();
    let game_command = (!p.host_args.is_empty()).then(|| {
        // Show the command the host really gets with this plan's values.
        let dlss = g.upscaler.dlss_mode().unwrap_or("quality").to_string();
        let args: Vec<String> = p
            .host_args
            .iter()
            .filter_map(|a| match a.as_str() {
                "$title" => Some(title.clone()),
                "$Dlss" => Some(dlss.clone()),
                "\"--$Console\"" => Some(format!("--{}", g.console.cli())),
                "$consoleFlag" => (g.console == crate::config::ConsoleProfile::SeriesS).then(|| "--series-s".to_string()),
                "$frameGenFlag" => (!g.frame_generation).then(|| "--no-framegen-ready".to_string()),
                _ => Some(a.clone()),
            })
            .collect();
        display_command(&host.display().to_string(), &args)
    });

    finish(LaunchPlan {
        tier: Tier::High,
        script: script.display().to_string(),
        launcher_command: display_command(&program, &args),
        program,
        args,
        env,
        cwd: script.parent().map(|d| d.display().to_string()).unwrap_or_default(),
        game_command,
        settings,
        checks,
        ready: false,
        blockers: vec![],
        run_prefix: None,
        runs_dir: layout.runs_dir().display().to_string(),
        host_exe: Some(host.display().to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::super::test_support::fake_root;
    use super::*;
    use crate::config::{AppConfig, Resolution};
    use crate::hardware::rules::tests::{dev_pc, hw};
    use crate::hardware::RebarStatus;

    #[test]
    fn preserves_exe_name_and_args() {
        let r = fake_root(b"x");
        let cfg = AppConfig::default();
        let h = dev_pc();
        let p = plan(&PlanInput { layout: &r.layout, cfg: &cfg, hw: Some(&h), running: &[], launcher_busy: false });
        assert_eq!(p.args.len(), 6, "HIGH launcher takes no parameters: {:?}", p.args);
        assert!(p.checks.iter().find(|c| c.id == "host-args").unwrap().ok);
        let gc = p.game_command.unwrap();
        assert!(gc.contains(r"target\release\victory-fox-strong3-rt.exe"));
        assert!(gc.ends_with("--series-s --dlss quality --no-framegen-ready"));
        assert!(p.ready, "blockers: {:?}", p.blockers);
    }

    #[test]
    fn high_environment_values() {
        let r = fake_root(b"x");
        let mut cfg = AppConfig::default();
        cfg.graphics.high.resolution = Resolution::R1440;
        let h = dev_pc();
        let p = plan(&PlanInput { layout: &r.layout, cfg: &cfg, hw: Some(&h), running: &[], launcher_busy: false });
        let s = |k: &str| p.settings.iter().find(|s| s.key == k).unwrap().clone();
        assert_eq!(s("textureRoom").effective, "94");
        let res = s("resolution");
        assert_eq!((res.status, res.effective.as_str(), res.matches), (ApplyStatus::Fixed, "1920x1080", false));
        assert_eq!(s("upscaler").effective, "quality");
        // Options the launcher hard-codes are not offered at all.
        for gone in ["ambientMode", "ambientFloor", "bakeSources", "framesInFlight", "rayTracing", "hideOverlay", "osd"] {
            assert!(p.settings.iter().all(|s| s.key != gone), "{gone}");
        }
        assert!(p.env.is_empty());
    }

    #[test]
    fn v1_script_takes_display_dlss_and_texture() {
        let r = super::super::test_support::fake_root_v1();
        let mut cfg = AppConfig::default();
        cfg.graphics.high.resolution = Resolution::R1440;
        cfg.graphics.high.upscaler = crate::config::Upscaler::DlssBalanced;
        cfg.graphics.high.mouse_look = true;
        cfg.graphics.high.mouse_sensitivity = 0.5;
        cfg.trainer.fps_counter = false;
        cfg.graphics.high.console = crate::config::ConsoleProfile::SeriesX;
        cfg.graphics.high.frame_generation = true;
        let h = dev_pc();
        let p = plan(&PlanInput { layout: &r.layout, cfg: &cfg, hw: Some(&h), running: &[], launcher_busy: false });
        let after = |f: &str| p.args.iter().position(|a| a == f).map(|i| p.args[i + 1].as_str());
        assert_eq!(after("-DisplayMode"), Some("2560x1440"));
        assert_eq!(after("-Dlss"), Some("balanced"));
        assert_eq!(after("-TextureRoomPercent"), Some("94"));
        assert!(p.args.iter().any(|a| a == "-MouseLook"));
        assert_eq!(after("-MouseSensitivity"), Some("0.5"));
        assert_eq!(after("-FpsCounter"), Some("Off"));
        assert_eq!(after("-Console"), Some("series-x"));
        assert_eq!(after("-FrameGen"), Some("On"));
        let gc = p.game_command.clone().unwrap();
        // Series X is the host's default: no console flag (it knows only --series-s).
        assert!(gc.contains("viper") && gc.ends_with(" --dlss balanced") && !gc.contains("--series-"), "{gc}");
        for k in ["resolution", "upscaler", "textureRoom", "mouseLook", "fpsCounter", "console", "frameGeneration"] {
            assert_eq!(p.settings.iter().find(|s| s.key == k).unwrap().status, ApplyStatus::Applied, "{k}");
        }
        assert!(p.checks.iter().find(|c| c.id == "host-args").unwrap().ok);
    }

    #[test]
    fn refuses_non_rtx() {
        let r = fake_root(b"x");
        let cfg = AppConfig::default();
        let h = hw("AMD Radeon RX 7900 XTX", 0x1002, 24, RebarStatus::Enabled, "AMD Ryzen 9 7950X", 16, 2);
        let p = plan(&PlanInput { layout: &r.layout, cfg: &cfg, hw: Some(&h), running: &[], launcher_busy: false });
        assert!(!p.ready);
        assert!(!p.checks.iter().find(|c| c.id == "rtx").unwrap().ok);
        let p = plan(&PlanInput { layout: &r.layout, cfg: &cfg, hw: None, running: &[], launcher_busy: false });
        assert!(!p.ready, "no detection = no HIGH");
    }

    #[test]
    fn live_high_plan_is_ready_on_this_pc() {
        let root = Path::new(r"C:\Users\dev\Downloads\GTA");
        if !root.join(crate::paths::HIGH_LAUNCHER_REL).is_file() {
            return;
        }
        let layout = crate::paths::InstallLayout::from_root(root);
        let cfg = AppConfig::default();
        let h = dev_pc();
        let p = plan(&PlanInput { layout: &layout, cfg: &cfg, hw: Some(&h), running: &[], launcher_busy: false });
        let hard: Vec<_> = p.checks.iter().filter(|c| c.blocking && !c.ok && c.id != "single-instance").collect();
        assert!(hard.is_empty(), "{hard:#?}");
        for s in &p.settings {
            eprintln!("{:<22} {:<12} want {:<14} game {:<14} {:?}", s.label, format!("{:?}", s.status), s.requested, s.effective, s.via);
        }
        for k in ["resolution", "upscaler", "textureRoom", "mouseLook", "fpsCounter", "console", "frameGeneration", "trainer", "rayTracing"] {
            assert_eq!(p.settings.iter().find(|s| s.key == k).map(|s| s.status), Some(ApplyStatus::Applied), "{k}");
        }
        let after = |p: &LaunchPlan, f: &str| p.args.iter().position(|a| a == f).map(|i| p.args[i + 1].clone());
        assert_eq!((after(&p, "-Trainer").as_deref(), after(&p, "-RayTracing").as_deref()), (Some("On"), Some("Off")));
        let mut cfg = AppConfig::default();
        cfg.trainer.enabled = false;
        cfg.graphics.high.ray_tracing = true;
        let p = plan(&PlanInput { layout: &layout, cfg: &cfg, hw: Some(&h), running: &[], launcher_busy: false });
        assert_eq!((after(&p, "-Trainer").as_deref(), after(&p, "-RayTracing").as_deref()), (Some("Off"), Some("On")));
    }
}

/// What the launcher last passed HIGH for the choices its F1 menu can change too (`<config>\high-menu-sync.json`).
/// The script writes them into victory-settings.txt at every start; a different value there afterwards means the
/// player changed it in the F1 menu, and the launcher takes it over instead of resetting it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MenuSync {
    pub console: String,
    pub dlss: String,
    pub framegen: bool,
}

impl Default for MenuSync {
    /// The 1.0.3 script's defaults, which every start wrote before the launcher passed its own.
    fn default() -> Self {
        Self { console: "series-s".into(), dlss: "quality".into(), framegen: false }
    }
}

impl MenuSync {
    pub fn of(g: &crate::config::GraphicsSettings) -> Self {
        Self { console: g.console.cli().into(), dlss: g.upscaler.dlss_mode().unwrap_or("quality").into(), framegen: g.frame_generation }
    }
}

/// Takes the F1 menu's saved choices (victory-settings.txt) that differ from what the launcher last passed into
/// the HIGH graphics settings. Returns the names of what changed.
pub fn adopt_menu_choices(g: &mut crate::config::GraphicsSettings, menu: &str, last: &MenuSync) -> Vec<&'static str> {
    use crate::config::{ConsoleProfile, Upscaler};
    let saved = |k: &str| {
        menu.lines()
            .filter_map(|l| l.split_once('='))
            .filter(|(n, _)| n.trim() == k)
            .map(|(_, v)| v.trim().to_string())
            .last()
    };
    let mut changed = Vec::new();
    if let Some(c) = saved("VICTORY_MENU_CONSOLE").filter(|c| *c != last.console) {
        match c.as_str() {
            "series-s" => g.console = ConsoleProfile::SeriesS,
            "series-x" => g.console = ConsoleProfile::SeriesX,
            _ => {}
        }
        if matches!(c.as_str(), "series-s" | "series-x") {
            changed.push("console");
        }
    }
    if let Some(d) = saved("VICTORY_MENU_DLSS").filter(|d| *d != last.dlss) {
        let u = match d.as_str() {
            "quality" => Some(Upscaler::DlssQuality),
            "balanced" => Some(Upscaler::DlssBalanced),
            "performance" => Some(Upscaler::DlssPerformance),
            "off" => Some(Upscaler::DlssOff),
            _ => None, // DLAA / off: the 1.0.3 script can't be told those
        };
        if let Some(u) = u {
            g.upscaler = u;
            changed.push("dlss");
        }
    }
    if let Some(on) = saved("VICTORY_MENU_FRAMEGEN").map(|f| f.parse::<u32>().map(|n| n > 0).unwrap_or(false)).filter(|on| *on != last.framegen) {
        g.frame_generation = on;
        changed.push("frameGeneration");
    }
    changed
}

#[cfg(test)]
mod menu_sync_tests {
    use super::*;

    #[test]
    fn f1_changes_are_taken_over() {
        let mut g = crate::config::GraphicsSettings::default();
        let last = MenuSync::default();
        // what the script wrote: nothing to take over
        assert!(adopt_menu_choices(&mut g, "VICTORY_MENU_CONSOLE=series-s\nVICTORY_MENU_DLSS=quality\nVICTORY_MENU_FRAMEGEN=0\n", &last).is_empty());
        // the player picked Series X, DLAA and 2x frame generation in F1
        let menu = "VICTORY_X=1\nVICTORY_MENU_CONSOLE=series-s\nVICTORY_MENU_CONSOLE=series-x\nVICTORY_MENU_DLSS=dlaa\nVICTORY_MENU_FRAMEGEN=2\n";
        assert_eq!(adopt_menu_choices(&mut g, menu, &last), vec!["console", "frameGeneration"]);
        assert_eq!(g.console, crate::config::ConsoleProfile::SeriesX);
        assert!(g.frame_generation);
        // the next start passes those, so the same file changes nothing
        let now = MenuSync::of(&g);
        assert!(adopt_menu_choices(&mut g, menu, &now).is_empty());
    }
}

//! MID adapter: `cool_fox-release\strong3\Launch-Impressed-3436-SM-Frozen-1F30.ps1`.
//!
//! FurrVI passes `-AmbientMode`, `-AmbientFloor`, the tuning parameters (`-TextureRoomPercent`,
//! `-Ccd`, `-LaneCore`, `-WindowsBarMB/-Pct`, `-CardStepsMB`, `-SubmitFrames`) and `-FpsCounter`.
//! Development switches (`-SeedRun`, the candidate builds, `-BakeSources`, `-HideFurrVI`) are never passed.

use super::facts;
use super::probe::{ParamEffect, ScriptProbe};
use super::*;
use crate::config::{CcdPlacement, Tier};
use crate::hardware::rules;

/// Full SHA-256 of the frozen 1F30 build (the script compares the whole hash).
pub const FROZEN_SHA256: &str = "1F30F1D5DB95DB68D1863C3339723C37407830466565EEDB92C34E5D8003397C";
pub const FROZEN_PREFIX: &str = "1F30F1D5DB95";

/// The MID launcher accepts -CardStepsMB 8, 16 or 32; pick the nearest.
pub fn card_steps_choice(mb: u32) -> u32 {
    match mb {
        0..=11 => 8,
        12..=23 => 16,
        _ => 32,
    }
}

pub fn plan(input: &PlanInput) -> LaunchPlan {
    plan_with(input, &input.layout.mid_launcher())
}

/// The plan for a given launch script: the developer's (`plan`) or a downloaded build's (`tierbuild::plan`, which
/// keeps only the arguments: each is passed only when that script declares the parameter).
pub fn plan_with(input: &PlanInput, script: &Path) -> LaunchPlan {
    let layout = input.layout;
    let script = script.to_path_buf();
    let probe = ScriptProbe::read(&script).ok();
    let g = &input.cfg.graphics.mid;
    let program = powershell_exe();
    let mut args = base_args(&script);
    let mut settings = Vec::new();
    let mut env: Vec<EnvVar> = Vec::new();
    let mut checks = common_checks(input, &script, probe.as_ref());

    let empty = ScriptProbe::default();
    let p = probe.as_ref().unwrap_or(&empty);
    let frozen = p.var("frozen").map(PathBuf::from).unwrap_or_else(|| layout.mid_frozen_exe());
    let host_reads = |var: &str| -> Option<bool> { facts::file_contains(&frozen, &[var]).ok().map(|v| v[0]) };

    // ---- flags the script declares --------------------------------------------------------
    let mut flag = |name: &str, key: &str, label: &str, value: Option<String>, requested: String| {
        match p.param_effect(name) {
            ParamEffect::Absent => settings.push(unsupported(key, label, requested, "(script default)", &format!("This MID launcher has no -{name} parameter."))),
            effect => {
                args.push(format!("-{name}"));
                if let Some(v) = &value {
                    args.push(v.clone());
                }
                let (status, note) = if effect == ParamEffect::Effective {
                    (ApplyStatus::Applied, format!("Passed as -{name}."))
                } else {
                    (
                        ApplyStatus::NoEffect,
                        format!("Passed as -{name}, but the MID launcher only reads it for its candidate builds; the frozen 1F30 path ignores it."),
                    )
                };
                settings.push(SettingApplication {
                    key: key.into(),
                    label: label.into(),
                    effective: if status == ApplyStatus::Applied { requested.clone() } else { "(ignored on this path)".into() },
                    matches: status == ApplyStatus::Applied,
                    requested,
                    status,
                    via: Some(format!("-{name}")),
                    note,
                });
            }
        }
    };
    flag("AmbientMode", "ambientMode", "Ambient lighting", Some(g.ambient_mode.flag().into()), g.ambient_mode.flag().into());
    flag("AmbientFloor", "ambientFloor", "Ambient floor", Some(format!("{:.2}", g.ambient_floor)), format!("{:.2}", g.ambient_floor));
    let fps = if input.cfg.trainer.fps_counter { "On" } else { "Off" };
    flag("FpsCounter", "fpsCounter", "FPS counter", Some(fps.into()), fps.into());
    // An older script without -Trainer always injects it, which only matters when asked for Off.
    if !input.cfg.trainer.enabled || p.param_effect("Trainer") != ParamEffect::Absent {
        let t = if input.cfg.trainer.enabled { "On" } else { "Off" };
        flag("Trainer", "trainer", "Mod menu", Some(t.into()), t.into());
    }
    let mode = g.resolution.display_mode();
    flag("DisplayMode", "resolution", "Resolution", Some(mode.into()), mode.into());
    let fsr = g.fsr_quality.min(4).to_string();
    flag("FsrQuality", "fsrQuality", "FSR quality", Some(fsr.clone()), fsr);
    let sharpen = format!("{:.2}", g.fsr_sharpen);
    flag("FsrSharpen", "fsrSharpen", "FSR sharpening", Some(sharpen.clone()), sharpen);
    flag("Console", "console", "Console profile", Some(g.console.cli().into()), g.console.cli().into());
    let caps = input.hw.map(|h| rules::capabilities(h, &input.cfg.hardware_overrides));
    let exe = p.var("runtime").and_then(|r| Path::new(r).file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "furrvi-mid.exe".into());
    settings.push(smooth_motion(&exe, caps.as_ref().map(|c| c.smooth_motion).unwrap_or(false)));

    // ---- environment mapping (MID tuning variables) ---------------------------------------
    let auto = input.hw.map(rules::auto_tuning);
    let tuning = auto.as_ref().map(|a| rules::effective_tuning(a, &input.cfg.hardware_overrides, Tier::Mid));
    // A script parameter wins (the script then sets the variable from it); without one, the
    // variable is reported as the script sets it.
    let mut envset = |key: &str, label: &str, var: &str, desired: Option<String>, param: (&str, String)| {
        let requested = desired.clone().unwrap_or_else(|| "(unset)".into());
        if p.param_effect(param.0) == ParamEffect::Effective {
            args.push(format!("-{}", param.0));
            args.push(param.1.clone());
            settings.push(SettingApplication {
                key: key.into(),
                label: label.into(),
                effective: requested.clone(),
                requested,
                status: ApplyStatus::Applied,
                via: Some(format!("-{}", param.0)),
                matches: true,
                note: format!("Passed as -{} {}; the launcher sets {var} from it.", param.0, param.1),
            });
            return;
        }
        let (s, e) = resolve_env(p, host_reads(var), EnvRequest { key, label, var, desired, requested });
        settings.push(s);
        if let Some(e) = e {
            env.push(e);
        }
    };
    let fif = g.frames_in_flight.clamp(1, 2).to_string();
    envset("framesInFlight", "Frames in flight", "VICTORY_SUBMIT_FRAMES", Some(fif.clone()), ("SubmitFrames", fif));
    if let Some(t) = &tuning {
        let tex = t.texture_room_percent.clamp(40, 95).to_string();
        envset("textureRoom", "Texture memory", "VICTORY_TEXTURE_ROOM_PERCENT", Some(tex.clone()), ("TextureRoomPercent", tex));
        let (ccd_env, ccd_flag) = match t.ccd {
            CcdPlacement::Far => (Some("far".to_string()), "far"),
            CcdPlacement::Off => (None, "off"),
        };
        envset("ccd", "CCD placement", "VICTORY_CCD", ccd_env, ("Ccd", ccd_flag.into()));
        let lane = if t.lane_core { "1" } else { "0" }.to_string();
        envset("laneCore", "Lane core", "VICTORY_LANE_CORE", Some(lane.clone()), ("LaneCore", lane));
        let (mb, pct) = (t.rebar_windows.mb.min(4096).to_string(), t.rebar_windows.pct.min(100).to_string());
        envset("rebarMb", "ReBAR windows (MB)", "VICTORY_WINDOWS_BAR_MB", Some(mb.clone()), ("WindowsBarMB", mb));
        envset("rebarPct", "ReBAR windows (%)", "VICTORY_WINDOWS_BAR_PCT", Some(pct.clone()), ("WindowsBarPct", pct));
        let steps = card_steps_choice(t.card_steps_mb).to_string();
        envset("cardStepsMb", "Card-step buffer", "VICTORY_CARD_STEPS_MB", Some(steps.clone()), ("CardStepsMB", steps));
    }

    // ---- MID-specific checks --------------------------------------------------------------
    checks.push(file_check("frozen-exe", "Frozen MID executable", &frozen, true));
    // The script pins its frozen build by full SHA-256 (`$expect`); FurrVI checks the same hash,
    // so a new frozen build is followed when the script is updated, never silently accepted.
    let expect = p.expected_sha256.clone();
    checks.push(check(
        "script-hash-check",
        "Launcher pins its frozen build hash",
        expect.is_some(),
        true,
        match &expect {
            Some(h) => format!("$expect = {}…{}", &h[..12], if h.starts_with(FROZEN_PREFIX) { " (1F30)" } else { "" }),
            None => "The script's $expect hash line was not found; refusing to launch an unverified build.".into(),
        },
    ));
    if let (true, Some(want)) = (frozen.is_file(), &expect) {
        match facts::sha256_file(&frozen) {
            Ok(h) => {
                let ok = &h == want;
                checks.push(check(
                    "frozen-sha",
                    "Frozen exe SHA-256",
                    ok,
                    true,
                    if ok { format!("{}… verified", &h[..12]) } else { format!("Hash {}… does not match the pinned {}…. Refusing to launch.", &h[..12], &want[..12]) },
                ));
            }
            Err(e) => checks.push(check("frozen-sha", "Frozen exe SHA-256", false, true, e)),
        }
    }
    if let (Some(runs), Some(seed)) = (p.var("runsDir"), p.param("SeedRun").and_then(|s| s.default.clone())) {
        let saves = Path::new(runs).join(&seed).join(r"data\7952987A\saves");
        let ok = saves.is_dir();
        checks.push(check("seed-saves", "Seed run has saves", ok, true, if ok { saves.display().to_string() } else { format!("Missing: {}", saves.display()) }));
    }
    let sync = layout.sync_trainer_script();
    checks.push(file_check("sync-trainer", "FurrVI Sync-Trainer.ps1", &sync, true));
    checks.push(file_check("viper-exe", "Viper patcher", &layout.viper_exe(), true));
    checks.push(file_check("shvi-core", "SHVI core", &layout.shvi_core(), true));

    let runs_dir = p.var("runsDir").map(str::to_string).unwrap_or_else(|| layout.runs_dir().display().to_string());
    let game_command = p.game_command.as_ref().map(|c| {
        let runtime = p.var("runtime").unwrap_or("<strong3>\\furrvi-mid.exe");
        let game = p.var("game").unwrap_or("<package>\\game_scarlett_master.viper");
        c.replacen("{0}", runtime, 1)
            .replacen("{1}", game, 1)
            .replacen("{2}", &format!("{runs_dir}\\{}<stamp>\\runtime.log", p.run_prefix.clone().unwrap_or_default()), 1)
            .replacen("{3}", g.console.cli(), 1)
    });

    finish(LaunchPlan {
        tier: Tier::Mid,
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
        run_prefix: p.run_prefix.clone(),
        runs_dir,
        // the script copies its frozen exe to furrvi-mid.exe beside itself and runs that
        host_exe: script.parent().map(|d| d.join(&exe).display().to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::super::test_support::fake_root;
    use super::*;
    use crate::config::{AmbientMode, AppConfig};
    use crate::hardware::rules::tests::dev_pc;
    use crate::processes::GameProcess;

    fn input<'a>(l: &'a crate::paths::InstallLayout, cfg: &'a AppConfig, hw: &'a HardwareReport, running: &'a [GameProcess]) -> PlanInput<'a> {
        PlanInput { layout: l, cfg, hw: Some(hw), running, launcher_busy: false }
    }

    fn arg_after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
        args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(String::as_str)
    }

    #[test]
    fn maps_settings_to_script_flags() {
        let r = fake_root(b"not the frozen build");
        let mut cfg = AppConfig::default();
        cfg.graphics.mid.ambient_mode = AmbientMode::Estimate;
        cfg.graphics.mid.ambient_floor = 0.35;
        let hw = dev_pc();
        let p = plan(&input(&r.layout, &cfg, &hw, &[]));
        assert_eq!(&p.args[..6], &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", r.layout.mid_launcher().to_str().unwrap()]);
        assert_eq!(arg_after(&p.args, "-AmbientMode"), Some("Estimate"));
        assert_eq!(arg_after(&p.args, "-AmbientFloor"), Some("0.35"));
        // Development-only switches are never passed.
        for dev in ["-SeedRun", "-MandyFriendlyCandidate", "-SkinVisualCandidate", "-BakeSources", "-HideFurrVI", "-Osd"] {
            assert!(!p.args.iter().any(|a| a == dev), "{dev}");
        }
        let s = |k: &str| p.settings.iter().find(|s| s.key == k).unwrap().clone();
        assert_eq!(s("ambientMode").status, ApplyStatus::Applied);
        assert_eq!(s("ambientFloor").status, ApplyStatus::Applied);
        for gone in ["bakeSources", "hideOverlay", "upscaler", "frameGeneration", "rayTracing", "osd"] {
            assert!(p.settings.iter().all(|s| s.key != gone), "{gone}");
        }
    }

    #[test]
    fn defaults_pass_brief_defaults() {
        let r = fake_root(b"x");
        let cfg = AppConfig::default();
        let hw = dev_pc();
        let p = plan(&input(&r.layout, &cfg, &hw, &[]));
        assert_eq!(arg_after(&p.args, "-AmbientMode"), Some("Constant"));
        assert_eq!(arg_after(&p.args, "-AmbientFloor"), Some("0.28"));

    }

    #[test]
    fn tuning_is_reported_as_fixed_and_never_overridden() {
        let r = fake_root(b"x");
        let mut cfg = AppConfig::default();
        cfg.hardware_overrides.mode = crate::config::TuningMode::Manual;
        cfg.hardware_overrides.texture_room_percent_mid = Some(70);
        let hw = dev_pc();
        let p = plan(&input(&r.layout, &cfg, &hw, &[]));
        assert!(p.env.is_empty(), "MID clears VICTORY_* and sets FURRVI_OSD itself: {:?}", p.env);
        let t = p.settings.iter().find(|s| s.key == "textureRoom").unwrap();
        assert_eq!(t.status, ApplyStatus::Fixed);
        assert_eq!(t.effective, "88");
        assert!(!t.matches);
        let c = p.settings.iter().find(|s| s.key == "cardStepsMb").unwrap();
        assert_eq!((c.effective.as_str(), c.matches), ("16", true));
    }

    #[test]
    fn refuses_on_hash_mismatch() {
        let r = fake_root(b"tampered");
        let cfg = AppConfig::default();
        let hw = dev_pc();
        let p = plan(&input(&r.layout, &cfg, &hw, &[]));
        let c = p.checks.iter().find(|c| c.id == "frozen-sha").unwrap();
        assert!(!c.ok && c.blocking);
        assert!(!p.ready);
        assert!(p.blockers.iter().any(|b| b.contains("SHA-256")));
        // Everything else in the fake root is in place.
        let others: Vec<_> = p.checks.iter().filter(|c| !c.ok && c.id != "frozen-sha").collect();
        assert!(others.is_empty(), "{others:?}");
    }

    #[test]
    fn refuses_when_game_running() {
        let r = fake_root(b"x");
        let cfg = AppConfig::default();
        let hw = dev_pc();
        let running = [GameProcess { pid: 42, name: "furrvi-mid.exe".into(), path: None, tier: None }];
        let p = plan(&input(&r.layout, &cfg, &hw, &running));
        let c = p.checks.iter().find(|c| c.id == "single-instance").unwrap();
        assert!(!c.ok && c.detail.contains("pid 42"));
    }

    #[test]
    fn refuses_other_package() {
        let r = fake_root(b"x");
        let mut layout = r.layout.clone();
        layout.package_dir = r.dir.path().join("other");
        let cfg = AppConfig::default();
        let hw = dev_pc();
        let p = plan(&input(&layout, &cfg, &hw, &[]));
        assert!(!p.checks.iter().find(|c| c.id == "package-match").unwrap().ok);
    }

    #[test]
    fn v1_script_takes_tuning_as_parameters() {
        let r = super::super::test_support::fake_root_v1();
        let mut cfg = AppConfig::default();
        cfg.hardware_overrides.mode = crate::config::TuningMode::Manual;
        cfg.hardware_overrides.texture_room_percent_mid = Some(70);
        cfg.hardware_overrides.ccd = Some(CcdPlacement::Off);
        cfg.hardware_overrides.lane_core = Some(false);
        cfg.hardware_overrides.card_steps_mb = Some(13);
        cfg.graphics.mid.frames_in_flight = 1;
        cfg.trainer.fps_counter = false;
        cfg.graphics.mid.resolution = crate::config::Resolution::R1440;
        cfg.graphics.mid.fsr_quality = 4;
        cfg.graphics.mid.fsr_sharpen = 0.7;
        cfg.graphics.mid.console = crate::config::ConsoleProfile::SeriesX;
        let hw = dev_pc();
        let p = plan(&input(&r.layout, &cfg, &hw, &[]));
        for (flag, v) in [
            ("-TextureRoomPercent", "70"),
            ("-Ccd", "off"),
            ("-LaneCore", "0"),
            ("-WindowsBarMB", "1024"),
            ("-WindowsBarPct", "95"),
            ("-CardStepsMB", "16"),
            ("-SubmitFrames", "1"),
            ("-FpsCounter", "Off"),
            ("-DisplayMode", "2560x1440"),
            ("-FsrQuality", "4"),
            ("-FsrSharpen", "0.70"),
            ("-Console", "series-x"),
        ] {
            assert_eq!(arg_after(&p.args, flag), Some(v), "{flag}");
        }
        for k in ["textureRoom", "ccd", "laneCore", "rebarMb", "rebarPct", "cardStepsMb", "framesInFlight", "fpsCounter", "resolution", "fsrQuality", "fsrSharpen", "console"] {
            let s = p.settings.iter().find(|s| s.key == k).unwrap();
            assert_eq!(s.status, ApplyStatus::Applied, "{k}");
        }
        assert!(p.env.is_empty());
    }

    #[test]
    fn card_steps_snap_to_allowed_values() {
        assert_eq!([card_steps_choice(4), card_steps_choice(8), card_steps_choice(12), card_steps_choice(16), card_steps_choice(40)], [8, 8, 16, 16, 32]);
    }

    /// Dry run against the real install and live hardware: builds the plan, starts nothing.
    #[test]
    fn live_mid_dry_run() {
        let root = Path::new(r"C:\Users\dev\Downloads\GTA");
        if !root.join(crate::paths::MID_LAUNCHER_REL).is_file() {
            return;
        }
        let layout = crate::paths::InstallLayout::from_root(root);
        let cfg = AppConfig::default();
        let hw = crate::hardware::detect();
        let running = crate::processes::list_game_processes();
        let p = plan(&PlanInput { layout: &layout, cfg: &cfg, hw: Some(&hw), running: &running, launcher_busy: false });
        let hard: Vec<_> = p.checks.iter().filter(|c| c.blocking && !c.ok && c.id != "single-instance").collect();
        assert!(hard.is_empty(), "{hard:#?}");
        assert!(p.checks.iter().any(|c| c.id == "frozen-sha" && c.ok));
        let mut off = cfg.clone();
        off.trainer.enabled = false;
        let q = plan(&PlanInput { layout: &layout, cfg: &off, hw: Some(&hw), running: &running, launcher_busy: false });
        let t = q.settings.iter().find(|s| s.key == "trainer").expect("trainer setting");
        assert_eq!(t.status, ApplyStatus::Applied, "{}", t.note);
        assert!(q.args.windows(2).any(|w| w[0] == "-Trainer" && w[1] == "Off"), "{:?}", q.args);
        eprintln!("launcher: {}\ngame: {:?}", p.launcher_command, p.game_command);
        for s in &p.settings {
            eprintln!("{:<22} {:<12} want {:<14} game {:<14} {:?}", s.label, format!("{:?}", s.status), s.requested, s.effective, s.via);
        }
    }

    #[test]
    fn live_frozen_exe_hash_matches() {
        let exe = Path::new(r"C:\Users\dev\Downloads\GTA").join(crate::paths::MID_FROZEN_EXE_REL);
        if !exe.is_file() {
            return;
        }
        assert_eq!(facts::sha256_file(&exe).unwrap(), FROZEN_SHA256, "the original 1F30 freeze is untouched");
        // The live script pins whichever frozen build it plays; that one must match too.
        let script = Path::new(r"C:\Users\dev\Downloads\GTA").join(crate::paths::MID_LAUNCHER_REL);
        let p = ScriptProbe::read(&script).unwrap();
        let pinned = PathBuf::from(p.var("frozen").unwrap());
        assert_eq!(&facts::sha256_file(&pinned).unwrap(), p.expected_sha256.as_ref().unwrap());
    }
}

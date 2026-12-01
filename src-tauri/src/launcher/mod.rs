//! Launch service. Each tier has an adapter that turns the saved settings into a call of that
//! tier's existing PowerShell launcher. The scripts keep all performance logic; the adapters
//! validate, pass only what a script accepts, and report what each setting does.

pub mod facts;
pub mod high;
pub mod mid;
pub mod probe;
pub mod runner;

use crate::config::{AppConfig, Tier};
use crate::hardware::HardwareReport;
use crate::paths::{self, InstallLayout};
use crate::processes::GameProcess;
use probe::ScriptProbe;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ApplyStatus {
    /// Passed to the script as a flag or environment variable.
    Applied,
    /// The script sets this itself; the value shown is what the game gets.
    Fixed,
    /// Accepted by the script but not read on this launch path.
    NoEffect,
    /// Neither the script nor the host has an input for it.
    Unsupported,
    /// Controlled outside the game (NVIDIA driver profile).
    Driver,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SettingApplication {
    pub key: String,
    pub label: String,
    pub requested: String,
    pub effective: String,
    pub status: ApplyStatus,
    /// `-AmbientMode`, `env VICTORY_X`, `victory-settings.txt`, ...
    pub via: Option<String>,
    pub matches: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PreflightCheck {
    pub id: String,
    pub label: String,
    pub ok: bool,
    pub blocking: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EnvVar {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPlan {
    pub tier: Tier,
    pub script: String,
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<EnvVar>,
    pub cwd: String,
    pub launcher_command: String,
    pub game_command: Option<String>,
    pub settings: Vec<SettingApplication>,
    pub checks: Vec<PreflightCheck>,
    pub ready: bool,
    pub blockers: Vec<String>,
    pub run_prefix: Option<String>,
    pub runs_dir: String,
    /// The host executable this start runs (shader pre-compiling uses it), when known.
    pub host_exe: Option<String>,
}

pub struct PlanInput<'a> {
    pub layout: &'a InstallLayout,
    pub cfg: &'a AppConfig,
    pub hw: Option<&'a HardwareReport>,
    pub running: &'a [GameProcess],
    pub launcher_busy: bool,
}

pub fn powershell_exe() -> String {
    // Wine / Proton have no Windows PowerShell 5.1: PowerShell 7 installed into the prefix runs the scripts
    if crate::platform::on_linux() {
        if let Some(p) = crate::platform::pwsh_exe() {
            return p.display().to_string();
        }
    }
    if let Some(root) = std::env::var_os("SystemRoot") {
        let p = PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        if p.is_file() {
            return p.display().to_string();
        }
    }
    "powershell.exe".to_string()
}

/// `-NoProfile -ExecutionPolicy Bypass -File <script>`: each element is its own argv entry, so
/// no value is ever parsed as PowerShell code.
pub fn base_args(script: &Path) -> Vec<String> {
    vec![
        "-NoProfile".into(),
        "-NonInteractive".into(),
        "-ExecutionPolicy".into(),
        "Bypass".into(),
        "-File".into(),
        script.display().to_string(),
    ]
}

/// Readable command line for the Tools page (display only; never executed).
pub fn display_command(program: &str, args: &[String]) -> String {
    std::iter::once(program.to_string())
        .chain(args.iter().cloned())
        .map(|a| if a.contains(' ') || a.is_empty() { format!("\"{a}\"") } else { a })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn check(id: &str, label: &str, ok: bool, blocking: bool, detail: impl Into<String>) -> PreflightCheck {
    PreflightCheck { id: id.into(), label: label.into(), ok, blocking, detail: detail.into() }
}

pub(crate) fn file_check(id: &str, label: &str, path: &Path, blocking: bool) -> PreflightCheck {
    let ok = path.exists();
    check(id, label, ok, blocking, if ok { path.display().to_string() } else { format!("Missing: {}", path.display()) })
}

/// Checks both adapters share: single instance, script present, package valid and the same
/// package the script plays.
pub(crate) fn common_checks(input: &PlanInput, script: &Path, probe: Option<&ScriptProbe>) -> Vec<PreflightCheck> {
    let mut out = Vec::new();
    let names: Vec<String> = probe
        .map(|p| p.process_guard.clone())
        .filter(|g| !g.is_empty())
        .unwrap_or_else(|| crate::processes::GAME_PROCESS_NAMES.iter().map(|s| s.to_string()).collect());
    let running: Vec<_> = input
        .running
        .iter()
        .filter(|p| {
            names.iter().any(|n| p.name.trim_end_matches(".exe").eq_ignore_ascii_case(n))
                || crate::processes::GAME_PROCESS_NAMES.iter().any(|n| p.name.trim_end_matches(".exe").eq_ignore_ascii_case(n))
        })
        .collect();
    out.push(check(
        "single-instance",
        "No game running",
        running.is_empty(),
        true,
        if running.is_empty() {
            "No Victory process is open.".to_string()
        } else {
            format!(
                "Already running: {}. Close it first (Tools → Close running game).",
                running.iter().map(|p| format!("{} (pid {})", p.name, p.pid)).collect::<Vec<_>>().join(", ")
            )
        },
    ));
    out.push(check(
        "launcher-idle",
        "No launch in progress",
        !input.launcher_busy,
        true,
        if input.launcher_busy { "A launcher script started by FurrVI is still running." } else { "Idle." },
    ));
    out.push(file_check("script", "Tier launcher script", script, true));
    let pkg = paths::validate_package(&input.layout.package_dir);
    out.push(check("package", "Game package", pkg.valid, true, format!("{} {}", pkg.path, pkg.message)));
    if let Some(dir) = probe.and_then(|p| p.game_dir()) {
        let same = paths::same_path(Path::new(dir), &input.layout.package_dir);
        out.push(check(
            "package-match",
            "Launcher uses the selected package",
            same,
            true,
            if same {
                dir.to_string()
            } else {
                format!(
                    "The tier launcher plays {dir}, but FurrVI is set to {}. Select that package in Settings (the scripts are not modified).",
                    input.layout.package_dir.display()
                )
            },
        ));
    }
    out
}

pub(crate) fn finish(mut plan: LaunchPlan) -> LaunchPlan {
    plan.blockers = plan.checks.iter().filter(|c| c.blocking && !c.ok).map(|c| format!("{}: {}", c.label, c.detail)).collect();
    plan.ready = plan.blockers.is_empty();
    plan
}

/// Environment variable setting. The order of precedence follows what the script does:
/// a value it writes to its settings file or assigns at top level wins; a `VICTORY_*` value is
/// wiped when the script clears inherited variables; otherwise the child gets ours, but only
/// if the host executable actually reads that variable.
pub(crate) struct EnvRequest<'a> {
    pub key: &'a str,
    pub label: &'a str,
    pub var: &'a str,
    pub desired: Option<String>,
    pub requested: String,
}

pub(crate) fn resolve_env(probe: &ScriptProbe, host_reads: Option<bool>, r: EnvRequest) -> (SettingApplication, Option<EnvVar>) {
    let want = r.desired.clone().unwrap_or_else(|| "(unset)".into());
    let mk = |status, effective: String, via: Option<String>, note: String| SettingApplication {
        key: r.key.into(),
        label: r.label.into(),
        requested: r.requested.clone(),
        matches: effective == want,
        effective,
        status,
        via,
        note,
    };
    if let Some(v) = probe.fixed_settings.get(r.var) {
        return (
            mk(ApplyStatus::Fixed, v.clone(), Some("victory-settings.txt".into()), format!("The launcher writes {}={v} into its settings file on every launch.", r.var)),
            None,
        );
    }
    if let Some(v) = probe.env_fixed.get(r.var) {
        return (
            mk(ApplyStatus::Fixed, v.clone(), Some(format!("script $env:{}", r.var)), format!("The launcher script sets {}={v} itself.", r.var)),
            None,
        );
    }
    if r.var.starts_with("VICTORY_") && probe.clears_victory_env {
        return (
            mk(
                ApplyStatus::Fixed,
                "(unset)".into(),
                Some("script clears VICTORY_*".into()),
                "The launcher clears inherited VICTORY_* variables, so a value from FurrVI would not reach the game.".into(),
            ),
            None,
        );
    }
    if host_reads == Some(false) {
        return (mk(ApplyStatus::Unsupported, "(not read)".into(), None, format!("The tier's game host does not read {}.", r.var)), None);
    }
    let note = if host_reads.is_none() { "Host executable not found; the variable is passed but could not be verified." } else { "Passed to the launcher's environment." };
    let ev = r.desired.clone().map(|value| EnvVar { name: r.var.into(), value });
    (mk(ApplyStatus::Applied, want.clone(), Some(format!("env {}", r.var)), note.into()), ev)
}

/// A setting passed as a script parameter that the script declares and reads.
pub(crate) fn applied_param(key: &str, label: &str, param: &str, value: &str, sets: &str) -> SettingApplication {
    SettingApplication {
        key: key.into(),
        label: label.into(),
        requested: value.into(),
        effective: value.into(),
        status: ApplyStatus::Applied,
        via: Some(format!("-{param}")),
        matches: true,
        note: format!("Passed as -{param} {value}; the launcher sets {sets} from it."),
    }
}

pub(crate) fn unsupported(key: &str, label: &str, requested: String, effective: &str, note: &str) -> SettingApplication {
    SettingApplication {
        key: key.into(),
        label: label.into(),
        matches: requested == effective,
        requested,
        effective: effective.into(),
        status: ApplyStatus::Unsupported,
        via: None,
        note: note.into(),
    }
}

pub(crate) fn fixed(key: &str, label: &str, requested: String, effective: String, via: &str, note: String) -> SettingApplication {
    SettingApplication {
        key: key.into(),
        label: label.into(),
        matches: requested == effective,
        requested,
        effective,
        status: ApplyStatus::Fixed,
        via: Some(via.into()),
        note,
    }
}

/// Smooth Motion is an NVIDIA driver feature set per executable; no script input.
pub(crate) fn smooth_motion(exe: &str, available: bool) -> SettingApplication {
    SettingApplication {
        key: "smoothMotion".into(),
        label: "NVIDIA Smooth Motion".into(),
        requested: if available { "NVIDIA Profile Inspector".into() } else { "Not available".into() },
        effective: if available { format!("driver profile for {exe}") } else { "Not available".into() },
        status: ApplyStatus::Driver,
        via: Some("NVIDIA Profile Inspector per-game profile".into()),
        matches: true,
        note: if available {
            format!("In NVIDIA Profile Inspector, select the profile for {exe} and enable Smooth Motion. It doubles shown frames in the driver; input lag rises slightly.")
        } else {
            "Needs an NVIDIA RTX 40 or 50 series GPU.".into()
        },
    }
}

pub fn on_off(b: bool) -> String {
    if b { "On".into() } else { "Off".into() }
}

pub fn build_plan(tier: Tier, input: &PlanInput) -> LaunchPlan {
    match tier {
        Tier::Mid => mid::plan(input),
        Tier::High => high::plan(input),
    }
}

#[cfg(test)]
pub mod test_support {
    use super::*;
    use crate::paths::*;

    /// A fake GTA root with the real scripts (as fixtures) and placeholder files.
    pub struct FakeRoot {
        pub dir: tempfile::TempDir,
        pub layout: InstallLayout,
    }

    pub fn fake_root(frozen_bytes: &[u8]) -> FakeRoot {
        fake_root_with(probe::tests::MID, probe::tests::HIGH, frozen_bytes)
    }

    /// Fake root running the scripts that take FurrVI's optional parameters.
    pub fn fake_root_v1() -> FakeRoot {
        fake_root_with(probe::tests::MID_V1, probe::tests::HIGH_V1, b"x")
    }

    pub fn fake_root_with(mid_script: &str, high_script: &str, frozen_bytes: &[u8]) -> FakeRoot {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let layout = InstallLayout::from_root(&root);
        let w = |rel: &str, data: &[u8]| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, data).unwrap();
        };
        // Point the MID script's hard-coded package/runs at this fake root.
        let mid = mid_script
            .replace(r"C:\Users\dev\Downloads\GTA", &root.display().to_string());
        w(MID_LAUNCHER_REL, mid.as_bytes());
        w(HIGH_LAUNCHER_REL, high_script.as_bytes());
        w(MID_FROZEN_EXE_REL, frozen_bytes);
        w(HIGH_EXE_REL, b"host VICTORY_AMBIENT VICTORY_DISPLAY_MODE");
        w(&format!(r"{PACKAGE_REL}\game_scarlett_master.exe"), b"exe");
        w(&format!(r"{PACKAGE_REL}\game_scarlett_master.viper"), b"FurrVI Remove clothing Object spooner");
        w(&format!(r"{PACKAGE_REL}\shvi\shvi_core.dll"), b"core");
        w(&format!(r"{STREAMLINE_REL}\sl.interposer.dll"), b"sl");
        w(r"viper\app\viper.exe", b"viper");
        w(r"FurrVI\Sync-Trainer.ps1", b"# sync");
        w(r"FurrVI\paths.ps1", b"# paths");
        w(r"victory-dev-v2\runs\fox-strong3-impressed-3436-sm-20261127-010748-873\data\7952987A\saves\s.bin", b"s");
        w(r"victory-dev-v2\runs\trustno1-nvidia-1080p-sm-trainer-20261127-085159-106\profile\victory\victory-settings.txt", b"");
        w(r"victory-dev-v2\runs\trustno1-nvidia-1080p-sm-trainer-20261127-085159-106\data\x", b"");
        FakeRoot { dir, layout }
    }

    #[test]
    fn display_command_quotes_spaces() {
        let s = display_command("powershell.exe", &["-File".into(), r"C:\a b\c.ps1".into()]);
        assert_eq!(s, r#"powershell.exe -File "C:\a b\c.ps1""#);
    }
}

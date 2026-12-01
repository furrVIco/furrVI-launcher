//! Runs a planned launch: starts the tier script with argv-separated arguments, captures its
//! output to a log file, and tracks the child until it exits.

use super::LaunchPlan;
use crate::config::Tier;
use once_cell::sync::Lazy;
use regex::Regex;
use serde::Serialize;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

const TAIL_LINES: usize = 200;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchSnapshot {
    pub tier: Tier,
    pub pid: u32,
    pub started_at: String,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub capture_log: String,
    /// Run folder reported by the script (MID: "... launch -> <run>").
    pub run_dir: Option<String>,
    pub tail: Vec<String>,
}

#[derive(Default)]
struct Shared {
    exit_code: Option<i32>,
    finished: bool,
    run_dir: Option<String>,
    tail: VecDeque<String>,
}

pub struct RunningLaunch {
    pub tier: Tier,
    pub pid: u32,
    pub started_at: String,
    pub capture_log: PathBuf,
    shared: Arc<Mutex<Shared>>,
}

static RUN_LINE: Lazy<Regex> = Lazy::new(|| Regex::new(r"launch -> (.+?)\s*$").unwrap());

/// Pulls the run folder out of the MID script's "Frozen 1F30 launch -> <run>" line.
pub fn parse_run_dir(line: &str) -> Option<String> {
    RUN_LINE.captures(line).map(|c| c[1].to_string())
}

impl RunningLaunch {
    pub fn snapshot(&self) -> LaunchSnapshot {
        let s = self.shared.lock().unwrap();
        LaunchSnapshot {
            tier: self.tier,
            pid: self.pid,
            started_at: self.started_at.clone(),
            running: !s.finished,
            exit_code: s.exit_code,
            capture_log: self.capture_log.display().to_string(),
            run_dir: s.run_dir.clone(),
            tail: s.tail.iter().cloned().collect(),
        }
    }
    pub fn is_running(&self) -> bool {
        !self.shared.lock().unwrap().finished
    }
}

fn pump(reader: impl std::io::Read + Send + 'static, log: Arc<Mutex<File>>, shared: Arc<Mutex<Shared>>, prefix: &'static str) {
    std::thread::spawn(move || {
        let r = BufReader::new(reader);
        for line in r.split(b'\n') {
            let Ok(bytes) = line else { break };
            let text = String::from_utf8_lossy(&bytes).trim_end_matches('\r').to_string();
            if let Ok(mut f) = log.lock() {
                let _ = writeln!(f, "{prefix}{text}");
            }
            let clean = crate::monitoring::strip_ansi(&text);
            let mut s = shared.lock().unwrap();
            if s.run_dir.is_none() {
                if let Some(d) = parse_run_dir(&clean) {
                    s.run_dir = Some(d);
                }
            }
            s.tail.push_back(format!("{prefix}{clean}"));
            while s.tail.len() > TAIL_LINES {
                s.tail.pop_front();
            }
        }
    });
}

pub fn spawn(plan: &LaunchPlan, logs_dir: &Path) -> Result<RunningLaunch, String> {
    if !plan.ready {
        return Err(format!("Launch blocked:\n{}", plan.blockers.join("\n")));
    }
    std::fs::create_dir_all(logs_dir).map_err(|e| format!("Cannot create {}: {e}", logs_dir.display()))?;
    let stamp = chrono::Local::now();
    let tier = match plan.tier {
        Tier::Mid => "mid",
        Tier::High => "high",
    };
    let capture_log = logs_dir.join(format!("{tier}-{}.log", stamp.format("%Y%m%d-%H%M%S")));
    let mut f = File::create(&capture_log).map_err(|e| format!("Cannot create {}: {e}", capture_log.display()))?;
    let _ = writeln!(f, "# FurrVI launch {} at {}", tier.to_uppercase(), stamp.to_rfc3339());
    let _ = writeln!(f, "# {}", plan.launcher_command);
    for e in &plan.env {
        let _ = writeln!(f, "# env {}={}", e.name, e.value);
    }
    let log = Arc::new(Mutex::new(f));

    let mut cmd = Command::new(&plan.program);
    cmd.args(&plan.args).current_dir(&plan.cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for e in &plan.env {
        cmd.env(&e.name, &e.value);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child: Child = cmd.spawn().map_err(|e| format!("Could not start PowerShell ({}): {e}", plan.program))?;
    let shared = Arc::new(Mutex::new(Shared::default()));
    if let Some(out) = child.stdout.take() {
        pump(out, log.clone(), shared.clone(), "");
    }
    if let Some(err) = child.stderr.take() {
        pump(err, log.clone(), shared.clone(), "[stderr] ");
    }
    let pid = child.id();
    {
        let shared = shared.clone();
        let log = log.clone();
        std::thread::spawn(move || {
            let status = child.wait();
            let code = status.ok().and_then(|s| s.code());
            if let Ok(mut f) = log.lock() {
                let _ = writeln!(f, "# launcher exited with {code:?}");
            }
            let mut s = shared.lock().unwrap();
            s.exit_code = code;
            s.finished = true;
        });
    }
    Ok(RunningLaunch { tier: plan.tier, pid, started_at: stamp.to_rfc3339(), capture_log, shared })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_dir_line() {
        assert_eq!(
            parse_run_dir(r"Frozen 1F30 launch -> C:\G\victory-dev-v2\runs\fox-strong3-impressed-3436-sm-20261128-013428-774"),
            Some(r"C:\G\victory-dev-v2\runs\fox-strong3-impressed-3436-sm-20261128-013428-774".into())
        );
        assert_eq!(parse_run_dir("Exe hash 1F30F1D5DB95  SM=victory-fox-strong3-rt.exe"), None);
    }

    #[test]
    fn refuses_blocked_plan() {
        let plan = LaunchPlan {
            tier: Tier::Mid,
            script: String::new(),
            program: "powershell.exe".into(),
            args: vec![],
            env: vec![],
            cwd: ".".into(),
            launcher_command: String::new(),
            game_command: None,
            settings: vec![],
            checks: vec![],
            ready: false,
            blockers: vec!["No game running: pid 1".into()],
            run_prefix: None,
            runs_dir: String::new(),
            host_exe: None,
        };
        let t = tempfile::tempdir().unwrap();
        let e = spawn(&plan, t.path()).err().unwrap();
        assert!(e.contains("Launch blocked"));
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 0, "nothing is started or written");
    }
}

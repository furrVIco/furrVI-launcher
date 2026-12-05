//! Shader pre-compiling: every shader of the game translated into a build's shader cache before playing,
//! so the first minutes of a start (and every new area) don't stutter while shaders translate.
//!
//! Works for any build whose host has VIctory's `shaders` command (MID, HIGH, and the forks added as custom
//! builds). The cache is keyed by the translator and the switches of a run, so `resources/Precompile-Shaders.ps1`
//! runs the build's own launch script with -DryRun first (the exact start environment), then `<host> shaders`.
//! A marker per build remembers which host executable the cache was filled for: a build update means
//! pre-compiling again.

use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

pub const SCRIPT: &str = include_str!("../resources/Precompile-Shaders.ps1");

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    Running,
    Done,
    Failed,
    Stopped,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobState {
    pub step: Step,
    pub message: String,
    pub log: String,
    /// Shaders in the cache so far (the host prints every thousandth, then the total).
    pub shaders: u64,
    /// Shaders the translator can't handle (they translate at play time, or never).
    pub failed: u64,
    /// How far through the game's files (by size), when the host says ("… 85 % of bytes"); newer forks do.
    pub percent: Option<u8>,
    /// "shaders", then "pipelines" while the host warms the pipelines earlier starts wrote down.
    pub phase: String,
    /// Pipelines warmed so far, and how many this run makes.
    pub pipelines: u64,
    pub pipelines_total: u64,
    /// What the driver shader cache check found and did (NVIDIA), one line.
    pub driver: Option<String>,
    pub started_at: String,
    #[serde(skip)]
    pub pid: Option<u32>,
}

pub type Job = Arc<Mutex<JobState>>;

/// What the build's start looks like: its launch script and arguments, and its host.
#[derive(Debug, Clone)]
pub struct Request {
    pub script: PathBuf,
    /// The script's arguments after `-File <script>`, as the launcher starts it.
    pub script_args: Vec<String>,
    pub runtime: PathBuf,
    /// HIGH (`play`): the folder with play-*.log and victory-settings.txt.
    pub play_home: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    /// Worker threads; 0: every logical core.
    pub jobs: u32,
}

/// The last finished pre-compile of a build.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Marker {
    pub runtime: String,
    pub runtime_len: u64,
    pub runtime_modified: u64,
    pub at: String,
    pub shaders: u64,
    pub failed: u64,
    pub seconds: f64,
    /// Pipelines warmed by that run (0: none written down yet, or a host without `warm`).
    #[serde(default)]
    pub pipelines: u64,
}

fn stamp(p: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(p).ok()?;
    let modified = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some((m.len(), modified))
}

pub fn marker_path(config_dir: &Path, key: &str) -> PathBuf {
    let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    config_dir.join("shaders").join(format!("{safe}.json"))
}

pub fn read_marker(config_dir: &Path, key: &str) -> Option<Marker> {
    serde_json::from_str(&std::fs::read_to_string(marker_path(config_dir, key)).ok()?).ok()
}

/// The marker was written for this very host executable.
pub fn is_current(m: &Marker, runtime: &Path) -> bool {
    stamp(runtime).is_some_and(|(len, modified)| m.runtime == runtime.display().to_string() && m.runtime_len == len && m.runtime_modified == modified)
}

/// The host has VIctory's `shaders` command (`<exe> help` lists it). Upstream VIctory and some forks don't.
pub fn supports(runtime: &Path) -> bool {
    let mut cmd = Command::new(runtime);
    cmd.arg("help").stdin(Stdio::null());
    no_window(&mut cmd);
    cmd.output().map(|o| lists_shaders(&String::from_utf8_lossy(&o.stdout))).unwrap_or(false)
}

fn lists_shaders(help: &str) -> bool {
    help.lines().any(|l| l.trim_start().starts_with("shaders ") || l.trim() == "shaders")
}

/// Splits a launch's `-File <script> -Name value ... -Switch` into named values and switches.
pub fn split_args(args: &[String]) -> Option<(PathBuf, Vec<String>)> {
    let i = args.iter().position(|a| a.eq_ignore_ascii_case("-File"))?;
    let script = PathBuf::from(args.get(i + 1)?);
    Some((script, args[i + 2..].to_vec()))
}

/// `{"params": {...}, "switches": [...]}` for the wrapper: a `-Name` followed by another `-Name` (or nothing) is a switch.
fn args_json(script_args: &[String]) -> serde_json::Value {
    let (mut params, mut switches) = (serde_json::Map::new(), Vec::new());
    let mut i = 0;
    while i < script_args.len() {
        let a = &script_args[i];
        let Some(name) = a.strip_prefix('-').filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric())) else {
            i += 1;
            continue;
        };
        let value = script_args.get(i + 1).filter(|v| !(v.starts_with('-') && v.len() > 1 && v[1..].chars().all(|c| c.is_ascii_alphabetic())));
        match value {
            Some(v) => {
                params.insert(name.to_string(), serde_json::Value::String(v.clone()));
                i += 2;
            }
            None => {
                switches.push(serde_json::Value::String(name.to_string()));
                i += 1;
            }
        }
    }
    serde_json::json!({ "params": params, "switches": switches })
}

fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS (the host inherits it): the PC stays usable meanwhile
        cmd.creation_flags(0x0800_0000 | 0x0000_4000);
    }
}

/// The last "… (51 %, 85 % of bytes) …" of the log: how far by size.
pub fn parse_percent(text: &str) -> Option<u8> {
    let line = text.lines().rev().find(|l| l.contains("% of bytes"))?;
    let before = line.split("% of bytes").next()?;
    let n = before.rsplit(|c: char| !c.is_ascii_digit() && c != ' ').next()?.trim();
    n.parse::<u8>().ok().map(|p| p.min(100))
}

/// "12000 shaders in the cache, 34 s" (progress) and the final "41234 shaders in the cache, 12 do not translate, 95 s".
pub fn parse_progress(text: &str) -> (u64, u64, Option<f64>) {
    let (mut shaders, mut failed, mut seconds) = (0, 0, None);
    for line in text.lines() {
        let Some((n, rest)) = line.trim().split_once(" shaders in the cache, ") else { continue };
        let Ok(n) = n.trim().parse::<u64>() else { continue };
        shaders = n;
        if let Some((f, rest)) = rest.split_once(" do not translate, ") {
            failed = f.trim().parse().unwrap_or(0);
            seconds = rest.trim().trim_end_matches(" s").trim().parse().ok();
        }
    }
    (shaders, failed, seconds)
}

/// The warm phase of the log (after "== FurrVI: warming pipelines"): whether it began, pipelines made so far,
/// how many it makes ("… 1234 to make, 8 processes"), and the total of the final "1234 made in 56 s (…)".
pub fn parse_warm(text: &str) -> (bool, u64, u64) {
    let Some(at) = text.find("== FurrVI: warming pipelines") else { return (false, 0, 0) };
    let (mut done, mut total) = (0, 0);
    // Darner's preload ends with its pipeline library ("into the pipeline library: …", "500 of 3213 in the
    // library, 30 s"): not the warm, so the count stops there.
    let warm = &text[at..];
    let warm = warm.find("into the pipeline library").map_or(warm, |end| &warm[..end]);
    for line in warm.lines().map(str::trim) {
        if let Some((head, _)) = line.split_once(" to make, ") {
            total = head.rsplit(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
        } else if let Some((n, rest)) = line.split_once(" of ") {
            if rest.ends_with(" s") {
                done = n.parse().unwrap_or(done);
            }
        } else if let Some((n, _)) = line.split_once(" made in ") {
            done = n.parse().unwrap_or(done);
        }
    }
    (true, done, total)
}

/// Darner's last step: its pipeline library ("into the pipeline library: 8942 pipelines …", then "500 of 8942 in
/// the library, 30 s"). It takes minutes; (made, total) once it has started.
pub fn parse_library(text: &str) -> Option<(u64, u64)> {
    let at = text.rfind("into the pipeline library: ")?;
    let rest = &text[at + "into the pipeline library: ".len()..];
    let total = rest.split_whitespace().next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let mut done = 0;
    for line in rest.lines().map(str::trim) {
        if let Some((n, tail)) = line.split_once(" of ") {
            if tail.contains(" in the library") || tail.contains(" in the pipeline library") {
                done = n.parse().unwrap_or(done);
            }
        }
    }
    Some((done, total))
}

fn read_log(path: &Path) -> String {
    let mut s = Vec::new();
    let _ = std::fs::File::open(path).and_then(|mut f| f.read_to_end(&mut s));
    String::from_utf8_lossy(&s).into_owned()
}

/// Starts the pre-compile in the background. `key` names the build ("mid", "high", "custom-<id>").
pub fn start(req: Request, key: &str, config_dir: &Path, log: PathBuf, all_pipelines: bool) -> Result<Job, String> {
    let scripts = config_dir.join("scripts");
    std::fs::create_dir_all(&scripts).map_err(|e| e.to_string())?;
    let wrapper = scripts.join("Precompile-Shaders.ps1");
    std::fs::write(&wrapper, SCRIPT).map_err(|e| e.to_string())?;
    let args_file = scripts.join(format!("precompile-{key}.json"));
    std::fs::write(&args_file, args_json(&req.script_args).to_string()).map_err(|e| e.to_string())?;
    if let Some(p) = log.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let out = std::fs::File::create(&log).map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(crate::launcher::powershell_exe());
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&wrapper)
        .arg("-Script")
        .arg(&req.script)
        .arg("-ArgsFile")
        .arg(&args_file)
        .arg("-Runtime")
        .arg(&req.runtime)
        .args(["-Jobs", &req.jobs.to_string()]);
    if all_pipelines {
        cmd.arg("-AllPipelines");
    }
    if let Some(h) = &req.play_home {
        cmd.arg("-PlayHome").arg(h);
    }
    for (k, v) in &req.env {
        cmd.env(k, v);
    }
    cmd.stdin(Stdio::null()).stdout(out).stderr(err);
    no_window(&mut cmd);
    let child = cmd.spawn().map_err(|e| format!("Could not start PowerShell: {e}"))?;
    let job: Job = Arc::new(Mutex::new(JobState {
        step: Step::Running,
        message: "Pre-compiling shaders…".into(),
        log: log.display().to_string(),
        shaders: 0,
        failed: 0,
        percent: None,
        phase: "shaders".into(),
        pipelines: 0,
        pipelines_total: 0,
        driver: None,
        started_at: chrono::Local::now().to_rfc3339(),
        pid: Some(child.id()),
    }));
    let (j, marker, runtime) = (job.clone(), marker_path(config_dir, key), req.runtime.clone());
    std::thread::spawn(move || watch(child, j, &log, &marker, &runtime));
    Ok(job)
}

fn watch(mut child: Child, job: Job, log: &Path, marker: &Path, runtime: &Path) {
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {}
            Err(_) => break None,
        }
        let text = read_log(log);
        let (n, f, _) = parse_progress(&text);
        let (warming, made, total) = parse_warm(&text);
        let library = parse_library(&text);
        let percent = if let Some((d, t)) = library {
            (t > 0).then(|| ((d * 100 / t).min(99)) as u8)
        } else if warming {
            (total > 0).then(|| ((made * 100 / total).min(99)) as u8)
        } else {
            parse_percent(&text)
        };
        {
            let mut s = job.lock().unwrap();
            s.shaders = n;
            s.failed = f;
            s.percent = percent;
            if let Some((d, t)) = library {
                s.phase = "library".into();
                s.message = "Building the pipeline library…".into();
                s.pipelines = d;
                s.pipelines_total = t;
            } else if warming {
                s.phase = "pipelines".into();
                s.message = "Warming pipelines…".into();
                s.pipelines = made;
                s.pipelines_total = total;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(1000));
    };
    let text = read_log(log);
    let (n, f, secs) = parse_progress(&text);
    let (_, made, _) = parse_warm(&text);
    let mut s = job.lock().unwrap();
    s.pipelines = made;
    s.shaders = n;
    s.failed = f;
    s.percent = None;
    s.pid = None;
    if s.step == Step::Stopped {
        s.message = format!("Stopped. {n} shaders are in the cache; pre-compiling again goes on quickly.");
        return;
    }
    match (status.map(|x| x.success()), secs) {
        (Some(true), Some(secs)) => {
            s.step = Step::Done;
            let took = chrono::DateTime::parse_from_rfc3339(&s.started_at)
                .map(|t| (chrono::Local::now().fixed_offset() - t).num_milliseconds() as f64 / 1e3)
                .unwrap_or(secs);
            s.message = if made > 0 {
                format!("{n} shaders pre-compiled and {made} pipelines warmed in {}.", human(took))
            } else {
                format!("{n} shaders pre-compiled in {}.", human(took))
            };
            if let Some((len, modified)) = stamp(runtime) {
                let m = Marker {
                    runtime: runtime.display().to_string(),
                    runtime_len: len,
                    runtime_modified: modified,
                    at: chrono::Local::now().to_rfc3339(),
                    shaders: n,
                    failed: f,
                    seconds: secs,
                    pipelines: made,
                };
                if let Some(p) = marker.parent() {
                    let _ = std::fs::create_dir_all(p);
                }
                let _ = std::fs::write(marker, serde_json::to_string_pretty(&m).unwrap_or_default());
            }
        }
        _ => {
            s.step = Step::Failed;
            let last = text
                .lines()
                .map(|l| crate::monitoring::strip_ansi(l.trim()))
                .filter(|l| !l.is_empty() && !l.contains(" INFO ") && !l.starts_with("At ") && !l.starts_with('+'))
                .last()
                .unwrap_or_default();
            s.message = if last.is_empty() { "Pre-compiling stopped with an error; see the log.".into() } else { format!("Pre-compiling failed: {last}") };
        }
    }
}

// ---- ASTRA (larp): the start's pipeline warm-up, run on its own ----------------------------------------------

/// `key=value` of a larp log line (tracing's fields), as a number.
fn field(line: &str, key: &str) -> Option<u64> {
    line.split_whitespace().find_map(|t| t.strip_prefix(key)?.strip_prefix('=')?.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok())
}

/// What a larp pre-compile's log says: (pipelines made, of how many, finished, listed at the end).
/// Lines: "pipelines: those of the title's creations in earlier runs are queued listed=… queued=…",
/// "pipelines: precompile progress made=… of=…", "pipelines: precompile done, exiting made=… listed=…".
pub fn parse_larp(text: &str) -> (u64, u64, bool, Option<u64>) {
    let (mut made, mut of, mut done, mut listed) = (0, 0, false, None);
    for line in text.lines() {
        let line = crate::monitoring::strip_ansi(line);
        if line.contains("pipelines: precompile progress") {
            made = field(&line, "made").unwrap_or(made);
            of = field(&line, "of").unwrap_or(of);
        } else if line.contains("are queued") && line.contains("pipelines: those of the title's creations") {
            of = of.max(field(&line, "queued").unwrap_or(0));
        } else if line.contains("pipelines: precompile done") {
            made = field(&line, "made").unwrap_or(made);
            of = of.max(made);
            listed = field(&line, "listed");
            done = true;
        }
    }
    (made, of, done, listed)
}

/// Starts an ASTRA pre-compile: larp's start with LARP_PRECOMPILE=1 (`cmd`), which exits once the listed
/// pipelines are made and written. `runtime` (larp.exe) is what the marker is kept for.
pub fn start_larp(mut cmd: Command, key: &str, config_dir: &Path, log: PathBuf, runtime: PathBuf) -> Result<Job, String> {
    if let Some(p) = log.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let out = std::fs::File::create(&log).map_err(|e| e.to_string())?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    cmd.stdin(Stdio::null()).stdout(out).stderr(err);
    no_window(&mut cmd);
    let child = cmd.spawn().map_err(|e| format!("Could not start larp: {e}"))?;
    let job: Job = Arc::new(Mutex::new(JobState {
        step: Step::Running,
        message: "Starting the game to warm its pipelines…".into(),
        log: log.display().to_string(),
        shaders: 0,
        failed: 0,
        percent: None,
        phase: "pipelines".into(),
        pipelines: 0,
        pipelines_total: 0,
        driver: None,
        started_at: chrono::Local::now().to_rfc3339(),
        pid: Some(child.id()),
    }));
    let (j, marker) = (job.clone(), marker_path(config_dir, key));
    std::thread::spawn(move || watch_larp(child, j, &log, &marker, &runtime));
    Ok(job)
}

fn watch_larp(mut child: Child, job: Job, log: &Path, marker: &Path, runtime: &Path) {
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {}
            Err(_) => break None,
        }
        let (made, of, done, _) = parse_larp(&read_log(log));
        {
            let mut s = job.lock().unwrap();
            s.pipelines = made;
            s.pipelines_total = of;
            s.percent = (of > 0).then(|| ((made * 100 / of).min(99)) as u8);
            s.message = if done { "Writing the pipelines to the cache…".into() } else { "Warming pipelines…".into() };
        }
        std::thread::sleep(std::time::Duration::from_millis(1000));
    };
    let text = read_log(log);
    let (made, _, done, listed) = parse_larp(&text);
    let mut s = job.lock().unwrap();
    s.pipelines = made;
    s.percent = None;
    s.pid = None;
    if s.step == Step::Stopped {
        s.message = format!("Stopped. {made} pipelines were made; what was written stays in the cache.");
        return;
    }
    let took = chrono::DateTime::parse_from_rfc3339(&s.started_at)
        .map(|t| (chrono::Local::now().fixed_offset() - t).num_milliseconds() as f64 / 1e3)
        .unwrap_or(0.0);
    let code = status.and_then(|x| x.code());
    // larp ends itself once the pipelines are written ("precompile done"): 0, or 3 when nothing was listed
    match (done, listed.unwrap_or(made)) {
        (true, n) if n > 0 => {
            s.step = Step::Done;
            s.message = format!("{made} pipelines warmed in {}. The next start finds them on disk.", human(took));
            if let Some((len, modified)) = stamp(runtime) {
                let m = Marker {
                    runtime: runtime.display().to_string(),
                    runtime_len: len,
                    runtime_modified: modified,
                    at: chrono::Local::now().to_rfc3339(),
                    shaders: 0,
                    failed: 0,
                    seconds: took,
                    pipelines: made,
                };
                if let Some(p) = marker.parent() {
                    let _ = std::fs::create_dir_all(p);
                }
                let _ = std::fs::write(marker, serde_json::to_string_pretty(&m).unwrap_or_default());
            }
        }
        (true, _) => {
            s.step = Step::Failed;
            s.message = format!(
                "Nothing to warm yet ({} listed): play ASTRA once (the pipelines a run meets are listed), then pre-compile.",
                listed.unwrap_or(0)
            );
        }
        _ => {
            s.step = Step::Failed;
            let last = text
                .lines()
                .map(|l| crate::monitoring::strip_ansi(l.trim()))
                .filter(|l| !l.is_empty() && (l.contains(" ERROR ") || l.contains(" WARN ") || l.contains("error")))
                .last()
                .unwrap_or_default();
            s.message = if last.is_empty() {
                format!("The game closed before the pipelines were made (exit code {}). See the log.", code.map_or("none".into(), |c| c.to_string()))
            } else {
                format!("Pre-compiling failed: {last}")
            };
        }
    }
}

fn human(secs: f64) -> String {
    let s = secs.round() as u64;
    if s >= 60 { format!("{} min {} s", s / 60, s % 60) } else { format!("{s} s") }
}

/// Stops a running pre-compile (PowerShell and the host under it). What is in the cache stays.
pub fn stop(job: &Job) {
    let pid = {
        let mut s = job.lock().unwrap();
        if s.step != Step::Running {
            return;
        }
        s.step = Step::Stopped;
        s.pid
    };
    if let Some(pid) = pid {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/T", "/F", "/PID", &pid.to_string()]).stdout(Stdio::null()).stderr(Stdio::null());
        no_window(&mut cmd);
        let _ = cmd.status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn larp_lines() {
        let t = "2026-12-05T12:00:01.000Z  INFO larp_gpu::pipeline::make: pipelines: those of the title's creations in earlier runs are queued listed=24000 queued=23950 quad_mask_variants=400\n\
                 2026-12-05T12:00:03.000Z  INFO larp_gpu::pipeline::make: pipelines: precompile progress made=1200 of=24350\n";
        assert_eq!(parse_larp(t), (1200, 24350, false, None));
        let end = format!("{t}2026-12-05T12:09:00.000Z  INFO larp_gpu::pipeline::make: pipelines: precompile done, exiting made=24350 listed=24010 drain_ms=812\n");
        assert_eq!(parse_larp(&end), (24350, 24350, true, Some(24010)));
        // colour codes around the fields
        assert_eq!(parse_larp("\u{1b}[32m INFO\u{1b}[0m pipelines: precompile progress \u{1b}[3mmade\u{1b}[0m\u{1b}[2m=\u{1b}[0m5 \u{1b}[3mof\u{1b}[0m\u{1b}[2m=\u{1b}[0m9\n"), (5, 9, false, None));
    }

    #[test]
    fn library_lines() {
        let t = "== FurrVI: warming pipelines\n3024 made in 249 s\ninto the pipeline library: 8942 pipelines (loading and slow ones), 21 threads\n500 of 8942 in the library, 1 s\n6000 of 8942 in the library, 248 s\n";
        assert_eq!(parse_library(t), Some((6000, 8942)));
        assert_eq!(parse_library("== FurrVI: warming pipelines\n200 of 3024, 16 s\n"), None);
    }

    #[test]
    fn warm_lines() {
        assert_eq!(parse_warm("41234 shaders in the cache, 3 do not translate, 95 s
"), (false, 0, 0));
        let log = "41234 shaders in the cache, 3 do not translate, 95 s
== FurrVI: warming pipelines
5400 pipelines known, 400 made before (ab12), 2 bad; 4998 to make, 8 processes
1000 of 4998, 12 s
2000 of 4998, 25 s
";
        assert_eq!(parse_warm(log), (true, 2000, 4998));
        let end = format!("{log}4998 made in 61 s (3 have no host pipeline, 0 ended their process); ms each: median 9.1, p90 30.2, p99 210.0, most 1800, sum 300 s
");
        assert_eq!(parse_warm(&end), (true, 4998, 4998));
        // Darner's preload: its pipeline library comes after the warm and is not counted as it.
        let darner = format!("{end}into the pipeline library: 120 pipelines (loading and slow ones), 8 threads
40 of 120 in the library, 2 s
119 of 120 in the pipeline library in 3 s
");
        assert_eq!(parse_warm(&darner), (true, 4998, 4998));
    }

    #[test]
    fn progress_lines() {
        let log = "== FurrVI: x\n1000 shaders in the cache, 4 s\n2000 shaders in the cache, 9 s\n";
        assert_eq!(parse_progress(log), (2000, 0, None));
        let done = format!("{log}41234 shaders in the cache, 12 do not translate, 95 s\n     7  unsupported op  (e.g. abcd)\n");
        assert_eq!(parse_progress(&done), (41234, 12, Some(95.0)));
        assert_eq!(parse_percent(log), None);
        let fork = "21000 shaders in the cache, file 32 of 62 (51 %, 85 % of bytes), 36 s\n";
        assert_eq!(parse_progress(fork), (21000, 0, None));
        assert_eq!(parse_percent(fork), Some(85));
    }

    #[test]
    fn launch_args_become_params_and_switches() {
        let a: Vec<String> = ["-NoProfile", "-File", r"C:\b\Launch-FurrVI.ps1", "-GameDir", r"C:\g", "-MouseLook", "-MouseSensitivity", "1.5", "-AmbientFloor", "-0.1", "-Trainer", "On"]
            .map(String::from)
            .to_vec();
        let (script, rest) = split_args(&a).unwrap();
        assert_eq!(script, PathBuf::from(r"C:\b\Launch-FurrVI.ps1"));
        let j = args_json(&rest);
        assert_eq!(j["params"]["GameDir"], r"C:\g");
        assert_eq!(j["params"]["MouseSensitivity"], "1.5");
        assert_eq!(j["params"]["AmbientFloor"], "-0.1", "a negative number is a value");
        assert_eq!(j["params"]["Trainer"], "On");
        assert_eq!(j["switches"], serde_json::json!(["MouseLook"]));
    }

    #[test]
    fn help_lists_the_command() {
        assert!(lists_shaders("Commands:\n  translate    Run every shader\n  shaders      Translate every shader found\n"));
        assert!(!lists_shaders("Commands:\n  translate    Run every shader found (shaders)\n  run  x\n"));
    }

    #[test]
    fn marker_follows_the_host() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("host.exe");
        std::fs::write(&exe, b"MZ1").unwrap();
        let (len, modified) = stamp(&exe).unwrap();
        let m = Marker { runtime: exe.display().to_string(), runtime_len: len, runtime_modified: modified, at: String::new(), shaders: 1, failed: 0, seconds: 1.0, pipelines: 0 };
        assert!(is_current(&m, &exe));
        std::fs::write(&exe, b"MZ22").unwrap();
        assert!(!is_current(&m, &exe), "an updated build pre-compiles again");
        assert_eq!(marker_path(t.path(), "custom:a/b").file_name().unwrap(), "custom_a_b.json");
    }
}

#[cfg(test)]
mod live {
    use super::*;

    fn run(req: Request, key: &str) -> JobState {
        let t = tempfile::tempdir().unwrap();
        let job = start(req, key, t.path(), t.path().join("shaders.log"), false).unwrap();
        for _ in 0..1800 {
            if job.lock().unwrap().step != Step::Running {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let s = job.lock().unwrap().clone();
        eprintln!("{}\n{:?}", read_log(Path::new(&s.log)).lines().filter(|l| !l.contains(" INFO ")).collect::<Vec<_>>().join("\n"), s);
        if s.step == Step::Done {
            assert!(read_marker(t.path(), key).is_some(), "marker written");
        }
        s
    }

    /// The developer's GTA folder (%USERPROFILE%\Downloads\GTA); the live tests skip where it is missing.
    fn gta() -> PathBuf {
        PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(r"Downloads\GTA")
    }

    fn build(tier: &str) -> Option<(PathBuf, PathBuf)> {
        let b = gta().join(format!(r"FurrVI\release\out\furrVI-{tier}"));
        let g = gta().join(crate::paths::PACKAGE_REL);
        (b.is_dir() && g.is_dir()).then_some((b, g))
    }

    /// `cargo test --lib live_mid_precompile -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_mid_precompile() {
        let Some((b, g)) = build("mid") else { return };
        let args = ["-GameDir", &g.display().to_string(), "-BuildDir", &b.display().to_string(), "-Trainer", "Off"].map(String::from).to_vec();
        let s = run(Request { script: b.join("Launch-FurrVI.ps1"), script_args: args, runtime: b.join(r"bin\furrvi-mid.exe"), play_home: None, env: vec![], jobs: 0 }, "mid");
        assert_eq!(s.step, Step::Done, "{}", s.message);
        assert!(s.shaders > 20_000);
    }

    /// The custom-build path: FurrVI's Launch-Custom.ps1 -DryRun, then the fork's own host.
    #[test]
    #[ignore]
    fn live_custom_precompile() {
        let dir = gta().join(r"FurrVI-builds\custom\VIctory-NVIDIA");
        let Some(exe) = crate::custom::find_exe(&dir) else { return };
        assert!(supports(&exe));
        let t = tempfile::tempdir().unwrap();
        let b = crate::config::CustomBuild { id: "t".into(), name: "t".into(), url: String::new(), dir: dir.display().to_string(), added_at: String::new(), branch: None, settings: Default::default() };
        let cfg = crate::config::AppConfig::default();
        let layout = crate::paths::InstallLayout::from_root(gta());
        let i = crate::custom::LaunchInput { build: &b, cfg: &cfg, layout: &layout, seed_data: None, script_dir: t.path() };
        let args = crate::custom::launch_args(&i, &exe, &t.path().join("Launch-Custom.ps1"));
        std::fs::write(t.path().join("Launch-Custom.ps1"), crate::custom::LAUNCH_SCRIPT).unwrap();
        let (script, script_args) = split_args(&args).unwrap();
        let s = run(Request { script, script_args, runtime: exe, play_home: None, env: vec![], jobs: 0 }, "custom:t");
        assert_eq!(s.step, Step::Done, "{}", s.message);
    }

    #[test]
    #[ignore]
    fn live_high_precompile() {
        let Some((b, g)) = build("high") else { return };
        let home = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join(r"FurrVI\high\profile\victory");
        let args = ["-GameDir", &g.display().to_string(), "-BuildDir", &b.display().to_string(), "-Trainer", "Off"].map(String::from).to_vec();
        let s = run(Request { script: b.join("Launch-FurrVI.ps1"), script_args: args, runtime: b.join(r"bin\furrvi-high.exe"), play_home: Some(home), env: vec![], jobs: 0 }, "high");
        assert_eq!(s.step, Step::Done, "{}", s.message);
    }
}

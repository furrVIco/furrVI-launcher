//! Run reports: what one game run's log says, gathered for the Run page (and its HTML export).
//!
//! Read only. Every MID run (`runtime.log`), HIGH play log and custom build log is a run. A report
//! holds the switches the run started with (its header line), the frame lines every 5 seconds
//! (fps, frame time and where it goes), the worst moments in the world, warnings grouped by
//! message, lines that repeat thousands of times, the newest log lines for searching, and the
//! same summary for earlier runs of the same build so they can be compared.

use once_cell::sync::Lazy;
use regex::Regex;
use serde::Serialize;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

/// Below this many draws a frame the title is on a loading screen, not in the world.
pub const WORLD_DRAWS: f64 = 1000.0;
/// Log lines kept for searching (the newest).
const KEEP_LINES: usize = 20_000;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunInfo {
    pub path: String,
    /// "mid", "high", "max", "astra" or "custom".
    pub tier: String,
    /// "MID", "HIGH" or the custom build's name.
    pub label: String,
    pub modified: Option<String>,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    /// Seconds since the log's first line.
    pub t: f64,
    pub fps: f64,
    pub ms: f64,
    pub prep: f64,
    pub copies: f64,
    pub copy_mb: f64,
    pub textures: f64,
    pub tex_mb: f64,
    pub wait: f64,
    pub back: f64,
    pub back_mb: f64,
    pub draws: f64,
    pub heap: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// Median fps in the world.
    pub median: Option<f64>,
    /// The 5th percentile of world fps: how low it goes, without the single worst moment.
    pub low: Option<f64>,
    pub worst: Option<f64>,
    pub best: Option<f64>,
    /// Share of world time under 15 fps, in percent.
    pub under15: Option<f64>,
    /// Seconds until the first frame in the world.
    pub to_world: Option<f64>,
    /// Seconds spent in the world.
    pub world_s: f64,
    pub ms_median: Option<f64>,
    pub draws_median: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Warn {
    pub level: String,
    pub module: String,
    /// The message with its numbers replaced by N, so repeats group together.
    pub key: String,
    pub n: u64,
    pub first: f64,
    pub last: f64,
    pub example: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub t: f64,
    pub level: String,
    pub module: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRow {
    pub path: String,
    pub when: Option<String>,
    pub summary: Summary,
    pub console: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub run: RunInfo,
    /// The first timestamp in the log (UTC), when there is one.
    pub started: Option<String>,
    /// Seconds from the first to the last timestamp.
    pub span: f64,
    pub console: Option<String>,
    pub build: Option<String>,
    /// The `VICTORY_*` switches the run started with, from its header line.
    pub switches: Vec<(String, String)>,
    pub summary: Summary,
    pub samples: Vec<Sample>,
    pub worst: Vec<Sample>,
    pub warns: Vec<Warn>,
    pub noise: Vec<(String, u64)>,
    pub lines: Vec<LogLine>,
    pub total_lines: u64,
    pub history: Vec<HistoryRow>,
    pub world_draws: f64,
    /// What the launcher handed this run (its launch record), when one fits the log's start.
    pub launch: Option<crate::launches::LaunchRecord>,
    /// The game's own settings.xml beside the run (as it is now), and its path.
    pub game_settings: Vec<(String, String)>,
    pub game_settings_path: Option<String>,
}

static HEAD: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z)\s+([A-Z]+)\s+([A-Za-z0-9_:]+):\s?(.*)$").unwrap());
static FRAME: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        // MID / HIGH / MAX: "(0.8 preparing: copies .., textures ..; 0.0 on the GPU; ..)"; ASTRA: "(0.2 ms preparing: copies ..; 0.0 ms on the GPU; ..)"
        r"^([\d.]+) fps, ([\d.]+) ms/frame \(([\d.]+)(?: ms)? preparing(?:: copies ([\d.]+) ms ([\d.]+) MB(?:, textures ([\d.]+) ms ([\d.]+) MB)?)?(?:; ([\d.]+)(?: ms)? on the GPU)?(?:; ([\d.]+)(?: ms)? copying back ([\d.]+) MB)?[^)]*\)(?:, (\d+) draws/frame)?",
    )
    .unwrap()
});
static HEAP: Lazy<Regex> = Lazy::new(|| Regex::new(r"heap buffers [\d.]+ passes ([\d.]+) ms").unwrap());
static NUM: Lazy<Regex> = Lazy::new(|| Regex::new(r"0x[0-9a-fA-F]+|\b[0-9a-f]{8,}\b|-?\d+(?:\.\d+)?").unwrap());
static ANSI: Lazy<Regex> = Lazy::new(|| Regex::new(r"\x1b\[[0-9;?]*[ -/]*[@-~]").unwrap());

fn secs(ts: &str) -> Option<f64> {
    chrono::DateTime::parse_from_rfc3339(ts).ok().map(|d| d.timestamp_micros() as f64 / 1e6)
}

fn normalized(msg: &str) -> String {
    let s = NUM.replace_all(msg, "N");
    let s = s.trim();
    s.chars().take(140).collect()
}

fn percentile(sorted: &[f64], p: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    Some(sorted[i.min(sorted.len() - 1)])
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub fn summarize(samples: &[Sample]) -> Summary {
    let world: Vec<&Sample> = samples.iter().filter(|s| s.draws >= WORLD_DRAWS).collect();
    let mut fps: Vec<f64> = world.iter().map(|s| s.fps).collect();
    fps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut ms: Vec<f64> = world.iter().map(|s| s.ms).collect();
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut draws: Vec<f64> = world.iter().map(|s| s.draws).collect();
    draws.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let world_s = match (world.first(), world.last()) {
        (Some(a), Some(b)) => (b.t - a.t).max(0.0),
        _ => 0.0,
    };
    Summary {
        median: percentile(&fps, 0.5).map(round1),
        low: percentile(&fps, 0.05).map(round1),
        worst: fps.first().copied().map(round1),
        best: fps.last().copied().map(round1),
        under15: (!fps.is_empty()).then(|| round1(fps.iter().filter(|f| **f < 15.0).count() as f64 * 100.0 / fps.len() as f64)),
        to_world: world.first().map(|s| round1(s.t)),
        world_s: round1(world_s),
        ms_median: percentile(&ms, 0.5).map(round1),
        draws_median: percentile(&draws, 0.5).map(|d| d.round()),
    }
}

fn frame(msg: &str, t: f64) -> Option<Sample> {
    let c = FRAME.captures(msg)?;
    let f = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
    Some(Sample {
        t: round1(t),
        fps: f(1),
        ms: f(2),
        prep: f(3),
        copies: f(4),
        copy_mb: f(5),
        textures: f(6),
        tex_mb: f(7),
        wait: f(8),
        back: f(9),
        back_mb: f(10),
        draws: f(11),
        heap: HEAP.captures(msg).and_then(|h| h[1].parse().ok()).unwrap_or(0.0),
    })
}

/// The header line some launchers write first: `# console=series-s build=release switches: K=V K=V`.
fn header(line: &str) -> Option<(Option<String>, Option<String>, Vec<(String, String)>)> {
    let rest = line.strip_prefix('#')?.trim();
    let mut console = None;
    let mut build = None;
    let mut switches = Vec::new();
    let (head, sw) = rest.split_once("switches:").unwrap_or((rest, ""));
    for tok in head.split_whitespace() {
        if let Some(v) = tok.strip_prefix("console=") {
            console = Some(v.to_string());
        } else if let Some(v) = tok.strip_prefix("build=") {
            build = Some(v.to_string());
        }
    }
    for tok in sw.split_whitespace() {
        if let Some((k, v)) = tok.split_once('=') {
            if k.starts_with("VICTORY_") {
                switches.push((k.to_string(), v.to_string()));
            }
        }
    }
    (console.is_some() || !switches.is_empty()).then_some((console, build, switches))
}

/// Reads one log. `full` = also warnings, noise and lines (the report); otherwise frames only (history).
fn read_log(path: &Path, full: bool) -> Result<Report, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    let meta = file.metadata().ok();
    let mut start: Option<f64> = None;
    let mut started = None;
    let mut last_t = 0.0f64;
    let mut console = None;
    let mut build = None;
    let mut switches = Vec::new();
    let mut samples = Vec::new();
    let mut warns: HashMap<String, Warn> = HashMap::new();
    let mut noise: HashMap<String, u64> = HashMap::new();
    let mut lines: std::collections::VecDeque<LogLine> = std::collections::VecDeque::new();
    let mut total = 0u64;
    for raw in BufReader::new(file).split(b'\n') {
        let Ok(raw) = raw else { break };
        total += 1;
        let line = String::from_utf8_lossy(&raw);
        let line = ANSI.replace_all(line.trim_end_matches('\r'), "");
        if total <= 3 && line.starts_with('#') {
            if let Some((c, b, s)) = header(&line) {
                console = c;
                build = b;
                switches = s;
            }
            continue;
        }
        let Some(c) = HEAD.captures(&line) else { continue };
        let Some(abs) = secs(&c[1]) else { continue };
        if start.is_none() {
            start = Some(abs);
            started = Some(c[1].to_string());
        }
        let t = abs - start.unwrap_or(abs);
        last_t = last_t.max(t);
        let (level, module, msg) = (&c[2], &c[3], &c[4]);
        // MID / HIGH (victory), MAX (darner) and ASTRA (larp) hosts write the same frame lines
        if matches!(module, "victory_gpu::host" | "darner_gpu::host" | "larp_gpu::host") {
            if let Some(s) = frame(msg, t) {
                samples.push(s);
                continue;
            }
        }
        if !full {
            continue;
        }
        let key = normalized(msg);
        if level == "WARN" || level == "ERROR" {
            let w = warns.entry(format!("{level} {module}: {key}")).or_insert_with(|| Warn {
                level: level.to_string(),
                module: module.to_string(),
                key: key.clone(),
                n: 0,
                first: round1(t),
                last: round1(t),
                example: msg.chars().take(400).collect(),
            });
            w.n += 1;
            w.last = round1(t);
        }
        let short: String = key.chars().take(48).collect();
        *noise.entry(format!("{module}: {short}")).or_insert(0) += 1;
        lines.push_back(LogLine { t: round1(t), level: level.to_string(), module: module.to_string(), text: msg.chars().take(500).collect() });
        if lines.len() > KEEP_LINES {
            lines.pop_front();
        }
    }
    let summary = summarize(&samples);
    let mut worst: Vec<Sample> = samples.iter().filter(|s| s.draws >= WORLD_DRAWS).cloned().collect();
    worst.sort_by(|a, b| a.fps.partial_cmp(&b.fps).unwrap());
    worst.truncate(10);
    let mut warns: Vec<Warn> = warns.into_values().collect();
    warns.sort_by(|a, b| b.n.cmp(&a.n));
    warns.truncate(40);
    let mut noise: Vec<(String, u64)> = noise.into_iter().filter(|(_, n)| *n >= 500).collect();
    noise.sort_by(|a, b| b.1.cmp(&a.1));
    noise.truncate(40);
    Ok(Report {
        run: RunInfo {
            path: path.display().to_string(),
            tier: String::new(),
            label: String::new(),
            modified: meta.as_ref().and_then(|m| m.modified().ok()).map(|t| chrono::DateTime::<chrono::Local>::from(t).to_rfc3339()),
            size: meta.map(|m| m.len()).unwrap_or(0),
        },
        started,
        span: round1(last_t),
        console,
        build,
        switches,
        summary,
        samples,
        worst,
        warns,
        noise,
        lines: lines.into_iter().collect(),
        total_lines: total,
        history: vec![],
        world_draws: WORLD_DRAWS,
        launch: None,
        game_settings: vec![],
        game_settings_path: None,
    })
}

/// The report for `run`, with earlier runs of the same build (newest first, up to 12) summarized.
pub fn build(run: &RunInfo, all: &[RunInfo], config_dir: Option<&Path>) -> Result<Report, String> {
    let path = Path::new(&run.path);
    let mut r = read_log(path, true)?;
    r.run = run.clone();
    if let Some(cfg) = config_dir {
        // when the log was made: its creation time (right after the launch), else its first line
        let made = std::fs::metadata(path).and_then(|m| m.created()).ok().map(|t| chrono::DateTime::<chrono::Local>::from(t).fixed_offset());
        let when = made.or_else(|| r.started.as_deref().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()));
        r.launch = when.and_then(|w| crate::launches::find(cfg, &run.tier, &run.label, w));
    }
    if let Some((p, v)) = crate::launches::game_settings_near(path) {
        r.game_settings_path = Some(p.display().to_string());
        r.game_settings = v;
    }
    r.history = all
        .iter()
        .filter(|o| o.tier == run.tier && o.label == run.label && o.path != run.path)
        .take(12)
        .filter_map(|o| {
            let h = read_log(Path::new(&o.path), false).ok()?;
            Some(HistoryRow { path: o.path.clone(), when: o.modified.clone(), summary: h.summary, console: h.console })
        })
        .collect();
    Ok(r)
}

/// Logs in `dir` whose names start with `prefix` and end with `.log`, newest first.
pub fn logs_in(dir: &Path, prefix: &str) -> Vec<PathBuf> {
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    n.starts_with(prefix) && n.ends_with(".log") && e.path().is_file()
                })
                .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|(_, p)| p).collect()
}

pub fn info(path: &Path, tier: &str, label: &str) -> RunInfo {
    let meta = std::fs::metadata(path).ok();
    RunInfo {
        path: path.display().to_string(),
        tier: tier.into(),
        label: label.into(),
        modified: meta.as_ref().and_then(|m| m.modified().ok()).map(|t| chrono::DateTime::<chrono::Local>::from(t).to_rfc3339()),
        size: meta.map(|m| m.len()).unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_and_astra_frame_lines() {
        let max = frame("60.0 fps, 16.7 ms/frame (0.8 preparing: copies 0.0 ms 0.0 MB, textures 0.3 ms 6.4 MB; 0.0 on the GPU; 0.0 copying back 0.0 MB), 7185 draws/frame, dropped 0", 0.0).expect("MAX");
        assert_eq!((max.fps, max.tex_mb, max.draws), (60.0, 6.4, 7185.0));
        let astra = frame("73.8 fps, 13.6 ms/frame (0.2 ms preparing: copies 0.1 ms 2.0 MB; 0.4 ms on the GPU; 0.3 ms copying back 1.0 MB), 6900 draws/frame; dropped per frame: 0", 0.0).expect("ASTRA");
        assert_eq!((astra.fps, astra.prep, astra.copy_mb, astra.back_mb, astra.draws), (73.8, 0.2, 2.0, 1.0, 6900.0));
    }

    const LOG: &str = "# console=series-s build=release switches: VICTORY_AMBIENT=0.8 VICTORY_BVH_BUILDER=1\n\
2026-11-29T14:58:31.000000Z  INFO victory_gpu::host: 30.0 fps, 33.3 ms/frame (0.2 preparing: copies 0.0 ms 0.0 MB, textures 0.0 ms 0.0 MB; 0.0 on the GPU; 0.0 copying back 0.0 MB), 10 draws/frame, dropped 0; heap buffers 0.0 passes 0.0 ms;\n\
2026-11-29T14:58:36.000000Z  WARN victory_gpu::device: slot=0x218 calls=1 not implemented\n\
2026-11-29T14:58:36.500000Z  WARN victory_gpu::device: slot=0x218 calls=2 not implemented\n\
2026-11-29T14:58:41.000000Z  INFO victory_gpu::host: 20.0 fps, 50.0 ms/frame (12.5 preparing: copies 3.0 ms 40.0 MB, textures 5.0 ms 20.0 MB; 1.5 on the GPU; 2.0 copying back 8.0 MB), 5000 draws/frame, dropped 1; heap buffers 2.0 passes 4.5 ms;\n\
2026-11-29T14:58:46.000000Z  INFO victory_gpu::host: 12.0 fps, 83.3 ms/frame (20.0 preparing: copies 1.0 ms 1.0 MB, textures 1.0 ms 1.0 MB; 0.5 on the GPU; 0.0 copying back 0.0 MB), 6000 draws/frame\n";

    #[test]
    fn reads_frames_header_and_warnings() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("play-1.log");
        std::fs::write(&p, LOG).unwrap();
        let r = read_log(&p, true).unwrap();
        assert_eq!(r.console.as_deref(), Some("series-s"));
        assert_eq!(r.switches, vec![("VICTORY_AMBIENT".into(), "0.8".into()), ("VICTORY_BVH_BUILDER".into(), "1".into())]);
        assert_eq!(r.samples.len(), 3);
        let s = &r.samples[1];
        assert_eq!((s.t, s.fps, s.copies, s.copy_mb, s.textures, s.wait, s.back_mb, s.draws, s.heap), (10.0, 20.0, 3.0, 40.0, 5.0, 1.5, 8.0, 5000.0, 4.5));
        assert_eq!(r.span, 15.0);
        // the loading frame (10 draws) is not the world
        assert_eq!((r.summary.to_world, r.summary.worst, r.summary.best, r.summary.under15), (Some(10.0), Some(12.0), Some(20.0), Some(50.0)));
        assert_eq!(r.worst.first().map(|w| w.fps), Some(12.0));
        assert_eq!(r.warns.len(), 1, "numbers don't split a warning");
        assert_eq!((r.warns[0].n, r.warns[0].first, r.warns[0].last), (2, 5.0, 5.5));
        assert_eq!(r.lines.len(), 2);
    }

    /// The newest HIGH play log on this PC: `cargo test --lib live_run_report -- --nocapture`.
    #[test]
    fn live_run_report() {
        let dir = Path::new(r"C:\Users\dev\Downloads\GTA\victory-dev-v2\runs\trustno1-nvidia-1080p-sm-trainer-20261127-085159-106\profile\victory\logs");
        let logs = logs_in(dir, "play-");
        let Some(p) = logs.first() else { return };
        let all: Vec<RunInfo> = logs.iter().map(|p| info(p, "high", "HIGH")).collect();
        let t = std::time::Instant::now();
        let r = build(&all[0], &all, None).unwrap();
        eprintln!(
            "{}: {} samples, {:?}, {} warn groups, {} noise, {} lines of {}, {} switches, {} earlier runs, {:?}",
            p.display(),
            r.samples.len(),
            r.summary,
            r.warns.len(),
            r.noise.len(),
            r.lines.len(),
            r.total_lines,
            r.switches.len(),
            r.history.len(),
            t.elapsed()
        );
        assert!(!r.samples.is_empty());
    }
}

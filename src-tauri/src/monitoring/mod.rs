//! Runtime log monitoring: newest run detection, incremental tailing, ANSI stripping and the
//! `victory_gpu::host: <fps> fps, <ms> ms/frame (...)` line written every five seconds.

use once_cell::sync::Lazy;
use regex::Regex;
use serde::Serialize;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

static ANSI: Lazy<Regex> = Lazy::new(|| Regex::new(r"\x1b\[[0-9;?]*[ -/]*[@-~]").unwrap());
static HOST: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"^(?:(\S+)\s+)?(?:[A-Z]+\s+)?(?:victory|darner|larp)_gpu::host:\s+([0-9]+(?:\.[0-9]+)?) fps, ([0-9]+(?:\.[0-9]+)?) ms/frame(?: \(([0-9.]+) preparing(?:.*?; ([0-9.]+) on the GPU)?(?:.*?; ([0-9.]+) copying back)?[^)]*\))?(?:, ([0-9]+) draws/frame)?",
    )
    .unwrap()
});

pub fn strip_ansi(s: &str) -> String {
    ANSI.replace_all(s, "").into_owned()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PerfSample {
    pub at: Option<String>,
    pub fps: f64,
    pub frame_ms: f64,
    pub preparing_ms: Option<f64>,
    pub gpu_wait_ms: Option<f64>,
    pub copy_back_ms: Option<f64>,
    pub draws: Option<u32>,
}

pub fn parse_host_line(line: &str) -> Option<PerfSample> {
    let clean = strip_ansi(line);
    let c = HOST.captures(clean.trim())?;
    let f = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<f64>().ok());
    Some(PerfSample {
        at: c.get(1).map(|m| m.as_str().to_string()),
        fps: f(2)?,
        frame_ms: f(3)?,
        preparing_ms: f(4),
        gpu_wait_ms: f(5),
        copy_back_ms: f(6),
        draws: c.get(7).and_then(|m| m.as_str().parse().ok()),
    })
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MonitorChunk {
    pub path: String,
    pub exists: bool,
    pub offset: u64,
    pub size: u64,
    pub samples: Vec<PerfSample>,
    pub lines: Vec<String>,
    pub modified: Option<String>,
}

const FIRST_READ: u64 = 512 * 1024;
const MAX_READ: u64 = 4 * 1024 * 1024;

/// Reads new text since `offset` (or the last 512 KB on the first call). Only whole lines are
/// consumed, so a line being written is picked up on the next poll.
pub fn poll(path: &Path, offset: Option<u64>, keep_lines: usize) -> MonitorChunk {
    let mut chunk = MonitorChunk {
        path: path.display().to_string(),
        exists: false,
        offset: offset.unwrap_or(0),
        size: 0,
        samples: vec![],
        lines: vec![],
        modified: None,
    };
    let Ok(mut f) = File::open(path) else { return chunk };
    let meta = f.metadata().ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    chunk.exists = true;
    chunk.size = size;
    chunk.modified = meta.and_then(|m| m.modified().ok()).map(|t| chrono::DateTime::<chrono::Local>::from(t).to_rfc3339());
    let start = match offset {
        Some(o) if o <= size => o,
        Some(_) => 0, // file was replaced
        None => size.saturating_sub(FIRST_READ),
    };
    // Larger backlogs are read MAX_READ at a time across polls.
    let len = (size - start).min(MAX_READ);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return chunk;
    }
    let mut buf = Vec::with_capacity(len as usize);
    let _ = f.take(len).read_to_end(&mut buf);
    let consumed = buf.iter().rposition(|&b| b == b'\n').map(|p| p + 1).unwrap_or(0);
    let text = String::from_utf8_lossy(&buf[..consumed]);
    let mut lines: Vec<String> = text.lines().map(|l| strip_ansi(l.trim_end_matches('\r'))).collect();
    // A first read may start mid-line.
    if offset.is_none() && start > 0 && !lines.is_empty() {
        lines.remove(0);
    }
    chunk.samples = lines.iter().filter_map(|l| parse_host_line(l)).collect();
    let skip = lines.len().saturating_sub(keep_lines);
    chunk.lines = lines.split_off(skip);
    chunk.offset = start + consumed as u64;
    chunk
}

/// Newest run folder named `prefix` + timestamp. Variants such as `<prefix>noshade-...` are other
/// recipes, not runs of this launcher, so the part after the prefix must start with a digit.
pub fn latest_run(runs_dir: &Path, prefix: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(runs_dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.strip_prefix(prefix).and_then(|rest| rest.chars().next()).is_some_and(|c| c.is_ascii_digit())
        })
        .map(|e| e.path())
        .collect();
    dirs.sort();
    dirs.pop()
}

/// Newest `play-*.log` the HIGH host writes into its profile (`<run>\profile\victory\logs`).
pub fn latest_play_log(logs_dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(logs_dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with("play-") && n.ends_with(".log")
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p)
}

/// Newest FurrVI capture log for a tier (`<tier>-<stamp>.log`).
pub fn latest_capture(logs_dir: &Path, tier: &str) -> Option<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(logs_dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "log").unwrap_or(false))
        .filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with(&format!("{tier}-"))).unwrap_or(false))
        .collect();
    files.sort();
    files.pop()
}

/// GPU stalls that freeze the whole desktop: `victory_gpu::host: slow host submission ms=<n>`.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct StallReport {
    pub stalled: bool,
    /// Slow submissions of at least `STALL_MS` within the window.
    pub count: usize,
    pub worst_ms: u64,
    pub log: Option<String>,
}

pub const STALL_MS: u64 = 1000;
const STALL_WINDOW_S: i64 = 30;
const STALL_COUNT: usize = 3;
static SLOW: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(\S+Z)\s+WARN\s+victory_gpu::host: slow host submission ms=(\d+)").unwrap());

/// Reads the end of `log` and reports a stall when the GPU took `STALL_MS`+ per submission
/// at least `STALL_COUNT` times in the last `STALL_WINDOW_S` seconds before `now`.
pub fn stall_report(log: &Path, now: chrono::DateTime<chrono::Utc>) -> StallReport {
    let mut r = StallReport { log: Some(log.display().to_string()), ..Default::default() };
    let Ok(mut f) = File::open(log) else { return r };
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = f.seek(SeekFrom::Start(size.saturating_sub(256 * 1024)));
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    for line in String::from_utf8_lossy(&buf).lines() {
        let clean = strip_ansi(line);
        let Some(c) = SLOW.captures(clean.trim()) else { continue };
        let (Ok(at), Ok(ms)) = (chrono::DateTime::parse_from_rfc3339(&c[1]), c[2].parse::<u64>()) else { continue };
        if ms >= STALL_MS && (0..=STALL_WINDOW_S).contains(&(now - at.with_timezone(&chrono::Utc)).num_seconds()) {
            r.count += 1;
            r.worst_ms = r.worst_ms.max(ms);
        }
    }
    r.stalled = r.count >= STALL_COUNT;
    r
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PerfSummary {
    pub samples: usize,
    pub latest_fps: Option<f64>,
    pub latest_frame_ms: Option<f64>,
    pub median_fps: Option<f64>,
    pub min_fps: Option<f64>,
    pub max_fps: Option<f64>,
}

pub fn summarize(samples: &[PerfSample]) -> PerfSummary {
    let mut fps: Vec<f64> = samples.iter().map(|s| s.fps).collect();
    fps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = if fps.is_empty() {
        None
    } else if fps.len() % 2 == 1 {
        Some(fps[fps.len() / 2])
    } else {
        Some((fps[fps.len() / 2 - 1] + fps[fps.len() / 2]) / 2.0)
    };
    PerfSummary {
        samples: samples.len(),
        latest_fps: samples.last().map(|s| s.fps),
        latest_frame_ms: samples.last().map(|s| s.frame_ms),
        median_fps: median,
        min_fps: fps.first().copied(),
        max_fps: fps.last().copied(),
    }
}

// ---- frames on screen ---------------------------------------------------------------------
//
// The `victory_gpu::host` line counts the frames the game renders. DLSS Frame Generation (inside
// Streamline's present), Smooth Motion (in the driver) and Lossless Scaling (its own window) add
// frames after that, so the rendered rate alone undercounts what is on screen. Windows reports
// real presented frames only to administrator tools (PresentMon, FrameView), so the on-screen
// rate here is the rendered rate times each frame generator that is known to be running.

static FG_SWITCH: Lazy<Regex> = Lazy::new(|| Regex::new(r"DLSS Frame Generation switched.*?\bon=(true|false)\b.*?\btimes=([0-9]+)").unwrap());
/// Darner (MAX), about once a second: what its Streamline presents did, counted.
static FG_COUNTED: Lazy<Regex> = Lazy::new(|| Regex::new(r"DLSS Frame Generation: ([0-9]+) presents with it on, ([0-9]+) off, ([0-9]+) frames shown by it").unwrap());
/// larp (ASTRA): frame generation switched on, by DLSS or FSR, and how many frames it adds to each.
static FG_LARP_ON: Lazy<Regex> = Lazy::new(|| Regex::new(r"\b(DLSS|FSR) frame generation: on, ([0-9]+) generated to each frame").unwrap());

/// What the log has said about DLSS Frame Generation, read incrementally.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameGenScan {
    pub offset: u64,
    /// Frames shown per rendered frame (1 = off), from the last "switched" line.
    pub dlss_times: Option<u32>,
    /// The host said frame generation cannot run here.
    pub unsupported: bool,
    /// Which frame generator (DLSS or FSR), when the log names it.
    pub generator: Option<String>,
    /// Counted by the host (MAX): (frames the game presented, frames frame generation added) over the last second.
    pub counted: Option<(u32, u32)>,
}

/// Continues `prev` over what was appended to `path` (whole lines only; a replaced file restarts).
pub fn scan_framegen(path: &Path, prev: &FrameGenScan) -> FrameGenScan {
    let mut out = prev.clone();
    let Ok(mut f) = File::open(path) else { return out };
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    if out.offset > size {
        out = FrameGenScan::default();
    }
    // A long log (MAX writes ~1 GB over a session) is read from its last 64 MB the first time: its counts come
    // every second, so the newest ones are what matters.
    if out.offset == 0 {
        out.offset = size.saturating_sub(64 * 1024 * 1024);
    }
    // At most 64 MB per call; the rest is read on the next poll.
    let len = (size - out.offset).min(64 * 1024 * 1024);
    if len == 0 || f.seek(SeekFrom::Start(out.offset)).is_err() {
        return out;
    }
    let mut buf = Vec::with_capacity(len as usize);
    let _ = f.take(len).read_to_end(&mut buf);
    let consumed = buf.iter().rposition(|&b| b == b'\n').map(|p| p + 1).unwrap_or(0);
    for line in buf[..consumed].split(|&b| b == b'\n') {
        if !line.windows(16).any(|w| w.eq_ignore_ascii_case(b"Frame Generation")) {
            continue;
        }
        let line = strip_ansi(&String::from_utf8_lossy(line));
        if let Some(c) = FG_COUNTED.captures(&line) {
            let n = |i: usize| c[i].parse::<u32>().unwrap_or(0);
            let (with, without, shown) = (n(1), n(2), n(3));
            if with + without > 0 {
                out.counted = Some((with + without, shown));
                out.generator = Some("DLSS".into());
                out.unsupported = false;
            }
        } else if let Some(c) = FG_LARP_ON.captures(&line) {
            out.dlss_times = Some(c[2].parse::<u32>().unwrap_or(0) + 1);
            out.generator = Some(c[1].to_string());
            out.unsupported = false;
        } else if line.contains("frame generation: off;") {
            out.dlss_times = Some(1);
        } else if let Some(c) = FG_SWITCH.captures(&line) {
            let on = &c[1] == "true";
            let times = c[2].parse::<u32>().unwrap_or(1).max(1);
            out.dlss_times = Some(if on { times } else { 1 });
            out.unsupported = false;
        } else if line.contains("DLSS Frame Generation is not supported here") || line.contains("DLSS Frame Generation stays off") {
            out.unsupported = true;
        }
    }
    out.offset += consumed as u64;
    out
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FrameFactor {
    pub name: String,
    /// Frames shown per rendered frame.
    pub times: f64,
    /// Where FurrVI knows it from.
    pub source: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OnScreen {
    /// Product of the factors (1 when nothing adds frames).
    pub multiplier: f64,
    /// Lossless Scaling adaptive mode aims for this many frames on screen instead of a multiple.
    pub adaptive_target: Option<f64>,
    pub factors: Vec<FrameFactor>,
    pub notes: Vec<String>,
}

/// Lossless Scaling's frame generation settings while it runs.
pub struct LosslessNow<'a> {
    pub frame_generation: &'a str,
    pub mode: &'a str,
    pub multiplier: f32,
    pub target: f32,
}

pub fn on_screen(fg: &FrameGenScan, smooth_motion_setting: bool, lossless: Option<LosslessNow>) -> OnScreen {
    let mut factors = Vec::new();
    let mut notes = Vec::new();
    let mut adaptive_target = None;
    let gen = fg.generator.as_deref().unwrap_or("DLSS");
    match (fg.counted, fg.dlss_times) {
        // counted by the host: the frames it really presented, not a setting
        (Some((real, added)), _) if added > 0 => factors.push(FrameFactor {
            name: format!("{gen} Frame Generation"),
            times: (real + added) as f64 / real as f64,
            source: format!("game log, measured: {real} game frames + {added} generated in the last second"),
        }),
        (_, Some(t)) if t > 1 => factors.push(FrameFactor { name: format!("{gen} Frame Generation"), times: t as f64, source: format!("game log: switched on, {t}X") }),
        _ => {
            if fg.unsupported {
                notes.push("DLSS Frame Generation cannot run with this build (the game log says so).".into());
            }
            // The driver turns Smooth Motion off while DLSS Frame Generation runs.
            if smooth_motion_setting {
                factors.push(FrameFactor {
                    name: "Smooth Motion".into(),
                    times: 2.0,
                    source: "your Graphics setting (the driver does not report whether it is active)".into(),
                });
            }
        }
    }
    if let Some(l) = lossless {
        if !l.frame_generation.eq_ignore_ascii_case("Off") {
            if l.mode.eq_ignore_ascii_case("ADAPTIVE") && l.frame_generation.eq_ignore_ascii_case("LSFG3") {
                adaptive_target = Some(l.target as f64);
                factors.push(FrameFactor { name: "Lossless Scaling (adaptive)".into(), times: 1.0, source: format!("Lossless Scaling is running, aiming for {} fps", l.target) });
            } else {
                let times = if l.frame_generation.eq_ignore_ascii_case("LSFG3") { l.multiplier as f64 } else { 2.0 };
                factors.push(FrameFactor { name: format!("Lossless Scaling {}", l.frame_generation), times, source: format!("Lossless Scaling is running, {times}X") });
            }
        }
    }
    notes.push(if fg.counted.is_some_and(|(_, a)| a > 0) {
        "On screen is the rendered rate in the game log times the frames frame generation added, as the host counted them. Your monitor's refresh rate can cap what you see.".into()
    } else {
        "On screen is worked out from the rendered rate in the game log times each frame generator. Real presented frames are only visible to administrator tools (PresentMon, FrameView), and your monitor's refresh rate can cap what you see.".into()
    });
    let multiplier = factors.iter().map(|f| f.times).product();
    OnScreen { multiplier, adaptive_target, factors, notes }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../../tests/fixtures/runtime-sample.log");

    #[test]
    fn parses_real_sample_lines() {
        let samples: Vec<_> = SAMPLE.lines().filter_map(parse_host_line).collect();
        assert!(samples.len() >= 6, "got {}", samples.len());
        let first = &samples[0];
        assert_eq!(first.fps, 30.0);
        assert_eq!(first.frame_ms, 33.3);
        assert_eq!(first.preparing_ms, Some(0.1));
        assert_eq!(first.gpu_wait_ms, Some(0.0));
        assert_eq!(first.draws, Some(11));
        assert_eq!(first.at.as_deref(), Some("2026-11-28T07:34:37.694793Z"));
        assert!(samples.iter().any(|s| s.fps == 35.1 && s.frame_ms == 28.5), "TrustNo1 console line");
        // Non-FPS host lines are ignored.
        assert!(parse_host_line("2026-11-28T07:34:31.871447Z  INFO victory_gpu::host: host D3D12 device ready").is_none());
    }

    #[test]
    fn strips_ansi_before_parsing() {
        let colored = "\x1b[2m2026-11-28T07:34:37.694793Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mvictory_gpu::host\x1b[0m\x1b[2m:\x1b[0m 24.6 fps, 40.7 ms/frame (1.2 preparing: copies 0.0 ms 0.0 MB, textures 0.4 ms 3.1 MB; 6.3 on the GPU; 0.0 copying back 0.0 MB), 9 draws/frame";
        let s = parse_host_line(colored).unwrap();
        assert_eq!((s.fps, s.frame_ms, s.gpu_wait_ms, s.draws), (24.6, 40.7, Some(6.3), Some(9)));
        assert_eq!(strip_ansi("\x1b[31mred\x1b[0m"), "red");
    }

    #[test]
    fn incremental_poll_only_reads_whole_lines() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("runtime.log");
        let line = "2026-11-28T07:34:37.694793Z  INFO victory_gpu::host: 30.0 fps, 33.3 ms/frame (0.1 preparing: copies 0.0 ms 0.0 MB, textures 0.0 ms 0.0 MB; 0.0 on the GPU; 0.0 copying back 0.0 MB), 11 draws/frame\n";
        std::fs::write(&p, format!("{line}partial 2")).unwrap();
        let a = poll(&p, None, 10);
        assert_eq!(a.samples.len(), 1);
        assert_eq!(a.offset as usize, line.len());
        std::fs::write(&p, format!("{line}2026-11-28T07:34:42Z  INFO victory_gpu::host: 31.5 fps, 31.7 ms/frame, 4 draws/frame\n")).unwrap();
        let b = poll(&p, Some(a.offset), 10);
        assert_eq!(b.samples.len(), 1);
        assert_eq!(b.samples[0].fps, 31.5);
        let c = poll(&p, Some(b.offset), 10);
        assert!(c.samples.is_empty() && c.lines.is_empty());
        let missing = poll(&t.path().join("nope.log"), None, 10);
        assert!(!missing.exists);
    }

    #[test]
    fn latest_run_by_stamp() {
        let t = tempfile::tempdir().unwrap();
        for n in ["fox-strong3-impressed-3436-sm-20261127-010748-873", "fox-strong3-impressed-3436-sm-20261128-013428-774", "fox-strong3-impressed-3436-sm-noshade-20261126-233812-063", "trustno1-x"] {
            std::fs::create_dir(t.path().join(n)).unwrap();
        }
        let l = latest_run(t.path(), "fox-strong3-impressed-3436-sm-").unwrap();
        assert!(l.ends_with("fox-strong3-impressed-3436-sm-20261128-013428-774"));
    }

    #[test]
    fn framegen_scan_reads_the_last_switch_incrementally() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("play.log");
        std::fs::write(&p, "x\n2026-11-29T10:36:15Z  INFO victory_gpu::streamline: DLSS Frame Generation switched frame=3004 on=true times=2 code=0 result=\"ok\"\n").unwrap();
        let a = scan_framegen(&p, &FrameGenScan::default());
        assert_eq!(a.dlss_times, Some(2));
        let mut f = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
        std::io::Write::write_all(&mut f, b"\x1b[32mINFO\x1b[0m victory_gpu::streamline: DLSS Frame Generation switched frame=9 on=false times=1 code=0\npartial").unwrap();
        drop(f);
        let b = scan_framegen(&p, &a);
        assert_eq!(b.dlss_times, Some(1));
        assert!(b.offset < std::fs::metadata(&p).unwrap().len(), "the unfinished line waits");
        let mut f = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
        std::io::Write::write_all(&mut f, b" WARN Streamline: DLSS Frame Generation is not supported here: no adapter\n").unwrap();
        drop(f);
        assert!(scan_framegen(&p, &b).unsupported);
    }

    /// The experimental HIGH run that had DLSS Frame Generation on (2X) and the stable HIGH that cannot.
    #[test]
    fn live_framegen_logs() {
        let exp = Path::new(r"C:\Users\dev\Downloads\GTA\FurrVI-builds\experimental\runs\high-adapterfix\profile\victory\logs\play-20261129-103534-12572.log");
        let stable = Path::new(r"C:\Users\dev\Downloads\GTA\victory-dev-v2\runs\trustno1-nvidia-1080p-sm-trainer-20261127-085159-106\profile\victory\logs\play-20261129-102305-64416.log");
        if !exp.is_file() || !stable.is_file() {
            return;
        }
        let e = scan_framegen(exp, &FrameGenScan::default());
        let rendered = poll(exp, Some(0), 0).samples.last().map(|s| s.fps);
        let o = on_screen(&e, false, None);
        eprintln!("experimental: {e:?} rendered {rendered:?} -> on screen x{} = {:?}", o.multiplier, rendered.map(|r| r * o.multiplier));
        assert_eq!(e.dlss_times, Some(2));
        let s = scan_framegen(stable, &FrameGenScan::default());
        eprintln!("stable HIGH: {s:?}");
        assert!(s.unsupported && s.dlss_times.is_none());
    }

    #[test]
    fn max_and_astra_logs() {
        let max = "2026-12-05T06:18:02.929962Z  INFO darner_gpu::host: 60.0 fps, 16.7 ms/frame (0.1 preparing: copies 0.0 ms 0.0 MB, textures 0.0 ms 0.0 MB; 0.0 on the GPU; 0.0 copying back 0.0 MB), 11 draws/frame, dropped 0";
        let s = parse_host_line(max).expect("darner line");
        assert_eq!((s.fps, s.frame_ms, s.draws), (60.0, 16.7, Some(11)));
        let astra = "2026-12-05T19:05:03.991488Z  INFO larp_gpu::host: 73.8 fps, 13.6 ms/frame (0.1 ms preparing: copies 0.0 ms 0.0 MB; 0.0 ms on the GPU; 0.0 ms copying back 0.0 MB), 11 draws/frame; dropped";
        assert_eq!(parse_host_line(astra).map(|s| s.fps), Some(73.8));
        let dir = std::env::temp_dir().join(format!("furrvi-fg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("darner-play-x.log");
        std::fs::write(&log, "a INFO darner_gpu::streamline: DLSS Frame Generation: 20 presents with it on, 0 off, 20 frames shown by it (status 0x0)
").unwrap();
        let fg = scan_framegen(&log, &FrameGenScan::default());
        assert_eq!(fg.counted, Some((20, 20)));
        let on = on_screen(&fg, true, None);
        assert_eq!(on.multiplier, 2.0, "measured, and Smooth Motion is left out while frame generation runs");
        let log = dir.join("astra-x.log");
        std::fs::write(&log, "a INFO larp_gpu::dlssfg: DLSS frame generation: on, 2 generated to each frame of the title (3x) generated_each=2
").unwrap();
        let fg = scan_framegen(&log, &FrameGenScan::default());
        assert_eq!(fg.dlss_times, Some(3));
        std::fs::write(&log, "a INFO larp_gpu::dlssfg: DLSS frame generation: on, 1 generated to each frame of the title (2x) generated_each=1
b INFO larp_gpu::dlssfg: frame generation: off; the title's frames are presented as they are
").unwrap();
        assert_eq!(scan_framegen(&log, &FrameGenScan::default()).dlss_times, Some(1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn on_screen_factors() {
        let dlss = FrameGenScan { offset: 0, dlss_times: Some(3), unsupported: false, ..Default::default() };
        assert_eq!(on_screen(&dlss, true, None).multiplier, 3.0, "Smooth Motion does not stack on DLSS FG");
        let o = on_screen(&FrameGenScan::default(), true, Some(LosslessNow { frame_generation: "LSFG3", mode: "FIXED", multiplier: 2.0, target: 120.0 }));
        assert_eq!(o.multiplier, 4.0);
        let o = on_screen(&FrameGenScan::default(), false, Some(LosslessNow { frame_generation: "LSFG3", mode: "ADAPTIVE", multiplier: 2.0, target: 120.0 }));
        assert_eq!((o.multiplier, o.adaptive_target), (1.0, Some(120.0)));
        assert_eq!(on_screen(&FrameGenScan::default(), false, None).multiplier, 1.0);
    }

    #[test]
    fn summary_stats() {
        let mk = |fps| PerfSample { at: None, fps, frame_ms: 1000.0 / fps, preparing_ms: None, gpu_wait_ms: None, copy_back_ms: None, draws: None };
        let s = summarize(&[mk(20.0), mk(30.0), mk(25.0)]);
        assert_eq!((s.median_fps, s.min_fps, s.max_fps, s.latest_fps), (Some(25.0), Some(20.0), Some(30.0), Some(25.0)));
        assert_eq!(summarize(&[]).median_fps, None);
    }

    #[test]
    fn live_latest_logs_have_frame_lines() {
        let root = Path::new(r"C:\Users\dev\Downloads\GTA");
        let runs = root.join(r"victory-dev-v2\runs");
        if !runs.is_dir() {
            return;
        }
        let mid = latest_run(&runs, "fox-strong3-impressed-3436-sm-").unwrap();
        let mid_name = mid.file_name().unwrap().to_string_lossy().into_owned();
        assert!(!mid_name.contains("noshade"), "{mid_name}");
        let mid_chunk = poll(&mid.join("runtime.log"), None, 20);
        eprintln!("MID {mid_name}: {:?}", summarize(&mid_chunk.samples));
        assert!(!mid_chunk.samples.is_empty(), "no FPS lines in {mid_name}");

        // HIGH writes frame lines to play-*.log; a session closed in its first seconds has none yet.
        let logs = runs.join(r"trustno1-nvidia-1080p-sm-trainer-20261127-085159-106\profile\victory\logs");
        let Some(newest) = latest_play_log(&logs) else { return };
        eprintln!("HIGH newest: {}", newest.display());
        let parsed = std::fs::read_dir(&logs)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("play-"))
            .map(|e| poll(&e.path(), None, 20).samples.len())
            .max()
            .unwrap_or(0);
        assert!(parsed > 0, "no HIGH play log has FPS lines");
    }

    #[test]
    fn stalls_need_several_recent_multi_second_submissions() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("runtime.log");
        let line = |ts: &str, ms: u32| format!("{ts}  WARN victory_gpu::host: slow host submission ms={ms} lists=33 pipelines={{\"[compute 1]\"}}\n");
        let log = [line("2026-11-29T10:18:00.0Z", 3000), line("2026-11-29T10:19:40.0Z", 400), line("2026-11-29T10:19:45.0Z", 3058), line("2026-11-29T10:19:50.0Z", 3069), line("2026-11-29T10:19:55.0Z", 1200)].concat();
        std::fs::write(&p, log).unwrap();
        let at = |s: &str| chrono::DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&chrono::Utc);
        let r = stall_report(&p, at("2026-11-29T10:20:00Z"));
        assert_eq!((r.stalled, r.count, r.worst_ms), (true, 3, 3069), "old and short stalls do not count");
        assert!(!stall_report(&p, at("2026-11-29T10:21:00Z")).stalled, "stalls end");
        assert!(!stall_report(&t.path().join("none.log"), at("2026-11-29T10:20:00Z")).stalled);
    }

    /// The custom-build session that froze the PC on 2026-11-29 is caught.
    #[test]
    fn live_freeze_session_is_detected() {
        let p = Path::new(r"C:\Users\dev\Downloads\GTA\custom-builds\VIctory-furrvi\logs\runtime-20261129-041740.log");
        if !p.is_file() {
            return;
        }
        let at = |s: &str| chrono::DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&chrono::Utc);
        let early = stall_report(p, at("2026-11-29T10:18:30Z"));
        let frozen = stall_report(p, at("2026-11-29T10:19:30Z"));
        eprintln!("at 10:18:30 {early:?}\nat 10:19:30 {frozen:?}");
        assert!(!early.stalled, "still 30 fps at 10:18:30");
        assert!(frozen.stalled && frozen.worst_ms >= 3000);
    }

    #[test]
    fn live_sample_runs_parse() {
        let runs = Path::new(r"C:\Users\dev\Downloads\GTA\victory-dev-v2\runs");
        for run in ["fox-strong3-impressed-3436-sm-20261128-013428-774", "fox-strong3-nort-20261126-183109-965"] {
            let log = runs.join(run).join("runtime.log");
            if !log.is_file() {
                continue;
            }
            let text = String::from_utf8_lossy(&std::fs::read(&log).unwrap()).into_owned();
            let n = text.lines().filter_map(parse_host_line).count();
            assert!(n > 0, "{run}: no FPS lines parsed");
            let chunk = poll(&log, None, 20);
            assert!(chunk.exists);
            eprintln!("{run}: {n} samples, tail summary {:?}", summarize(&chunk.samples));
        }
    }
}

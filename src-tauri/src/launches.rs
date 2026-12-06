//! Launch records: everything one Play press handed the game, kept so a run's report can show it.
//!
//! Every launch (MID, HIGH, custom build, and from 1.0.52 MAX, ASTRA and POTATO) writes `launches\<time>-<tier>.json` into the config folder: the
//! command and each script parameter, the environment the plan sets, how each launcher setting was applied,
//! the launcher's own settings for that build (graphics, advanced game / host settings, trainer, Lossless
//! Scaling, the custom build's gear settings) and the PC it ran on. A report finds the record whose time
//! fits its log. Reports also read the game's `settings.xml` beside the run (see [`game_settings_near`]).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Records kept (the oldest are removed).
const KEEP: usize = 300;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchRecord {
    /// Local time of the Play press (RFC 3339).
    pub time: String,
    /// "mid", "high" or "custom".
    pub tier: String,
    /// "MID", "HIGH" or the custom build's name.
    pub label: String,
    pub launcher_version: String,
    /// The whole command line as it was started.
    pub command: String,
    /// Titled groups of `name = value`, in display order.
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Section {
    pub title: String,
    pub rows: Vec<(String, String)>,
}

impl LaunchRecord {
    pub fn new(tier: &str, label: &str, command: String) -> Self {
        LaunchRecord {
            time: chrono::Local::now().to_rfc3339(),
            tier: tier.into(),
            label: label.into(),
            launcher_version: env!("CARGO_PKG_VERSION").into(),
            command,
            sections: Vec::new(),
        }
    }

    /// Adds a section unless it has no rows.
    pub fn add(&mut self, title: &str, rows: Vec<(String, String)>) {
        if !rows.is_empty() {
            self.sections.push(Section { title: title.into(), rows });
        }
    }

    /// A record of a process about to start (MAX, ASTRA, POTATO): its whole command line and every variable the
    /// launcher sets on it (one taken away is left out).
    pub fn of_command(tier: &str, label: &str, cmd: &std::process::Command) -> Self {
        let line = std::iter::once(cmd.get_program())
            .chain(cmd.get_args())
            .map(|a| a.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(" ");
        let mut rec = LaunchRecord::new(tier, label, line);
        rec.add(
            "Environment set by the launcher",
            cmd.get_envs().filter_map(|(k, v)| Some((k.to_string_lossy().into_owned(), v?.to_string_lossy().into_owned()))).collect(),
        );
        rec
    }

    /// Adds any serializable value, flattened to `a.b.c = value` rows.
    pub fn add_value<T: Serialize>(&mut self, title: &str, v: &T) {
        let mut rows = Vec::new();
        if let Ok(v) = serde_json::to_value(v) {
            flatten("", &v, &mut rows);
        }
        self.add(title, rows);
    }
}

fn scalar(v: &Value) -> String {
    match v {
        Value::Null => "—".into(),
        Value::String(s) if s.is_empty() => "(empty)".into(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `{"a": {"b": 1}, "c": [2, 3]}` → `a.b = 1`, `c[0] = 2`, `c[1] = 3`.
pub fn flatten(prefix: &str, v: &Value, out: &mut Vec<(String, String)>) {
    let key = |k: &str| if prefix.is_empty() { k.to_string() } else { format!("{prefix}.{k}") };
    match v {
        Value::Object(m) => {
            if m.is_empty() && !prefix.is_empty() {
                out.push((prefix.into(), "(none)".into()));
            }
            for (k, x) in m {
                flatten(&key(k), x, out);
            }
        }
        Value::Array(a) if a.iter().all(|x| !x.is_object() && !x.is_array()) => {
            out.push((prefix.into(), if a.is_empty() { "(none)".into() } else { a.iter().map(scalar).collect::<Vec<_>>().join(", ") }));
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                flatten(&format!("{prefix}[{i}]"), x, out);
            }
        }
        other => out.push((if prefix.is_empty() { "value".into() } else { prefix.into() }, scalar(other))),
    }
}

/// A PowerShell `-File script -Name value -Switch …` argument list as `(Name, value)` rows (the script first).
pub fn script_params(args: &[String]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut i = match args.iter().position(|a| a.eq_ignore_ascii_case("-File")) {
        Some(f) => {
            if let Some(s) = args.get(f + 1) {
                out.push(("script".into(), s.clone()));
            }
            f + 2
        }
        None => 0,
    };
    while i < args.len() {
        let a = &args[i];
        if let Some(name) = a.strip_prefix('-').filter(|n| !n.is_empty() && n.chars().next().is_some_and(|c| c.is_ascii_alphabetic())) {
            match args.get(i + 1) {
                Some(v) if !(v.starts_with('-') && v.chars().nth(1).is_some_and(|c| c.is_ascii_alphabetic())) => {
                    out.push((name.into(), v.clone()));
                    i += 2;
                }
                _ => {
                    out.push((name.into(), "(switch on)".into()));
                    i += 1;
                }
            }
        } else {
            out.push((format!("arg {i}"), a.clone()));
            i += 1;
        }
    }
    out
}

fn dir(config_dir: &Path) -> PathBuf {
    config_dir.join("launches")
}

/// Saves `rec` (best effort: a record that cannot be written never stops a launch).
pub fn save(config_dir: &Path, rec: &LaunchRecord) {
    let d = dir(config_dir);
    if std::fs::create_dir_all(&d).is_err() {
        return;
    }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f");
    let tag: String = rec.label.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(40).collect();
    let path = d.join(format!("{stamp}-{}-{tag}.json", rec.tier));
    if let Ok(b) = serde_json::to_vec_pretty(rec) {
        let _ = std::fs::write(&path, b);
    }
    let mut all: Vec<PathBuf> = std::fs::read_dir(&d).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect()).unwrap_or_default();
    if all.len() > KEEP {
        all.sort();
        for p in &all[..all.len() - KEEP] {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// The record of the launch that made a log which started at `when`: same tier and label, pressed at most
/// 20 minutes before (MID builds and seeds first) and at most 2 minutes after (clock and file-time slack).
pub fn find(config_dir: &Path, tier: &str, label: &str, when: chrono::DateTime<chrono::FixedOffset>) -> Option<LaunchRecord> {
    let rd = std::fs::read_dir(dir(config_dir)).ok()?;
    let mut best: Option<(i64, LaunchRecord)> = None;
    for e in rd.flatten() {
        let Ok(b) = std::fs::read(e.path()) else { continue };
        let Ok(r) = serde_json::from_slice::<LaunchRecord>(&b) else { continue };
        if r.tier != tier || (tier == "custom" && r.label != label) {
            continue;
        }
        let Ok(t) = chrono::DateTime::parse_from_rfc3339(&r.time) else { continue };
        let before = (when - t).num_seconds();
        if !(-120..=20 * 60).contains(&before) {
            continue;
        }
        let gap = before.abs();
        if best.as_ref().is_none_or(|(g, _)| gap < *g) {
            best = Some((gap, r));
        }
    }
    best.map(|(_, r)| r)
}

/// The game's own `settings.xml` beside a run's log (the log's folder and up to three above it, in their
/// `data` folders): every `<name value="…" />`, nested ones as `parent.name`. With the file's path.
pub fn game_settings_near(log: &Path) -> Option<(PathBuf, Vec<(String, String)>)> {
    const REL: &str = r"7952987A\storage\settings\settings.xml";
    let mut d = log.parent();
    for _ in 0..4 {
        let here = d?;
        for data in ["data", "data-custom"] {
            let p = here.join(data).join(REL);
            if p.is_file() {
                let text = std::fs::read_to_string(&p).ok()?;
                return Some((p, parse_settings_xml(&text)));
            }
        }
        d = here.parent();
    }
    None
}

pub fn parse_settings_xml(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(lt) = rest.find('<') {
        rest = &rest[lt + 1..];
        let Some(gt) = rest.find('>') else { break };
        let tag = rest[..gt].trim();
        rest = &rest[gt + 1..];
        if tag.starts_with('?') || tag.starts_with('!') {
            continue;
        }
        if let Some(close) = tag.strip_prefix('/') {
            if stack.last().is_some_and(|s| s == close.trim()) {
                stack.pop();
            }
            continue;
        }
        let self_closing = tag.ends_with('/');
        let body = tag.trim_end_matches('/').trim();
        let name = body.split_whitespace().next().unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let value = body.find("value=\"").and_then(|i| body[i + 7..].find('"').map(|j| body[i + 7..i + 7 + j].to_string()));
        if self_closing {
            if let Some(v) = value {
                // the root element (`<Settings>`) is left out of the name
                let parents: Vec<&str> = stack.iter().skip(1).map(String::as_str).collect();
                let full = if parents.is_empty() { name.to_string() } else { format!("{}.{name}", parents.join(".")) };
                out.push((full, v));
            }
        } else {
            stack.push(name.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_a_larp_command() {
        let mut c = std::process::Command::new("larp.exe");
        c.args(["run", "game.exe"]).env("LARP_RT", "1").env("LARP_UPSCALER_SCALE", "0.5").env_remove("LARP_GONE");
        let r = LaunchRecord::of_command("potato", "POTATO", &c);
        assert_eq!((r.tier.as_str(), r.command.as_str()), ("potato", "larp.exe run game.exe"));
        let env = &r.sections[0];
        assert!(env.rows.contains(&("LARP_UPSCALER_SCALE".into(), "0.5".into())) && !env.rows.iter().any(|(k, _)| k == "LARP_GONE"));
    }

    #[test]
    fn params_and_flatten() {
        let a: Vec<String> = ["-NoProfile", "-File", "C:\\s.ps1", "-Exe", "C:\\v.exe", "-DryRun", "-FsrQuality", "2", "-Offset", "-1"].map(String::from).to_vec();
        let p = script_params(&a);
        assert_eq!(p[0], ("script".into(), "C:\\s.ps1".into()));
        assert!(p.contains(&("Exe".into(), "C:\\v.exe".into())));
        assert!(p.contains(&("DryRun".into(), "(switch on)".into())));
        assert!(p.contains(&("FsrQuality".into(), "2".into())));
        assert!(p.contains(&("Offset".into(), "-1".into())), "a negative number is a value: {p:?}");
        let mut rows = Vec::new();
        flatten("", &serde_json::json!({"a": {"b": 1, "e": {}}, "c": [2, 3], "d": ""}), &mut rows);
        assert_eq!(rows, vec![("a.b".into(), "1".into()), ("a.e".into(), "(none)".into()), ("c".into(), "2, 3".into()), ("d".into(), "(empty)".into())]);
    }

    #[test]
    fn settings_xml_nested_names() {
        let x = "<?xml version=\"1.0\"?>\n<Settings>\n <graphics>\n  <lodScale value=\"1.000000\" />\n  <resolutionFullscreen>\n   <width value=\"1920\" />\n  </resolutionFullscreen>\n </graphics>\n <gamma value=\"15\" />\n</Settings>";
        assert_eq!(
            parse_settings_xml(x),
            vec![("graphics.lodScale".into(), "1.000000".into()), ("graphics.resolutionFullscreen.width".into(), "1920".into()), ("gamma".into(), "15".into())]
        );
    }

    #[test]
    fn finds_the_launch_before_the_log() {
        let d = tempfile::tempdir().unwrap();
        let mut r = LaunchRecord::new("custom", "NV", "x".into());
        r.time = "2026-11-30T10:00:00+01:00".into();
        save(d.path(), &r);
        let mut other = LaunchRecord::new("custom", "Other", "y".into());
        other.time = "2026-11-30T10:00:30+01:00".into();
        save(d.path(), &other);
        let at = |s: &str| chrono::DateTime::parse_from_rfc3339(s).unwrap();
        assert_eq!(find(d.path(), "custom", "NV", at("2026-11-30T09:01:00Z")).map(|r| r.command), Some("x".into()));
        assert!(find(d.path(), "custom", "NV", at("2026-11-30T10:00:00Z")).is_none(), "an hour later is another launch");
        assert!(find(d.path(), "mid", "MID", at("2026-11-30T09:01:00Z")).is_none());
    }
}

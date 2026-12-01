//! Static reading of a tier launcher script (no PowerShell is run). The launch adapters use it
//! to pass only the flags a script declares, and to tell the user honestly which settings the
//! script fixes itself (its own `$env:` lines, its settings file, its command line).

use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    Switch,
    Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScriptParam {
    pub name: String,
    pub kind: ParamKind,
    pub default: Option<String>,
    pub validate_set: Vec<String>,
    pub validate_range: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamEffect {
    /// Read on the normal launch path.
    Effective,
    /// Declared, but only read inside the script's candidate-build branches.
    CandidateOnly,
    Absent,
}

#[derive(Debug, Clone, Default)]
pub struct ScriptProbe {
    pub path: PathBuf,
    pub text: String,
    pub params: Vec<ScriptParam>,
    /// `$env:NAME = value` at the top level (column 0), last one wins.
    pub env_fixed: BTreeMap<String, String>,
    /// `$env:NAME =` inside a condition or block.
    pub env_conditional: BTreeSet<String>,
    /// The script removes every inherited `VICTORY_*` variable before setting its own.
    pub clears_victory_env: bool,
    /// Simple top-level variables whose value could be resolved (paths and literals).
    pub vars: BTreeMap<String, String>,
    /// `$fixedSettings = [ordered]@{ ... }` entries (written to victory-settings.txt).
    pub fixed_settings: BTreeMap<String, String>,
    /// Process names in the script's own "already running" guard.
    pub process_guard: Vec<String>,
    /// MID: `$expect = '<sha256>'`.
    pub expected_sha256: Option<String>,
    /// MID: the inner game command template (`$cmd = '...'`).
    pub game_command: Option<String>,
    /// HIGH: arguments after `& $hostExe`.
    pub host_args: Vec<String>,
    /// MID: run-folder prefix (`'fox-strong3-impressed-3436-sm-' + (Get-Date ...)`).
    pub run_prefix: Option<String>,
    pub sources_sync_trainer: bool,
}

static ENV_TOP: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?m)^\$env:([A-Za-z0-9_]+)\s*=\s*(.+?)\s*$").unwrap());
static ENV_ANY: Lazy<Regex> = Lazy::new(|| Regex::new(r"\$env:([A-Za-z0-9_]+)\s*=[^=]").unwrap());
static CLEARS: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)Get-ChildItem\s+Env:VICTORY_\*").unwrap());
static VAR_TOP: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?m)^\$([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.+?)\s*$").unwrap());
static PROC_GUARD: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)Get-Process\s+-Name\s+(.+?)\s+-ErrorAction").unwrap());
static EXPECT: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?m)^\$expect\s*=\s*'([0-9A-Fa-f]{64})'").unwrap());
static CMD: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?m)^\$cmd\s*=\s*'([^']*)'").unwrap());
static HOST: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?m)^&\s+\$hostExe\s+(.+?)\s*$").unwrap());
static RUN_PREFIX: Lazy<Regex> = Lazy::new(|| Regex::new(r"\('([A-Za-z0-9._-]+-)'\s*\+\s*\(Get-Date").unwrap());
static SYNC: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)Sync-FurrVITrainer\s+-GameDir").unwrap());
static IDENT: Lazy<Regex> = Lazy::new(|| Regex::new(r"\$([A-Za-z_][A-Za-z0-9_]*)").unwrap());
static VSET: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)ValidateSet\(([^)]*)\)").unwrap());
static VRANGE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)ValidateRange\(\s*([-0-9.]+)\s*,\s*([-0-9.]+)\s*\)").unwrap());

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 && ((t.starts_with('\'') && t.ends_with('\'')) || (t.starts_with('"') && t.ends_with('"'))) {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

fn is_literal(s: &str) -> bool {
    let t = s.trim();
    t.len() >= 2 && t.starts_with('\'') && t.ends_with('\'') && !t[1..t.len() - 1].contains('\'')
}

/// Byte range of the script's leading `param( ... )` block content, if the script has one.
fn param_block(text: &str) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut i = 0;
    let len = bytes.len();
    // Skip BOM, blank lines, comments and attributes such as [CmdletBinding()].
    loop {
        while i < len && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if text[i..].starts_with('\u{feff}') {
            i += '\u{feff}'.len_utf8();
            continue;
        }
        if text[i..].starts_with("<#") {
            i = text[i..].find("#>").map(|p| i + p + 2)?;
            continue;
        }
        if i < len && bytes[i] == b'#' {
            i = text[i..].find('\n').map(|p| i + p + 1).unwrap_or(len);
            continue;
        }
        if i < len && bytes[i] == b'[' {
            // attribute line
            i = text[i..].find('\n').map(|p| i + p + 1).unwrap_or(len);
            continue;
        }
        break;
    }
    let rest = &text[i..];
    if !rest.get(..5).map(|s| s.eq_ignore_ascii_case("param")).unwrap_or(false) {
        return None;
    }
    let open = i + rest.find('(')?;
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut comment = false;
    for (j, &b) in bytes.iter().enumerate().skip(open) {
        // A `# ...` comment runs to the end of its line; an apostrophe in it is not a quote.
        if comment {
            comment = b != b'\n';
            continue;
        }
        if quote.is_none() && b == b'#' {
            comment = true;
            continue;
        }
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None => match b {
                b'\'' | b'"' => quote = Some(b),
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((open + 1, j));
                    }
                }
                _ => {}
            },
        }
    }
    None
}

/// Drops `# ...` line comments outside quotes (commas and apostrophes in them are prose).
fn strip_comments(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut quote: Option<char> = None;
    let mut comment = false;
    for c in s.chars() {
        if comment {
            if c == '\n' {
                comment = false;
                out.push(c);
            }
            continue;
        }
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '#' => {
                comment = true;
                continue;
            }
            None if c == '\'' || c == '"' => quote = Some(c),
            None => {}
        }
        out.push(c);
    }
    out
}

fn split_top_level(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut paren, mut bracket) = (0i32, 0i32);
    let mut quote: Option<char> = None;
    for c in s.chars() {
        match quote {
            Some(q) if c == q => {
                quote = None;
                cur.push(c);
            }
            Some(_) => cur.push(c),
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    cur.push(c);
                }
                '(' => {
                    paren += 1;
                    cur.push(c)
                }
                ')' => {
                    paren -= 1;
                    cur.push(c)
                }
                '[' => {
                    bracket += 1;
                    cur.push(c)
                }
                ']' => {
                    bracket -= 1;
                    cur.push(c)
                }
                ',' if paren == 0 && bracket == 0 => out.push(std::mem::take(&mut cur)),
                _ => cur.push(c),
            },
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

fn parse_param(entry: &str) -> Option<ScriptParam> {
    // Attributes come first; the variable is the first `$name` outside quotes.
    let mut name = None;
    let mut name_end = 0;
    let mut quote: Option<char> = None;
    for (idx, c) in entry.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '\'' || c == '"' => quote = Some(c),
            None if c == '$' => {
                if let Some(m) = IDENT.find(&entry[idx..]) {
                    if m.start() == 0 {
                        name = Some(entry[idx + 1..idx + m.end()].to_string());
                        name_end = idx + m.end();
                        break;
                    }
                }
            }
            None => {}
        }
    }
    let name = name?;
    let attrs = &entry[..name_end];
    let kind = if attrs.to_lowercase().contains("[switch]") { ParamKind::Switch } else { ParamKind::Value };
    let tail = entry[name_end..].trim();
    let default = tail.strip_prefix('=').map(|d| unquote(d));
    let validate_set = VSET
        .captures(attrs)
        .map(|c| c[1].split(',').map(unquote).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    let validate_range = VRANGE.captures(attrs).and_then(|c| Some((c[1].parse().ok()?, c[2].parse().ok()?)));
    Some(ScriptParam { name, kind, default, validate_set, validate_range })
}

/// Drops a trailing `# comment` (a `#` outside quotes that follows whitespace).
pub fn strip_comment(s: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut prev_ws = true;
    for (i, c) in s.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '\'' || c == '"' => quote = Some(c),
            None if c == '#' && prev_ws => return s[..i].trim_end(),
            None => {}
        }
        prev_ws = c.is_whitespace();
    }
    s.trim_end()
}

fn eval_expr(expr: &str, vars: &BTreeMap<String, String>, script_dir: &Path) -> Option<String> {
    let e = strip_comment(expr).trim();
    if is_literal(e) {
        return Some(unquote(e));
    }
    let lower = e.to_lowercase();
    if lower == "split-path -parent $psscriptroot" {
        return script_dir.parent().map(|p| p.display().to_string());
    }
    if lower == "split-path -parent $myinvocation.mycommand.path" || lower == "$psscriptroot" {
        return Some(script_dir.display().to_string());
    }
    static JOIN: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^Join-Path\s+\$([A-Za-z_][A-Za-z0-9_]*)\s+'([^']+)'$").unwrap());
    if let Some(c) = JOIN.captures(e) {
        let base = if c[1].eq_ignore_ascii_case("PSScriptRoot") {
            script_dir.display().to_string()
        } else {
            vars.get(&c[1].to_lowercase())?.clone()
        };
        return Some(PathBuf::from(base).join(&c[2]).display().to_string());
    }
    None
}

impl ScriptProbe {
    pub fn read(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        let text = String::from_utf8_lossy(&raw).trim_start_matches('\u{feff}').to_string();
        Ok(Self::parse(path, &text))
    }

    pub fn parse(path: &Path, text: &str) -> Self {
        let text = text.replace("\r\n", "\n");
        let script_dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut p = ScriptProbe { path: path.to_path_buf(), ..Default::default() };

        if let Some((a, b)) = param_block(&text) {
            p.params = split_top_level(&strip_comments(&text[a..b])).iter().filter_map(|e| parse_param(e)).collect();
        }
        for c in ENV_TOP.captures_iter(&text) {
            p.env_fixed.insert(c[1].to_string(), unquote(strip_comment(&c[2])));
        }
        for c in ENV_ANY.captures_iter(&text) {
            if !p.env_fixed.contains_key(&c[1]) {
                p.env_conditional.insert(c[1].to_string());
            }
        }
        p.clears_victory_env = CLEARS.is_match(&text);

        let mut vars: BTreeMap<String, String> = BTreeMap::new();
        for c in VAR_TOP.captures_iter(&text) {
            let name = c[1].to_lowercase();
            if name == "env" {
                continue;
            }
            if let Some(v) = eval_expr(&c[2], &vars, &script_dir) {
                vars.insert(name, v);
            }
        }
        p.vars = vars;

        if let Some(start) = text.find("$fixedSettings = [ordered]@{") {
            let body = &text[start..];
            let end = body.find("\n}").unwrap_or(body.len());
            for line in body[..end].lines().skip(1) {
                if let Some((k, v)) = line.split_once('=') {
                    let k = k.trim();
                    if k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.is_empty() {
                        let v = v.trim();
                        let val = if let Some(var) = v.strip_prefix('$') {
                            p.vars.get(&var.to_lowercase()).cloned().unwrap_or_else(|| v.to_string())
                        } else {
                            unquote(v)
                        };
                        p.fixed_settings.insert(k.to_string(), val);
                    }
                }
            }
        }

        for c in PROC_GUARD.captures_iter(&text) {
            for n in c[1].split(',') {
                let n = unquote(n);
                if !n.is_empty() && !p.process_guard.contains(&n) {
                    p.process_guard.push(n);
                }
            }
        }
        p.expected_sha256 = EXPECT.captures(&text).map(|c| c[1].to_uppercase());
        p.game_command = CMD.captures(&text).map(|c| c[1].to_string());
        p.host_args = HOST
            .captures(&text)
            .map(|c| c[1].split_whitespace().map(str::to_string).collect())
            .unwrap_or_default();
        p.run_prefix = RUN_PREFIX.captures(&text).map(|c| c[1].to_string());
        p.sources_sync_trainer = SYNC.is_match(&text);
        p.text = text;
        p
    }

    pub fn param(&self, name: &str) -> Option<&ScriptParam> {
        self.params.iter().find(|p| p.name.eq_ignore_ascii_case(name))
    }

    pub fn var(&self, name: &str) -> Option<&str> {
        self.vars.get(&name.to_lowercase()).map(String::as_str)
    }

    /// Whether a declared parameter is read on the normal launch path, or only inside the
    /// script's candidate-build branches (lines mentioning "candidate", or blocks opened by one).
    pub fn param_effect(&self, name: &str) -> ParamEffect {
        if self.param(name).is_none() {
            return ParamEffect::Absent;
        }
        let body_start = param_block(&self.text).map(|(_, b)| b + 1).unwrap_or(0);
        let body = &self.text[body_start.min(self.text.len())..];
        let needle = Regex::new(&format!(r"(?i)\${}\b", regex::escape(name))).unwrap();
        let bound = format!("containskey('{}')", name.to_lowercase());
        let mut last_top = String::new();
        let mut used = false;
        for line in body.lines() {
            let top_level = !line.starts_with(char::is_whitespace) && !line.trim().is_empty();
            if top_level {
                last_top = line.to_lowercase();
            }
            if !needle.is_match(line) || line.to_lowercase().contains(&bound) {
                continue;
            }
            used = true;
            // `if (-not $useCandidate)` guards the normal path, so it is not a candidate gate.
            let candidate_gate = |l: &str| l.contains("candidate") && !l.contains("-not $usecandidate");
            let gated = candidate_gate(&line.to_lowercase()) || (!top_level && candidate_gate(&last_top));
            if !gated {
                return ParamEffect::Effective;
            }
        }
        // Declared but only read in candidate branches (or never read): no effect here.
        let _ = used;
        ParamEffect::CandidateOnly
    }

    /// The package folder the script plays from (`$gameDir`).
    pub fn game_dir(&self) -> Option<&str> {
        self.var("gameDir")
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn comments_in_the_param_block_are_prose() {
        let text = "param(\n    [string]$A = 'x',\n    # the title's switch, with a comma\n    [ValidateSet('On','Off')][string]$Trainer = 'On'\n)\nif ($Trainer -eq 'On') { 1 }\n";
        let p = ScriptProbe::parse(Path::new(r"C:\G\x.ps1"), text);
        assert_eq!(p.param("Trainer").and_then(|t| t.default.clone()).as_deref(), Some("On"));
        assert_eq!(p.param_effect("Trainer"), ParamEffect::Effective);
    }

    pub const MID: &str = include_str!("../../tests/fixtures/Launch-Impressed-3436-SM-Frozen-1F30-v0.ps1");
    pub const HIGH: &str = include_str!("../../tests/fixtures/Launch-TrustNo1-1080p-SM-Trainer-v0.ps1");
    /// The scripts with FurrVI's optional parameters (2026-11-28).
    pub const MID_V1: &str = include_str!("../../tests/fixtures/Launch-Impressed-3436-SM-Frozen-1F30.ps1");
    pub const HIGH_V1: &str = include_str!("../../tests/fixtures/Launch-TrustNo1-1080p-SM-Trainer.ps1");

    #[test]
    fn v1_params_default_to_the_old_values() {
        let m = ScriptProbe::parse(Path::new(r"C:\G\cool_fox-release\strong3\x.ps1"), MID_V1);
        for (name, default) in [
            ("TextureRoomPercent", "88"),
            ("Ccd", "far"),
            ("LaneCore", "1"),
            ("WindowsBarMB", "1024"),
            ("WindowsBarPct", "95"),
            ("CardStepsMB", "16"),
            ("SubmitFrames", "2"),
            ("Osd", "0"),
            ("FpsCounter", "On"),
            ("DisplayMode", "1920x1080"),
            ("FsrQuality", "2"),
            ("FsrSharpen", "0.45"),
            ("Console", "series-s"),
        ] {
            assert_eq!(m.param(name).and_then(|p| p.default.as_deref()), Some(default), "{name}");
            assert_eq!(m.param_effect(name), ParamEffect::Effective, "{name}");
        }
        let h = ScriptProbe::parse(Path::new(r"C:\G\victory-dev-v2\x.ps1"), HIGH_V1);
        for (name, default) in [("DisplayMode", "1920x1080"), ("Dlss", "quality"), ("TextureRoomPercent", "94"), ("FpsCounter", "On"), ("Console", "series-s"), ("FrameGen", "Off")] {
            assert_eq!(h.param(name).and_then(|p| p.default.as_deref()), Some(default), "{name}");
            assert_eq!(h.param_effect(name), ParamEffect::Effective, "{name}");
        }
        assert_eq!(h.host_args, crate::launcher::high::HOST_ARGS_PARAM3);
        // A HIGH script from before the Series X fix (already downloaded builds) still reads as the older form.
        let old = HIGH_V1.replace("& $hostExe play $title $consoleFlag --dlss", "& $hostExe play $title \"--$Console\" --dlss");
        let o = ScriptProbe::parse(Path::new(r"C:\G\victory-dev-v2\x.ps1"), &old);
        assert_eq!(o.host_args, crate::launcher::high::HOST_ARGS_PARAM2);
    }

    pub fn mid() -> ScriptProbe {
        ScriptProbe::parse(Path::new(r"C:\G\cool_fox-release\strong3\Launch-Impressed-3436-SM-Frozen-1F30.ps1"), MID)
    }
    pub fn high() -> ScriptProbe {
        ScriptProbe::parse(Path::new(r"C:\G\victory-dev-v2\Launch-TrustNo1-1080p-SM-Trainer.ps1"), HIGH)
    }

    #[test]
    fn trailing_comments_are_ignored() {
        assert_eq!(strip_comment("Join-Path $here 'ab-x'  # was 'ab-y'"), "Join-Path $here 'ab-x'");
        assert_eq!(strip_comment("'a#b' # c"), "'a#b'");
        assert_eq!(strip_comment("'0'   # F3 does nothing"), "'0'");
        let p = ScriptProbe::parse(Path::new(r"C:\G\s\x.ps1"), "$here = Split-Path -Parent $MyInvocation.MyCommand.Path\n$d = Join-Path $here 'ab-new'  # (was ab-old)\n$env:VICTORY_X = '0'   # note\n");
        assert_eq!(p.var("d"), Some(r"C:\G\s\ab-new"));
        assert_eq!(p.env_fixed.get("VICTORY_X").map(String::as_str), Some("0"));
    }

    #[test]
    fn mid_params() {
        let p = mid();
        let names: Vec<_> = p.params.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(
            names,
            ["SeedRun", "AmbientMode", "MandyFriendlyCandidate", "SkinVisualCandidate", "HideFurrVI", "BakeSources", "AmbientFloor"]
        );
        let am = p.param("AmbientMode").unwrap();
        assert_eq!(am.validate_set, ["Constant", "Estimate", "Off"]);
        assert_eq!(am.default.as_deref(), Some("Constant"));
        assert_eq!(p.param("AmbientFloor").unwrap().validate_range, Some((0.0, 1.0)));
        assert_eq!(p.param("HideFurrVI").unwrap().kind, ParamKind::Switch);
        assert_eq!(p.param("BakeSources").unwrap().validate_set, ["Off", "Count", "Upload"]);
    }

    #[test]
    fn mid_param_effects() {
        let p = mid();
        assert_eq!(p.param_effect("AmbientMode"), ParamEffect::Effective);
        assert_eq!(p.param_effect("AmbientFloor"), ParamEffect::Effective);
        assert_eq!(p.param_effect("BakeSources"), ParamEffect::CandidateOnly);
        assert_eq!(p.param_effect("HideFurrVI"), ParamEffect::CandidateOnly);
        assert_eq!(p.param_effect("Resolution"), ParamEffect::Absent);
    }

    #[test]
    fn mid_env_and_guards() {
        let p = mid();
        assert!(p.clears_victory_env);
        for (k, v) in [
            ("VICTORY_CARD_STEPS", "2"),
            ("VICTORY_CARD_STEPS_MB", "16"),
            ("VICTORY_CARD_STEPS_MOST", "32768"),
            ("VICTORY_WAIT_RESIDENT", "textures"),
            ("VICTORY_CCD", "far"),
            ("VICTORY_LANE_CORE", "1"),
            ("VICTORY_WINDOWS_BAR_MB", "1024"),
            ("VICTORY_WINDOWS_BAR_PCT", "95"),
            ("VICTORY_SUBMIT_FRAMES", "2"),
            ("VICTORY_SECTION_MB", "2"),
            ("VICTORY_HOLES_ONCE", "30"),
            ("VICTORY_TEXTURE_ROOM_PERCENT", "88"),
            ("FURRVI_OSD", "0"),
        ] {
            assert_eq!(p.env_fixed.get(k).map(String::as_str), Some(v), "{k}");
        }
        assert!(p.env_conditional.contains("VICTORY_AMBIENT"));
        assert!(p.env_conditional.contains("VICTORY_BAKE_SOURCES"));
        assert_eq!(p.process_guard, ["victory-fox-strong3-rt"]);
        assert!(p.expected_sha256.as_deref().unwrap().starts_with("1F30F1D5DB95"));
        assert!(p.game_command.as_deref().unwrap().contains("--console series-s --execute"));
        assert_eq!(p.run_prefix.as_deref(), Some("fox-strong3-impressed-3436-sm-"));
        assert_eq!(p.game_dir(), Some(r"C:\Users\dev\Downloads\GTA\xcl-dev\retail-runs\package-1.0.2.1"));
        assert!(p.var("freezeDir").unwrap().ends_with(r"strong3\ab-current-1F30F1D5DB95"));
        assert!(p.sources_sync_trainer);
    }

    #[test]
    fn high_probe() {
        let p = high();
        assert!(p.params.is_empty(), "the HIGH launcher takes no parameters");
        assert!(!p.clears_victory_env);
        assert_eq!(p.env_fixed.get("VICTORY_AMBIENT").map(String::as_str), Some("0.8"));
        assert_eq!(p.env_fixed.get("VICTORY_AMBIENT_SPECULAR").map(String::as_str), Some("1"));
        assert_eq!(p.env_fixed.get("VICTORY_AMBIENT_SHADE").map(String::as_str), Some("0"));
        assert_eq!(p.env_fixed.get("VICTORY_TEXTURE_NO_WAIT").map(String::as_str), Some("0"));
        assert_eq!(p.env_fixed.get("VICTORY_WAIT_RESIDENT").map(String::as_str), Some("textures"));
        assert_eq!(p.env_fixed.get("VICTORY_TEXTURE_ROOM_PERCENT").map(String::as_str), Some("94"));
        assert!(!p.env_fixed.contains_key("FURRVI_OSD"));
        assert_eq!(p.fixed_settings.get("VICTORY_MENU_CONSOLE").map(String::as_str), Some("series-s"));
        assert_eq!(p.fixed_settings.get("VICTORY_MENU_DLSS").map(String::as_str), Some("quality"));
        assert_eq!(p.fixed_settings.get("VICTORY_MENU_FRAMEGEN").map(String::as_str), Some("0"));
        assert_eq!(p.fixed_settings.get("VICTORY_DISPLAY_MODE").map(String::as_str), Some("1920x1080"));
        assert!(p.fixed_settings.get("VICTORY_SHVI_CORE").unwrap().ends_with(r"shvi\shvi_core.dll"));
        assert_eq!(p.host_args, ["play", "$title", "--series-s", "--dlss", "quality", "--no-framegen-ready"]);
        assert_eq!(p.process_guard, ["victory-fox-strong3-rt", "victory-trustno1-nvidia"]);
        assert_eq!(p.game_dir(), Some(r"C:\G\xcl-dev\retail-runs\package-1.0.2.1"));
        assert_eq!(p.var("hostExe"), Some(r"C:\G\victory-dev-v2\trustno1-victory-nvidia\target\release\victory-fox-strong3-rt.exe"));
        assert!(p.sources_sync_trainer);
    }

    #[test]
    fn live_scripts_still_parse_the_same_way() {
        // Guards against the real launchers drifting from the fixtures this app was built on.
        let root = Path::new(r"C:\Users\dev\Downloads\GTA");
        let mid_path = root.join(crate::paths::MID_LAUNCHER_REL);
        let high_path = root.join(crate::paths::HIGH_LAUNCHER_REL);
        if !mid_path.is_file() || !high_path.is_file() {
            eprintln!("live scripts not present; skipped");
            return;
        }
        let m = ScriptProbe::read(&mid_path).unwrap();
        assert!(m.param("AmbientMode").is_some() && m.param("AmbientFloor").is_some());
        assert_eq!(m.expected_sha256.as_deref().map(str::len), Some(64), "the live MID script pins a full SHA-256");
        assert!(m.var("frozen").unwrap().ends_with(crate::paths::GAME_EXE_NAME), "frozen path resolves (trailing comments ignored)");
        for name in ["AmbientMode", "AmbientFloor", "TextureRoomPercent", "Ccd", "LaneCore", "WindowsBarMB", "WindowsBarPct", "CardStepsMB", "SubmitFrames", "FpsCounter", "DisplayMode", "FsrQuality", "FsrSharpen", "Console"] {
            assert_eq!(m.param_effect(name), ParamEffect::Effective, "MID -{name}");
        }
        let h = ScriptProbe::read(&high_path).unwrap();
        assert!(h.var("hostExe").unwrap().ends_with("furrvi-high.exe"));
        assert_eq!(h.host_args, crate::launcher::high::HOST_ARGS_PARAM3);
        for name in ["DisplayMode", "Dlss", "TextureRoomPercent", "MouseLook", "MouseSensitivity", "FpsCounter", "Console", "FrameGen"] {
            assert_eq!(h.param_effect(name), ParamEffect::Effective, "HIGH -{name}");
        }
    }
}

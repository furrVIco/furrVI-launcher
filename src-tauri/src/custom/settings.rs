//! What a custom build lets the player change, found in its own source so it works for any fork:
//!
//! 1. **Its menu.** VIctory forks with an in-game settings menu (F1) keep it as a table of
//!    `Item { var, label, values, live }` rows: an environment variable and the values it accepts.
//! 2. **Presets.** Every `VICTORY_*` variable the source reads (`env::var("VICTORY_…")`, directly or
//!    through a `const`) is matched against flags FurrVI knows from MID and HIGH (ray tracing,
//!    texture memory, controls, lighting…), which get proper labels and choices.
//! 3. **Other flags.** The rest of what the build reads, minus debugging/dump switches and the
//!    paths FurrVI sets itself, as free values for players who know the fork.
//!
//! The chosen values are handed to the build at launch (see `Launch-Custom.ps1`, `-EnvFile`).

use once_cell::sync::Lazy;
use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SettingOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BuildSetting {
    /// The environment variable, e.g. `VICTORY_MENU_DLSS`.
    pub var: String,
    pub label: String,
    /// "choice" (pick one of `options`) or "text" (a free value).
    pub kind: String,
    /// "menu" (the build's own menu), "preset" (a flag FurrVI knows) or "detected".
    pub group: String,
    pub options: Vec<SettingOption>,
    /// The build reads it while running (its F1 menu changes it at once).
    pub live: bool,
    pub hint: Option<String>,
    /// The game executable reads this variable itself. Some menu rows (DLSS, frame generation,
    /// picture size…) are only read by the fork's own launch script, so setting them from FurrVI
    /// does nothing; the gear flags those instead of pretending they apply.
    pub read: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildSettings {
    /// The menu source file, when the build has one.
    pub source: Option<String>,
    /// How many `VICTORY_*` variables the source reads.
    pub flags_read: usize,
    pub settings: Vec<BuildSetting>,
    /// The player's choices (var → value); absent = the build's default.
    pub values: BTreeMap<String, String>,
}

fn opt(value: &str, label: &str) -> SettingOption {
    SettingOption { value: value.into(), label: label.into() }
}

fn toggle() -> Vec<SettingOption> {
    vec![opt("", "Off"), opt("1", "On")]
}

/// Flags FurrVI knows from the MID and HIGH recipes: shown when a build reads them.
fn catalog() -> Vec<(&'static str, &'static str, Vec<SettingOption>, &'static str)> {
    vec![
        ("VICTORY_BVH_BUILDER", "Ray tracing", toggle(), "The title's ray-traced indirect light. About half the frame rate."),
        ("VICTORY_RT_RESOLVE", "Ray tracing resolve", toggle(), "Shades ray-tracing hits; only useful with ray tracing on."),
        ("VICTORY_TEXTURE_ROOM_PERCENT", "Texture memory", vec![opt("60", "60%"), opt("70", "70%"), opt("80", "80%"), opt("88", "88%"), opt("94", "94%")], "Share of video memory for textures. 24 GB cards: 88-94, 12 GB: 70, 8 GB: 60."),
        ("VICTORY_WAIT_RESIDENT", "Wait for textures", vec![opt("", "Off"), opt("textures", "Textures")], "Waits for textures to load instead of drawing blurry ones."),
        ("VICTORY_TEXTURE_NO_WAIT", "Texture no wait", vec![opt("0", "Off"), opt("1", "On")], "Draws before textures arrive (faster, blurrier)."),
        ("VICTORY_MNK", "Mouse and keyboard", toggle(), "Shows the game a keyboard and mouse. Needed for the FurrVI menu's F4 on some forks."),
        ("VICTORY_CONTROLS", "Controls", vec![opt("", "Auto"), opt("keyboard", "Keyboard"), opt("gamepad", "Gamepad"), opt("dualsense", "DualSense")], ""),
        ("VICTORY_MOUSE_CAPTURE", "Mouse capture", toggle(), "Keeps the mouse in the window for mouse look."),
        ("VICTORY_MOUSE_WARP", "Mouse warp", toggle(), ""),
        ("VICTORY_MOUSE_SENSITIVITY", "Mouse sensitivity", vec![opt("0.5", "0.5"), opt("1", "1"), opt("1.5", "1.5"), opt("2", "2")], ""),
        ("VICTORY_MOUSE_SENS", "Mouse sensitivity", vec![opt("0.5", "0.5"), opt("1", "1"), opt("1.5", "1.5"), opt("2", "2")], ""),
        ("VICTORY_DUALSENSE", "DualSense controller", toggle(), "Reads a PlayStation controller directly."),
        ("VICTORY_FULLSCREEN", "Fullscreen (no border)", toggle(), ""),
        ("VICTORY_WINDOW_MAX", "Start maximized", toggle(), ""),
        ("VICTORY_AMBIENT", "Light estimate", vec![opt("", "Off"), opt("0.5", "0.5"), opt("0.8", "0.8"), opt("1", "1"), opt("constant:0.18", "Constant fill")], "Soft fill light for faces and shadows."),
        ("VICTORY_AMBIENT_SHADE", "Ambient shade", vec![opt("0", "0 (no smudge)"), opt("1", "1")], ""),
        ("VICTORY_AMBIENT_FLOOR", "Ambient floor", vec![opt("0.28", "0.28"), opt("0.42", "0.42")], "Minimum fill light."),
        ("VICTORY_AMBIENT_SPECULAR", "Reflection estimate", toggle(), ""),
        ("VICTORY_BAKE_SOURCES", "Bake light sources", toggle(), ""),
        ("VICTORY_FPS_LINE", "FPS at the top", vec![opt("0", "Off"), opt("1", "On")], ""),
        ("VICTORY_PANEL", "Stats panel (F3)", vec![opt("0", "Off"), opt("1", "On")], ""),
        ("VICTORY_SUBMIT_FRAMES", "Frames in flight", vec![opt("1", "1"), opt("2", "2")], "2 is smoother; 1 has less input lag."),
        ("VICTORY_CCD", "CCD placement", vec![opt("far", "Far"), opt("off", "Off")], "Two-CCD Ryzen CPUs only."),
        ("VICTORY_LANE_CORE", "Lane core", vec![opt("0", "Off"), opt("1", "On")], "Reserves a core for the submit lane (8+ cores)."),
        ("VICTORY_MENU_DLSS", "DLSS", vec![opt("quality", "Quality"), opt("balanced", "Balanced"), opt("performance", "Performance"), opt("off", "Off")], ""),
        ("VICTORY_MENU_FRAMEGEN", "Frame generation", vec![opt("0", "Off"), opt("2", "2X"), opt("3", "3X"), opt("4", "4X")], ""),
        ("VICTORY_MENU_CONSOLE", "Console profile", vec![opt("series-s", "Series S"), opt("series-x", "Series X")], ""),
        ("VICTORY_DISPLAY_MODE", "Display mode", vec![opt("1280x720", "720p"), opt("1920x1080", "1080p"), opt("2560x1440", "1440p")], ""),
        ("VICTORY_VEHICLE_AUTO_CENTER", "Vehicle auto-center", toggle(), ""),
    ]
}

/// Set by FurrVI's launch script or meaningless to players: never offered.
fn reserved(var: &str) -> bool {
    const EXACT: &[&str] = &[
        "VICTORY_GAME_DIR", "VICTORY_DATA_DIR", "VICTORY_LOAD_DLLS", "VICTORY_SHVI_CORE", "VICTORY_LOG", "VICTORY_CACHE_DIR", "VICTORY_HOME",
        "VICTORY_MENU_FILE", "VICTORY_MENU_PLAY", "VICTORY_MENU_ARGS", "VICTORY_WINDOW_MODE", "VICTORY_WINDOW_SIZE", "VICTORY_DISPLAY", "VICTORY_STREAMLINE_DIR", "VICTORY_FIDELITYFX_DIR", "VICTORY_CONFIG",
    ];
    // Debugging, dumps and tests: read by every fork, useless (or harmful) to play with.
    const NOISE: &[&str] = &[
        "DUMP", "TRACE", "_LOG", "LOGS", "CAPTURE_", "REPORT", "PEEK", "CHILD", "BREAKPOINT", "CRASH", "TRAP", "_TEST", "DEBUG", "STACKS",
        "_DIR", "_PATH", "_FILE", "REFERENCE", "CENSUS", "JOURNAL", "DIFF", "VERIFY", "ASSERT", "BENCH", "_OP", "_STOP", "PROBE_", "SNAP", "REPLAY", "RECORD",
    ];
    EXACT.contains(&var) || (NOISE.iter().any(|n| var.contains(n)) && !catalog().iter().any(|c| c.0 == var))
}

/// "VICTORY_TEXTURE_ROOM_PERCENT" → "Texture room percent".
fn label_of(var: &str) -> String {
    let s = var.trim_start_matches("VICTORY_").replace('_', " ").to_lowercase();
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

static STR_CONST: Lazy<Regex> = Lazy::new(|| Regex::new(r#"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?const\s+([A-Z0-9_]+)\s*:\s*&(?:'static\s+)?str\s*=\s*"([^"]*)"\s*;"#).unwrap());
static LIST_CONST: Lazy<Regex> = Lazy::new(|| Regex::new(r#"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?const\s+([A-Z0-9_]+)\s*:\s*&\[\(&(?:'static\s+)?str,\s*&(?:'static\s+)?str\)\]\s*=\s*(&\[[^;]*\])\s*;"#).unwrap());
static ITEM: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"Item\s*\{\s*var:\s*("[^"]*"|[A-Z0-9_]+)\s*,\s*label:\s*"([^"]*)"\s*,\s*values:\s*(&\[[^\]]*\]|[A-Z0-9_]+)\s*,\s*live:\s*(true|false)\s*,?\s*\}"#).unwrap()
});
static PAIR: Lazy<Regex> = Lazy::new(|| Regex::new(r#"\(\s*"([^"]*)"\s*,\s*"([^"]*)"\s*\)"#).unwrap());
// A variable counts as read when its name is passed to a call: `env::var("VICTORY_X")`, but also
// the forks' helpers (`switch::on("VICTORY_X")`, `enabled(…)`, `of(…)`). Macros (`info!(…)`) don't match.
static ENV_LIT: Lazy<Regex> = Lazy::new(|| Regex::new(r#"[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*\(\s*"(VICTORY_[A-Z0-9_]+)"\s*[,)]"#).unwrap());
static DIRECT_ENV: Lazy<Regex> = Lazy::new(|| Regex::new(r#"env::var(?:_os)?\(\s*"(VICTORY_[A-Z0-9_]+)"\s*\)"#).unwrap());
static ENV_CONST: Lazy<Regex> = Lazy::new(|| Regex::new(r#"[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*\(\s*([A-Z][A-Z0-9_]*)\s*[,)]"#).unwrap());

fn pairs(list: &str) -> Vec<SettingOption> {
    PAIR.captures_iter(list).map(|c| opt(&c[1], &c[2])).collect()
}

/// The menu table in one source file's text.
pub fn parse(text: &str) -> Vec<BuildSetting> {
    let strs: HashMap<&str, &str> = STR_CONST.captures_iter(text).map(|c| (c.get(1).unwrap().as_str(), c.get(2).unwrap().as_str())).collect();
    let lists: HashMap<&str, &str> = LIST_CONST.captures_iter(text).map(|c| (c.get(1).unwrap().as_str(), c.get(2).unwrap().as_str())).collect();
    let mut out: Vec<BuildSetting> = Vec::new();
    for c in ITEM.captures_iter(text) {
        let var = match c[1].strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
            Some(v) => v.to_string(),
            None => match strs.get(&c[1]) {
                Some(v) => v.to_string(),
                None => continue,
            },
        };
        let options = if c[3].starts_with('&') { pairs(&c[3]) } else { lists.get(&c[3]).map(|l| pairs(l)).unwrap_or_default() };
        // A row with one choice is an action (key bindings, a GPU list filled at run time), not a setting.
        if options.len() < 2 || !var.starts_with("VICTORY_") || out.iter().any(|s| s.var == var) {
            continue;
        }
        out.push(BuildSetting { var, label: c[2].to_string(), kind: "choice".into(), group: "menu".into(), options, live: &c[4] == "true", hint: None, read: true });
    }
    out
}

/// `VICTORY_*` variables one source file reads, directly or through its own `const`s.
pub fn env_reads(text: &str) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = ENV_LIT.captures_iter(text).map(|c| c[1].to_string()).collect();
    let strs: HashMap<&str, &str> = STR_CONST.captures_iter(text).map(|c| (c.get(1).unwrap().as_str(), c.get(2).unwrap().as_str())).collect();
    for c in ENV_CONST.captures_iter(text) {
        if let Some(v) = strs.get(&c[1]).filter(|v| v.starts_with("VICTORY_")) {
            out.insert(v.to_string());
        }
    }
    out
}

/// Rust sources in a clone, outside build output.
fn sources(repo: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(repo.to_path_buf(), 0u32)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if depth < 8 && !matches!(name.as_str(), "target" | ".git" | "node_modules" | "tests" | "benches" | "examples") {
                    stack.push((p, depth + 1));
                }
            } else if name.ends_with(".rs") {
                out.push(p);
                if out.len() >= 8000 {
                    return out;
                }
            }
        }
    }
    out
}

/// Everything a clone lets the player change: its menu, known presets, then other flags it reads.
pub fn detect(repo: &Path) -> (Option<PathBuf>, usize, Vec<BuildSetting>) {
    let mut menu: Option<(PathBuf, Vec<BuildSetting>)> = None;
    let mut reads = BTreeSet::new();
    for p in sources(repo) {
        let Ok(t) = std::fs::read_to_string(&p) else { continue };
        if menu.is_none() && t.contains("Item {") && t.contains("values:") {
            let s = parse(&t);
            if !s.is_empty() {
                menu = Some((p.clone(), s));
                // The menu reads its own rows (through its constants) to show and save them; that is
                // not the game using them. A direct `env::var("VICTORY_X")` in it still is.
                reads.extend(DIRECT_ENV.captures_iter(&t).map(|c| c[1].to_string()));
                continue;
            }
        }
        // `play.rs` is the forks' `play` command, which turns its menu choices (DLSS, frame
        // generation, picture size…) into switches. FurrVI starts builds with `run`, so what only
        // `play` reads never reaches the game from here.
        let play_command = p.file_name().is_some_and(|n| n == "play.rs");
        if t.contains("VICTORY_") && !play_command {
            reads.extend(env_reads(&t));
        }
    }
    let (source, mut out) = menu.map(|(p, s)| (Some(p), s)).unwrap_or((None, vec![]));
    // Menu rows only count as applied when the executable itself reads the variable.
    for s in out.iter_mut() {
        s.read = reads.contains(&s.var);
    }
    for (var, label, options, hint) in catalog() {
        if reads.contains(var) && !out.iter().any(|s| s.var == var) {
            out.push(BuildSetting { var: var.into(), label: label.into(), kind: "choice".into(), group: "preset".into(), options, live: false, hint: (!hint.is_empty()).then(|| hint.to_string()), read: true });
        }
    }
    for var in &reads {
        if !reserved(var) && !out.iter().any(|s| &s.var == var) {
            out.push(BuildSetting { var: var.clone(), label: label_of(var), kind: "text".into(), group: "detected".into(), options: vec![], live: false, hint: None, read: true });
        }
    }
    out.retain(|s| !reserved(&s.var) || s.group == "menu");
    (source, reads.len(), out)
}

/// Keeps only variables the build reads, with a value it offers (or a sane free value).
pub fn sanitize(values: &BTreeMap<String, String>, settings: &[BuildSetting]) -> BTreeMap<String, String> {
    values
        .iter()
        .filter(|(k, v)| {
            settings.iter().any(|s| {
                &s.var == *k
                    && if s.kind == "text" {
                        v.len() <= 200 && !v.chars().any(|c| c.is_control())
                    } else {
                        s.options.iter().any(|o| &o.value == *v)
                    }
            })
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// `VAR=value` lines for the launch script (an empty value unsets the variable).
pub fn env_file_text(values: &BTreeMap<String, String>) -> String {
    values
        .iter()
        .filter(|(k, _)| k.starts_with("VICTORY_") && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .map(|(k, v)| format!("{k}={}\r\n", v.replace(['\r', '\n'], "")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
const MFG: &str = "VICTORY_MFG_UNLOCKER";
const BINDS: &str = "VICTORY_MENU_KEY_BINDINGS";
const UNSET_ON: &[(&str, &str)] = &[("", "OFF"), ("1", "ON")];
const ITEMS: &[Item] = &[
    Item { var: "VICTORY_MENU_DLSS", label: "DLSS", values: &[("quality", "QUALITY"), ("off", "OFF")], live: false },
    Item { var: MFG, label: "MFG UNLOCKER (MOD, RTX 20/30)", values: UNSET_ON, live: false },
    Item { var: BINDS, label: "KEY BINDINGS", values: &[("", "ENTER OPENS")], live: false },
    Item { var: "VICTORY_PANEL", label: "STATS PANEL (F3)", values: &[("0", "OFF"), ("1", "ON")], live: true },
];
"#;

    #[test]
    fn reads_menu_rows_and_resolves_constants() {
        let s = parse(SAMPLE);
        assert_eq!(s.iter().map(|x| x.var.as_str()).collect::<Vec<_>>(), ["VICTORY_MENU_DLSS", "VICTORY_MFG_UNLOCKER", "VICTORY_PANEL"]);
        assert!(s[2].live && s.iter().all(|x| x.group == "menu"));
    }

    #[test]
    fn any_fork_gets_presets_and_other_flags() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join(r"crates\x\src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("lib.rs"),
            r#"const SENS: &str = "VICTORY_MOUSE_SENS";
fn f() {
    let a = std::env::var_os("VICTORY_BVH_BUILDER");
    let b = std::env::var(SENS);
    let c = std::env::var("VICTORY_FOG_SCALE");
    let d = std::env::var("VICTORY_XMA_DUMP");
    let e = std::env::var("VICTORY_GAME_DIR");
}"#,
        )
        .unwrap();
        // Build output is not source.
        std::fs::create_dir_all(t.path().join(r"target\x")).unwrap();
        std::fs::write(t.path().join(r"target\x\gen.rs"), r#"std::env::var("VICTORY_FROM_TARGET")"#).unwrap();
        let (menu, read, s) = detect(t.path());
        assert!(menu.is_none());
        assert_eq!(read, 5);
        let by = |v: &str| s.iter().find(|x| x.var == v).map(|x| (x.group.as_str(), x.kind.as_str()));
        assert_eq!(by("VICTORY_BVH_BUILDER"), Some(("preset", "choice")));
        assert_eq!(by("VICTORY_MOUSE_SENS"), Some(("preset", "choice")), "read through a const");
        assert_eq!(by("VICTORY_FOG_SCALE"), Some(("detected", "text")));
        assert_eq!(by("VICTORY_XMA_DUMP"), None, "debug switches are left out");
        assert_eq!(by("VICTORY_GAME_DIR"), None, "FurrVI sets the paths itself");
        assert_eq!(by("VICTORY_FROM_TARGET"), None);
        assert_eq!(s.iter().find(|x| x.var == "VICTORY_FOG_SCALE").unwrap().label, "Fog scale");

        let mut v = BTreeMap::new();
        v.insert("VICTORY_BVH_BUILDER".to_string(), "1".to_string());
        v.insert("VICTORY_FOG_SCALE".to_string(), "1.5".to_string());
        v.insert("VICTORY_BVH_BUILDER_X".to_string(), "1".to_string());
        v.insert("VICTORY_MOUSE_SENS".to_string(), "99".to_string());
        let clean = sanitize(&v, &s);
        assert_eq!(env_file_text(&clean), "VICTORY_BVH_BUILDER=1\r\nVICTORY_FOG_SCALE=1.5\r\n");
    }

    /// The clones on this PC: `cargo test --lib live_custom_settings -- --nocapture`.
    #[test]
    fn live_custom_settings() {
        for (repo, menu_expected) in [(r"C:\Users\dev\Downloads\GTA\FurrVI-builds\custom\VIctory-NVIDIA", true), (r"C:\Users\dev\Downloads\GTA\custom-builds\VIctory", false)] {
            let repo = Path::new(repo);
            if !repo.is_dir() {
                continue;
            }
            let (src, read, s) = detect(repo);
            let count = |g: &str| s.iter().filter(|x| x.group == g).count();
            eprintln!("{}: reads {read} flags; menu {} (from {src:?}), presets {}, other {}", repo.display(), count("menu"), count("preset"), count("detected"));
            eprintln!("  presets: {:?}", s.iter().filter(|x| x.group == "preset").map(|x| &x.label).collect::<Vec<_>>());
            eprintln!("  menu rows the exe does not read: {:?}", s.iter().filter(|x| !x.read).map(|x| &x.var).collect::<Vec<_>>());
            assert_eq!(src.is_some(), menu_expected);
            if menu_expected {
                let read = |v: &str| s.iter().find(|x| x.var == v).map(|x| x.read);
                assert_eq!(read("VICTORY_MENU_DLSS"), Some(false), "only the fork's launch script reads it");
                assert_eq!(read("VICTORY_BVH_BUILDER"), Some(true));
            }
            assert!(!s.is_empty(), "every VIctory fork reads some flags");
        }
    }
}

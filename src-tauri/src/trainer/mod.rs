//! FurrVI trainer: status of the canonical dist files and the staged package copies, the menu
//! keybind (package `viper.toml`, `[keys] menu`), and staging through the existing
//! `FurrVI\Sync-Trainer.ps1`.
//!
//! Disabling is not offered: both tier launchers stage the trainer on every launch (MID calls
//! Sync-FurrVITrainer, HIGH also refuses to start without the FurrVI markers in the `.viper`).
//! Restoring a `.viper` backup would be undone by the next launch, so a toggle would be fake.

use crate::launcher::facts;
use crate::launcher::high::VIPER_MARKERS;
use crate::paths::InstallLayout;
use std::path::PathBuf;
use once_cell::sync::Lazy;
use regex::Regex;
use serde::Serialize;
use std::path::Path;
use std::process::{Command, Stdio};

pub const DEFAULT_MENU_KEY: &str = "F4";
pub const KEY_BACKUP: &str = "viper.toml.furrvi-backup";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileState {
    pub path: String,
    pub present: bool,
    pub size: Option<u64>,
    pub sha256: Option<String>,
    pub modified: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyBinding {
    pub action: String,
    pub key: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrainerStatus {
    pub dist_asi: FileState,
    pub dist_dll: FileState,
    pub package_asi: FileState,
    pub package_dll: FileState,
    pub asi_in_sync: bool,
    pub dll_in_sync: bool,
    pub viper: FileState,
    pub viper_markers: Vec<(String, bool)>,
    pub viper_backups: Vec<String>,
    pub menu_key: String,
    pub menu_key_source: String,
    pub bindings: Vec<KeyBinding>,
    pub sync_script: FileState,
    pub viper_exe_present: bool,
    pub toggle_available: bool,
    pub toggle_reason: String,
    /// "staged" | "out-of-sync" | "missing"
    pub state: String,
}

fn file_state(p: &Path, hash: bool) -> FileState {
    let meta = std::fs::metadata(p).ok();
    FileState {
        path: p.display().to_string(),
        present: meta.as_ref().map(|m| m.is_file()).unwrap_or(false),
        size: meta.as_ref().map(|m| m.len()),
        sha256: if hash && p.is_file() { facts::sha256_file(p).ok() } else { None },
        modified: meta
            .and_then(|m| m.modified().ok())
            .map(|t| chrono::DateTime::<chrono::Local>::from(t).to_rfc3339()),
    }
}

static SECTION: Lazy<Regex> = Lazy::new(|| Regex::new(r"^\s*\[([^\]]+)\]\s*$").unwrap());
static KV: Lazy<Regex> = Lazy::new(|| Regex::new(r##"^\s*([A-Za-z0-9_]+)\s*=\s*"?([^"#]*?)"?\s*(#.*)?$"##).unwrap());
static KEY_OK: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:(?:Ctrl|Shift|Alt)\+){0,3}F(?:[1-9]|1[0-2])$").unwrap());

pub fn read_bindings(toml: &str) -> Vec<KeyBinding> {
    let mut section = String::new();
    let mut out = Vec::new();
    for line in toml.lines() {
        if let Some(c) = SECTION.captures(line) {
            section = c[1].trim().to_string();
            continue;
        }
        if section == "keys" {
            if let Some(c) = KV.captures(line) {
                out.push(KeyBinding { action: c[1].to_string(), key: c[2].trim().to_string() });
            }
        }
    }
    out
}

/// Normalises "ctrl+f4" → "Ctrl+F4"; only F1–F12 with optional Ctrl/Shift/Alt are accepted
/// (the forms Viper documents for `[keys]`).
pub fn normalize_key(key: &str) -> Result<String, String> {
    let parts: Vec<String> = key
        .split('+')
        .map(|p| {
            let p = p.trim();
            match p.to_lowercase().as_str() {
                "ctrl" | "control" => "Ctrl".to_string(),
                "shift" => "Shift".to_string(),
                "alt" => "Alt".to_string(),
                other => other.to_uppercase(),
            }
        })
        .collect();
    let k = parts.join("+");
    if KEY_OK.is_match(&k) {
        Ok(k)
    } else {
        Err(format!("\"{key}\" is not a supported key. Use F1–F12, optionally with Ctrl+, Shift+ or Alt+."))
    }
}

/// Returns the new file text with `[keys] menu = "<key>"`, changing nothing else.
pub fn set_menu_key_text(toml: &str, key: &str) -> String {
    let nl = if toml.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = toml.lines().map(str::to_string).collect();
    let mut section = String::new();
    let mut keys_header: Option<usize> = None;
    for (i, line) in lines.iter_mut().enumerate() {
        if let Some(c) = SECTION.captures(line) {
            section = c[1].trim().to_string();
            if section == "keys" {
                keys_header = Some(i);
            }
            continue;
        }
        if section == "keys" {
            if let Some(c) = KV.captures(line) {
                if &c[1] == "menu" {
                    *line = format!("menu = \"{key}\"");
                    return lines.join(nl) + if toml.ends_with('\n') { nl } else { "" };
                }
            }
        }
    }
    match keys_header {
        Some(h) => lines.insert(h + 1, format!("menu = \"{key}\"")),
        None => {
            if lines.last().map(|l| !l.trim().is_empty()).unwrap_or(false) {
                lines.push(String::new());
            }
            lines.push("[keys]".into());
            lines.push(format!("menu = \"{key}\""));
        }
    }
    lines.join(nl) + nl
}

/// A Twitch channel name from what the player typed: a name, `@name` or a twitch.tv link.
pub fn normalize_twitch(input: &str) -> Result<String, String> {
    let s = input.trim();
    let s = s.rsplit("twitch.tv/").next().unwrap_or(s).trim_matches('/').trim_start_matches('@');
    let s = s.split(['/', '?']).next().unwrap_or("").to_ascii_lowercase();
    if s.is_empty() {
        return Ok(String::new());
    }
    if (3..=25).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        Ok(s)
    } else {
        Err(format!("\"{s}\" isn't a Twitch channel name (3 to 25 letters, numbers or _)."))
    }
}

/// A `[mod]` setting's value as written (quotes taken off), `None` when it isn't set.
pub fn mod_setting(toml: &str, key: &str) -> Option<String> {
    let mut section = String::new();
    for line in toml.lines() {
        if let Some(c) = SECTION.captures(line) {
            section = c[1].trim().to_string();
            continue;
        }
        if section == "mod" {
            if let Some(c) = KV.captures(line) {
                if &c[1] == key {
                    let v = c[2].trim().to_string();
                    return (!v.is_empty()).then_some(v);
                }
            }
        }
    }
    None
}

/// The file text with `[mod] <key> = <value>` (`value` as TOML text, e.g. `"name"` or `8`), or the line
/// taken out when `value` is `None`; nothing else changes.
pub fn set_mod_setting_text(toml: &str, key: &str, value: Option<&str>) -> String {
    let nl = if toml.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = toml.lines().map(str::to_string).collect();
    let mut section = String::new();
    let mut mod_header: Option<usize> = None;
    let mut found: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        if let Some(c) = SECTION.captures(line) {
            section = c[1].trim().to_string();
            if section == "mod" {
                mod_header = Some(i);
            }
            continue;
        }
        if section == "mod" && KV.captures(line).is_some_and(|c| &c[1] == key) {
            found = Some(i);
        }
    }
    match (found, value) {
        (Some(i), None) => {
            lines.remove(i);
        }
        (Some(i), Some(v)) => lines[i] = format!("{key} = {v}"),
        (None, None) => {}
        (None, Some(v)) => match mod_header {
            Some(h) => lines.insert(h + 1, format!("{key} = {v}")),
            None => {
                if lines.last().map(|l| !l.trim().is_empty()).unwrap_or(false) {
                    lines.push(String::new());
                }
                lines.push("[mod]".into());
                lines.push(format!("{key} = {v}"));
            }
        },
    }
    lines.join(nl) + nl
}

/// `[mod] twitch_channel`, the chat the chaos mod reads for votes (`None` when it isn't set).
pub fn twitch_channel(toml: &str) -> Option<String> {
    mod_setting(toml, "twitch_channel")
}

/// The file text with `[mod] twitch_channel` set (or taken out when `channel` is empty).
pub fn set_twitch_channel_text(toml: &str, channel: &str) -> String {
    let quoted = format!("\"{channel}\"");
    set_mod_setting_text(toml, "twitch_channel", (!channel.is_empty()).then_some(quoted.as_str()))
}

/// The longest stream delay the trainer waits for (it caps it the same way).
pub const MAX_VOTE_DELAY_SECS: u32 = 30;

/// Writes the package's viper.toml through `edit` (kept as found: BOM, line ends; the first change of
/// the file keeps a copy of it, as the menu key does). The mod reads it when the game starts.
fn edit_viper(layout: &InstallLayout, edit: impl FnOnce(&str) -> String) -> Result<(), String> {
    let path = layout.package_viper_toml();
    if !path.is_file() {
        return Err(format!("{} wasn't found; launch the game once so the trainer is staged.", path.display()));
    }
    let raw = std::fs::read(&path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let bom = raw.starts_with(&[0xEF, 0xBB, 0xBF]);
    let text = String::from_utf8_lossy(&raw).trim_start_matches('\u{feff}').to_string();
    let backup_path = layout.package_dir.join(KEY_BACKUP);
    if !backup_path.exists() {
        std::fs::copy(&path, &backup_path).map_err(|e| format!("Cannot back up {}: {e}", path.display()))?;
    }
    let new = edit(&text);
    let mut bytes = Vec::new();
    if bom {
        bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    }
    bytes.extend_from_slice(new.as_bytes());
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, &bytes).map_err(|e| format!("Cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("Cannot replace {}: {e}", path.display()))
}

/// Writes `[mod] vote_delay_secs` (0 takes the line out): how far the stream runs behind the game, so
/// the chaos mod keeps each chat vote open that much longer.
pub fn set_vote_delay(layout: &InstallLayout, secs: u32) -> Result<u32, String> {
    let secs = secs.min(MAX_VOTE_DELAY_SECS);
    let value = secs.to_string();
    edit_viper(layout, |t| set_mod_setting_text(t, "vote_delay_secs", (secs > 0).then_some(value.as_str())))?;
    Ok(secs)
}

/// Writes `[mod] twitch_channel` in the package's viper.toml (kept as found: BOM, line ends; the first
/// change of the file keeps a copy of it, as the menu key does). The mod reads it when the game starts.
pub fn set_twitch_channel(layout: &InstallLayout, input: &str) -> Result<Option<String>, String> {
    let channel = normalize_twitch(input)?;
    edit_viper(layout, |t| set_twitch_channel_text(t, &channel))?;
    Ok((!channel.is_empty()).then_some(channel))
}

pub fn status(layout: &InstallLayout) -> TrainerStatus {
    let dist_asi = file_state(&layout.dist_asi(), true);
    let dist_dll = file_state(&layout.dist_dll(), true);
    let package_asi = file_state(&layout.package_asi(), true);
    let package_dll = file_state(&layout.package_dll(), true);
    let asi_in_sync = dist_asi.sha256.is_some() && dist_asi.sha256 == package_asi.sha256;
    let dll_in_sync = dist_dll.sha256.is_some() && dist_dll.sha256 == package_dll.sha256;
    let viper_path = layout.package_viper();
    let viper = file_state(&viper_path, false);
    let found = if viper.present { facts::file_contains(&viper_path, &VIPER_MARKERS).unwrap_or_default() } else { vec![] };
    let viper_markers: Vec<(String, bool)> =
        VIPER_MARKERS.iter().enumerate().map(|(i, m)| (m.to_string(), found.get(i).copied().unwrap_or(false))).collect();
    let mut viper_backups: Vec<String> = std::fs::read_dir(&layout.package_dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| n.starts_with("game_scarlett_master.viper.bak"))
                .collect()
        })
        .unwrap_or_default();
    viper_backups.sort();

    let toml = std::fs::read_to_string(layout.package_viper_toml()).ok();
    let bindings = toml.as_deref().map(read_bindings).unwrap_or_default();
    let (menu_key, menu_key_source) = match bindings.iter().find(|b| b.action == "menu") {
        Some(b) => (b.key.clone(), "viper.toml [keys] menu".to_string()),
        None if toml.is_some() => (DEFAULT_MENU_KEY.to_string(), "trainer default (no [keys] menu line)".to_string()),
        None => (DEFAULT_MENU_KEY.to_string(), "trainer default (no viper.toml)".to_string()),
    };
    let all_markers = viper_markers.iter().all(|(_, f)| *f);
    let state = if !dist_asi.present || !dist_dll.present {
        "missing"
    } else if asi_in_sync && dll_in_sync && all_markers {
        "staged"
    } else {
        "out-of-sync"
    };
    TrainerStatus {
        dist_asi,
        dist_dll,
        package_asi,
        package_dll,
        asi_in_sync,
        dll_in_sync,
        viper,
        viper_markers,
        viper_backups,
        menu_key,
        menu_key_source,
        bindings,
        sync_script: file_state(&layout.sync_trainer_script(), false),
        viper_exe_present: layout.viper_exe().is_file(),
        toggle_available: false,
        toggle_reason: "Both tier launchers stage the trainer on every launch: MID runs Sync-FurrVITrainer, and HIGH refuses to start unless the patched .viper contains FurrVI. Restoring a .viper backup would be undone by the next launch, so FurrVI does not offer an off switch. The menu stays closed until you press its key.".into(),
        state: state.into(),
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyChange {
    pub key: String,
    pub file: String,
    pub backup: Option<String>,
    pub conflicts: Vec<String>,
}

pub fn conflicts(bindings: &[KeyBinding], key: &str) -> Vec<String> {
    let mut out: Vec<String> = bindings
        .iter()
        .filter(|b| b.action != "menu" && b.key.eq_ignore_ascii_case(key))
        .map(|b| format!("{} is also bound to {}", key, b.action))
        .collect();
    if key.eq_ignore_ascii_case("F9") {
        out.push("F9 also shows or hides the MID performance OSD".into());
    }
    out
}

/// Writes `[keys] menu` in the package's viper.toml. The first change keeps a copy of the
/// original file next to it; the change is undone by setting the key back.
pub fn set_menu_key(layout: &InstallLayout, key: &str) -> Result<KeyChange, String> {
    let key = normalize_key(key)?;
    let path = layout.package_viper_toml();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let backup_path = layout.package_dir.join(KEY_BACKUP);
    let mut backup = None;
    if path.is_file() && !backup_path.exists() {
        std::fs::copy(&path, &backup_path).map_err(|e| format!("Cannot back up {}: {e}", path.display()))?;
        backup = Some(backup_path.display().to_string());
    }
    let new = set_menu_key_text(&text, &key);
    // viper.toml starts with a UTF-8 BOM in the package; keep the file's encoding as found.
    let bom = std::fs::read(&path).map(|b| b.starts_with(&[0xEF, 0xBB, 0xBF])).unwrap_or(false);
    let body = new.trim_start_matches('\u{feff}');
    let mut bytes = Vec::new();
    if bom {
        bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    }
    bytes.extend_from_slice(body.as_bytes());
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, &bytes).map_err(|e| format!("Cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("Cannot replace {}: {e}", path.display()))?;
    let bindings = read_bindings(body);
    Ok(KeyChange { conflicts: conflicts(&bindings, &key), key, file: path.display().to_string(), backup })
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub ok: bool,
    pub exit_code: Option<i32>,
    pub output: String,
    pub command: String,
}

/// Arguments for `Sync-Trainer.ps1 -GameDir <package>` (stages dist and runs the Viper patch).
pub fn sync_args(layout: &InstallLayout) -> Vec<String> {
    let mut a = crate::launcher::base_args(&layout.sync_trainer_script());
    a.push("-GameDir".into());
    a.push(layout.package_dir.display().to_string());
    a
}

/// Stages the trainer: the developer's `Sync-Trainer.ps1` when this PC has it, else the copy the launcher
/// carries plus the Viper patch of an installed MID / HIGH build (`viper`: its viper.exe and build folder).
/// Only called on an explicit, confirmed user action.
pub fn sync(layout: &InstallLayout, viper: Option<(PathBuf, PathBuf)>) -> Result<SyncResult, String> {
    if !crate::processes::list_game_processes().is_empty() {
        return Err("Close the game before staging the trainer (its files are in use).".into());
    }
    let script = layout.sync_trainer_script();
    if !script.is_file() {
        return sync_bundled(layout, viper);
    }
    let program = crate::launcher::powershell_exe();
    let args = sync_args(layout);
    let mut cmd = Command::new(&program);
    cmd.args(&args).current_dir(&layout.furrvi_dir).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| format!("Could not start PowerShell: {e}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(SyncResult {
        ok: out.status.success(),
        exit_code: out.status.code(),
        output: crate::monitoring::strip_ansi(&text),
        command: crate::launcher::display_command(&program, &args),
    })
}

/// A player's install: copies the menu in from the launcher and patches the game with a build's viper.exe.
fn sync_bundled(layout: &InstallLayout, viper: Option<(PathBuf, PathBuf)>) -> Result<SyncResult, String> {
    if crate::tierbuild::bundled().is_none() {
        return Err("This launcher build carries no FurrVI files. Reinstall the launcher.".into());
    }
    let game = &layout.package_dir;
    if !layout.package_exe().is_file() {
        return Err(format!("No game_scarlett_master.exe in {}", game.display()));
    }
    let mut lines = vec![format!("Copying the FurrVI menu into {}", game.display())];
    let notes = crate::tierbuild::stage_furrvi(game, true);
    lines.extend(notes.iter().cloned());
    let Some((exe, _build)) = viper else {
        lines.push("No MID / HIGH build is installed yet, so the game was not patched. Install one, or just press Play: it patches on launch.".into());
        return Ok(SyncResult { ok: notes.is_empty(), exit_code: None, output: lines.join("\n"), command: "copy the launcher's FurrVI files".into() });
    };
    let mut cmd = Command::new(&exe);
    cmd.arg("patch").arg(layout.package_exe()).arg("--dir").arg(game).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| format!("Could not start {}: {e}", exe.display()))?;
    lines.push(crate::monitoring::strip_ansi(&format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))));
    Ok(SyncResult {
        ok: notes.is_empty() && out.status.success(),
        exit_code: out.status.code(),
        output: lines.join("\n"),
        command: format!("{} patch {} --dir {}", exe.display(), layout.package_exe().display(), game.display()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The menu the launcher ships must link into the game: VIper refuses a mod DLL with an entry point ("mod: has an
    /// entry point"), which a RUSTFLAGS build makes (it replaces the crate's /NOENTRY link flags). 1.0.21 to 1.0.25
    /// shipped one by mistake.
    #[test]
    fn shipped_menu_has_no_entry_point() {
        let dll = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\..\dist\mods\viper_trainer.dll");
        let Ok(d) = std::fs::read(&dll) else { return };
        let pe = u32::from_le_bytes(d[0x3c..0x40].try_into().unwrap()) as usize;
        let entry = u32::from_le_bytes(d[pe + 40..pe + 44].try_into().unwrap());
        assert_eq!(entry, 0, "{} has an entry point: rebuild it with -C link-arg=/NOENTRY /NODEFAULTLIB /DYNAMICBASE", dll.display());
    }

    /// A player's install has no FurrVI\dist: the trainer status reads the launcher's own copy, and
    /// "Stage trainer now" copies that into the game (no Sync-Trainer.ps1 needed).
    #[test]
    fn players_use_the_launchers_copy() {
        let res = tempfile::tempdir().unwrap();
        let bundle = res.path().join("furrvi");
        for rel in [r"mods\viper_trainer.dll", r"shvi\shvi_core.dll", r"shvi\plugins\trainer.asi", r"shvi\plugins\furrvi_cam.asi"] {
            std::fs::create_dir_all(bundle.join(rel).parent().unwrap()).unwrap();
            std::fs::write(bundle.join(rel), format!("FurrVI {rel}")).unwrap();
        }
        crate::tierbuild::set_resource_dir(res.path().to_path_buf());
        let root = tempfile::tempdir().unwrap();
        let layout = InstallLayout { gta_root: root.path().into(), furrvi_dir: root.path().join("FurrVI"), package_dir: root.path().join("game") };
        std::fs::create_dir_all(&layout.package_dir).unwrap();
        std::fs::write(layout.package_exe(), "exe").unwrap();
        assert_eq!(layout.dist_dll(), bundle.join(r"mods\viper_trainer.dll"));
        let before = status(&layout);
        assert!(before.dist_asi.present && before.dist_dll.present);
        assert_ne!(before.state, "missing");
        // an older launcher's empty overlay.off is taken out again
        std::fs::create_dir_all(layout.package_dir.join("shvi")).unwrap();
        std::fs::write(layout.package_dir.join(r"shvi\overlay.off"), b"").unwrap();
        let r = sync(&layout, None).unwrap();
        assert!(r.ok, "{}", r.output);
        assert!(r.output.contains("not patched"), "{}", r.output);
        let after = status(&layout);
        assert!(after.dll_in_sync && after.asi_in_sync);
        assert!(layout.package_dir.join(r"shvi\shvi_core.dll").is_file());
        // F4 opens FurrVI's menu only: ScriptHook's own "VI TRAINER" menu is switched off, its overlay stays on
        assert!(layout.package_dir.join(r"shvi\trainer.menu.off").is_file());
        assert!(!layout.package_dir.join(r"shvi\overlay.off").exists());
    }

    const PKG_TOML: &str = "\u{feff}[viper]\r\nupdate = false\r\n\r\n[keys]\r\nmenu = \"F4\"\r\nspawn_vehicle = \"F5\"\r\ninvincible = \"F9\"\r\n\r\n[mod]\r\nammo = 250\r\n";

    #[test]
    fn reads_bindings() {
        let b = read_bindings(PKG_TOML);
        assert_eq!(b[0], KeyBinding { action: "menu".into(), key: "F4".into() });
        assert_eq!(b.len(), 3);
    }

    #[test]
    fn key_validation() {
        assert_eq!(normalize_key("f4").unwrap(), "F4");
        assert_eq!(normalize_key("ctrl + f10").unwrap(), "Ctrl+F10");
        assert!(normalize_key("F13").is_err());
        assert!(normalize_key("A").is_err());
        assert!(normalize_key("F4\"\n[evil]").is_err());
    }

    #[test]
    fn rewrites_only_the_menu_line() {
        let out = set_menu_key_text(PKG_TOML, "F3");
        assert!(out.contains("menu = \"F3\"\r\n"));
        assert_eq!(out.replace("menu = \"F3\"", "menu = \"F4\""), PKG_TOML);
        let added = set_menu_key_text("[viper]\nupdate = false\n", "F2");
        assert!(added.ends_with("[keys]\nmenu = \"F2\"\n"));
        let inserted = set_menu_key_text("[keys]\nspawn = \"F5\"\n[mod]\n", "F2");
        assert_eq!(read_bindings(&inserted)[0].action, "menu");
        assert!(inserted.contains("[mod]"));
    }

    #[test]
    fn twitch_channel_is_read_written_and_taken_out() {
        let toml = "[keys]\r\nmenu = \"F4\"\r\n\r\n[mod]\r\nammo = 250\r\n# twitch_channel = \"yourchannel\"\r\n";
        assert_eq!(twitch_channel(toml), None);
        let set = set_twitch_channel_text(toml, "furrvi");
        assert_eq!(twitch_channel(&set).as_deref(), Some("furrvi"));
        assert!(set.contains("[mod]\r\ntwitch_channel = \"furrvi\"\r\nammo = 250"));
        let again = set_twitch_channel_text(&set, "other_one");
        assert_eq!(twitch_channel(&again).as_deref(), Some("other_one"));
        assert_eq!(again.lines().filter(|l| l.starts_with("twitch_channel = ")).count(), 1);
        let off = set_twitch_channel_text(&again, "");
        assert_eq!(twitch_channel(&off), None);
        assert!(off.contains("# twitch_channel = \"yourchannel\""), "the example comment stays");
        assert_eq!(normalize_twitch("https://www.twitch.tv/SomeOne/videos").unwrap(), "someone");
        assert_eq!(normalize_twitch("@abc_123").unwrap(), "abc_123");
        assert!(normalize_twitch("no spaces allowed").is_err());
        // the stream delay is a plain number, and 0 takes it out
        let d = set_mod_setting_text(&again, "vote_delay_secs", Some("8"));
        assert_eq!(mod_setting(&d, "vote_delay_secs").as_deref(), Some("8"));
        assert_eq!(mod_setting(&set_mod_setting_text(&d, "vote_delay_secs", None), "vote_delay_secs"), None);
        // a file without [mod] gets one
        assert!(set_twitch_channel_text("[keys]\nmenu = \"F4\"\n", "abc").ends_with("[mod]\ntwitch_channel = \"abc\"\n"));
    }

    #[test]
    fn set_key_backs_up_once_and_keeps_bom() {
        let t = tempfile::tempdir().unwrap();
        let layout = InstallLayout::with_overrides(t.path(), None, Some(t.path().to_path_buf()));
        std::fs::write(layout.package_viper_toml(), PKG_TOML).unwrap();
        let c = set_menu_key(&layout, "f9").unwrap();
        assert_eq!(c.key, "F9");
        assert!(c.backup.is_some());
        assert!(c.conflicts.iter().any(|x| x.contains("invincible")));
        let bytes = std::fs::read(layout.package_viper_toml()).unwrap();
        assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        assert_eq!(std::fs::read_to_string(t.path().join(KEY_BACKUP)).unwrap(), PKG_TOML);
        let c2 = set_menu_key(&layout, "F4").unwrap();
        assert!(c2.backup.is_none(), "the original backup is never overwritten");
        assert_eq!(std::fs::read_to_string(layout.package_viper_toml()).unwrap(), PKG_TOML, "reversible");
    }

    #[test]
    fn sync_uses_existing_script_with_package() {
        let layout = InstallLayout::from_root(r"C:\G");
        let a = sync_args(&layout);
        assert_eq!(a[4], "-File");
        assert_eq!(a[5], r"C:\G\FurrVI\Sync-Trainer.ps1");
        assert_eq!(&a[6..], ["-GameDir", r"C:\G\xcl-dev\retail-runs\package-1.0.2.1"]);
    }

    #[test]
    fn live_status_reads_without_writing() {
        let root = Path::new(r"C:\Users\dev\Downloads\GTA");
        if !root.join("FurrVI").is_dir() {
            return;
        }
        let layout = InstallLayout::from_root(root);
        let before = std::fs::metadata(layout.dist_asi()).and_then(|m| m.modified()).ok();
        let s = status(&layout);
        assert!(s.dist_asi.present && s.dist_dll.present);
        assert!(!s.toggle_available);
        assert_eq!(std::fs::metadata(layout.dist_asi()).and_then(|m| m.modified()).ok(), before);
        eprintln!("trainer state {} key {} ({})", s.state, s.menu_key, s.menu_key_source);
    }
}

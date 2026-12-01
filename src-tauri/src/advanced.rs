//! Advanced MID / HIGH settings (2026-11-29): the game's own graphics options (its `settings.xml`) and
//! the host's switches (`VICTORY_*`), chosen on the Graphics page.
//!
//! Only what the player changed is stored; everything else keeps the build's default. At launch the
//! launcher writes `furrvi-settings-<tier>.json` into its config folder and passes it to the build's
//! script as `-SettingsFile` (when the script takes that parameter). The script writes the game values
//! into `settings.xml` and the switches into the host's environment (MID) or its settings file (HIGH).
//! An empty switch value switches a build default off.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::Tier;

/// Switches that break things: GPU driver crashes, blocky lighting, banding, debugging output.
const FORBIDDEN: [&str; 7] = ["WAVE_WIDE", "SKIP_PIPELINES", "CARD_HASH", "CARD_MERGE", "DUMP", "TRACE", "DEBUG"];
/// The scripts' own folders, menu loading and logging.
const RESERVED: [&str; 12] = [
    "VICTORY_GAME_DIR",
    "VICTORY_CACHE_DIR",
    "VICTORY_DATA_DIR",
    "VICTORY_STREAMLINE_DIR",
    "VICTORY_CONFIG",
    "VICTORY_LOG",
    "VICTORY_LOAD_DLLS",
    "VICTORY_SHVI_CORE",
    "VICTORY_WINDOW_ICON",
    "VICTORY_MENU_FILE",
    "VICTORY_MENU_PLAY",
    "VICTORY_MENU_ARGS",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AdvancedSettings {
    /// `settings.xml` name → value as the game writes it (`true`, `1.200000`, `512`).
    pub game: BTreeMap<String, String>,
    /// `VICTORY_*` → value; `""` switches it off.
    pub env: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AdvancedConfigs {
    pub mid: AdvancedSettings,
    pub high: AdvancedSettings,
    /// Custom builds: the game's settings.xml values only (their host switches are each build's own, in its gear).
    pub custom: AdvancedSettings,
}

impl AdvancedConfigs {
    pub fn for_tier(&self, tier: Tier) -> &AdvancedSettings {
        match tier {
            Tier::Mid => &self.mid,
            Tier::High => &self.high,
        }
    }

    pub fn sanitize(&mut self) {
        self.mid.sanitize();
        self.high.sanitize();
        self.custom.sanitize();
        self.custom.env.clear();
    }
}

fn safe_value(v: &str) -> bool {
    v.len() <= 80 && v.chars().all(|c| c.is_ascii_alphanumeric() || " ._,x:-".contains(c))
}

fn game_name_ok(k: &str) -> bool {
    (2..=64).contains(&k.len()) && k.starts_with(|c: char| c.is_ascii_alphabetic()) && k.chars().all(|c| c.is_ascii_alphanumeric())
}

pub fn env_name_ok(k: &str) -> bool {
    let Some(rest) = k.strip_prefix("VICTORY_") else { return false };
    (1..=60).contains(&rest.len())
        && rest.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && !FORBIDDEN.iter().any(|f| k.contains(f))
        && !RESERVED.contains(&k)
}

impl AdvancedSettings {
    pub fn is_empty(&self) -> bool {
        self.game.is_empty() && self.env.is_empty()
    }

    pub fn sanitize(&mut self) {
        self.game.retain(|k, v| game_name_ok(k) && !v.is_empty() && safe_value(v));
        self.env.retain(|k, v| env_name_ok(k) && safe_value(v));
    }

    pub fn count(&self) -> usize {
        self.game.len() + self.env.len()
    }
}

pub fn settings_path(config_dir: &Path, tier: Tier) -> PathBuf {
    config_dir.join(match tier {
        Tier::Mid => "furrvi-settings-mid.json",
        Tier::High => "furrvi-settings-high.json",
    })
}

/// Writes the tier's settings file (sanitized again, whatever the config holds).
pub fn write(config_dir: &Path, tier: Tier, s: &AdvancedSettings) -> std::io::Result<PathBuf> {
    let mut s = s.clone();
    s.sanitize();
    let path = settings_path(config_dir, tier);
    std::fs::create_dir_all(config_dir)?;
    std::fs::write(&path, serde_json::to_vec_pretty(&s).map_err(std::io::Error::other)?)?;
    Ok(path)
}

/// Whether a launch script takes `-SettingsFile` (an older build's script does not, and PowerShell
/// refuses a parameter it does not know).
pub fn script_takes_settings(script: &Path) -> bool {
    std::fs::read(script).map(|b| String::from_utf8_lossy(&b).contains("$SettingsFile")).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_drops_forbidden_and_reserved() {
        let mut s = AdvancedSettings::default();
        s.env.insert("VICTORY_FAST_CORES".into(), "3".into());
        s.env.insert("VICTORY_WATER_LIGHT".into(), String::new());
        s.env.insert("VICTORY_WAVE_WIDE".into(), "1".into());
        s.env.insert("VICTORY_SKIP_PIPELINES".into(), "1".into());
        s.env.insert("VICTORY_CARD_HASH_X".into(), "1".into());
        s.env.insert("VICTORY_DUMP_DRAWS".into(), "1".into());
        s.env.insert("VICTORY_GAME_DIR".into(), "C:x".into());
        s.env.insert("victory_lower".into(), "1".into());
        s.env.insert("VICTORY_BAD".into(), "a;b".into());
        s.game.insert("lodScale".into(), "1.200000".into());
        s.game.insert("bad<".into(), "1".into());
        s.game.insert("gamma".into(), String::new());
        s.sanitize();
        assert_eq!(s.env.keys().collect::<Vec<_>>(), ["VICTORY_FAST_CORES", "VICTORY_WATER_LIGHT"]);
        assert_eq!(s.game.keys().collect::<Vec<_>>(), ["lodScale"]);
    }

    #[test]
    fn writes_json_the_scripts_read() {
        let dir = std::env::temp_dir().join(format!("furrvi-adv-{}", std::process::id()));
        let mut s = AdvancedSettings::default();
        s.game.insert("motionBlur".into(), "false".into());
        s.env.insert("VICTORY_MENU_DLSS".into(), "dlaa".into());
        let p = write(&dir, Tier::High, &s).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
        assert_eq!(v["game"]["motionBlur"], "false");
        assert_eq!(v["env"]["VICTORY_MENU_DLSS"], "dlaa");
        let _ = std::fs::remove_dir_all(dir);
    }
}

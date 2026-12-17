# 04 - VODKA backend patch (code-level sketch, not applied)

Backend half of "VODKA as a first-class build" for `FurrVI-launcher-public` (plan: `FurrVI-dev\market\VODKA-BUILD-INTEGRATION.md:41-59`; conflicts: its `:72-83`). Nothing applied: no launcher source edited, no build, no `.rpf` touched. `VODKA-LATEST-FACTS.md` was not present in that folder when read, so every VODKA fact below is checked against the sources.

Paths, relative to `C:\Users\bxdr\Downloads\GTA` (same keys as `VODKA-BUILD-INTEGRATION.md:3`): L = `FurrVI-launcher-public\src-tauri\src`, V = `research\gta6-tifa\extracted\vodka\Source\VODKA`, VL = `vodka\launcher\src-tauri\src`, VR = `vodka-run`. Other files are written in full.

## 1. `L:vodka.rs` - the new module

```rust
// L:vodka.rs - VODKA (skuza-oss/vodka, a larp fork) as its own card, beside ASTRA and MAX.
use crate::commands::AppState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tauri::State;

pub const KEY: &str = "vodka";
pub const REPO_VODKA: &str = "skuza-oss/vodka";
const MARKER: &str = "furrvi-build.json"; // as L:astra.rs:23 and L:darner.rs:102

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)] // L:astra.rs:64-66, L:darner.rs:19-21
pub struct Prefs {
    pub exe: String,        // vodka.exe; never vodka-launcher.exe (VL:config.rs:341-356)
    pub game_exe: String,   // empty: the package's game_scarlett_master.exe (L:astra.rs:314)
    pub root: String,       // empty: vodka_dir(cfg)\run; logs under it (L:astra.rs:338-344)
    pub data_dir: String,   // empty: %LOCALAPPDATA%\larp\data (V:crates/larp-core/src/config.rs:28-30,53)
    pub cache_dir: String,  // empty: %LOCALAPPDATA%\larp\cache (same)
    pub selected: bool,
    pub console: String,    // series-s | series-x (V:apps/larp/src/main.rs:209,244-248)
    pub stream_budget: Option<u64>, // --stream-budget (V:apps/larp/src/main.rs:211-216)
    pub card_budget: Option<u64>,   // --card-budget (V:apps/larp/src/main.rs:217-221)
    pub skip_intro: bool,   // `-- -skipToIIS` (V:apps/larp/src/main.rs:222-225; VL:process.rs:504-507)
    pub menu: bool,         // FurrVI menu build, when L:astra.rs:1204-1254 has this version
    pub override_settings: bool, // L:darner.rs:30-31
    pub settings: BTreeMap<String, String>, // settings.ini writes, only with override_settings
    pub extra_env: String,  // LARP_NAME=value;... (L:astra.rs:109-111)
    pub untested_picks: u32, // L:astra.rs:112-113
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info { // fields after L:astra.rs:203-244 and L:darner.rs:41-57
    pub prefs: Prefs,
    pub exe: String, pub game_exe: String, pub root: String,
    pub data_dir: String, pub cache_dir: String, pub settings_file: String,
    pub exe_ok: bool, pub game_ok: bool,
    pub vodka_dir: Option<String>, pub vodka_version: Option<String>, pub vodka_job: Option<crate::darner::MaxJob>,
}

fn prefs_path(config_dir: &Path) -> PathBuf { config_dir.join("vodka.json") } // L:darner.rs:59-61
pub fn load(config_dir: &Path) -> Prefs { /* read, parse, else Default */ }     // L:darner.rs:63-65
fn store(config_dir: &Path, p: &Prefs) -> Result<(), String> { /* pretty */ }    // L:darner.rs:67-70

/// `<builds folder>\vodka`, else `%LOCALAPPDATA%\FurrVI\vodka` (L:darner.rs:104-112, L:astra.rs:251-259;
/// builds_dir is Settings -> Paths, L:config/mod.rs:532-541).
pub fn vodka_dir(cfg: &crate::config::AppConfig) -> Option<PathBuf> { /* same chain */ }

pub struct Resolved { pub exe: PathBuf, pub game: PathBuf, pub root: PathBuf, pub data: PathBuf,
                      pub cache: PathBuf, pub settings: PathBuf } // settings: <data>\7952987A\settings.ini (VL:settings.rs:114-116)
pub fn resolved(p: &Prefs, cfg: &crate::config::AppConfig) -> Resolved { /* L:astra.rs:304-346 */ }

/// Backup, then write only the named keys, section-aware: L:darner.rs:344-347's backup +
/// L:astra.rs:1109-1139's writer (not a flat key=value merge: the ini has [picture] and [untested], VR:data\7952987A\settings.ini:11).
pub fn merge_settings(path: &Path, values: &BTreeMap<String, String>) -> Result<(), String> { /* ... */ }

pub fn latest() -> Result<String, String> { /* REPO_VODKA + vodka-win64 predicate */ } // L:darner.rs:151-175
pub fn install(target: &Path) -> Result<String, String> { /* L:darner.rs:177-239 */ }
#[tauri::command] pub async fn vodka_latest() -> Option<String> { /* L:darner.rs:256-259 */ }
#[tauri::command] pub fn vodka_install(state: State<AppState>) -> Result<(), String> { /* L:darner.rs:263-283 */ }
#[tauri::command] pub fn vodka_get(state: State<AppState>) -> Info { /* L:darner.rs:376-379 */ }
#[tauri::command] pub fn vodka_save(state: State<AppState>, prefs: Prefs) -> Result<Info, String> { /* validate: L:astra.rs:847-902 */ }
#[tauri::command] pub fn vodka_untested_get(state: State<AppState>) -> crate::astra::UntestedList { /* L:astra.rs:996-1008 */ }
#[tauri::command] pub fn vodka_untested_set(state: State<AppState>, values: std::collections::HashMap<String, String>) -> Result<crate::astra::UntestedList, String> { /* L:astra.rs:1010-1062 */ }
#[tauri::command] pub async fn vodka_launch(state: State<'_, AppState>) -> Result<String, String> { /* section 2 */ }
```

- Download: `latest_release` (L:darner.rs:151-175) takes the first non-source `.zip` (L:darner.rs:160-174), so VODKA passes an asset predicate for `vodka-win64.zip` (`vodka\scripts\build-release.ps1:226-227`); unpack with `tierbuild::tar_exe` (L:tierbuild/mod.rs:317) and `darner::copy_over` (L:darner.rs:242-253), require root `vodka.exe` (`vodka\scripts\build-release.ps1:234`) and reject `vodka-launcher.exe` (VL:config.rs:341-356), then write MARKER like L:darner.rs:234-235. Parameterising `latest_release(repo, want_asset)` keeps MAX and ASTRA callers as they are (L:darner.rs:146-148, L:astra.rs:1701,1768).
- Launch args: `vodka.exe run <game> --execute --console <console> [--stream-budget N] [--card-budget N] [-- -skipToIIS]` (V:apps/larp/src/main.rs:197-229,345-361; VL:process.rs:491-508). Clear inherited `LARP_*` (L:astra.rs:1399-1404), then set `LARP_GAME_DIR`, `LARP_CACHE_DIR`, `LARP_DATA_DIR` (V:crates/larp-core/src/config.rs:26-30), `LARP_SHADER_REPLACE`, `LARP_DLSS_PATH`, `LARP_FSR_PATH`, `LARP_XESS_PATH`, `LARP_STREAMLINE_DIR`, `LARP_MNK_BINDINGS`, `LARP_OVERLAY_THEME`, `NO_COLOR=1` (VL:process.rs:301-385), the picture/launch keys (VL:process.rs:418-489), then `extra_env` (L:astra.rs:1509-1513).
- Log and record: `<root>\logs\vodka-<stamp>-rt<n><tag>.log` and `<config>\vodka-launch.log` (L:astra.rs:1521-1522,1652-1668); `LaunchRecord::of_command("vodka", "VODKA", &cmd)` (L:launches.rs:60-72; L:astra.rs:1576-1592).

## 2. Launch guard and `LastStart::Vodka`

- `vodka_launch` guards first: no game process (L:darner.rs:410-412; L:astra.rs:1597-1599) and no running shader job (L:darner.rs:413-415; L:astra.rs:1600-1602). "No game running" needs `vodka` in `GAME_PROCESS_NAMES` (L:processes/mod.rs:7, array 7 -> 8).
- On success `state.set_last_start(LastStart::Vodka)` (after-success order: L:astra.rs:1561-1565; L:darner.rs:416 sets it before).
- `LastStart` gets a `Vodka` variant (L:commands/mod.rs:36-43) and a restart arm `LastStart::Vodka => crate::vodka::vodka_launch(state).await.map(|_| None)` beside L:commands/mod.rs:626-631; the running-process fallback knows only darner.exe (L:commands/mod.rs:605-611).

## 3. `lib.rs` and config

- `pub mod vodka;` in the module list (L:lib.rs:4-36; astra at :4, darner at :10).
- Handlers after ASTRA/MAX: `vodka_get`, `vodka_save`, `vodka_launch`, `vodka_install`, `vodka_latest`, `vodka_untested_get`, `vodka_untested_set` (L:lib.rs:99-115).
- No new `PathsConfig` field: `builds_dir` is generic (L:config/mod.rs:532-541), and `vodka.json` sits in the launcher config dir beside `astra.json`/`darner.json` (L:astra.rs:281-283; L:darner.rs:59-61).

## 4. Reused from `astra.rs` vs parameterised

Reused as-is: `vodka_menu_exe` for the menu swap (L:astra.rs:1204-1254), keyed by the CHANGELOG version (L:custom/mod.rs:320-327); `custom::vodka_home()` as the default data/cache home (L:custom/mod.rs:334-338); the settings parser/writer (L:astra.rs:954,1109-1139) and `apply_picks` (L:astra.rs:1087-1107); the record/log shape (L:astra.rs:1521-1522,1576-1592).

Parameterised so ASTRA and VODKA do not drift:
- settings.ini location: ASTRA derives it from `root\data` (L:astra.rs:939-947); VODKA's is `<data>\7952987A\settings.ini` (VL:settings.rs:114-116). Turn `settings_ini(root)` into `settings_ini(data_dir: &Path)`; ASTRA passes `root\data`, VODKA its data dir, and the callers follow (L:astra.rs:1093,1580).
- Env assembly: extract the identical `LARP_*` path/clear part of L:astra.rs:1399-1508 into `fn larp_path_env(cmd, game, cache, data, shader_replace, dlss, fsr, streamline, bindings)`; ASTRA passes `root\{cache,data,logs}` (L:astra.rs:1365-1372), VODKA `{data,cache}` + `root\logs`. Setting-specific env stays per module.
- Keep ASTRA-only blocks out of the shared helper: DittoSR/OptiScaler/DLSS5 (L:astra.rs:1420-1454), the POTATO save copy (L:astra.rs:1377-1387), `LARP_NO_MODS` (L:astra.rs:1488-1489).

## 5. Conflict rules with the custom-build VODKA path

- A VODKA release imported as a custom build is detected by `vodka_release` (L:custom/mod.rs:313-318) and plays through `LarpBuild { vodka: true }` -> `astra::launch` (L:commands/mod.rs:2187-2196; L:astra.rs:1181-1190,1568-1571), cache/data from `vodka_home()` (L:astra.rs:1365-1372).
- Never pass `"vodka"` as an ASTRA `edition`: `Edition::of` maps everything but `"potato"` to ASTRA (L:astra.rs:36-39). VODKA gets its own key and commands.
- Shared larp home: both paths use `%LOCALAPPDATA%\larp` today (L:custom/mod.rs:334-338; L:astra.rs:1366-1372). The VODKA card sets `LARP_DATA_DIR`/`LARP_CACHE_DIR` explicitly; ASTRA must not silently share it (ASTRA defaults to `<GTA>\larp-run` or `<builds>\astra\run`, L:astra.rs:338-344).
- Migration: offer a one-time "Move to the VODKA card" that copies the custom folder into `<builds>\vodka` and turns the custom entry off; never delete the player's folder (deletion is opt-in: L:commands/mod.rs:2147-2171; work dirs: L:custom/mod.rs:388-400).
- Exclusive selection: ASTRA's save unselects the other larp edition (L:astra.rs:891-900), but `darner_save` never unselects ASTRA (L:darner.rs:381-394): one shared rule for MAX/ASTRA/POTATO/VODKA.
- Mods: launch with `prepare_mods(&config_dir, "vodka", ...)` (L:market.rs:1342); ASTRA-tagged entries stay ASTRA-only until the catalog lists VODKA (L:market_mods.rs:992-994).
- Settings writes: back settings.ini up first (L:darner.rs:344-347) and prefer env vars, which win over the ini (VR:data\7952987A\settings.ini:6-8).

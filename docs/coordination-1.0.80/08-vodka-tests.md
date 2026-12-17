# 08 - VODKA tests (src-tauri/src/vodka.rs)

Paste at the bottom of `src-tauri/src/vodka.rs`, like `astra.rs:1845`. No game, GPU or network: tempdirs only.

## Prerequisites (the vodka.rs sketch these tests fix; none of it exists today)

- `Prefs` (camelCase serde with `default`, `Debug + Clone + PartialEq`): `exe, game_exe, root, selected, console, resolution, upscaler, upscaler_scale, frame_generation, frame_generator, reflex, rt, hdr, skip_intro, menu, override_settings, extra_env, untested_picks`; `Default`.
- `load(&Path) -> Prefs` / `store(&Path, &Prefs) -> Result<(), String>` (`vodka.json` in the config dir), `clamp(&mut Prefs)`, `select(&Path, key) -> Result<(), String>` (one card selected on Home, as `astra_save` does).
- `dir_from(Option<&str>, Option<&Path>) -> Option<PathBuf>`, `vodka_dir(&AppConfig)`, `pick_exe(&str, &[PathBuf]) -> Option<PathBuf>`, `version_with(&Path, impl FnOnce(&Path) -> Option<String>)`, `exe_version(&Path)` (CHANGELOG first, via `custom::vodka_version`, custom/mod.rs:320-327).
- `merge_ini(&str, section, &[(&str, &str)], known: &[&str]) -> Result<String, String>`, `apply_ini(&Path, ...) -> Result<bool, String>` (writes `settings.ini.before-launcher` first, darner.rs:332-350).
- `struct Paths { game_dir, cache, data, shader_replace, dlss, fsr, streamline, mnk_bindings }`, `larp_env(&Prefs, &Paths) -> Vec<(String, String)>`, `guard(&[(String, u32)], shaders_running: bool) -> Result<(), String>`, `run_args(&Path, console: &str, skip_intro: bool) -> Vec<String>`.
- Outside vodka.rs: `darner::store` / `astra::store` become `pub(crate)` for `select`; the tables get their vodka rows (`nvidia_drs.rs:23`, `nip.rs:17`, `processes/mod.rs:7`).

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn prefs_roundtrip_defaults_clamp_and_selection() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(load(t.path()), Prefs::default(), "no file: the defaults");
        std::fs::write(t.path().join("vodka.json"), "{ not json").unwrap();
        assert_eq!(load(t.path()), Prefs::default(), "a corrupt file loads the defaults");
        let p = Prefs { exe: r"C:\v\vodka.exe".into(), selected: true, console: "series-x".into(), resolution: "2560x1440".into(), hdr: true, extra_env: "LARP_RT=1".into(), ..Prefs::default() };
        store(t.path(), &p).unwrap();
        assert_eq!(load(t.path()), p);
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(t.path().join("vodka.json")).unwrap()).unwrap();
        assert_eq!(raw["gameExe"].as_str(), Some(""), "camelCase on disk");
        let old: Prefs = serde_json::from_str(r#"{"console":"series-x","somethingNew":1}"#).unwrap();
        assert_eq!((old.console.as_str(), old.resolution.as_str()), ("series-x", "1920x1080"), "missing fields take defaults, unknown ones are tolerated");
        let mut bad = Prefs { console: "switch".into(), resolution: "garbage".into(), upscaler: "MAGIC".into(), upscaler_scale: "1.5".into(), frame_generation: "8x".into(), reflex: "ultra".into(), ..Prefs::default() };
        clamp(&mut bad);
        assert_eq!((bad.console.as_str(), bad.resolution.as_str(), bad.upscaler.as_str(), bad.upscaler_scale.as_str(), bad.frame_generation.as_str(), bad.reflex.as_str()), ("series-s", "1920x1080", "dlss", "0.667", "2x", "on"));
        // one card selected on Home: choosing one clears the other three
        for (file, text) in [("darner.json", r#"{"selected":true}"#), ("astra.json", r#"{"selected":true}"#), ("potato.json", r#"{"selected":true}"#)] {
            std::fs::write(t.path().join(file), text).unwrap();
        }
        select(t.path(), "vodka").unwrap();
        assert!(load(t.path()).selected);
        assert!(!crate::darner::load(t.path()).selected);
        assert!(!crate::astra::load(t.path(), crate::astra::Edition::Astra).selected);
        assert!(!crate::astra::load(t.path(), crate::astra::Edition::Potato).selected);
        select(t.path(), "darner").unwrap();
        assert!(!load(t.path()).selected, "choosing MAX lets VODKA go");
    }

    #[test]
    fn build_detection_and_folder_precedence() {
        let t = tempfile::tempdir().unwrap();
        let rel = t.path().join("release");
        std::fs::create_dir_all(rel.join("shader-replace")).unwrap();
        assert_eq!(crate::custom::vodka_release(&rel), None, "no vodka.exe yet");
        std::fs::write(rel.join("vodka-launcher.exe"), b"MZ").unwrap();
        assert_eq!(crate::custom::vodka_release(&rel), None, "the GUI is not the core exe");
        std::fs::write(rel.join("vodka.exe"), b"MZ").unwrap();
        assert_eq!(crate::custom::vodka_release(&rel), Some(rel.join("vodka.exe")));
        std::fs::write(rel.join("Cargo.toml"), "[workspace]").unwrap();
        assert_eq!(crate::custom::vodka_release(&rel), None, "source is built, not played");
        std::fs::remove_file(rel.join("Cargo.toml")).unwrap();
        std::fs::write(rel.join("CHANGELOG.md"), "# Changelog\n\n## 0.7.6 - Faster\n").unwrap();
        assert_eq!(version_with(&rel, |_| Some("0.7.5.0".into())).as_deref(), Some("0.7.6"), "the CHANGELOG wins");
        std::fs::write(rel.join("CHANGELOG.md"), "## Unreleased\n").unwrap();
        assert_eq!(version_with(&rel, |_| Some("0.7.6.0".into())).as_deref(), Some("0.7.6.0"), "else the exe's metadata");
        // builds folder > %LOCALAPPDATA%\FurrVI > a local GTA checkout
        assert_eq!(dir_from(Some(r"D:\builds"), Some(Path::new(r"C:\L"))), Some(PathBuf::from(r"D:\builds").join("vodka")));
        assert_eq!(dir_from(Some("  "), Some(Path::new(r"C:\L"))), Some(Path::new(r"C:\L").join("FurrVI").join("vodka")));
        assert_eq!(dir_from(None, None), None);
        let (b, g) = (t.path().join("b"), t.path().join("g"));
        std::fs::create_dir_all(b.join("vodka")).unwrap();
        std::fs::create_dir_all(g.join(r"vodka\target\release")).unwrap();
        std::fs::write(b.join(r"vodka\vodka.exe"), b"MZ").unwrap();
        std::fs::write(g.join(r"vodka\target\release\vodka.exe"), b"MZ").unwrap();
        let dirs = [b.join("vodka"), g.join(r"vodka\target\release")];
        assert_eq!(pick_exe("", &dirs), Some(b.join("vodka").join("vodka.exe")));
        assert_eq!(pick_exe(r"C:\x\vodka.exe", &dirs), Some(PathBuf::from(r"C:\x\vodka.exe")), "a chosen exe wins");
    }

    #[test]
    fn settings_merge_backs_up_and_keeps_the_rest() {
        let t = tempfile::tempdir().unwrap();
        let ini = t.path().join("settings.ini");
        let old = "[picture]\r\n; Frame rate.\r\nframe_rate = default\r\nupscaler = fsr\r\nupscaler = dlss\r\n\r\n[untested]\r\nlod_scale = 0.75\r\n";
        std::fs::write(&ini, old).unwrap();
        let known = ["frame_rate", "upscaler", "hdr"];
        assert!(apply_ini(&ini, "picture", &[("frame_rate", "60"), ("upscaler", "dlss"), ("hdr", "1")], &known).unwrap());
        let new = std::fs::read_to_string(&ini).unwrap();
        assert!(new.contains("frame_rate = 60\r\n"), "replaced in place");
        assert_eq!(new.matches("upscaler =").count(), 1, "a duplicate key replaced once");
        assert!(new.contains("; Frame rate.\r\n") && new.contains("[untested]\r\nlod_scale = 0.75\r\n"), "comments and other sections kept");
        assert!(new.find("hdr = 1").unwrap() < new.find("[untested]").unwrap(), "a missing key added to its own section");
        assert!(!new.replace("\r\n", "").contains('\n'), "line endings kept");
        assert_eq!(std::fs::read_to_string(t.path().join("settings.ini.before-launcher")).unwrap(), old, "backed up first");
        assert!(!apply_ini(&ini, "picture", &[("frame_rate", "60")], &known).unwrap(), "nothing changed: no write");
        assert!(apply_ini(&ini, "picture", &[("unknown_key", "1")], &known).is_err());
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), new, "a refused key writes nothing");
    }

    #[test]
    fn env_guard_and_args() {
        let p = Prefs { resolution: "2560x1440".into(), upscaler: "fsr".into(), frame_generation: "off".into(), frame_generator: "fsr".into(), reflex: "boost".into(), rt: true, extra_env: "LARP_RT=0; LARP_TEST=on; PATH=C:\\x".into(), ..Prefs::default() };
        let paths = Paths { game_dir: r"G:\game".into(), cache: r"C:\c".into(), data: r"C:\d".into(), shader_replace: Some(r"V:\shader-replace".into()), dlss: None, fsr: None, streamline: None, mnk_bindings: None };
        let env: std::collections::BTreeMap<String, String> = larp_env(&p, &paths).into_iter().collect();
        assert_eq!((env["LARP_GAME_DIR"].as_str(), env["LARP_CACHE_DIR"].as_str(), env["LARP_DATA_DIR"].as_str()), (r"G:\game", r"C:\c", r"C:\d"));
        assert_eq!((env["LARP_SHADER_REPLACE"].as_str(), env["LARP_NO_MODS"].as_str(), env["NO_COLOR"].as_str()), (r"V:\shader-replace", "0", "1"));
        assert_eq!(env["LARP_RT"], "0", "the extra field wins");
        assert!(env.contains_key("LARP_TEST") && !env.contains_key("PATH"), "only LARP_ names from the extra field");
        assert!(!env.contains_key("LARP_DLSS_PATH"), "not set without a folder");
        assert_eq!(crate::astra::extra_env("larp_x=1; LARP_Y = 2; DARNER_Z=3"), [("LARP_X".into(), "1".into()), ("LARP_Y".into(), "2".into())]);
        assert_eq!(guard(&[], false), Ok(()));
        let err = guard(&[("vodka.exe".into(), 4242)], false).unwrap_err();
        assert!(err.contains("vodka.exe") && err.contains("4242"), "{err}");
        assert!(guard(&[], true).unwrap_err().contains("Shaders"));
        let game = Path::new(r"G:\game\game_scarlett_master.exe");
        assert_eq!(run_args(game, "series-s", false), ["run", r"G:\game\game_scarlett_master.exe", "--execute", "--console", "series-s"]);
        let on = run_args(game, "series-x", true);
        assert_eq!(&on[on.len() - 2..], ["--", "-skipToIIS"], "nothing may come after -skipToIIS");
    }

    #[test]
    fn vodka_is_registered_in_the_tables() {
        assert_eq!(crate::nvidia_drs::BUILD_EXES.iter().filter(|(k, _)| *k == "vodka").count(), 1);
        assert_eq!(crate::nvidia_drs::build_exe("VODKA"), Some("vodka.exe"));
        assert_eq!(crate::nip::EXECUTABLES.iter().filter(|(e, _)| e.eq_ignore_ascii_case("vodka.exe")).count(), 1);
        assert!(crate::processes::is_game_name("vodka.exe") && crate::processes::is_game_name("VODKA.EXE"));
        assert!(!crate::processes::is_game_name("vodka-launcher.exe"), "the GUI is not the game");
        assert!(!crate::astra::Edition::ALL.iter().any(|e| e.key() == "vodka"), "VODKA is not an ASTRA edition");
        for table in [&crate::nvidia_drs::BUILD_EXES[..], &crate::nip::EXECUTABLES[..]] {
            let mut names: Vec<_> = table.iter().map(|(k, _)| k.to_ascii_lowercase()).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), table.len(), "a name twice");
        }
        let nip = "<ArrayOfProfile><Profile><ProfileName>mine</ProfileName><Executeables><string>vodka.exe</string></Executeables><Settings><ProfileSetting><SettingID>2954595074</SettingID><SettingValue>1</SettingValue><ValueType>Dword</ValueType></ProfileSetting></Settings></Profile></ArrayOfProfile>";
        let p = crate::nip::parse(nip, &[]).unwrap().profiles;
        assert_eq!((p[0].executable.as_str(), p[0].tier.as_str()), ("vodka.exe", "VODKA"));
        assert_eq!(crate::nip::parse(&crate::nip::decode(&crate::nip::render(&p)).unwrap(), &[]).unwrap().profiles, p);
    }
}
```

## Manual smoke checklist

1. `cargo test --lib vodka` passes, `cargo test --lib nip` still passes, and the app still builds.
2. A real VODKA release shows its CHANGELOG version; Play starts `vodka.exe run <game> --execute --console <profile>`; with skip intro on, the run log's command line ends `-- -skipToIIS`.
3. Menu on: `vodka-furrvi.exe` is downloaded beside vodka.exe for a version in `VODKA_MENU_VERSIONS`; an unbuilt version starts plain vodka.exe and the log says so.
4. Change one Options value: `settings.ini.before-launcher` holds the old file once, and the run log's `LARP_*` environment wins over settings.ini; with the game running, Play / Save / a settings write is refused with "is running (pid ...)".
5. Smooth Motion: apply, then find the `vodka.exe` profile in NVPI-R and in an exported `.nip` (it reads VODKA).

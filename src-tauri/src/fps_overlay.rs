//! The on-screen FPS counter (Mods > FPS counter) for the builds whose launch FurrVI runs itself: ASTRA, POTATO,
//! larp custom builds and the VIctory custom builds. It is the same overlay HIGH ships in `extras\fps-overlay`: a
//! topmost, click-through number over the game's window, fed by `WgcFps.exe` counting the frames Windows shows
//! (so generated frames count). It hides when the game isn't in front and quits when the game does.
//! Both files are kept in the launcher and written to `<config>\fps-overlay` (the sampler writes its number there).

use std::path::{Path, PathBuf};

const SCRIPT: &str = include_str!("../resources/fps-overlay/Start-DisplayedFpsOverlay.ps1");
const SAMPLER: &[u8] = include_bytes!("../resources/fps-overlay/WgcFps.exe");

/// Writes the overlay next to the config (only what changed: a running sampler keeps its exe locked); the script's path.
pub fn stage(config_dir: &Path) -> Result<PathBuf, String> {
    let dir = config_dir.join("fps-overlay");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (name, bytes) in [("Start-DisplayedFpsOverlay.ps1", SCRIPT.as_bytes()), ("WgcFps.exe", SAMPLER)] {
        let p = dir.join(name);
        if std::fs::read(&p).ok().as_deref() != Some(bytes) {
            std::fs::write(&p, bytes).map_err(|e| format!("Could not write {}: {e}", p.display()))?;
        }
    }
    Ok(dir.join("Start-DisplayedFpsOverlay.ps1"))
}

/// Starts the counter for the game process `process` (its exe name without `.exe`); it waits up to 3 minutes for
/// the game's window. Never fails a launch: a counter that can't start is only logged.
pub fn start(config_dir: &Path, process: &str, log: Option<&Path>) {
    let script = match stage(config_dir) {
        Ok(s) => s,
        Err(e) => return eprintln!("FurrVI: FPS counter not started: {e}"),
    };
    let mut cmd = std::process::Command::new(crate::launcher::powershell_exe());
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"]).arg(&script).arg("-WatchProcessName").arg(process);
    if let Some(l) = log {
        cmd.arg("-FpsLog").arg(l);
    }
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    if let Err(e) = cmd.spawn() {
        eprintln!("FurrVI: FPS counter not started: {e}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn stages_both_files_once() {
        let t = tempfile::tempdir().unwrap();
        let s = super::stage(t.path()).unwrap();
        assert!(s.is_file() && t.path().join(r"fps-overlay\WgcFps.exe").is_file());
        assert_eq!(super::stage(t.path()).unwrap(), s);
    }
}
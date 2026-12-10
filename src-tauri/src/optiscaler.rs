//! OptiScaler (GPL-3.0, github.com/optiscaler/OptiScaler) for ASTRA and POTATO: it takes larp's upscaler calls
//! (DLSS on NVIDIA, FSR elsewhere) and answers them with another upscaler, and can make the in-between frames
//! itself (Intel XeFG or AMD FSR frame generation).
//!
//! The package (OptiScaler 0.9.5 with fakenvapi, XeSS, FidelityFX and Nukem's DLL, from a furrVI-astra pre-release)
//! sits in `bin\optiscaler`. OptiScaler loads as a DXGI proxy, so while the option is on its DLL is copied beside
//! larp.exe as `dxgi.dll` (Windows looks in the exe's folder first), with a mark file saying FurrVI put it there;
//! `OptiDllPath=optiscaler` sends it to its folder for the rest. Off (and every pre-compile) takes out only a
//! `dxgi.dll` that has the mark. A player's own OptiScaler `dxgi.dll` (and ini) already there is set aside while the
//! option is on and put back when it is turned off; another mod's `dxgi.dll` is never touched. `OptiScaler.ini` beside larp.exe starts as the package's and keeps what its in-game
//! menu (Insert) saves, except the keys [`owned`] sets at every start.

use std::path::{Path, PathBuf};

/// The package's folder beside larp.exe.
pub const FOLDER: &str = "optiscaler";
/// The name OptiScaler loads under beside larp.exe.
const PROXY: &str = "dxgi.dll";
/// Beside the proxy while it is FurrVI's: without it a `dxgi.dll` there is someone else's and is left alone.
const MARK: &str = "dxgi.dll.furrvi-optiscaler";
const INI: &str = "OptiScaler.ini";

/// `bin\optiscaler` beside larp.exe, when the package is in it.
pub fn dir(exe: &Path) -> Option<PathBuf> {
    let d = exe.parent()?.join(FOLDER);
    d.join("OptiScaler.dll").is_file().then_some(d)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Off,
    /// OptiScaler's upscaler; the frames come from larp's own frame generation, as set
    On,
    /// and Intel's XeFG makes the in-between frames
    XeFg,
    /// and AMD's FSR frame generation makes them
    FsrFg,
}

impl Mode {
    /// The prefs' `optiscaler`: "on", "xefg", "fsrfg"; anything else is off.
    pub fn of(s: &str) -> Self {
        match s.trim() {
            "on" => Self::On,
            "xefg" => Self::XeFg,
            "fsrfg" => Self::FsrFg,
            _ => Self::Off,
        }
    }

    /// OptiScaler makes the in-between frames (larp's own frame generation then only hands it the inputs, or is off).
    pub fn makes_frames(self) -> bool {
        matches!(self, Self::XeFg | Self::FsrFg)
    }
}

/// The card, as far as OptiScaler's settings care.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Card {
    Nvidia,
    Intel,
    Other,
}

/// The keys FurrVI sets at every start, whatever the menu saved:
/// - `OptiDllPath`: its DLLs are in `bin\optiscaler`; `NvngxDlssPath`: NVIDIA's DLSS is ASTRA's (`bin\streamline`).
/// - `Dxgi=false`: no NVIDIA spoofing. With it an AMD card looks like an RTX 4090 to larp, which then skips its AMD
///   shader workarounds and the device is removed (larpcity/larp#5421).
/// - `OverlayMenu=true`: OptiScaler turns all its frame generation off without its menu.
/// - frame generation as the option says: on NVIDIA from larp's DLSS frame generation's inputs (Streamline's,
///   `dlssg`), elsewhere from the upscaler (`upscaler`; larp's own frame generation is then off).
/// - its log beside larp.exe (OptiScaler.log, Info), no update check.
pub fn owned(mode: Mode, card: Card, dlss_dir: Option<&Path>) -> Vec<(&'static str, &'static str, String)> {
    let dlss = dlss_dir.map(|d| d.join("nvngx_dlss.dll")).filter(|f| card == Card::Nvidia && f.is_file());
    let input = if !mode.makes_frames() {
        "nofg"
    } else if card == Card::Nvidia {
        "dlssg"
    } else {
        "upscaler"
    };
    let output = match mode {
        Mode::XeFg => "xefg",
        Mode::FsrFg => "fsrfg",
        _ => "nofg",
    };
    vec![
        ("Libraries", "OptiDllPath", FOLDER.to_string()),
        ("Libraries", "NvngxDlssPath", dlss.map_or_else(|| "auto".to_string(), |f| f.display().to_string())),
        ("Spoofing", "Dxgi", "false".into()),
        ("Menu", "OverlayMenu", "true".into()),
        ("FrameGen", "Enabled", mode.makes_frames().to_string()),
        ("FrameGen", "FGInput", input.into()),
        ("FrameGen", "FGOutput", output.into()),
        ("Hotfix", "CheckForUpdate", "false".into()),
        ("Log", "LogToFile", "true".into()),
        ("Log", "LogLevel", "2".into()),
    ]
}

/// The upscaler OptiScaler answers larp's with, set once when the ini is made (its menu can change it and keeps
/// that): NVIDIA's DLSS on NVIDIA, XeSS on Intel Arc (on its XMX units; +15% over larp's on a B580,
/// larpcity/larp#5724), FSR 3.1 / FSR 4 on the rest.
fn first_upscaler(card: Card) -> &'static str {
    match card {
        Card::Nvidia => "dlss",
        Card::Intel => "xess",
        Card::Other => "fsr31",
    }
}

/// `key=value` in `[section]` of an ini's text: the key's line replaced, else added at the end of the section, else
/// the section added. Comments and the other sections' keys of the same name (`Enabled`) stay as they are.
pub fn set_key(text: &str, section: &str, key: &str, value: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let header = format!("[{section}]");
    let line = format!("{key}={value}");
    let mut out: Vec<String> = Vec::new();
    let (mut inside, mut seen, mut done) = (false, false, false);
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') && t.ends_with(']') {
            if inside && !done {
                // the section's last key line, not after its trailing blank lines
                let at = out.iter().rposition(|o| !o.trim().is_empty()).map_or(out.len(), |i| i + 1);
                out.insert(at, line.clone());
                done = true;
            }
            inside = t.eq_ignore_ascii_case(&header);
            seen |= inside;
        } else if inside && !done && !t.starts_with(';') && t.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key)) {
            out.push(line.clone());
            done = true;
            continue;
        }
        out.push(l.to_string());
    }
    if !done {
        if !seen {
            out.push(String::new());
            out.push(header);
        }
        out.push(line);
    }
    let mut s = out.join(nl);
    if text.ends_with('\n') {
        s.push_str(nl);
    }
    s
}

/// A player's own OptiScaler install (its `dxgi.dll` and `OptiScaler.ini` beside larp.exe), set aside under these
/// names while FurrVI's is on and put back when the option is turned off.
const THEIRS: &str = "dxgi.dll.furrvi-theirs";
const THEIR_INI: &str = "OptiScaler.ini.furrvi-theirs";

/// A DLL that is an OptiScaler build (any version, any name): its own name is in it many times over.
fn is_optiscaler(f: &Path) -> bool {
    std::fs::read(f).is_ok_and(|b| b.windows(10).any(|w| w == b"OptiScaler"))
}

/// Takes FurrVI's `dxgi.dll` out (a pre-compile, the option off). Leaves a player's own set-aside install where it is.
pub fn take_out(exe_dir: &Path) -> Result<(), String> {
    let (proxy, mark) = (exe_dir.join(PROXY), exe_dir.join(MARK));
    if mark.exists() {
        if proxy.exists() {
            std::fs::remove_file(&proxy).map_err(|e| format!("Could not take OptiScaler out ({}): {e}. Close the game first.", proxy.display()))?;
        }
        let _ = std::fs::remove_file(&mark);
    }
    Ok(())
}

/// Puts back what [`sync`] set aside: a player's own OptiScaler `dxgi.dll` and ini.
fn put_theirs_back(exe_dir: &Path) -> Result<(), String> {
    let (proxy, theirs) = (exe_dir.join(PROXY), exe_dir.join(THEIRS));
    if theirs.exists() && !proxy.exists() {
        std::fs::rename(&theirs, &proxy).map_err(|e| format!("Could not put your own OptiScaler back ({}): {e}", proxy.display()))?;
    }
    let (ini, their_ini) = (exe_dir.join(INI), exe_dir.join(THEIR_INI));
    if their_ini.exists() && !theirs.exists() {
        let _ = std::fs::remove_file(&ini);
        std::fs::rename(&their_ini, &ini).map_err(|e| format!("Could not put your own OptiScaler.ini back: {e}"))?;
    }
    Ok(())
}

/// Puts OptiScaler beside larp.exe (`exe_dir`) or takes it out, as `mode` says; its ini gets [`owned`]'s keys.
/// A player's own OptiScaler already there is set aside while the option is on, and back when it is off.
/// Errors: the package missing with the option on, another mod's `dxgi.dll` in the way, a file larp holds open.
pub fn sync(exe_dir: &Path, mode: Mode, card: Card, dlss_dir: Option<&Path>) -> Result<(), String> {
    let proxy = exe_dir.join(PROXY);
    let mark = exe_dir.join(MARK);
    if mode == Mode::Off {
        take_out(exe_dir)?;
        return put_theirs_back(exe_dir);
    }
    let pkg = exe_dir.join(FOLDER);
    let dll = pkg.join("OptiScaler.dll");
    if !dll.is_file() {
        return Err("OptiScaler is on but its files are not installed: Graphics → OptiScaler → Install OptiScaler, or turn it off.".into());
    }
    if proxy.exists() && !mark.exists() {
        if !is_optiscaler(&proxy) {
            return Err(format!(
                "Another mod's dxgi.dll is beside larp.exe ({}), not OptiScaler's. Remove it to use OptiScaler, or turn OptiScaler off.",
                proxy.display()
            ));
        }
        // their own OptiScaler: set aside (once), with the ini as they left it
        let ini = exe_dir.join(INI);
        if ini.is_file() && !exe_dir.join(THEIR_INI).exists() {
            std::fs::copy(&ini, exe_dir.join(THEIR_INI)).map_err(|e| format!("Could not keep a copy of your OptiScaler.ini: {e}"))?;
        }
        if exe_dir.join(THEIRS).exists() {
            std::fs::remove_file(&proxy).map_err(|e| format!("Could not move {} aside: {e}. Close the game first.", proxy.display()))?;
        } else {
            std::fs::rename(&proxy, exe_dir.join(THEIRS)).map_err(|e| format!("Could not move {} aside: {e}. Close the game first.", proxy.display()))?;
        }
    }
    let same = std::fs::metadata(&proxy).ok().zip(std::fs::metadata(&dll).ok()).is_some_and(|(a, b)| a.len() == b.len())
        && std::fs::read(&proxy).ok() == std::fs::read(&dll).ok();
    if !same {
        // the mark first: a copy that fails half way is still taken out by Off
        std::fs::write(&mark, "FurrVI put dxgi.dll here: OptiScaler, from bin\\optiscaler. Turning OptiScaler off in the launcher removes both.\r\n")
            .map_err(|e| format!("Cannot write {}: {e}", mark.display()))?;
        std::fs::copy(&dll, &proxy).map_err(|e| format!("Could not put OptiScaler beside larp.exe ({}): {e}. Close the game first.", proxy.display()))?;
    }
    let ini = exe_dir.join(INI);
    let first = !ini.is_file();
    let mut text = std::fs::read_to_string(if first { pkg.join(INI) } else { ini.clone() }).unwrap_or_default();
    if first {
        text = set_key(&text, "Upscalers", "Dx12Upscaler", first_upscaler(card));
    }
    for (s, k, v) in owned(mode, card, dlss_dir) {
        text = set_key(&text, s, k, &v);
    }
    std::fs::write(&ini, text).map_err(|e| format!("Cannot write {}: {e}", ini.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const INI_TEXT: &str = "[Upscalers]\r\n; xess, dlss\r\nDx12Upscaler=auto\r\n\r\n[FrameGen]\r\n; Enabled\r\nEnabled=auto\r\nFGInput=auto\r\n\r\n[CAS]\r\nEnabled=auto\r\n";

    #[test]
    fn a_key_changes_in_its_own_section_only() {
        let t = set_key(INI_TEXT, "FrameGen", "Enabled", "true");
        assert!(t.contains("[FrameGen]\r\n; Enabled\r\nEnabled=true\r\n"));
        assert!(t.contains("[CAS]\r\nEnabled=auto\r\n"));
        assert!(t.ends_with("\r\n") && !t.contains("\n\n"));
    }

    #[test]
    fn a_missing_key_or_section_is_added() {
        let t = set_key(INI_TEXT, "FrameGen", "FGOutput", "xefg");
        assert!(t.contains("FGInput=auto\r\nFGOutput=xefg\r\n\r\n[CAS]"));
        let t = set_key(INI_TEXT, "Spoofing", "Dxgi", "false");
        assert!(t.ends_with("[Spoofing]\r\nDxgi=false\r\n"));
    }

    #[test]
    fn frame_generation_inputs_follow_the_card() {
        let get = |m, c| owned(m, c, None).into_iter().filter(|(s, _, _)| *s == "FrameGen").map(|(_, k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ");
        assert_eq!(get(Mode::On, Card::Nvidia), "Enabled=false FGInput=nofg FGOutput=nofg");
        assert_eq!(get(Mode::XeFg, Card::Nvidia), "Enabled=true FGInput=dlssg FGOutput=xefg");
        assert_eq!(get(Mode::FsrFg, Card::Other), "Enabled=true FGInput=upscaler FGOutput=fsrfg");
        assert!(owned(Mode::On, Card::Other, None).contains(&("Spoofing", "Dxgi", "false".into())));
    }

    #[test]
    fn on_puts_it_beside_larp_and_off_takes_only_ours_out() {
        let root = std::env::temp_dir().join(format!("furrvi-opti-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bin = root.join("bin");
        std::fs::create_dir_all(bin.join(FOLDER)).unwrap();
        std::fs::create_dir_all(bin.join("streamline")).unwrap();
        std::fs::write(bin.join("streamline").join("nvngx_dlss.dll"), b"dlss").unwrap();
        std::fs::write(bin.join(FOLDER).join("OptiScaler.dll"), b"opti").unwrap();
        std::fs::write(bin.join(FOLDER).join(INI), INI_TEXT).unwrap();

        assert!(sync(&bin, Mode::Off, Card::Nvidia, None).is_ok());
        assert!(!bin.join(PROXY).exists());

        sync(&bin, Mode::XeFg, Card::Nvidia, Some(&bin.join("streamline"))).unwrap();
        assert_eq!(std::fs::read(bin.join(PROXY)).unwrap(), b"opti");
        let ini = std::fs::read_to_string(bin.join(INI)).unwrap();
        assert!(ini.contains("Dx12Upscaler=dlss") && ini.contains("FGOutput=xefg") && ini.contains("OptiDllPath=optiscaler"));
        assert!(ini.contains(&format!("NvngxDlssPath={}", bin.join("streamline").join("nvngx_dlss.dll").display())));

        // the menu's own choice of upscaler stays; the frame generation follows the option
        std::fs::write(bin.join(INI), ini.replace("Dx12Upscaler=dlss", "Dx12Upscaler=xess")).unwrap();
        sync(&bin, Mode::On, Card::Nvidia, None).unwrap();
        let ini = std::fs::read_to_string(bin.join(INI)).unwrap();
        assert!(ini.contains("Dx12Upscaler=xess") && ini.contains("FGOutput=nofg"));

        sync(&bin, Mode::Off, Card::Nvidia, None).unwrap();
        assert!(!bin.join(PROXY).exists() && !bin.join(MARK).exists());

        // someone else's dxgi.dll: never overwritten, never removed
        std::fs::write(bin.join(PROXY), b"theirs").unwrap();
        assert!(sync(&bin, Mode::On, Card::Nvidia, None).is_err());
        sync(&bin, Mode::Off, Card::Nvidia, None).unwrap();
        assert_eq!(std::fs::read(bin.join(PROXY)).unwrap(), b"theirs");

        // on without the package
        std::fs::remove_file(bin.join(PROXY)).unwrap();
        std::fs::remove_dir_all(bin.join(FOLDER)).unwrap();
        assert!(sync(&bin, Mode::On, Card::Nvidia, None).unwrap_err().contains("not installed"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_players_own_optiscaler_is_set_aside_and_put_back() {
        let root = std::env::temp_dir().join(format!("furrvi-opti-theirs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bin = root.join("bin");
        std::fs::create_dir_all(bin.join(FOLDER)).unwrap();
        std::fs::write(bin.join(FOLDER).join("OptiScaler.dll"), b"ours: OptiScaler 0.9.5").unwrap();
        std::fs::write(bin.join(FOLDER).join(INI), INI_TEXT).unwrap();
        // their manual install: OptiScaler.dll renamed dxgi.dll, their own ini
        std::fs::write(bin.join(PROXY), b"theirs: OptiScaler 0.9.4").unwrap();
        std::fs::write(bin.join(INI), "[Upscalers]\r\nDx12Upscaler=xess\r\n").unwrap();

        sync(&bin, Mode::XeFg, Card::Nvidia, None).unwrap();
        assert_eq!(std::fs::read(bin.join(PROXY)).unwrap(), b"ours: OptiScaler 0.9.5");
        assert_eq!(std::fs::read(bin.join(THEIRS)).unwrap(), b"theirs: OptiScaler 0.9.4");
        let ini = std::fs::read_to_string(bin.join(INI)).unwrap();
        assert!(ini.contains("Dx12Upscaler=xess") && ini.contains("FGOutput=xefg"), "their choices kept, ours added");

        // a pre-compile only takes ours out; the next start puts ours in again, theirs stays aside
        take_out(&bin).unwrap();
        assert!(!bin.join(PROXY).exists() && bin.join(THEIRS).exists());
        sync(&bin, Mode::On, Card::Nvidia, None).unwrap();
        assert_eq!(std::fs::read(bin.join(THEIRS)).unwrap(), b"theirs: OptiScaler 0.9.4");

        // off: theirs back exactly as it was
        sync(&bin, Mode::Off, Card::Nvidia, None).unwrap();
        assert_eq!(std::fs::read(bin.join(PROXY)).unwrap(), b"theirs: OptiScaler 0.9.4");
        assert_eq!(std::fs::read_to_string(bin.join(INI)).unwrap(), "[Upscalers]\r\nDx12Upscaler=xess\r\n");
        assert!(!bin.join(THEIRS).exists() && !bin.join(THEIR_INI).exists() && !bin.join(MARK).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The real package (FURRVI_OPTISCALER_PKG: the unpacked furrVI-astra-optiscaler zip) in a throw-away bin.
    #[test]
    fn real_package_gets_furrvis_keys() {
        let Some(pkg) = std::env::var_os("FURRVI_OPTISCALER_PKG").map(PathBuf::from) else { return };
        let root = std::env::temp_dir().join(format!("furrvi-opti-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bin = root.join("bin");
        std::fs::create_dir_all(bin.join(FOLDER)).unwrap();
        for e in std::fs::read_dir(&pkg).unwrap().flatten().filter(|e| e.path().is_file()) {
            std::fs::copy(e.path(), bin.join(FOLDER).join(e.file_name())).unwrap();
        }
        sync(&bin, Mode::XeFg, Card::Nvidia, None).unwrap();
        let ini = std::fs::read_to_string(bin.join(INI)).unwrap();
        let value = |sec: &str, key: &str| {
            let mut inside = false;
            ini.lines().find_map(|l| {
                let t = l.trim();
                if t.starts_with('[') {
                    inside = t == format!("[{sec}]");
                    return None;
                }
                (inside && !t.starts_with(';')).then(|| t.split_once('=')).flatten().filter(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string())
            })
        };
        for (s, k, v) in [("Upscalers", "Dx12Upscaler", "dlss"), ("FrameGen", "Enabled", "true"), ("FrameGen", "FGInput", "dlssg"), ("FrameGen", "FGOutput", "xefg"), ("Spoofing", "Dxgi", "false"), ("Menu", "OverlayMenu", "true"), ("Libraries", "OptiDllPath", "optiscaler"), ("Hotfix", "CheckForUpdate", "false")] {
            assert_eq!(value(s, k).as_deref(), Some(v), "{s}/{k}");
        }
        // every other section's Enabled stays auto, and nothing else moved
        assert_eq!(value("OutputScaling", "Enabled").as_deref(), Some("auto"));
        assert_eq!(value("CAS", "Enabled").as_deref(), Some("auto"));
        let before = std::fs::read_to_string(pkg.join(INI)).unwrap();
        assert_eq!(before.lines().count(), ini.lines().count(), "keys replaced in place, none added");
        assert_eq!(std::fs::read(bin.join(PROXY)).unwrap(), std::fs::read(pkg.join("OptiScaler.dll")).unwrap());
        sync(&bin, Mode::Off, Card::Nvidia, None).unwrap();
        assert!(!bin.join(PROXY).exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}

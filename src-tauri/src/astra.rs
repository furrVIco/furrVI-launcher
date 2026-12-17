//! ASTRA: the larp build (github.com/gamingwithhomie/larp, a separate VIctory fork) as its own card beside MAX.
//! Started like `GTA\larp\Play-Larp.ps1`: `larp.exe run <game exe> --execute --console <console>` with the LARP_*
//! settings in the environment (larp reads them over its own settings.ini), its console output in `<root>\logs`.
//!
//! Pre-compile (Tools, key "astra") runs the same start with `LARP_PRECOMPILE=1` (FurrVI's switch in the local larp
//! build): larp makes every pipeline its earlier runs listed, as it does at a start while it holds the title at its
//! menu, writes them to its cache and exits. A later start then finds them on disk.
//!
//! Download: releases of furrVIco/furrVI-astra, a zip with `bin\larp.exe` (and `bin\D3D12\D3D12Core.dll`, the
//! build's `shader-replace\` beside `bin\`), unpacked into `<builds folder>\astra` (else %LOCALAPPDATA%\FurrVI\astra).

use crate::commands::AppState;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tauri::State;

pub const SHADER_KEY: &str = "astra";
pub const REPO_ASTRA: &str = "furrVIco/furrVI-astra";
/// POTATO: larp tuned for RTX 30-series and other cards that run out of GPU time or video memory, ray tracing kept.
pub const POTATO_KEY: &str = "potato";
pub const REPO_POTATO: &str = "furrVIco/furrvi-potato";
const ASTRA_MARKER: &str = "furrvi-build.json";

/// The larp cards: ASTRA, and POTATO (its own build, folder, settings and picks, the same code).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edition {
    #[default]
    Astra,
    Potato,
}

impl Edition {
    pub const ALL: [Edition; 2] = [Edition::Astra, Edition::Potato];

    /// The command's `edition` argument: "potato", else ASTRA.
    pub fn of(s: Option<&str>) -> Self {
        if s.is_some_and(|s| s.trim().eq_ignore_ascii_case(POTATO_KEY)) { Edition::Potato } else { Edition::Astra }
    }
    /// Its shader key, log prefix and folder name.
    pub fn key(self) -> &'static str {
        match self {
            Edition::Astra => SHADER_KEY,
            Edition::Potato => POTATO_KEY,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Edition::Astra => "ASTRA",
            Edition::Potato => "POTATO",
        }
    }
    pub fn repo(self) -> &'static str {
        match self {
            Edition::Astra => REPO_ASTRA,
            Edition::Potato => REPO_POTATO,
        }
    }
    fn idx(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    /// larp.exe (empty: `<GTA>\larp\target\release\larp.exe`, or a custom build's)
    pub exe: String,
    /// the game's game_scarlett_master.exe (empty: the package folder's)
    pub game_exe: String,
    /// cache, data (saves) and logs (empty: `<GTA>\larp-run` if there, else %LOCALAPPDATA%\FurrVI\astra)
    pub root: String,
    /// the Home page's chosen card
    pub selected: bool,
    /// LARP_RT: host ray tracing
    pub rt: bool,
    /// LARP_FRAME_GENERATION=2x (DLSS frame generation); `frame_generation` wins when set
    pub frame_gen: bool,
    /// LARP_FRAME_GENERATION: off, 2x, 3x or 4x (empty: `frame_gen`'s 2x / off)
    pub frame_generation: String,
    /// LARP_FRAME_GENERATOR: dlss, fsr, mvfg (larp's own, any card, up to 4x) or ditto (DittoSR's, 2x)
    pub frame_generator: String,
    /// LARP_UPSCALER: dlss, fsr, dittosr or off
    pub upscaler: String,
    /// DittoSR's `sharpness` in `bin\dittosr\dittosr.ini`, 0 to 1 (empty: 0.6)
    pub ditto_sharpness: String,
    /// DittoSR's `frame_weight`, 0.25 to 4 (empty: 2.0): lower steadier, higher crisper in motion
    pub ditto_frame_weight: String,
    /// LARP_REFLEX: off, on or boost
    pub reflex: String,
    /// LARP_CONTROLS: mnk, pad or auto
    pub controls: String,
    /// set once `controls` has been moved off the old `mnk` default: `auto` lets the prompts follow the device in hand
    /// (a file without it still has the old default)
    #[serde(default)]
    pub controls_auto: bool,
    /// LARP_SHARPENING: 0 to 1 (empty: larp's)
    pub sharpening: String,
    /// LARP_HDR=1
    pub hdr: bool,
    /// --console: series-s or series-x
    pub console: String,
    /// LARP_RESOLUTION
    pub resolution: String,
    /// LARP_UPSCALER_SCALE (DLSS render scale; 0.667 = Quality)
    pub upscaler_scale: String,
    /// LARP_FRAME_RATE: 30, 40 or 60
    pub frame_rate: u32,
    /// More larp settings for a start, `LARP_NAME=value` separated by `;` or new lines (test runs such as
    /// LARP_RT_WHOLE=1); only LARP_ names, and they win over the ones above. Not used by pre-compile.
    pub extra_env: String,
    /// The version of FurrVI's untested-setting picks ([`PICKS`]) already put into larp's settings.ini
    pub untested_picks: u32,
    /// Pre-compile by itself, in the background, when the ASTRA build changes ([`spawn_auto_precompile`])
    pub auto_precompile: bool,
    /// LARP_TEXTURE_DETAIL: full, 1 level down or 2 levels down (empty: larp's F10 value). Each level takes about
    /// three quarters off the nearest textures' video memory.
    pub texture_detail: String,
    /// Limit frame-time spikes: a pipeline still compiling in play waits at most 8 ms a frame (its draws skipped
    /// meanwhile) and a quad-mask variant runs with its whole pipeline, instead of the game's thread waiting 0.3-3 s
    /// (LARP_PIPELINE_WAIT_MS=8, LARP_PIPELINE_WAIT_MULTI_DROP=1, LARP_QUAD_NO_WAIT=1).
    pub limit_spikes: bool,
    /// LARP_DISPLAY_MODE: windowed, borderless or fullscreen (empty: larp's F10 value). larp has no exclusive mode:
    /// fullscreen is a borderless window covering the monitor, as borderless is.
    pub display_mode: String,
    /// OptiScaler beside larp.exe ([`crate::optiscaler`]): off, on (its upscaler, larp's frame generation), xefg or
    /// fsrfg (its frame generation, Intel's or AMD's). Empty: off.
    pub optiscaler: String,
    /// DLSS 5 neural rendering ([`dlss5_dir`]): LARP_DLSS_NR=1 and the model's folder as LARP_DLSS_NR_PATH, on NVIDIA
    /// RTX in ASTRA builds that have it (larpcity/larp #3157). A pass on every real frame: it changes the look and
    /// costs fps.
    pub dlss5: bool,
    /// The part of the output's size DLSS 5 runs at (`scale` in larp's dlss5.ini): 1.0, 0.75, 0.67 or 0.5. Empty:
    /// larp's (F10 → DLSS 5).
    pub dlss5_scale: String,
    /// -skipToIIS after `--`: the title's intro scenes play at 100× (Vodka's "Skip Intro Movies")
    pub skip_intro: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            exe: String::new(),
            game_exe: String::new(),
            root: String::new(),
            selected: false,
            rt: true,
            frame_gen: true,
            frame_generation: "2x".into(),
            frame_generator: "dlss".into(),
            upscaler: "dlss".into(),
            ditto_sharpness: String::new(),
            ditto_frame_weight: String::new(),
            reflex: "on".into(),
            controls: "auto".into(),
            controls_auto: true,
            sharpening: String::new(),
            hdr: false,
            console: "series-s".into(),
            resolution: "1920x1080".into(),
            upscaler_scale: "0.667".into(),
            frame_rate: 60,
            extra_env: String::new(),
            untested_picks: 0,
            auto_precompile: false,
            texture_detail: String::new(),
            limit_spikes: false,
            display_mode: String::new(),
            optiscaler: String::new(),
            dlss5: false,
            dlss5_scale: String::new(),
            skip_intro: false,
        }
    }
}

impl Prefs {
    /// A card's first settings: POTATO's are for RTX 30-series cards (no DLSS frame generation, 8-12 GB): ray tracing
    /// on, DLSS Performance (half the pixels of 1080p), frame generation off (from 15-25 real fps any frame generator
    /// leaves trails behind moving things; turn on FSR 2x in Options once the real fps is near 40).
    pub fn for_edition(ed: Edition) -> Self {
        match ed {
            Edition::Astra => Self::default(),
            Edition::Potato => Self {
                rt: true,
                frame_gen: false,
                frame_generation: "off".into(),
                frame_generator: "fsr".into(),
                upscaler: "dlss".into(),
                upscaler_scale: "0.5".into(),
                reflex: "on".into(),
                console: "series-s".into(),
                resolution: "1920x1080".into(),
                frame_rate: 60,
                texture_detail: "1 level down".into(),
                limit_spikes: true,
                ..Self::default()
            },
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    /// "astra" or "potato"
    pub edition: &'static str,
    pub prefs: Prefs,
    pub exe: String,
    pub game_exe: String,
    pub root: String,
    pub exe_ok: bool,
    pub game_ok: bool,
    /// D3D12\D3D12Core.dll (Agility SDK) next to larp.exe: without it larp gets no D3D12 device
    pub agility_ok: bool,
    /// the Streamline folder with nvngx_dlss.dll / nvngx_dlssg.dll larp gets as LARP_DLSS_PATH
    pub dlss_dir: Option<String>,
    /// ASTRA as downloaded (github.com/furrVIco/furrVI-astra): its folder, the release there, a download in progress
    pub astra_dir: Option<String>,
    pub astra_version: Option<String>,
    pub astra_job: Option<crate::darner::MaxJob>,
    /// AMD's FidelityFX runtime beside larp.exe (`binsr`, in releases from v1.0.2): FSR, and frame generation on
    /// cards without DLSS's (RTX 30 and older), where larp picks FSR's by itself
    pub fsr_ok: bool,
    /// whether the card has DLSS frame generation (RTX 40 / 50); None before the hardware is read
    pub dlss_fg_card: Option<bool>,
    /// the FSR runtime's download (by itself on such cards, or from the button)
    pub fsr_job: Option<crate::darner::MaxJob>,
    /// DittoSR's DLL in `bin\dittosr` beside larp.exe: the `dittosr` upscaler and the `ditto` frame generator
    pub ditto_ok: bool,
    /// the frame generator files' download (FSR runtime and DittoSR, from the button)
    pub ditto_job: Option<crate::darner::MaxJob>,
    /// OptiScaler's package in `bin\optiscaler` beside larp.exe
    pub optiscaler_ok: bool,
    /// its download, from the button
    pub optiscaler_job: Option<crate::darner::MaxJob>,
    /// larp.exe has DLSS 5 (its LARP_DLSS_NR switch is in the program)
    pub dlss5_code: bool,
    /// the DLSS 5 model (`nvngx_dlssnr.dll`) in `dlssnr` beside larp.exe, and which build it is where the launcher put it
    pub dlss5_ok: bool,
    pub dlss5_build: Option<String>,
    /// the card's RTX generation (20 / 30 / 40 / 50); None where it is not an RTX card or not read yet
    pub rtx_generation: Option<u32>,
}

/// `<builds folder>\astra`, else `%LOCALAPPDATA%\FurrVI\astra`.
pub fn astra_dir(cfg: &crate::config::AppConfig) -> Option<PathBuf> {
    edition_dir(cfg, Edition::Astra)
}

/// `<builds folder>\<astra|potato>`, else `%LOCALAPPDATA%\FurrVI\<astra|potato>`.
pub fn edition_dir(cfg: &crate::config::AppConfig, ed: Edition) -> Option<PathBuf> {
    cfg.paths
        .builds_dir
        .as_deref()
        .filter(|b| !b.trim().is_empty())
        .map(|b| Path::new(b).join(ed.key()))
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("FurrVI").join(ed.key())))
}

/// AMD's FidelityFX runtime ASTRA's release carries beside larp.exe (`binsr`).
fn fsr_dir(exe: &Path) -> Option<PathBuf> {
    let here = exe.parent()?;
    // (a larp release's bin\fsr when this is FurrVI's build of it in bin\furrvi-menu)
    [here.join("fsr"), here.parent().map(|d| d.join("fsr")).unwrap_or_default()].into_iter().find(|d| d.join("amd_fidelityfx_loader_dx12.dll").is_file())
}

/// DittoSR beside larp.exe (`bin\dittosr`, from the frame generator files' download): its `amd_fidelityfx_dx12.dll`.
fn ditto_dir(exe: &Path) -> Option<PathBuf> {
    let here = exe.parent()?;
    [here.join("dittosr"), here.parent().map(|d| d.join("dittosr")).unwrap_or_default()]
        .into_iter()
        .find(|d| d.join("amd_fidelityfx_dx12.dll").is_file())
}

fn astra_version(dir: &Path) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join(ASTRA_MARKER)).ok()?).ok()?;
    v.get("tag").and_then(|t| t.as_str()).map(str::to_owned)
}

fn prefs_path(config_dir: &Path, ed: Edition) -> PathBuf {
    config_dir.join(format!("{}.json", ed.key()))
}

pub fn load(config_dir: &Path, ed: Edition) -> Prefs {
    let mut p: Prefs =
        std::fs::read_to_string(prefs_path(config_dir, ed)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| Prefs::for_edition(ed));
    // once: the old mouse-and-keyboard default becomes automatic, so a controller gets its own button prompts
    if !p.controls_auto {
        if p.controls.trim() == "mnk" {
            p.controls = "auto".into();
        }
        p.controls_auto = true;
    }
    p
}

pub(crate) fn store(config_dir: &Path, ed: Edition, p: &Prefs) -> Result<(), String> {
    std::fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
    std::fs::write(prefs_path(config_dir, ed), serde_json::to_string_pretty(p).unwrap_or_default()).map_err(|e| e.to_string())
}

/// What a start uses: larp.exe, the game exe and the root folder (cache, data, logs).
pub struct Resolved {
    pub exe: PathBuf,
    pub game: PathBuf,
    pub root: PathBuf,
    pub gta_root: PathBuf,
}

pub fn resolved(p: &Prefs, cfg: &crate::config::AppConfig, ed: Edition) -> Resolved {
    let layout = crate::commands::layout_from(cfg);
    let gta = layout.gta_root.clone();
    let game = if p.game_exe.trim().is_empty() { layout.package_dir.join("game_scarlett_master.exe") } else { PathBuf::from(p.game_exe.trim()) };
    if ed == Edition::Potato {
        // POTATO plays only its own build (downloaded, or Locate…), never ASTRA's or a local larp, in its own folder
        let dir = edition_dir(cfg, ed).unwrap_or_default();
        let exe = if p.exe.trim().is_empty() {
            [dir.join("bin").join("larp.exe"), dir.join("larp.exe")].into_iter().find(|x| x.is_file()).unwrap_or_else(|| dir.join("bin").join("larp.exe"))
        } else {
            PathBuf::from(p.exe.trim())
        };
        let root = if p.root.trim().is_empty() { dir.join("run") } else { PathBuf::from(p.root.trim()) };
        return Resolved { exe, game, root, gta_root: gta };
    }
    let exe = if !p.exe.trim().is_empty() {
        PathBuf::from(p.exe.trim())
    } else {
        // ASTRA as downloaded first (as MAX does), then a local larp build
        let mut dirs: Vec<PathBuf> = astra_dir(cfg).into_iter().collect();
        dirs.push(gta.join("larp"));
        dirs.extend(cfg.custom_builds.iter().map(|b| PathBuf::from(&b.dir)));
        dirs.iter()
            .flat_map(|d| [d.join("target").join("release").join("larp.exe"), d.join("bin").join("larp.exe"), d.join("larp.exe")])
            .find(|x| x.is_file())
            .unwrap_or_else(|| gta.join(r"larp\target\release\larp.exe"))
    };
    let root = if !p.root.trim().is_empty() {
        PathBuf::from(p.root.trim())
    } else if gta.join("larp-run").is_dir() {
        gta.join("larp-run")
    } else {
        astra_dir(cfg).unwrap_or_default().join("run")
    };
    Resolved { exe, game, root, gta_root: gta }
}

/// A folder with nvngx_dlss.dll (and the frame generation model): HIGH's Streamline, as downloaded or built here.
fn dlss_dir(cfg: &crate::config::AppConfig, gta: &Path, exe: &Path) -> Option<PathBuf> {
    // the release's own (bin\streamline beside larp.exe) first
    // (bin\dlss in larp's own releases)
    let mut dirs: Vec<PathBuf> = exe.parent().map(|d| [d.join("streamline"), d.join("dlss")]).into_iter().flatten().collect();
    dirs.extend(exe.parent().and_then(Path::parent).map(|d| d.join("dlss")));
    dirs.extend(crate::tierbuild::downloaded(cfg, crate::config::Tier::High).into_iter().map(|d| d.join(r"bin\streamline")));
    // a downloaded ASTRA / POTATO carries the same Streamline: lets a hand-picked larp.exe (a dev build) find DLSS
    dirs.extend(Edition::ALL.into_iter().filter_map(|ed| edition_dir(cfg, ed)).map(|d| d.join(r"bin\streamline")));
    dirs.push(gta.join(r"FurrVI\release\out\furrVI-high\bin\streamline"));
    dirs.into_iter().find(|d| d.join("nvngx_dlss.dll").is_file())
}

fn agility_ok(exe: &Path) -> bool {
    exe.parent().is_some_and(|d| d.join(r"D3D12\D3D12Core.dll").is_file())
}

fn info(state: &AppState, ed: Edition) -> Info {
    let prefs = load(&state.config_dir, ed);
    let cfg = state.cfg.lock().unwrap().clone();
    let r = resolved(&prefs, &cfg, ed);
    let dir = edition_dir(&cfg, ed);
    // read before the literal: dlss_fg_card below holds the hardware lock to its end
    let rtx_generation = state.hw.lock().unwrap().as_ref().and_then(|h| h.gpu.as_ref()).and_then(|g| g.rtx_generation);
    Info {
        edition: ed.key(),
        astra_version: dir.as_deref().and_then(astra_version),
        astra_dir: dir.map(|d| d.display().to_string()),
        astra_job: ASTRA_JOB[ed.idx()].lock().unwrap().clone(),
        exe_ok: r.exe.is_file(),
        game_ok: r.game.is_file(),
        agility_ok: agility_ok(&r.exe),
        fsr_ok: fsr_dir(&r.exe).is_some(),
        fsr_job: FSR_JOB[ed.idx()].lock().unwrap().clone(),
        ditto_ok: ditto_dir(&r.exe).is_some(),
        ditto_job: DITTO_JOB[ed.idx()].lock().unwrap().clone(),
        optiscaler_ok: crate::optiscaler::dir(&r.exe).is_some(),
        optiscaler_job: OPTI_JOB[ed.idx()].lock().unwrap().clone(),
        dlss5_code: exe_has_dlss5(&r.exe),
        dlss5_ok: dlss5_dir(&r.exe).is_some(),
        dlss5_build: dlss5_dir(&r.exe).and_then(|d| std::fs::read_to_string(d.join(DLSS5_MARK)).ok()).map(|t| t.trim().to_string()),
        rtx_generation,
        dlss_fg_card: state.hw.lock().unwrap().as_ref().map(|h| crate::hardware::rules::capabilities(h, &cfg.hardware_overrides).smooth_motion),
        dlss_dir: dlss_dir(&cfg, &r.gta_root, &r.exe).map(|d| d.display().to_string()),
        exe: r.exe.display().to_string(),
        game_exe: r.game.display().to_string(),
        root: r.root.display().to_string(),
        prefs,
    }
}

#[tauri::command]
pub fn astra_get(state: State<AppState>, edition: Option<String>) -> Info {
    let ed = Edition::of(edition.as_deref());
    let i = info(&state, ed);
    // a card without DLSS frame generation gets AMD's FSR runtime by itself (once a session): nothing to click
    if i.dlss_fg_card == Some(false) && !i.fsr_ok && i.exe_ok && !FSR_TRIED[ed.idx()].swap(true, std::sync::atomic::Ordering::SeqCst) && start_fsr(&state, ed).is_ok() {
        return info(&state, ed);
    }
    i
}

// ---- FSR frame generation: AMD's FidelityFX runtime, for cards without DLSS frame generation ----------------

/// The runtime's zip (AMD FidelityFX SDK v2.4.0's signed DLLs and AMD's licence, flat) on a prerelease of
/// furrVI-astra of its own, so it is never the latest ASTRA build. It goes into `bin\fsr` beside larp.exe.
const FSR_URL: &str = "https://github.com/furrVIco/furrVI-astra/releases/download/fsr-2.4.0/furrVI-astra-fsr-2.4.0.zip";
type JobSlot = std::sync::Mutex<Option<crate::darner::MaxJob>>;
/// One per [`Edition`] (its files go beside its own larp.exe).
static FSR_JOB: [JobSlot; 2] = [std::sync::Mutex::new(None), std::sync::Mutex::new(None)];
static FSR_TRIED: [std::sync::atomic::AtomicBool; 2] = [std::sync::atomic::AtomicBool::new(false), std::sync::atomic::AtomicBool::new(false)];

fn set_fsr_job(ed: Edition, f: impl FnOnce(&mut crate::darner::MaxJob)) {
    let mut g = FSR_JOB[ed.idx()].lock().unwrap();
    f(g.get_or_insert_with(Default::default));
}

/// Starts the runtime's download in the background (Info.fsrJob shows how it goes).
fn start_fsr(state: &AppState, ed: Edition) -> Result<(), String> {
    if FSR_JOB[ed.idx()].lock().unwrap().as_ref().is_some_and(|j| j.running) {
        return Ok(());
    }
    let exe = {
        let cfg = state.cfg.lock().unwrap().clone();
        resolved(&load(&state.config_dir, ed), &cfg, ed).exe
    };
    if !exe.is_file() {
        return Err(format!("{} is not installed yet.", ed.label()));
    }
    if crate::processes::list_game_processes().iter().any(|p| p.name.eq_ignore_ascii_case("larp.exe")) {
        return Err("Close the game first.".into());
    }
    *FSR_JOB[ed.idx()].lock().unwrap() = Some(crate::darner::MaxJob { running: true, message: "Downloading FSR frame generation…".into(), ..Default::default() });
    std::thread::spawn(move || {
        let r = install_fsr(&exe, ed);
        set_fsr_job(ed, |j| {
            j.running = false;
            match r {
                Ok(m) => j.message = m,
                Err(e) => {
                    j.failed = true;
                    j.message = e;
                }
            }
        });
    });
    Ok(())
}

fn install_fsr(exe: &Path, ed: Edition) -> Result<String, String> {
    install_runtime(exe, FSR_URL, "fsr", "amd_fidelityfx_loader_dx12.dll", &|f| set_fsr_job(ed, f))?;
    Ok(format!("FSR frame generation installed: {} uses it when frame generation is on.", ed.label()))
}

/// Downloads `url` (a flat zip) and puts it in `bin\<folder>` beside larp.exe in one move, once `must_have` is in it.
fn install_runtime(exe: &Path, url: &str, folder: &str, must_have: &str, job: &dyn Fn(&dyn Fn(&mut crate::darner::MaxJob))) -> Result<(), String> {
    use std::io::{Read, Write};
    let bin = exe.parent().ok_or("larp.exe has no folder.")?;
    let resp = crate::tierbuild::agent()?.get(url).timeout(std::time::Duration::from_secs(1800)).call().map_err(|e| format!("Download failed: {e}"))?;
    let size: u64 = resp.header("Content-Length").and_then(|s| s.parse().ok()).unwrap_or(0);
    job(&|j| {
        j.total = size;
        j.received = 0;
    });
    let zip = bin.join(format!(".{folder}-download.zip"));
    let mut reader = resp.into_reader();
    let mut out = std::fs::File::create(&zip).map_err(|e| format!("Cannot write {}: {e}", zip.display()))?;
    let (mut buf, mut got) = (vec![0u8; 1 << 20], 0u64);
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        job(&|j| j.received = got);
    }
    drop(out);
    if size > 0 && got != size {
        let _ = std::fs::remove_file(&zip);
        return Err(format!("The download stopped early ({got} of {size} bytes)."));
    }
    // unpacked beside, then put in place in one move: larp never sees half a folder
    let staging = bin.join(format!(".{folder}.new"));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let mut tar = Command::new(crate::tierbuild::tar_exe());
    tar.arg("-xf").arg(&zip).arg("-C").arg(&staging).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        tar.creation_flags(0x0800_0000);
    }
    let o = tar.output().map_err(|e| format!("Could not start tar: {e}"));
    let _ = std::fs::remove_file(&zip);
    let o = o?;
    if !o.status.success() || !staging.join(must_have).is_file() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("Unpacking {folder} failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    let dir = bin.join(folder);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&staging, &dir).map_err(|e| format!("Cannot place {}: {e}", dir.display()))?;
    Ok(())
}

// ---- DittoSR (MIT, github.com/Vancete/DittoSR): the `dittosr` upscaler and the `ditto` frame generator ----------

/// DittoSR 0.7.0's DX12 provider (`amd_fidelityfx_dx12.dll`), its dittosr.ini, LICENSE, THIRD-PARTY-NOTICES.md and
/// licenses\, flat, on a prerelease of furrVI-astra of its own (never the latest ASTRA build). Goes into `bin\dittosr`.
const DITTO_URL: &str = "https://github.com/furrVIco/furrVI-astra/releases/download/dittosr-0.7.0/furrVI-astra-dittosr-0.7.0.zip";
static DITTO_JOB: [JobSlot; 2] = [std::sync::Mutex::new(None), std::sync::Mutex::new(None)];

fn set_ditto_job(ed: Edition, f: &dyn Fn(&mut crate::darner::MaxJob)) {
    let mut g = DITTO_JOB[ed.idx()].lock().unwrap();
    f(g.get_or_insert_with(Default::default));
}

/// Every frame generator's files, from the button in ASTRA's options: AMD's FSR runtime (if missing) and DittoSR.
/// MVFG is larp's own and needs none. Info.dittoJob shows how it goes.
#[tauri::command]
pub fn astra_install_fg_files(state: State<AppState>, edition: Option<String>) -> Result<(), String> {
    let ed = Edition::of(edition.as_deref());
    if DITTO_JOB[ed.idx()].lock().unwrap().as_ref().is_some_and(|j| j.running) || FSR_JOB[ed.idx()].lock().unwrap().as_ref().is_some_and(|j| j.running) {
        return Ok(());
    }
    let exe = {
        let cfg = state.cfg.lock().unwrap().clone();
        resolved(&load(&state.config_dir, ed), &cfg, ed).exe
    };
    if !exe.is_file() {
        return Err(format!("{} is not installed yet.", ed.label()));
    }
    if crate::processes::list_game_processes().iter().any(|p| p.name.eq_ignore_ascii_case("larp.exe")) {
        return Err("Close the game first.".into());
    }
    *DITTO_JOB[ed.idx()].lock().unwrap() = Some(crate::darner::MaxJob { running: true, message: "Downloading frame generator files…".into(), ..Default::default() });
    std::thread::spawn(move || {
        let job = |f: &dyn Fn(&mut crate::darner::MaxJob)| set_ditto_job(ed, f);
        let r = (|| -> Result<String, String> {
            let mut done = Vec::new();
            if fsr_dir(&exe).is_none() {
                job(&|j| j.message = "Downloading AMD FSR…".into());
                install_runtime(&exe, FSR_URL, "fsr", "amd_fidelityfx_loader_dx12.dll", &job)?;
                done.push("AMD FSR");
            }
            job(&|j| j.message = "Downloading DittoSR…".into());
            install_runtime(&exe, DITTO_URL, "dittosr", "amd_fidelityfx_dx12.dll", &job)?;
            done.push("DittoSR");
            Ok(format!("{} installed. MVFG needs no files. Pick a frame generator and start {}.", done.join(" and "), ed.label()))
        })();
        job(&|j| {
            j.running = false;
            match &r {
                Ok(m) => j.message = m.clone(),
                Err(e) => {
                    j.failed = true;
                    j.message = e.clone();
                }
            }
        });
    });
    Ok(())
}

/// A number from the form within `lo..=hi`, else `default`, as DittoSR's ini writes it.
fn ini_number(v: &str, lo: f64, hi: f64, default: &str) -> String {
    match v.trim().parse::<f64>() {
        Ok(x) if (lo..=hi).contains(&x) => format!("{x}"),
        _ => default.to_string(),
    }
}

/// DittoSR's settings for larp, written at each start: its frame generation on (`frame_gen=1`: larp's `ditto`
/// generator), its own menu and keys off (F9 and F10 are larp's), the form's sharpness and frame weight.
fn write_ditto_ini(dir: &Path, p: &Prefs) -> std::io::Result<()> {
    let ini = format!(
        "; DittoSR settings for ASTRA: the FurrVI launcher writes this file at each start (change them in ASTRA's Options).\r\n\
         [dittosr]\r\n\
         version=0.7.0\r\n\
         enabled=1\r\n\
         sharpness={}\r\n\
         frame_weight={}\r\n\
         frame_gen=1\r\n\
         menu_key=0\r\n\
         reload_key=0\r\n\
         toggle_key=0\r\n\
         \r\n\
         [debug]\r\n\
         enabled=0\r\n\
         indicator=0\r\n",
        ini_number(&p.ditto_sharpness, 0.0, 1.0, "0.6"),
        ini_number(&p.ditto_frame_weight, 0.25, 4.0, "2.0"),
    );
    std::fs::write(dir.join("dittosr.ini"), ini)
}

// ---- OptiScaler (GPL-3.0, github.com/optiscaler/OptiScaler): see crate::optiscaler ---------------------------------

/// OptiScaler 0.9.5's DX12 files (OptiScaler.dll, its ini, fakenvapi, XeSS / XeFG / XeLL, FidelityFX, Nukem's
/// dlssg_to_fsr3), their licences and SOURCE.txt, flat, on a prerelease of furrVI-astra of its own. Goes into
/// `bin\optiscaler`.
const OPTI_URL: &str = "https://github.com/furrVIco/furrVI-astra/releases/download/optiscaler-0.9.5/furrVI-astra-optiscaler-0.9.5.zip";
static OPTI_JOB: [JobSlot; 2] = [std::sync::Mutex::new(None), std::sync::Mutex::new(None)];

fn set_opti_job(ed: Edition, f: &dyn Fn(&mut crate::darner::MaxJob)) {
    let mut g = OPTI_JOB[ed.idx()].lock().unwrap();
    f(g.get_or_insert_with(Default::default));
}

/// OptiScaler's download, from the button in the Graphics tab. Info.optiscalerJob shows how it goes.
#[tauri::command]
pub fn astra_install_optiscaler(state: State<AppState>, edition: Option<String>) -> Result<(), String> {
    let ed = Edition::of(edition.as_deref());
    if OPTI_JOB[ed.idx()].lock().unwrap().as_ref().is_some_and(|j| j.running) {
        return Ok(());
    }
    let exe = {
        let cfg = state.cfg.lock().unwrap().clone();
        resolved(&load(&state.config_dir, ed), &cfg, ed).exe
    };
    if !exe.is_file() {
        return Err(format!("{} is not installed yet.", ed.label()));
    }
    if crate::processes::list_game_processes().iter().any(|p| p.name.eq_ignore_ascii_case("larp.exe")) {
        return Err("Close the game first.".into());
    }
    *OPTI_JOB[ed.idx()].lock().unwrap() = Some(crate::darner::MaxJob { running: true, message: "Downloading OptiScaler…".into(), ..Default::default() });
    std::thread::spawn(move || {
        let job = |f: &dyn Fn(&mut crate::darner::MaxJob)| set_opti_job(ed, f);
        let r = install_runtime(&exe, OPTI_URL, crate::optiscaler::FOLDER, "OptiScaler.dll", &job)
            .map(|()| format!("OptiScaler installed. {} starts with it while it is on; Insert opens its menu in game.", ed.label()));
        job(&|j| {
            j.running = false;
            match &r {
                Ok(m) => j.message = m.clone(),
                Err(e) => {
                    j.failed = true;
                    j.message = e.clone();
                }
            }
        });
    });
    Ok(())
}

// ---- DLSS 5 neural rendering (larpcity/larp #3157, #3190, #5231 in ASTRA builds that have them) --------------------
//
// The model (`nvngx_dlssnr.dll`): the launcher downloads the openNR FP16 build from furrVIco/furrVI-nr (user's decision,
// 2026-12-13) or takes the player's own copy, and installs it only when its SHA-256 is one of the builds larp accepts. NVIDIA's own (from RTX Remix 1.6)
// runs on RTX 50; openNR's FP16 builds (github.com/clshortfuse/openNR, made locally from NVIDIA's) on RTX 40 and older.

/// The model's folder beside larp.exe.
const DLSS5_FOLDER: &str = "dlssnr";
const DLSS5_DLL: &str = "nvngx_dlssnr.dll";
/// Which build the launcher put there (a line of text), beside the DLL.
const DLSS5_MARK: &str = "furrvi-build.txt";
/// The model the "Download DLSS 5" button gets: openNR FP16 310.9.16 (runs on RTX 20 to 50), hosted by FurrVI.
const DLSS5_URL: &str = "https://github.com/furrVIco/furrVI-nr/releases/download/v1/nvngx_dlssnr.dll";
const DLSS5_URL_SHA: &str = "cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed";

/// The builds larp's DLSS 5 accepts (`dlssnr::runtime`): SHA-256, what it is, whether it needs an RTX 50.
const DLSS5_BUILDS: [(&str, &str, bool); 3] = [
    ("2bc19bc09a7b89dd44f73e2ac0108fcc586e2154bdd0830f242f4f040e28789f", "NVIDIA 310.9.16 (RTX 50)", true),
    ("cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed", "openNR FP16 310.9.16 (RTX 40 and older)", false),
    ("e67dee209320cdafe0e93e45675d7aa34323a53acc57a72b2e40a181581c989a", "openNR FP16 310.8 (RTX 40 and older)", false),
];

/// `dlssnr` beside larp.exe (or beside its folder, as in releases' `bin`), where the model is.
fn dlss5_dir(exe: &Path) -> Option<PathBuf> {
    let here = exe.parent()?;
    [here.join(DLSS5_FOLDER), here.parent().map(|d| d.join(DLSS5_FOLDER)).unwrap_or_default()]
        .into_iter()
        .find(|d| d.join(DLSS5_DLL).is_file())
}

/// Whether larp.exe has DLSS 5: its switch's name is in the program. Read once per file and time it was written.
fn exe_has_dlss5(exe: &Path) -> bool {
    static SEEN: std::sync::Mutex<Option<(PathBuf, std::time::SystemTime, bool)>> = std::sync::Mutex::new(None);
    let Some(when) = exe.metadata().and_then(|m| m.modified()).ok() else { return false };
    let mut seen = SEEN.lock().unwrap();
    if let Some((p, w, has)) = seen.as_ref() {
        if p == exe && *w == when {
            return *has;
        }
    }
    let has = std::fs::read(exe).is_ok_and(|b| b.windows(17).any(|w| w == b"LARP_DLSS_NR_PATH"));
    *seen = Some((exe.to_path_buf(), when, has));
    has
}

/// The build a model file is, by its SHA-256: its name and whether it needs an RTX 50.
fn dlss5_build(bytes: &[u8]) -> Option<(&'static str, bool)> {
    use sha2::{Digest, Sha256};
    let hash: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    DLSS5_BUILDS.iter().find(|(h, _, _)| *h == hash).map(|(_, name, rtx50)| (*name, *rtx50))
}

/// Takes the player's `nvngx_dlssnr.dll` (from the button in the Graphics tab) into `dlssnr` beside larp.exe, when it
/// is a build larp accepts and the card can run it.
#[tauri::command]
pub async fn astra_install_dlss5(state: State<'_, AppState>, path: String, edition: Option<String>) -> Result<String, String> {
    let (exe, generation) = dlss5_target(&state, edition.as_deref())?;
    tauri::async_runtime::spawn_blocking(move || install_dlss5(&exe, Path::new(&path), generation))
        .await
        .map_err(|e| e.to_string())?
}

/// Downloads the DLSS 5 model from FurrVI's own release (checked by SHA-256) and installs it beside larp.exe: the
/// one-click route of the Graphics tab's button.
#[tauri::command]
pub async fn astra_download_dlss5(state: State<'_, AppState>, edition: Option<String>) -> Result<String, String> {
    let (exe, generation) = dlss5_target(&state, edition.as_deref())?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = exe.parent().ok_or("larp.exe has no folder")?.join(DLSS5_FOLDER);
        std::fs::create_dir_all(&dir).map_err(|e| format!("Could not make {}: {e}", dir.display()))?;
        let part = dir.join("nvngx_dlssnr.dll.download");
        let got = fetch_checked(DLSS5_URL, DLSS5_URL_SHA, &part);
        let done = got.and_then(|()| install_dlss5(&exe, &part, generation));
        let _ = std::fs::remove_file(&part);
        done
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `url` streamed into `to`, refused unless its SHA-256 is `sha256`.
fn fetch_checked(url: &str, sha256: &str, to: &Path) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    let resp = crate::tierbuild::agent()?.get(url).call().map_err(|e| match e {
        ureq::Error::Status(404, _) => "The DLSS 5 download isn't available right now. Try again later.".to_string(),
        e => format!("DLSS 5 download failed: {e}"),
    })?;
    let mut reader = resp.into_reader().take(1 << 30);
    let mut file = std::fs::File::create(to).map_err(|e| format!("Could not write {}: {e}", to.display()))?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("DLSS 5 download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| format!("Could not write {}: {e}", to.display()))?;
    }
    file.flush().map_err(|e| e.to_string())?;
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got != sha256 {
        return Err("The DLSS 5 download is damaged (checksum). Try again.".into());
    }
    Ok(())
}

/// The edition's larp.exe and the card's RTX generation, when the model may go in now (installed, game closed).
fn dlss5_target(state: &State<'_, AppState>, edition: Option<&str>) -> Result<(PathBuf, Option<u32>), String> {
    let ed = Edition::of(edition);
    let exe = {
        let cfg = state.cfg.lock().unwrap().clone();
        resolved(&load(&state.config_dir, ed), &cfg, ed).exe
    };
    if !exe.is_file() {
        return Err(format!("{} is not installed yet.", ed.label()));
    }
    if crate::processes::list_game_processes().iter().any(|p| p.name.eq_ignore_ascii_case("larp.exe")) {
        return Err("Close the game first.".into());
    }
    let generation = state.hardware().gpu.as_ref().and_then(|g| g.rtx_generation);
    Ok((exe, generation))
}

fn install_dlss5(exe: &Path, file: &Path, generation: Option<u32>) -> Result<String, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("Could not read {}: {e}", file.display()))?;
    let Some((name, rtx50)) = dlss5_build(&bytes) else {
        return Err("This is not a DLSS 5 model build larp accepts. Pick NVIDIA's nvngx_dlssnr.dll 310.9.16 (RTX 50) or an \
                    openNR FP16 build of it (RTX 40 and older)."
            .into());
    };
    if rtx50 && generation.is_some_and(|g| g < 50) {
        return Err(format!("{name} runs only on RTX 50 cards. On RTX {generation} cards use an openNR FP16 build.", generation = generation.unwrap_or(0)));
    }
    let dir = exe.parent().ok_or("larp.exe has no folder")?.join(DLSS5_FOLDER);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not make {}: {e}", dir.display()))?;
    let target = dir.join(DLSS5_DLL);
    let same = std::fs::canonicalize(file).ok().zip(std::fs::canonicalize(&target).ok()).is_some_and(|(a, b)| a == b);
    if !same {
        std::fs::write(&target, &bytes).map_err(|e| format!("Could not write {}: {e}", target.display()))?;
    }
    std::fs::write(dir.join(DLSS5_MARK), name).map_err(|e| e.to_string())?;
    Ok(format!("DLSS 5 model installed: {name}. Turn DLSS 5 on to use it."))
}

/// DLSS 5's `scale` for larp's dlss5.ini beside settings.ini: the launcher's own line (marked by the comment before
/// it) is replaced or taken out; the player's lines are left as they are. With no settings.ini yet (larp writes it at
/// its first start) nothing is written.
fn write_dlss5_scale(root: &Path, scale: Option<&str>) -> Result<(), String> {
    const MARK: &str = "# FurrVI launcher: DLSS 5 scale (ASTRA Options)";
    let Some(ini) = settings_ini(&root.join("data")).map(|s| s.with_file_name("dlss5.ini")) else { return Ok(()) };
    let text = std::fs::read_to_string(&ini).unwrap_or_default();
    if scale.is_none() && !text.contains(MARK) {
        return Ok(());
    }
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<String> = Vec::new();
    let mut skip = false;
    for line in text.lines() {
        if skip {
            skip = false;
            continue;
        }
        if line.trim() == MARK {
            skip = true;
            continue;
        }
        out.push(line.to_string());
    }
    if let Some(s) = scale {
        // after the last line, so it wins over a `scale` the player left above
        if out.is_empty() {
            out.push("[dlss5]".into());
        }
        out.push(MARK.into());
        out.push(format!("scale = {s}"));
    }
    let mut new = out.join(nl);
    new.push_str(nl);
    if new != text {
        std::fs::write(&ini, new).map_err(|e| format!("Could not write {}: {e}", ini.display()))?;
    }
    Ok(())
}

/// The FSR runtime's download, from the button in ASTRA's options.
#[tauri::command]
pub fn astra_install_fsr(state: State<AppState>, edition: Option<String>) -> Result<(), String> {
    start_fsr(&state, Edition::of(edition.as_deref()))
}

#[tauri::command]
pub fn astra_save(state: State<AppState>, prefs: Prefs, edition: Option<String>) -> Result<Info, String> {
    let ed = Edition::of(edition.as_deref());
    let mut p = prefs;
    if !matches!(p.console.as_str(), "series-s" | "series-x") {
        p.console = "series-s".into();
    }
    if !matches!(p.frame_rate, 30 | 40 | 60) {
        p.frame_rate = 60;
    }
    let pick = |v: &mut String, ok: &[&str], default: &str| {
        let t = v.trim().to_ascii_lowercase();
        *v = if ok.contains(&t.as_str()) { t } else { default.to_string() };
    };
    if p.frame_generation.trim().is_empty() {
        p.frame_generation = if p.frame_gen { "2x" } else { "off" }.into();
    }
    pick(&mut p.frame_generation, &["off", "2x", "3x", "4x"], "2x");
    p.frame_gen = p.frame_generation != "off";
    pick(&mut p.frame_generator, &["dlss", "fsr", "mvfg", "ditto"], "dlss");
    pick(&mut p.upscaler, &["dlss", "fsr", "dittosr", "off"], "dlss");
    p.ditto_sharpness = if p.ditto_sharpness.trim().is_empty() { String::new() } else { ini_number(&p.ditto_sharpness, 0.0, 1.0, "0.6") };
    p.ditto_frame_weight =
        if p.ditto_frame_weight.trim().is_empty() { String::new() } else { ini_number(&p.ditto_frame_weight, 0.25, 4.0, "2.0") };
    pick(&mut p.reflex, &["off", "on", "boost"], "on");
    pick(&mut p.texture_detail, &["", "full", "1 level down", "2 levels down"], "");
    pick(&mut p.display_mode, &["", "windowed", "borderless", "fullscreen"], "");
    pick(&mut p.optiscaler, &["", "off", "on", "xefg", "fsrfg"], "");
    pick(&mut p.dlss5_scale, &["", "1.0", "0.75", "0.67", "0.5"], "");
    pick(&mut p.controls, &["mnk", "pad", "auto"], "auto");
    p.controls_auto = true;
    if !p.sharpening.trim().is_empty() && p.sharpening.trim().parse::<f64>().map_or(true, |s| !(0.0..=1.0).contains(&s)) {
        p.sharpening.clear();
    }
    if p.upscaler_scale.trim().parse::<f64>().map_or(true, |s| !(0.3..=1.0).contains(&s)) {
        p.upscaler_scale = "0.667".into();
    }
    let res = p.resolution.trim().to_ascii_lowercase();
    if !res.split_once('x').is_some_and(|(w, h)| w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok()) {
        p.resolution = "1920x1080".into();
    }
    p.extra_env = extra_env(&p.extra_env).iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
    // the picks already put in are the launcher's to know, not the form's
    p.untested_picks = load(&state.config_dir, ed).untested_picks;
    store(&state.config_dir, ed, &p)?;
    // one card is chosen on Home: choosing this one lets the other larp card go
    if p.selected {
        for other in Edition::ALL.into_iter().filter(|o| *o != ed) {
            let mut q = load(&state.config_dir, other);
            if q.selected {
                q.selected = false;
                let _ = store(&state.config_dir, other, &q);
            }
        }
    }
    Ok(info(&state, ed))
}

// ---- larp's untested settings: the `[untested]` section of `<root>\data\<title id>\settings.ini` -----------------

/// One of larp's untested settings, as its settings.ini describes it: `; Label. Description.`, `; Values: a, b. When.`
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Untested {
    pub key: String,
    pub label: String,
    pub desc: String,
    pub values: Vec<String>,
    pub value: String,
    pub when: String,
    /// FurrVI's pick for it ([`PICKS`]), if any
    pub pick: Option<String>,
    /// the F10 page (and file section) it is on: "picture" or "untested"
    pub section: String,
}

/// `[picture]` settings the launcher sets itself (LARP_* from the form above, which win over the file): not listed.
const LAUNCHER_SETS: &[&str] =
    &["resolution", "frame_rate", "upscaler", "upscaler_mode", "upscaler_sharpening", "frame_generation", "frame_generator", "reflex"];

/// The file section a line opens, if it is one of the two F10 pages the launcher lists.
fn page_of(section: &str) -> Option<&'static str> {
    ["picture", "untested"].into_iter().find(|p| section.trim().eq_ignore_ascii_case(&format!("[{p}]")))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UntestedList {
    /// settings.ini read (none before larp's first start: it writes the file)
    pub path: Option<String>,
    pub items: Vec<Untested>,
}

/// larp's settings.ini under a data folder (`<data>\<title id>\settings.ini`), the newest if there are several.
pub(crate) fn settings_ini(data: &Path) -> Option<PathBuf> {
    std::fs::read_dir(data)
        .ok()?
        .flatten()
        .map(|d| d.path().join("settings.ini"))
        .filter(|f| f.is_file())
        .max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok())
}

fn is_section(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('[') && t.ends_with(']')
}

fn parse_untested(text: &str) -> Vec<Untested> {
    parse_untested_for(text, PICKS)
}

/// The listed settings, each with `picks`' value for it (the card's FurrVI pick) if any.
pub(crate) fn parse_untested_for(text: &str, picks: &[(&str, &str)]) -> Vec<Untested> {
    let (mut page, mut notes, mut items) = (None, Vec::<String>::new(), Vec::new());
    for line in text.lines() {
        let t = line.trim();
        if is_section(t) {
            page = page_of(t);
            notes.clear();
        } else if page.is_none() {
        } else if let Some(n) = t.strip_prefix(';') {
            notes.push(n.trim().to_string());
        } else if let Some((k, v)) = t.split_once('=') {
            let (mut label, mut desc, mut values, mut when) = (k.trim().to_string(), String::new(), Vec::new(), String::new());
            for n in &notes {
                if let Some(rest) = n.strip_prefix("Values:") {
                    let (list, after) = rest.split_once(". ").unwrap_or((rest.trim_end_matches('.'), ""));
                    values = list.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                    when = after.trim().to_string();
                } else if desc.is_empty() && label == k.trim() {
                    let (l, d) = n.split_once(". ").unwrap_or((n.trim_end_matches('.'), ""));
                    label = l.trim().to_string();
                    desc = d.trim().to_string();
                }
            }
            let pick = picks.iter().find(|(p, _)| *p == k.trim()).map(|(_, v)| v.to_string());
            let section = page.unwrap_or_default().to_string();
            if !(section == "picture" && LAUNCHER_SETS.contains(&k.trim())) {
                items.push(Untested { key: k.trim().to_string(), label, desc, values, value: v.trim().to_string(), when, pick, section });
            }
            notes.clear();
        } else if t.is_empty() {
            notes.clear();
        }
    }
    items
}

#[tauri::command]
pub fn astra_untested_get(state: State<AppState>, edition: Option<String>) -> UntestedList {
    let ed = Edition::of(edition.as_deref());
    let cfg = state.cfg.lock().unwrap().clone();
    let root = resolved(&load(&state.config_dir, ed), &cfg, ed).root;
    let Some(path) = settings_ini(&root.join("data")) else {
        return UntestedList { path: None, items: vec![] };
    };
    let items = std::fs::read_to_string(&path).map(|t| parse_untested_for(&t, picks(ed))).unwrap_or_default();
    UntestedList { path: Some(path.display().to_string()), items }
}

/// Writes changed untested settings into settings.ini, each only to one of the values its comment lists. larp
/// reads the file at a start (and writes it from its F10 menu), so not while the game runs.
#[tauri::command]
pub fn astra_untested_set(state: State<AppState>, values: std::collections::HashMap<String, String>, edition: Option<String>) -> Result<UntestedList, String> {
    let ed = Edition::of(edition.as_deref());
    if let Some(p) = crate::processes::list_game_processes().first() {
        return Err(format!("{} is running (pid {}). Close the game first: larp keeps its own copy of these settings.", p.name, p.pid));
    }
    let cfg = state.cfg.lock().unwrap().clone();
    let root = resolved(&load(&state.config_dir, ed), &cfg, ed).root;
    let path = settings_ini(&root.join("data")).ok_or_else(|| format!("larp's settings.ini is not there yet: start {} once and it writes it.", ed.label()))?;
    write_untested(&path, &values)?;
    Ok(UntestedList { path: Some(path.display().to_string()), items: parse_untested_for(&std::fs::read_to_string(&path).unwrap_or_default(), picks(ed)) })
}

/// Untested settings FurrVI sets for every player, measured on ASTRA: `lod_scale` 0.75 (objects switch to their
/// lower detail nearer: about 34 to 38 real fps where the game's own CPU work held the frame). Bump
/// [`PICKS_VERSION`] when this changes, so players get the new picks once.
pub const PICKS: &[(&str, &str)] = &[("lod_scale", "0.75")];
const PICKS_VERSION: u32 = 1;

/// POTATO's picks, for a GPU that is the limit (RTX 30-series at 100%): ray tracing stays on (its structures a
/// step cheaper), the sun's shadows and global illumination stay at medium, and the passes that cost GPU time
/// without being the look go low. Unmeasured on a 30-series card yet: the F10 list in POTATO's Options shows
/// each as "FurrVI pick" and any can be put back to Default there. Bump [`POTATO_PICKS_VERSION`] when this changes.
pub const POTATO_PICKS: &[(&str, &str)] = &[
    ("lod_scale", "0.25"),
    ("grass_lod", "0.25"),
    ("motion_blur", "off"),
    ("bvh_quality", "medium"),
    ("directional_shadow_quality", "medium"),
    ("global_illumination_quality", "medium"),
    ("local_shadow_quality", "low"),
    ("reflection_quality", "low"),
    ("mirror_quality", "low"),
    ("volumetrics_quality", "low"),
    ("particle_quality", "low"),
    ("water_quality", "low"),
    ("subsurface_scatter_quality", "low"),
    ("hair_simulation_quality", "low"),
    ("fur_display_quality", "low"),
    ("deepsurface_quality", "low"),
    ("decal_quality", "medium"),
    ("decoration_resolution_shift", "2"),
    ("directional_screen_space_shadow_quality", "0"),
];
/// 2 (1.0.52): version 1 left `lod_scale` at 0.75, ASTRA's pick that POTATO's first start copies with ASTRA's data.
/// 3 (1.0.53): `lod_scale` and `grass_lod` 0.5 -> 0.25. On an RTX 3060 with a Ryzen 7 5800X, 60 of a 65 ms frame was
/// CPU work and the real fps followed the draws a frame (about 26 under 4000 draws, 16 over 8000).
const POTATO_PICKS_VERSION: u32 = 3;

/// POTATO's own earlier picks a newer version may replace (a value the player chose stays).
const POTATO_EARLIER_PICKS: &[(&str, &str)] = &[("lod_scale", "0.5"), ("grass_lod", "0.5")];

/// Whether a pick may go over a setting's current value: the game's default, or for POTATO also ASTRA's own pick
/// (POTATO's first start copies ASTRA's data, so it holds ASTRA's picks the player never chose) and POTATO's own
/// earlier picks.
fn pick_replaces(ed: Edition, key: &str, value: &str) -> bool {
    value == "default"
        || (ed == Edition::Potato
            && PICKS.iter().chain(POTATO_EARLIER_PICKS).any(|(k, v)| *k == key && *v == value))
}

fn picks(ed: Edition) -> &'static [(&'static str, &'static str)] {
    match ed {
        Edition::Astra => PICKS,
        Edition::Potato => POTATO_PICKS,
    }
}

fn picks_version(ed: Edition) -> u32 {
    match ed {
        Edition::Astra => PICKS_VERSION,
        Edition::Potato => POTATO_PICKS_VERSION,
    }
}

/// Puts the card's picks into larp's settings.ini once (per its picks version), and only over a setting still at
/// the game's default: a value the player chose stays. Before larp's first start there is no file (larp writes it
/// at its first start or pre-compile), and the picks wait for the next start.
fn apply_picks(state: &AppState, ed: Edition) {
    let mut p = load(&state.config_dir, ed);
    if p.untested_picks >= picks_version(ed) {
        return;
    }
    let cfg = state.cfg.lock().unwrap().clone();
    let Some(path) = settings_ini(&resolved(&p, &cfg, ed).root.join("data")) else {
        return;
    };
    let known = std::fs::read_to_string(&path).map(|t| parse_untested(&t)).unwrap_or_default();
    let values: std::collections::HashMap<String, String> = picks(ed)
        .iter()
        .filter(|(k, v)| known.iter().any(|i| i.key == *k && pick_replaces(ed, k, &i.value) && i.values.iter().any(|x| x == v)))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    if !values.is_empty() && write_untested(&path, &values).is_err() {
        return;
    }
    p.untested_picks = picks_version(ed);
    let _ = store(&state.config_dir, ed, &p);
}

/// Writes `values` over the `[picture]` / `[untested]` settings of that name, each only to one its comment lists.
pub(crate) fn write_untested(path: &Path, values: &std::collections::HashMap<String, String>) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let known = parse_untested(&text);
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut inside = false;
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if is_section(t) {
            inside = page_of(t).is_some();
        } else if inside && !t.starts_with(';') {
            if let Some((k, _)) = t.split_once('=') {
                let k = k.trim();
                if let (Some(v), Some(item)) = (values.get(k), known.iter().find(|i| i.key == k)) {
                    if !item.values.iter().any(|x| x == v) {
                        return Err(format!("{}: \"{v}\" is not one of {}", item.label, item.values.join(", ")));
                    }
                    out.push(format!("{k} = {v}"));
                    continue;
                }
            }
        }
        out.push(line.to_string());
    }
    let mut new = out.join(nl);
    if text.ends_with('\n') {
        new.push_str(nl);
    }
    std::fs::write(path, new).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

/// The extra settings' pairs: `LARP_NAME=value`, a name of capitals, digits and `_`, a value on one line.
pub fn extra_env(text: &str) -> Vec<(String, String)> {
    text.split([';', '\n', '\r'])
        .filter_map(|part| {
            let (k, v) = part.trim().split_once('=')?;
            let k = k.trim().to_ascii_uppercase();
            let ok = k.len() > 5 && k.starts_with("LARP_") && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
            ok.then(|| (k, v.trim().to_string()))
        })
        .collect()
}

/// Copies a folder's files and subfolders into `to` (made as needed).
fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// The command a start (or a pre-compile) runs, every LARP_ setting in its environment, and the log it writes.
/// Checks what larp needs first. The first start copies MAX's saves (Darner's data folder) into ASTRA's data
/// folder; the originals are not touched.
static SHADER_HEAP_SET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// An upscaler / frame generator choice on a card without DLSS: FSR in place of DLSS (or nothing chosen).
fn not_dlss(v: &str) -> String {
    match v.trim() {
        "" | "dlss" => "fsr".to_string(),
        other => other.to_string(),
    }
}

/// A larp built from source as a custom build: its larp.exe, and the folder for its cache, data and logs.
pub struct LarpBuild {
    pub exe: PathBuf,
    pub root: PathBuf,
    /// a ready-to-run larp release (its `Larp` folder): its larp.exe may be larp's own, without FurrVI's menu loader
    pub release: bool,
    /// a Vodka release: its own cache and saves (`%LOCALAPPDATA%\larp`) and its `mods` folder; the menu through
    /// FurrVI's build of its version ([`vodka_menu_exe`])
    pub vodka: bool,
}

/// FurrVI's build of larp's own release, the same source with only FurrVI's menu patch added (`LARP_BUILD_OF`,
/// `VICTORY_LOAD_DLLS` in apps\larp\src\run.rs): larp's releases can't run the FurrVI menu, so with the Mod menu
/// on, an imported release plays through this one (its larp.exe, replacement shaders and D3D12 runtime), installed
/// once into the release's `bin\furrvi-menu`. NVIDIA and AMD builds, as larp ships them.
const LARP_MENU_VERSION: &str = "1.1.6";

fn larp_menu_url(amd: bool) -> String {
    let v = LARP_MENU_VERSION;
    let kind = if amd { "amd" } else { "nvidia" };
    format!("https://github.com/furrVIco/furrVI-astra/releases/download/larp-menu-{v}/furrVI-larp-menu-{v}-{kind}.zip")
}

/// The Vodka versions FurrVI has built with its menu patch (only `build_of` and `load_host_dlls` added to Vodka's own
/// source at that release's tag), published on furrVI-astra as `vodka-menu-<version>`.
const VODKA_MENU_VERSIONS: &[&str] = &["0.6.1"];

fn vodka_menu_url(v: &str) -> String {
    format!("https://github.com/furrVIco/furrVI-astra/releases/download/vodka-menu-{v}/furrVI-vodka-menu-{v}.zip")
}

/// FurrVI's menu-capable build of a Vodka release's own version: `<release>\vodka-furrvi.exe` beside its vodka.exe
/// (so it uses the release's shader-replace, D3D12, DLSS, FSR and Streamline folders), downloaded the first time
/// and again when the release's version changed. `Err` for a version FurrVI hasn't built.
pub(crate) fn vodka_menu_exe(root: &Path) -> Result<PathBuf, String> {
    let v = crate::custom::vodka_version(root).ok_or("this Vodka folder has no CHANGELOG.md naming its version")?;
    if !VODKA_MENU_VERSIONS.contains(&v.as_str()) {
        return Err(format!("FurrVI has no menu build of Vodka {v} yet"));
    }
    let exe = root.join("vodka-furrvi.exe");
    let stamp = root.join("vodka-furrvi.txt");
    if exe.is_file() && has_menu_loader(&exe) && std::fs::read_to_string(&stamp).is_ok_and(|s| s.trim() == v) {
        return Ok(exe);
    }
    let resp = crate::tierbuild::agent()?.get(&vodka_menu_url(&v)).timeout(std::time::Duration::from_secs(1800)).call().map_err(|e| format!("download failed: {e}"))?;
    let zip = root.join(".vodka-furrvi.zip");
    let mut out = std::fs::File::create(&zip).map_err(|e| format!("cannot write {}: {e}", zip.display()))?;
    std::io::copy(&mut resp.into_reader(), &mut out).map_err(|e| format!("download interrupted: {e}"))?;
    drop(out);
    let staging = root.join(".vodka-furrvi.new");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let mut tar = Command::new(crate::tierbuild::tar_exe());
    tar.arg("-xf").arg(&zip).arg("-C").arg(&staging).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        tar.creation_flags(0x0800_0000);
    }
    let o = tar.output().map_err(|e| format!("could not start tar: {e}"));
    let _ = std::fs::remove_file(&zip);
    let o = o?;
    let built = staging.join("vodka.exe");
    if !o.status.success() || !has_menu_loader(&built) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("unpacking failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    let _ = std::fs::remove_file(&exe);
    let placed = std::fs::rename(&built, &exe).map_err(|e| format!("cannot place {}: {e}", exe.display()));
    let _ = std::fs::remove_dir_all(&staging);
    placed?;
    let _ = std::fs::write(&stamp, &v);
    Ok(exe)
}

fn has_menu_loader(exe: &Path) -> bool {
    crate::launcher::facts::file_contains(exe, &["VICTORY_LOAD_DLLS"]).is_ok_and(|v| v.first() == Some(&true))
}

/// The menu-capable larp.exe for a release whose own can't load the menu: `<release>\bin\furrvi-menu\larp.exe`,
/// downloaded the first time (and again when its version or the card's kind changed).
fn larp_menu_exe(release_root: &Path, amd: bool) -> Result<PathBuf, String> {
    let bin = release_root.join("bin");
    let dir = bin.join("furrvi-menu");
    let exe = dir.join("larp.exe");
    let stamp = format!("{LARP_MENU_VERSION}-{}", if amd { "amd" } else { "nvidia" });
    if exe.is_file() && has_menu_loader(&exe) && std::fs::read_to_string(dir.join("furrvi-menu.txt")).is_ok_and(|s| s.trim() == stamp) {
        return Ok(exe);
    }
    let url = larp_menu_url(amd);
    let resp = crate::tierbuild::agent()?.get(&url).timeout(std::time::Duration::from_secs(1800)).call().map_err(|e| format!("download failed: {e}"))?;
    let zip = bin.join(".furrvi-menu.zip");
    let mut out = std::fs::File::create(&zip).map_err(|e| format!("cannot write {}: {e}", zip.display()))?;
    std::io::copy(&mut resp.into_reader(), &mut out).map_err(|e| format!("download interrupted: {e}"))?;
    drop(out);
    let staging = bin.join(".furrvi-menu.new");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let mut tar = Command::new(crate::tierbuild::tar_exe());
    tar.arg("-xf").arg(&zip).arg("-C").arg(&staging).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        tar.creation_flags(0x0800_0000);
    }
    let o = tar.output().map_err(|e| format!("could not start tar: {e}"));
    let _ = std::fs::remove_file(&zip);
    let o = o?;
    if !o.status.success() || !has_menu_loader(&staging.join("larp.exe")) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("unpacking failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    let _ = std::fs::write(staging.join("furrvi-menu.txt"), &stamp);
    // the release's own runtime DLLs beside its larp.exe (msvcp140, vcruntime140…), beside this one too
    for e in std::fs::read_dir(&bin).into_iter().flatten().flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("dll")) && !staging.join(e.file_name()).exists() {
            let _ = std::fs::copy(&p, staging.join(e.file_name()));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&staging, &dir).map_err(|e| format!("cannot place {}: {e}", dir.display()))?;
    Ok(exe)
}

/// ASTRA's game, else (for an imported larp release) the game folder its `configure.cmd` wrote in `game-dir.txt`.
fn game_for(game: PathBuf, build: Option<&LarpBuild>) -> PathBuf {
    if game.is_file() {
        return game;
    }
    build
        .and_then(|b| std::fs::read_to_string(b.root.join("game-dir.txt")).ok())
        .map(|t| PathBuf::from(t.trim().trim_matches('"')).join("game_scarlett_master.exe"))
        .filter(|g| g.is_file())
        .unwrap_or(game)
}

fn command(state: &AppState, ed: Edition, precompile: bool, menu: Option<&Menu>, build: Option<&LarpBuild>) -> Result<(Command, PathBuf, PathBuf), String> {
    let p = load(&state.config_dir, ed);
    let cfg = state.cfg.lock().unwrap().clone();
    let mut r = resolved(&p, &cfg, ed);
    // a custom build plays with ASTRA's settings, from its own larp.exe and folder
    if let Some(b) = build {
        r.exe = b.exe.clone();
        r.root = b.root.clone();
    }
    r.game = game_for(r.game, build);
    if !r.exe.is_file() {
        return Err(match ed {
            Edition::Astra => format!("larp.exe not found: {}. Build larp in GTA\\larp, or set it in the ASTRA card's ⋯ → Locate.", r.exe.display()),
            Edition::Potato => format!("larp.exe not found: {}. Download POTATO (Play), or set it in the POTATO card's ⋯ → Locate.", r.exe.display()),
        });
    }
    // DLSS, Reflex and the shader heap are NVIDIA's: other cards get FSR (upscaling and frame generation)
    let nvidia = state.hardware().gpu.as_ref().map_or(true, |g| g.vendor == crate::hardware::GpuVendor::Nvidia);
    // NVIDIA's shader heap: at the driver's default 512 MiB the GPU is lost after a while (0x887A0005, "device
    // removed"). larp's own `nv-profile --mb 2048` sets it for larp.exe (the launcher runs as administrator, which it
    // needs); once a session, and a failure (no NVIDIA card) leaves things as they were.
    if nvidia && !SHADER_HEAP_SET.swap(true, std::sync::atomic::Ordering::SeqCst) {
        let mut nv = Command::new(&r.exe);
        nv.args(["nv-profile", "--mb", "2048"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            nv.creation_flags(0x0800_0000);
        }
        let _ = nv.status();
    }
    if !r.game.is_file() {
        return Err(format!("Game not found: {}. Set it in the {} card's ⋯ → Options.", r.game.display(), ed.label()));
    }
    if !agility_ok(&r.exe) {
        return Err(format!(
            "D3D12\\D3D12Core.dll (Agility SDK 1.620) is missing next to {}. larp gets no D3D12 device without it.",
            r.exe.display()
        ));
    }
    let exe_dir = r.exe.parent().map(Path::to_path_buf).unwrap_or_default();
    // larp refuses a cache or data folder inside its source tree
    if let Some(src) = exe_dir.ancestors().find(|d| d.join("Cargo.toml").is_file()) {
        if r.root.starts_with(src) {
            return Err(format!("{}'s folder {} is inside larp's source tree; larp refuses that. Pick another in Options.", ed.label(), r.root.display()));
        }
    }
    let vodka = build.is_some_and(|b| b.vodka);
    let (cache, data, logs) = if vodka {
        // Vodka's own places: the shaders its launcher compiled and its saves carry over
        let home = crate::custom::vodka_home();
        (home.join("cache"), home.join("data"), r.root.join("logs"))
    } else {
        (r.root.join("cache"), r.root.join("data"), r.root.join("logs"))
    };
    for d in [&cache, &data, &logs] {
        std::fs::create_dir_all(d).map_err(|e| format!("Could not make {}: {e}", d.display()))?;
    }
    let empty = std::fs::read_dir(&data).map(|mut d| d.next().is_none()).unwrap_or(true);
    // POTATO's first start takes ASTRA's saves (the same game, the same larp) when there are any, else MAX's
    let astra_data = (ed == Edition::Potato && build.is_none())
        .then(|| resolved(&load(&state.config_dir, Edition::Astra), &cfg, Edition::Astra).root.join("data"))
        .filter(|d| d.is_dir() && std::fs::read_dir(d).is_ok_and(|mut e| e.next().is_some()));
    let max_data = crate::darner::home().join("data");
    if empty {
        if let Some(from) = astra_data {
            copy_dir(&from, &data).map_err(|e| format!("Could not copy ASTRA's saves into {}: {e}", data.display()))?;
        } else if max_data.is_dir() {
            copy_dir(&max_data, &data).map_err(|e| format!("Could not copy MAX's saves into {}: {e}", data.display()))?;
        }
    }
    let mut cmd = Command::new(&r.exe);
    // the FurrVI menu: the menu-patched title (larp identifies it as the build it was patched from)
    let title = menu.map_or(r.game.clone(), |m| m.title.clone());
    cmd.arg("run").arg(&title).arg("--execute").args(["--console", &p.console]);
    // -skipToIIS after `--`: larp forwards it to the title, whose intro scenes then play at 100× (Vodka's "Skip Intro
    // Movies"); never for a pre-compile. No larp argument may come after it.
    if p.skip_intro && !precompile {
        cmd.arg("--").arg("-skipToIIS");
    }
    cmd.current_dir(&exe_dir);
    for (k, _) in std::env::vars_os() {
        let k = k.to_string_lossy().to_string();
        if k.starts_with("LARP_") {
            cmd.env_remove(k);
        }
    }
    let game_dir = r.game.parent().map(Path::to_path_buf).unwrap_or_default();
    cmd.env("LARP_GAME_DIR", &game_dir).env("LARP_CACHE_DIR", &cache).env("LARP_DATA_DIR", &data);
    // the build's replacement shaders: <repo>\target\shader-replace beside target\release
    if let Some(sr) = [exe_dir.join("shader-replace"), exe_dir.parent().map(|d| d.join("shader-replace")).unwrap_or_default()].into_iter().find(|d| d.is_dir()) {
        cmd.env("LARP_SHADER_REPLACE", sr);
    }
    if let Some(d) = dlss_dir(&cfg, &r.gta_root, &r.exe) {
        cmd.env("LARP_DLSS_PATH", d);
    } else {
        eprintln!("{}: no Streamline folder (nvngx_dlss.dll) found: DLSS, DLSS frame generation and DLSS 5 stay off this run", ed.label());
    }
    // FSR (and its frame generation, which larp uses by itself where DLSS's isn't there): the release's binsr
    if let Some(fsr) = fsr_dir(&r.exe) {
        cmd.env("LARP_FSR_PATH", fsr);
    }
    // DittoSR (the `dittosr` upscaler, the `ditto` frame generator): its folder, and its ini as the form says
    if let Some(ditto) = ditto_dir(&r.exe) {
        if let Err(e) = write_ditto_ini(&ditto, &p) {
            eprintln!("FurrVI: dittosr.ini not written: {e}");
        }
        cmd.env("LARP_DITTOSR_PATH", ditto);
    }
    // OptiScaler: its dxgi.dll beside larp.exe while the option is on, never in a pre-compile
    let opti = if precompile { crate::optiscaler::Mode::Off } else { crate::optiscaler::Mode::of(&p.optiscaler) };
    let card = match state.hardware().gpu.as_ref().map(|g| g.vendor) {
        Some(crate::hardware::GpuVendor::Intel) => crate::optiscaler::Card::Intel,
        Some(crate::hardware::GpuVendor::Amd | crate::hardware::GpuVendor::Other) => crate::optiscaler::Card::Other,
        _ => crate::optiscaler::Card::Nvidia,
    };
    if precompile {
        crate::optiscaler::take_out(&exe_dir)?;
    } else {
        crate::optiscaler::sync(&exe_dir, opti, card, dlss_dir(&cfg, &r.gta_root, &r.exe).as_deref())?;
    }
    // DLSS 5: on NVIDIA RTX, in a build that has it, with the model installed; never in a pre-compile. Its scale goes
    // into larp's dlss5.ini (the launcher's own line; taken out again when the form leaves it to larp).
    if !precompile {
        let on = p.dlss5 && nvidia && exe_has_dlss5(&r.exe);
        match dlss5_dir(&r.exe).filter(|_| on) {
            Some(dir) => {
                cmd.env("LARP_DLSS_NR", "1").env("LARP_DLSS_NR_PATH", dir);
            }
            None if p.dlss5 => eprintln!("FurrVI: DLSS 5 is on but not used (not NVIDIA, a build without it, or no model)"),
            None => {}
        }
        let scale = Some(p.dlss5_scale.trim()).filter(|s| on && !s.is_empty());
        if let Err(e) = write_dlss5_scale(&r.root, scale) {
            eprintln!("FurrVI: {e}");
        }
    }
    let fg = if p.frame_generation.trim().is_empty() { if p.frame_gen { "2x" } else { "off" } } else { p.frame_generation.trim() };
    let or = |v: &str, d: &'static str| if v.trim().is_empty() { d.to_string() } else { v.trim().to_string() };
    if !p.sharpening.trim().is_empty() {
        cmd.env("LARP_SHARPENING", p.sharpening.trim());
    }
    if p.hdr {
        cmd.env("LARP_HDR", "1");
    }
    // texture detail (wins over F10's), and the frame-time spike limit (larp's pipeline wait budget)
    if !p.texture_detail.trim().is_empty() {
        cmd.env("LARP_TEXTURE_DETAIL", p.texture_detail.trim());
    }
    // the window (a pre-compile's stays off screen)
    if !p.display_mode.trim().is_empty() && !precompile {
        cmd.env("LARP_DISPLAY_MODE", p.display_mode.trim());
    }
    if p.limit_spikes && !precompile {
        cmd.env("LARP_PIPELINE_WAIT_MS", "8").env("LARP_PIPELINE_WAIT_MULTI_DROP", "1").env("LARP_QUAD_NO_WAIT", "1");
    }
    if let Some(m) = menu {
        // larp: the original the .viper was patched from (its hooks are per build); SHVI's hosted start
        cmd.env("LARP_BUILD_OF", &r.game).env("VICTORY_LOAD_DLLS", &m.core).env("VICTORY_SHVI_CORE", &m.core);
    }
    // the menu reads F4 from the game's keyboard: a pad-only choice keeps the keyboard from it, so auto then
    let controls = if menu.is_some() && p.controls.trim() == "pad" { "auto".to_string() } else { or(&p.controls, "auto") };
    cmd.env("LARP_CONTROLS", controls)
        .env("LARP_RESOLUTION", p.resolution.trim())
        .env("LARP_UPSCALER", if nvidia { or(&p.upscaler, "dlss") } else { not_dlss(&p.upscaler) })
        .env("LARP_UPSCALER_SCALE", p.upscaler_scale.trim())
        .env("LARP_FRAME_RATE", p.frame_rate.to_string())
        .env("LARP_FRAME_GENERATION", fg)
        .env("LARP_FRAME_GENERATOR", if nvidia { or(&p.frame_generator, "dlss") } else { not_dlss(&p.frame_generator) })
        .env("LARP_REFLEX", if nvidia { or(&p.reflex, "on") } else { "off".to_string() })
        // Vodka: its own `mods` folder (the player's DLL / ASI mods) stays on
        .env("LARP_NO_MODS", if vodka { "0" } else { "1" })
        .env("LARP_RT", if p.rt { "1" } else { "0" })
        // plain log lines (no colour codes) for the log file and the pre-compile's progress
        .env("NO_COLOR", "1");
    // OptiScaler's frame generation: on NVIDIA it starts from larp's DLSS frame generation's inputs through
    // Streamline (larpcity/larp#5540's setup), elsewhere from the upscaler with larp's own frame generation off
    if opti.makes_frames() {
        if nvidia {
            cmd.env("LARP_FRAME_GENERATOR", "dlss").env("LARP_FRAME_GENERATION", "2x").env("LARP_FG_BACKEND", "streamline");
        } else {
            cmd.env("LARP_FRAME_GENERATION", "off");
        }
    }
    // ray tracing on: the per-frame RT structures built for speed (ASTRA v1.2.0+, upstream larp #2814)
    if p.rt {
        cmd.env("LARP_RT_FAST_BUILD_TLAS", "1").env("LARP_RT_FAST_BUILD_DYNAMIC_BLAS", "1");
    }
    if precompile {
        cmd.env("LARP_PRECOMPILE", "1");
    }
    // test settings, named in the log's file name so runs can be told apart
    let extra = if precompile { vec![] } else { extra_env(&p.extra_env) };
    for (k, v) in &extra {
        cmd.env(k, v);
    }
    let tag: String = extra
        .iter()
        .map(|(k, v)| format!("-{}{}", k.trim_start_matches("LARP_").to_ascii_lowercase().replace('_', ""), if v == "1" { String::new() } else { v.chars().filter(|c| c.is_ascii_alphanumeric()).collect() }))
        .collect::<String>()
        .chars()
        .take(60)
        .collect();
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let log = logs.join(format!("{}-{}{stamp}-rt{}{tag}.log", ed.key(), if precompile { "precompile-" } else { "" }, if p.rt { 1 } else { 0 }));
    Ok((cmd, log, r.exe))
}

/// The card's pre-compile command, its log and larp.exe (the marker's runtime).
pub fn precompile_command(state: &AppState, ed: Edition) -> Result<(Command, PathBuf, PathBuf), String> {
    // the plain title: the same build, so the same pipelines, without patching the menu in first
    command(state, ed, true, None, None)
}


// ---- a pre-compile started by itself (none since 1.0.57; kept so Play still stops one) ---------------------------------------------------------

/// The pre-compile this launcher started by itself, while it runs: Play stops it rather than refusing.
static AUTO_JOB: [std::sync::Mutex<Option<crate::shaders::Job>>; 2] = [std::sync::Mutex::new(None), std::sync::Mutex::new(None)];
/// Play while a pre-compile the launcher started by itself runs: stops it (what it wrote stays in the cache) and
/// waits for its larp to end. False when the running pre-compile was started by the player (Tools).
fn stop_auto_precompile(state: &AppState) -> bool {
    Edition::ALL.into_iter().any(|ed| stop_auto_precompile_of(state, ed))
}

fn stop_auto_precompile_of(state: &AppState, ed: Edition) -> bool {
    let Some(job) = AUTO_JOB[ed.idx()].lock().unwrap().clone() else { return false };
    let running = |j: &crate::shaders::Job| j.lock().unwrap().step == crate::shaders::Step::Running;
    let is_it = state.shader_jobs.lock().unwrap().get(ed.key()).is_some_and(|j| std::sync::Arc::ptr_eq(j, &job));
    if !is_it || !running(&job) {
        return false;
    }
    crate::shaders::stop(&job);
    for _ in 0..50 {
        if crate::processes::list_game_processes().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    true
}

#[tauri::command]
pub async fn astra_launch(state: State<'_, AppState>, edition: Option<String>) -> Result<String, String> {
    let ed = Edition::of(edition.as_deref());
    let log = launch_edition(state.inner(), ed, None).await?;
    state.set_last_start(crate::commands::LastStart::Larp(ed));
    Ok(log)
}

/// Starts ASTRA, or a larp custom build with ASTRA's settings; the log's path.
pub async fn launch(state: &AppState, build: Option<&LarpBuild>) -> Result<String, String> {
    launch_edition(state, Edition::Astra, build).await
}

/// Starts ASTRA or POTATO (or a larp custom build with ASTRA's settings); the log's path.
/// The launch record a run report shows ("Exact launch settings"): the command, the LARP_* variables, the card's
/// Options and every larp setting (settings.ini's picture and untested pages) not left at its default.
fn record_launch(state: &AppState, ed: Edition, cmd: &Command, cfg: &crate::config::AppConfig) {
    let p = load(&state.config_dir, ed);
    let mut rec = crate::launches::LaunchRecord::of_command(ed.key(), ed.label(), cmd);
    rec.add_value(&format!("{} Options (launcher)", ed.label()), &p);
    if let Some(path) = settings_ini(&resolved(&p, cfg, ed).root.join("data")) {
        let changed = std::fs::read_to_string(&path)
            .map(|t| parse_untested(&t))
            .unwrap_or_default()
            .into_iter()
            .filter(|i| i.value != "default")
            .map(|i| (i.key, i.value))
            .collect();
        rec.add("larp settings.ini (not default)", changed);
    }
    crate::commands::record_common(&mut rec, state, cfg);
    crate::launches::save(&state.config_dir, &rec);
}

pub async fn launch_edition(state: &AppState, ed: Edition, build: Option<&LarpBuild>) -> Result<String, String> {
    // a background pre-compile the launcher started by itself gives way to Play
    stop_auto_precompile(state);
    if let Some(p) = crate::processes::list_game_processes().first() {
        return Err(format!("{} is running (pid {}). Close the game first.", p.name, p.pid));
    }
    if state.shader_jobs.lock().unwrap().values().any(|j| j.lock().unwrap().step == crate::shaders::Step::Running) {
        return Err("Shaders are being pre-compiled. Play after that (or stop it in Tools).".into());
    }
    let cfg = state.cfg.lock().unwrap().clone();
    // a larp without FurrVI's trainer loader (upstream larp's releases) plays the plain game: no menu-patched title
    let mut swapped = None;
    // a Vodka release: FurrVI's build of the same Vodka version, beside its vodka.exe
    if let Some(b) = build.filter(|b| cfg.trainer.enabled && b.release && b.vodka && !has_menu_loader(&b.exe)) {
        let root = b.root.clone();
        match tauri::async_runtime::spawn_blocking(move || vodka_menu_exe(&root)).await.map_err(|e| e.to_string()).and_then(|r| r) {
            Ok(exe) => swapped = Some(LarpBuild { exe, root: b.root.clone(), release: true, vodka: true }),
            Err(e) => eprintln!("FurrVI: Vodka's menu build not available ({e}); starting without the menu"),
        }
    }
    if let Some(b) = build.filter(|b| cfg.trainer.enabled && b.release && !b.vodka && !has_menu_loader(&b.exe)) {
        let amd = state.hardware().gpu.as_ref().is_some_and(|g| g.vendor == crate::hardware::GpuVendor::Amd);
        let root = b.root.clone();
        match tauri::async_runtime::spawn_blocking(move || larp_menu_exe(&root, amd)).await.map_err(|e| e.to_string()).and_then(|r| r) {
            Ok(exe) => swapped = Some(LarpBuild { exe, root: b.root.clone(), release: true, vodka: false }),
            // offline or not published: the plain game rather than no game
            Err(e) => eprintln!("FurrVI: larp's menu build not available ({e}); starting without the menu"),
        }
    }
    let build = swapped.as_ref().or(build);
    let loads_menu = build.map_or(true, |b| has_menu_loader(&b.exe));
    let menu = if cfg.trainer.enabled && loads_menu {
        let game = game_for(resolved(&load(&state.config_dir, ed), &cfg, ed).game, build);
        Some(prepare_menu(&cfg, &game).await?)
    } else {
        None
    };
    if build.is_none() {
        apply_picks(state, ed);
    }
    let (mut cmd, log, exe) = command(state, ed, false, menu.as_ref(), build)?;
    // the menu's Extra list: only Marketplace items whose files are still in the game
    if loads_menu {
        crate::market::refresh_extras(&crate::commands::layout_from(&cfg).package_dir);
    }
    // Marketplace mods turned on: loaded by the same list as the menu's core (a larp without FurrVI's loader can't)
    let mods = if loads_menu {
        crate::market::prepare_mods(&state.config_dir, ed.key(), menu.as_ref().map(|m| m.title.as_path()))
            .map_err(|e| format!("Marketplace mods: {e}\nTurn the mod off on the Mods page to play without it."))?
    } else {
        Default::default()
    };
    if let Some(list) = crate::market::load_list(menu.as_ref().map(|m| m.core.as_path()), &mods) {
        cmd.env("VICTORY_LOAD_DLLS", list);
    }
    for (k, v) in &mods.env {
        cmd.env(k, v);
    }
    let out = std::fs::File::create(&log).map_err(|e| format!("Could not write {}: {e}", log.display()))?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    cmd.stdin(Stdio::null()).stdout(out).stderr(err);
    let _ = std::fs::write(
        state.config_dir.join(format!("{}-launch.log", ed.key())),

        format!(
            "FurrVI {}\nmarketplace mods: {}{}\n{} {}\n{}\nlog: {}\n",
            env!("CARGO_PKG_VERSION"),
            if mods.items.is_empty() { "none".to_string() } else { mods.items.join(", ") },
            mods.notes.iter().map(|n| format!("\n  not loaded: {n}")).collect::<String>(),
            exe.display(),
            cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" "),
            cmd.get_envs().filter_map(|(k, v)| Some(format!("{}={}", k.to_string_lossy(), v?.to_string_lossy()))).collect::<Vec<_>>().join("\n"),
            log.display()
        ),
    );
    record_launch(state, ed, &cmd, &cfg);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // no console window: everything larp prints goes to the log
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn().map_err(|e| format!("Could not start larp: {e}"))?;
    for n in crate::market::start_mod_helpers(&state.config_dir, &mods) {
        eprintln!("FurrVI: {n}");
    }
    if cfg.trainer.fps_counter {
        if let Some(name) = exe.file_stem() {
            crate::fps_overlay::start(&state.config_dir, &name.to_string_lossy(), None);
        }
    }
    crate::commands::queue_start_commands(state);
    Ok(log.display().to_string())
}

// ---- download: releases of furrVIco/furrVI-astra -----------------------------------------------------------

static ASTRA_JOB: [JobSlot; 2] = [std::sync::Mutex::new(None), std::sync::Mutex::new(None)];

fn set_job(ed: Edition, f: impl FnOnce(&mut crate::darner::MaxJob)) {
    let mut g = ASTRA_JOB[ed.idx()].lock().unwrap();
    f(g.get_or_insert_with(Default::default));
}

fn install_astra(target: &Path, ed: Edition) -> Result<String, String> {
    use std::io::{Read, Write};
    let set_job = |f: &dyn Fn(&mut crate::darner::MaxJob)| set_job(ed, f);
    let (tag, name, url, size) = crate::darner::latest_release(ed.repo())?;
    set_job(&|j| {
        j.message = format!("Downloading {name} ({tag})…");
        j.total = size;
    });
    let parent = target.parent().ok_or("The build's folder has no parent folder.")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    let zip = parent.join(format!(".{}-download.zip", ed.key()));
    let resp = crate::tierbuild::agent()?.get(&url).timeout(std::time::Duration::from_secs(3600)).call().map_err(|e| format!("Download failed: {e}"))?;
    let mut reader = resp.into_reader();
    let mut out = std::fs::File::create(&zip).map_err(|e| format!("Cannot write {}: {e}", zip.display()))?;
    let (mut buf, mut got) = (vec![0u8; 1 << 20], 0u64);
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        set_job(&|j| j.received = got);
    }
    drop(out);
    if size > 0 && got != size {
        return Err(format!("The download stopped early ({got} of {size} bytes). Try again."));
    }
    set_job(&|j| j.message = "Unpacking…".into());
    let staging = parent.join(format!(".{}.new", ed.key()));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let mut tar = Command::new(crate::tierbuild::tar_exe());
    tar.arg("-xf").arg(&zip).arg("-C").arg(&staging).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        tar.creation_flags(0x0800_0000);
    }
    let o = tar.output().map_err(|e| format!("Could not start tar: {e}"))?;
    if !o.status.success() {
        return Err(format!("Unpacking failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    // a zip of one top folder (furrVI-astra\): that folder is the build
    let has_exe = |d: &Path| d.join("bin").join("larp.exe").is_file();
    let mut root = staging.clone();
    if !has_exe(&root) {
        if let Some(inner) = std::fs::read_dir(&staging).ok().into_iter().flatten().flatten().map(|e| e.path()).find(|p| has_exe(p)) {
            root = inner;
        }
    }
    if !has_exe(&root) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("{name} holds no bin\\larp.exe."));
    }
    if !crate::processes::list_game_processes().is_empty() && target.exists() {
        return Err(format!("Close the game before updating {}.", ed.label()));
    }
    crate::darner::copy_over(&root, target)?;
    let marker = serde_json::json!({ "repo": ed.repo(), "tag": tag, "asset": name, "installedAt": chrono::Local::now().to_rfc3339() });
    std::fs::write(target.join(ASTRA_MARKER), serde_json::to_vec_pretty(&marker).unwrap_or_default()).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_file(&zip);
    Ok(tag)
}

/// The latest furrVI-astra release's tag (None when GitHub can't be reached or there is none).
#[tauri::command]
pub async fn astra_latest(edition: Option<String>) -> Option<String> {
    let ed = Edition::of(edition.as_deref());
    tauri::async_runtime::spawn_blocking(move || crate::darner::latest_release(ed.repo()).ok().map(|(tag, ..)| tag)).await.ok().flatten()
}

/// Downloads the latest ASTRA release into the ASTRA folder, in the background (Info.astraJob shows how it goes).
#[tauri::command]
pub fn astra_install(state: State<AppState>, edition: Option<String>) -> Result<(), String> {
    let ed = Edition::of(edition.as_deref());
    if ASTRA_JOB[ed.idx()].lock().unwrap().as_ref().is_some_and(|j| j.running) {
        return Ok(());
    }
    let target = edition_dir(&state.cfg.lock().unwrap(), ed).ok_or_else(|| format!("No folder for {} (choose a builds folder in Settings → Paths).", ed.label()))?;
    *ASTRA_JOB[ed.idx()].lock().unwrap() = Some(crate::darner::MaxJob { running: true, message: "Looking for the latest release…".into(), ..Default::default() });
    std::thread::spawn(move || {
        let r = install_astra(&target, ed);
        set_job(ed, |j| {
            j.running = false;
            match r {
                Ok(tag) => j.message = format!("{} {tag} installed.", ed.label()),

                Err(e) => {
                    j.failed = true;
                    j.message = e;
                }
            }
        });
    });
    Ok(())
}

// ---- the FurrVI mod menu (as MAX: the Mods page's switch) ---------------------------------------------------

/// The menu-patched title and ScriptHook VI's core, for a start with the menu.
pub struct Menu {
    pub title: PathBuf,
    pub core: PathBuf,
}

/// The menu staged into the game's folder and the game patched to load it (game_scarlett_master.viper), as MAX
/// does; refuses when the patch did not run or is older than the menu.
pub(crate) async fn prepare_menu(cfg: &crate::config::AppConfig, game: &Path) -> Result<Menu, String> {
    let game_dir = game.parent().map(Path::to_path_buf).unwrap_or_default();
    let base = crate::commands::layout_from(cfg);
    let layout = crate::paths::InstallLayout::with_overrides(base.gta_root.clone(), Some(base.furrvi_dir.clone()), Some(game_dir.clone()));
    let viper = crate::tierbuild::build_viper(cfg);
    let l = layout.clone();
    let r = tauri::async_runtime::spawn_blocking(move || crate::trainer::sync(&l, viper)).await.map_err(|e| e.to_string())??;
    let last = || r.output.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("").to_string();
    if r.exit_code.is_some_and(|c| c != 0) {
        return Err(format!(
            "The FurrVI menu could not be patched into the game (the patcher stopped with code {}). Close the game and press Play again, or turn the Mod menu off on the Mods page to play ASTRA without it.\n{}",
            r.exit_code.unwrap_or_default(),
            last()
        ));
    }
    let title = layout.package_viper();
    if !title.is_file() {
        return Err(format!("The FurrVI menu could not be patched into the game ({}). Turn the Mod menu off on the Mods page to play ASTRA without it.", last()));
    }
    let modified = |p: PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if let (Some(menu), Some(patched)) = (modified(game_dir.join(r"mods\viper_trainer.dll")), modified(title.clone())) {
        if menu > patched {
            return Err(format!("The new FurrVI menu could not be patched into the game, so it would start with the old one. Close the game and press Play again.\n{}", last()));
        }
    }
    let core = layout.shvi_core();
    if !core.is_file() {
        return Err(format!("ScriptHook VI's core is missing: {}. Turn the Mod menu off on the Mods page to play ASTRA without it.", core.display()));
    }
    // the menu starts closed
    let lock = game_dir.join("shvi").join("menulock.bin");
    if lock.is_file() {
        let _ = std::fs::write(&lock, [0u8]);
    }
    Ok(Menu { title, core })
}


#[cfg(test)]
mod dlss5_tests {
    use super::*;

    #[test]
    fn the_launchers_scale_line_is_added_replaced_and_taken_out_leaving_the_players() {
        let root = std::env::temp_dir().join(format!("furrvi-dlss5-{}", std::process::id()));
        let title = root.join(r"data\7952987A");
        std::fs::create_dir_all(&title).unwrap();
        std::fs::write(title.join("settings.ini"), "[picture]\n").unwrap();
        let ini = title.join("dlss5.ini");
        std::fs::write(&ini, "[dlss5]\n# scale = 1.0\npreset = a\n").unwrap();
        write_dlss5_scale(&root, Some("0.67")).unwrap();
        write_dlss5_scale(&root, Some("0.5")).unwrap();
        let text = std::fs::read_to_string(&ini).unwrap();
        assert_eq!(text.matches("scale = 0.").count(), 1, "{text}");
        assert!(text.trim_end().ends_with("scale = 0.5"), "{text}");
        assert!(text.contains("preset = a") && text.contains("# scale = 1.0"));
        write_dlss5_scale(&root, None).unwrap();
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), "[dlss5]\n# scale = 1.0\npreset = a\n");
        // no settings.ini yet: nothing written
        let fresh = root.join("fresh");
        write_dlss5_scale(&fresh, Some("0.67")).unwrap();
        assert!(!fresh.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn only_known_model_builds_are_taken() {
        assert_eq!(dlss5_build(b"not a model"), None);
        assert_eq!(DLSS5_BUILDS.iter().filter(|(_, _, rtx50)| *rtx50).count(), 1);
    }
}

#[cfg(test)]
mod untested_tests {
    use super::*;

    #[test]
    fn potato_is_its_own_card() {
        assert_eq!(Edition::of(Some("potato")), Edition::Potato);
        assert_eq!(Edition::of(Some("POTATO ")), Edition::Potato);
        assert_eq!(Edition::of(None), Edition::Astra);
        assert_eq!(Edition::of(Some("anything")), Edition::Astra);
        let p = Prefs::for_edition(Edition::Potato);
        // ray tracing kept, no frame generation, DLSS Performance, lighter textures, the spike limit on
        assert!(p.rt && !p.frame_gen && p.frame_generation == "off");
        assert_eq!((p.upscaler.as_str(), p.upscaler_scale.as_str(), p.texture_detail.as_str()), ("dlss", "0.5", "1 level down"));
        assert!(p.limit_spikes && !Prefs::for_edition(Edition::Astra).limit_spikes);
        let mut keys: Vec<_> = POTATO_PICKS.iter().map(|(k, _)| *k).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), POTATO_PICKS.len(), "a POTATO pick named twice");
        assert_eq!(picks(Edition::Potato).len(), POTATO_PICKS.len());
        // ASTRA's lod_scale pick, copied into POTATO's data, gives way to POTATO's; a player's own value stays
        assert!(pick_replaces(Edition::Potato, "lod_scale", "0.75") && pick_replaces(Edition::Potato, "lod_scale", "default"));
        assert!(!pick_replaces(Edition::Potato, "lod_scale", "1.0") && !pick_replaces(Edition::Astra, "lod_scale", "0.75"));
        assert!(pick_replaces(Edition::Potato, "grass_lod", "0.5") && !pick_replaces(Edition::Astra, "grass_lod", "0.5"));
        assert!(!pick_replaces(Edition::Potato, "grass_lod", "0.75"));
    }

    #[test]
    fn reads_larps_untested_section() {
        let ini = "; Sync interval.\r\n; Values: default, 1, 2.\r\nsync_interval = default\r\n\r\n; Untested: settings.\r\n; low, medium.\r\n[untested]\r\n\r\n; Object detail distance. Distance scale of object detail.\r\n; Values: default, 0.25, 0.5, 0.75, 1. Takes effect at once.\r\nlod_scale = 0.75\r\n\r\n; Ray-traced sun shadows. Ray-traced shadows of the sun.\r\n; Values: default, low, medium, high, ultra. Takes effect at once: the title makes its renderer's resources again.\r\nrt_directional_shadows = default\r\n";
        let items = parse_untested(ini);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].key, "lod_scale");
        assert_eq!(items[0].label, "Object detail distance");
        assert_eq!(items[0].values, ["default", "0.25", "0.5", "0.75", "1"]);
        assert_eq!(items[0].value, "0.75");
        assert_eq!(items[1].label, "Ray-traced sun shadows");
        assert_eq!(items[1].values.last().unwrap(), "ultra");
        assert_eq!(items[1].section, "untested");
    }

    #[test]
    fn lists_the_picture_page_but_not_what_the_launcher_sets() {
        let ini = "[picture]\n\n; Frame-rate cap. Frames a second.\n; Values: default, 30, 60. Takes effect at once.\nframe_rate = default\n\n; Motion blur. Blur of moving things.\n; Values: default, off, on. Takes effect at once.\nmotion_blur = default\n\n[untested]\n\n; Object detail distance. Distance scale.\n; Values: default, 0.5, 0.75. Takes effect at once.\nlod_scale = default\n";
        let items = parse_untested(ini);
        let keys: Vec<_> = items.iter().map(|i| (i.key.as_str(), i.section.as_str())).collect();
        assert_eq!(keys, [("motion_blur", "picture"), ("lod_scale", "untested")]);
        let path = std::env::temp_dir().join(format!("furrvi-astra-ini-{}.ini", std::process::id()));
        std::fs::write(&path, ini).unwrap();
        let set = |k: &str, v: &str| super::write_untested(&path, &[(k.to_string(), v.to_string())].into_iter().collect());
        set("motion_blur", "off").unwrap();
        set("frame_rate", "30").unwrap(); // the launcher's own: left as it is
        assert!(set("motion_blur", "max").is_err());
        let out = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(out.contains("motion_blur = off\n") && out.contains("frame_rate = default\n"));
    }

    /// The release's DittoSR zip installs into bin\dittosr beside a larp.exe, and its ini gets the form's values
    /// (downloads from GitHub: `cargo test ditto -- --ignored`).
    #[test]
    #[ignore]
    fn ditto_files_install() {
        let bin = std::env::temp_dir().join(format!("furrvi-ditto-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bin);
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("larp.exe");
        std::fs::write(&exe, b"").unwrap();
        install_runtime(&exe, DITTO_URL, "dittosr", "amd_fidelityfx_dx12.dll", &|_| {}).unwrap();
        let dir = ditto_dir(&exe).expect("bin/dittosr with the DLL");
        assert!(dir.join("LICENSE").is_file());
        let p = Prefs { ditto_sharpness: "0.8".into(), ditto_frame_weight: "9".into(), ..Default::default() };
        write_ditto_ini(&dir, &p).unwrap();
        let ini = std::fs::read_to_string(dir.join("dittosr.ini")).unwrap();
        let _ = std::fs::remove_dir_all(&bin);
        assert!(ini.contains("sharpness=0.8\r\n") && ini.contains("frame_weight=2.0\r\n") && ini.contains("frame_gen=1\r\n"), "{ini}");
    }
}

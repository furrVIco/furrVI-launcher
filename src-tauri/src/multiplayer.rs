//! Multiplayer (dev only, 2026-12-02): the launcher side of FurrVI's local multiplayer test setup.
//!
//! Shown only on a PC that has `<GTA root>\FurrVI-mp` (the multiplayer project). It starts and stops the local
//! relay server and replay bots (`FurrVI-mp\server\target\release\furrvi-mp.exe`), and reads back what they and
//! the game report: the server's log (`FurrVI-mp\logs\server-*.log`) and the game plugin's `furrvi_mp: M1` lines
//! (`<package>\shvi\shvi.log`).
//!
//! Tailscale (2026-12-02): the server binds either 127.0.0.1 (this PC only) or this PC's Tailscale IPv4 (100.x, only
//! machines on your tailnet can reach it; your public IP is never shown). The game connects to the address in
//! `mods\viper-trainer\mp_server.txt` ("<IPv4> <port>"), which this file writes: your own Tailscale IP when you host,
//! the host's when you join. MagicDNS names are resolved here, so the game only gets an IPv4.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use serde::Serialize;
use tauri::State;

use crate::commands::AppState;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const BIND: &str = "127.0.0.1:7777";
const PORT: u16 = 7777;
/// The Windows Firewall rule "Allow over Tailscale" adds: UDP 7777 in, from tailnet addresses (100.64.0.0/10) only.
const FW_RULE: &str = "FurrVI MP (Tailscale)";

/// The server and bot processes this launcher started.
static CHILDREN: Mutex<Vec<Child>> = Mutex::new(Vec::new());
/// Where the server this launcher started listens ("" = none started here: then BIND is assumed).
static BOUND: Mutex<String> = Mutex::new(String::new());

fn hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// tailscale.exe: the default install folder, else PATH.
fn tailscale_exe() -> Option<PathBuf> {
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    let p = pf.join(r"Tailscale\tailscale.exe");
    if p.is_file() {
        return Some(p);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join("tailscale.exe")).find(|p| p.is_file())
}

/// Runs tailscale with `args`; (ok, stdout + stderr).
fn tailscale(args: &[&str]) -> Option<(bool, String)> {
    let exe = tailscale_exe()?;
    let mut cmd = Command::new(exe);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let o = hidden(&mut cmd).output().ok()?;
    let mut text = String::from_utf8_lossy(&o.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&o.stderr));
    Some((o.status.success(), text))
}

/// This PC's Tailscale IPv4 (100.x), if Tailscale is installed and connected.
fn tailscale_ip() -> Option<String> {
    let (ok, out) = tailscale(&["ip", "-4"])?;
    if !ok {
        return None;
    }
    out.lines().map(str::trim).find(|l| l.parse::<std::net::Ipv4Addr>().is_ok()).map(str::to_string)
}

fn firewall_rule_exists() -> bool {
    let mut cmd = Command::new("netsh");
    cmd.args(["advfirewall", "firewall", "show", "rule", &format!("name={FW_RULE}")]).stdout(Stdio::null()).stderr(Stdio::null());
    hidden(&mut cmd).status().map(|s| s.success()).unwrap_or(false)
}

/// "host", "host:port", "100.x.y.z" or a MagicDNS name ("pc-name" / "pc-name.tailnet.ts.net") -> an IPv4 + port.
fn resolve(addr: &str) -> Result<(std::net::Ipv4Addr, u16), String> {
    use std::net::ToSocketAddrs;
    let a = addr.trim();
    if a.is_empty() {
        return Err("No server address.".into());
    }
    let (host, port) = match a.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (h, p.parse::<u16>().map_err(|_| format!("Bad port in '{a}'."))?),
        _ => (a, PORT),
    };
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        return Ok((ip, port));
    }
    let found = (host, port).to_socket_addrs().map_err(|e| format!("Couldn't find '{host}': {e}. Is Tailscale connected?"))?;
    for sa in found {
        if let std::net::SocketAddr::V4(v4) = sa {
            return Ok((*v4.ip(), port));
        }
    }
    Err(format!("'{host}' has no IPv4 address."))
}

/// The game's server address file (mods\viper-trainer\mp_server.txt), as the dev menu reads it.
fn write_server_file(package: &Path, ip: std::net::Ipv4Addr, port: u16) -> Result<(), String> {
    let dir = package.join(r"mods\viper-trainer");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join("mp_server.txt"), format!("{ip} {port}")).map_err(|e| e.to_string())
}

fn read_server_file(package: &Path) -> Option<String> {
    let t = fs::read_to_string(package.join(r"mods\viper-trainer\mp_server.txt")).ok()?;
    let mut it = t.split_whitespace();
    Some(format!("{}:{}", it.next()?, it.next().unwrap_or("7777")))
}

fn mp_dir(state: &AppState) -> PathBuf {
    state.layout().gta_root.join("FurrVI-mp")
}

fn exe(dir: &Path) -> PathBuf {
    dir.join(r"server\target\release\furrvi-mp.exe")
}

/// Where the server runs and keeps its files (logs, spawn.txt, host.json): the multiplayer project where this PC has
/// it, else the launcher's own folder (%LOCALAPPDATA%\FurrVI\multiplayer), used with the server the launcher carries.
fn work_dir(state: &AppState) -> PathBuf {
    let dev = mp_dir(state);
    if dev.is_dir() {
        return dev;
    }
    std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("FurrVI").join("multiplayer")).unwrap_or(dev)
}

/// The server to run: the multiplayer project's own build where this PC has the project, else the launcher's.
fn server_bin(state: &AppState) -> Option<PathBuf> {
    let dev = mp_dir(state);
    if dev.is_dir() {
        return Some(exe(&dev)).filter(|p| p.is_file());
    }
    crate::tierbuild::bundled_mp().map(|d| d.join("furrvi-mp.exe")).filter(|p| p.is_file())
}

fn recording(package: &Path) -> PathBuf {
    package.join(r"mods\viper-trainer\mp_recording.bin")
}

/// The last `max` lines of a text file (reads at most the last 64 KB).
fn tail(path: &Path, max: usize) -> Vec<String> {
    let Ok(mut f) = fs::File::open(path) else { return Vec::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(64 * 1024);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return Vec::new();
    }
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<String> = text.lines().filter(|l| !l.trim().is_empty()).map(str::to_string).collect();
    if start > 0 && !lines.is_empty() {
        lines.remove(0); // a partial first line
    }
    let n = lines.len();
    lines.split_off(n.saturating_sub(max)).into_iter().map(|l| redact(&l)).collect()
}

/// Masks every IPv4 address in a log line except tailnet (100.64.0.0/10) and loopback ones, so no real IP shows.
fn redact(line: &str) -> String {
    let b = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() && (i == 0 || !(b[i - 1].is_ascii_digit() || b[i - 1] == b'.')) {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_digit() || b[j] == b'.') {
                j += 1;
            }
            let cand = line[i..j].trim_end_matches('.');
            if let Ok(ip) = cand.parse::<std::net::Ipv4Addr>() {
                let o = ip.octets();
                let ok = ip.is_loopback() || (o[0] == 100 && (64..128).contains(&o[1])) || ip.is_unspecified();
                out.push_str(if ok { cand } else { "x.x.x.x" });
                out.push_str(&line[i + cand.len()..j]);
                i = j;
                continue;
            }
            out.push_str(&line[i..j]);
            i = j;
            continue;
        }
        let ch = line[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// The newest file in `dir` whose name starts with `prefix` and ends with `.log` (not `.err.log`).
fn newest_log(dir: &Path, prefix: &str) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with(prefix) && n.ends_with(".log") && !n.ends_with(".err.log")
        })
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

/// How many `furrvi-mp.exe` processes run on this PC (started here or not).
fn running_count() -> usize {
    let mut cmd = Command::new("tasklist");
    cmd.args(["/FI", "IMAGENAME eq furrvi-mp.exe", "/FO", "CSV", "/NH"]).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).lines().filter(|l| l.contains("furrvi-mp.exe")).count(),
        Err(_) => 0,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MpStatus {
    /// `FurrVI-mp` exists on this PC, or the game has the multiplayer plugin (the page is shown then).
    pub available: bool,
    /// the multiplayer project (`FurrVI-mp`) is on this PC: the test tools (bots, recordings) are shown
    pub dev: bool,
    /// this launcher carries multiplayer (plugin and server): it can put it into the game when a squad plays
    pub bundled: bool,
    /// the game has the multiplayer plugin now
    pub installed: bool,
    /// a server can be started here (the multiplayer project's, or the one the launcher carries)
    pub can_host: bool,
    /// what the game connects to next (mods\viper-trainer\mp_server.txt), "ip:port"; none = 127.0.0.1:7777
    pub game_server: Option<String>,
    pub server_built: bool,
    /// furrvi-mp.exe processes running (the server plus the bot process)
    pub processes: usize,
    pub bind: String,
    pub recording: bool,
    pub recording_samples: u32,
    pub recording_path: String,
    /// the server's last status line ("online N: [...]"), if any
    pub online_line: Option<String>,
    pub server_log: Vec<String>,
    pub bot_log: Vec<String>,
    /// the game plugin's multiplayer lines (connect, players, slots, net stats, accuracy)
    pub game_log: Vec<String>,
}

#[tauri::command]
pub async fn mp_status(state: State<'_, AppState>) -> Result<MpStatus, String> {
    let dir = mp_dir(&state);
    let package = state.layout().package_dir;
    // the page shows where the multiplayer project is (hosting) or where the game has the multiplayer plugin (joining)
    let has_plugin = package.join(r"shvi\plugins\furrvi_mp.asi").is_file();
    let available = dir.is_dir() || has_plugin;
    let bundled = crate::tierbuild::bundled_mp().is_some();
    let server = server_bin(&state);
    let bound = BOUND.lock().unwrap().clone();
    let bind = if bound.is_empty() { BIND.to_string() } else { bound };
    let game_server = read_server_file(&package);
    if !available {
        return Ok(MpStatus {
            available,
            dev: false,
            bundled,
            installed: has_plugin,
            can_host: server.is_some(),
            game_server,
            server_built: false,
            processes: 0,
            bind,
            recording: false,
            recording_samples: 0,
            recording_path: String::new(),
            online_line: None,
            server_log: Vec::new(),
            bot_log: Vec::new(),
            game_log: Vec::new(),
        });
    }
    let logs = work_dir(&state).join("logs");
    let server_log = newest_log(&logs, "server-").map(|p| tail(&p, 14)).unwrap_or_default();
    let bot_log = newest_log(&logs, "bot-").map(|p| tail(&p, 6)).unwrap_or_default();
    let online_line = server_log.iter().rev().find(|l| l.contains("online")).cloned();
    let rec = recording(&package);
    let recording_samples = fs::read(&rec)
        .ok()
        .filter(|b| b.len() >= 16 && &b[0..4] == b"FMPR")
        .map(|b| u32::from_le_bytes([b[8], b[9], b[10], b[11]]))
        .unwrap_or(0);
    let game_log = tail(&package.join(r"shvi\shvi.log"), 4000)
        .into_iter()
        .filter(|l| l.contains("furrvi_mp: M1") || l.contains("furrvi_mp: M0 live") || l.contains("furrvi_mp: M0 snap"))
        .collect::<Vec<_>>();
    let n = game_log.len();
    let game_log = game_log.into_iter().skip(n.saturating_sub(16)).collect();
    Ok(MpStatus {
        available,
        dev: dir.is_dir(),
        bundled,
        installed: has_plugin,
        can_host: server.is_some() || dir.is_dir(),
        game_server,
        server_built: server.is_some(),
        processes: running_count(),
        bind,
        recording: recording_samples > 0,
        recording_samples,
        recording_path: rec.to_string_lossy().into(),
        online_line,
        server_log,
        bot_log,
        game_log,
    })
}

/// The characters the test bots play, in order (Mandy, Vicki), as FurrVI-mp\Start-M1-Test.ps1 uses them.
const BOT_MODELS: &str = "95460bfdb3907738,13ee48c8";

/// Starts the local server and `bots` replay bots (0 = the server only), plus the follow bot (copies you and your car)
/// with `follow`; `idle` makes the bots stand still at the clip's start instead of replaying it. The server always gets
/// FurrVI-mp\spawn.txt (the spawn point set with /setspawn), so this is the same setup as Start-M1-Test.ps1
/// -Bots 2 -Idle -Follow. Stops any running ones first.
#[tauri::command]
pub async fn mp_start(
    state: State<'_, AppState>,
    bots: u32,
    loss: u32,
    jitter: u32,
    follow: Option<bool>,
    idle: Option<bool>,
    tailscale_host: Option<bool>,
) -> Result<(), String> {
    // hosting over Tailscale: bind this PC's 100.x address (only the tailnet reaches it) and point our own game at it
    let bind_addr = if tailscale_host.unwrap_or(false) {
        let ip = tailscale_ip().ok_or("Tailscale isn't connected on this PC (install it and sign in first).")?;
        format!("{ip}:{PORT}")
    } else {
        BIND.to_string()
    };
    let follow = follow.unwrap_or(false);
    let idle = idle.unwrap_or(false);
    let dir = work_dir(&state);
    let package = state.layout().package_dir;
    let Some(bin) = server_bin(&state) else {
        return Err(if mp_dir(&state).is_dir() {
            "The multiplayer server isn't built yet: run `cargo build --release --offline` in FurrVI-mp\\server.".into()
        } else {
            "This launcher build doesn't carry the multiplayer server.".into()
        });
    };
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    stop_all();
    let logs = dir.join("logs");
    fs::create_dir_all(&logs).map_err(|e| e.to_string())?;
    let stamp = chrono_stamp();
    let spawn = |args: Vec<String>, name: &str| -> Result<Child, String> {
        let out = fs::File::create(logs.join(format!("{name}-{stamp}.log"))).map_err(|e| e.to_string())?;
        let err = fs::File::create(logs.join(format!("{name}-{stamp}.err.log"))).map_err(|e| e.to_string())?;
        let mut cmd = Command::new(&bin);
        // FurrVI-mp as the working folder: the server's relative paths (spawn.txt) are the same as from the script
        cmd.current_dir(&dir);
        cmd.args(&args).stdout(out).stderr(err).stdin(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn().map_err(|e| format!("{name}: {e}"))
    };
    let mut kids = Vec::new();
    let spawn_file = dir.join("spawn.txt");
    kids.push(spawn(
        {
            let h = read_host(&dir);
            vec![
                "server".into(),
                "--bind".into(),
                bind_addr.clone(),
                "--spawn-file".into(),
                spawn_file.to_string_lossy().into(),
                "--name".into(),
                if h.name.trim().is_empty() { "FurrVI server".into() } else { h.name.clone() },
                "--desc".into(),
                h.desc.clone(),
                "--max".into(),
                h.max_players.clamp(1, 32).to_string(),
            ]
        },
        "server",
    )?);
    *BOUND.lock().unwrap() = bind_addr.clone();
    if let Some((ip, port)) = bind_addr.rsplit_once(':').and_then(|(h, p)| Some((h.parse().ok()?, p.parse().ok()?))) {
        write_server_file(&package, ip, port)?;
    }
    if bots > 0 || follow {
        let rec = recording(&package);
        if !rec.is_file() {
            CHILDREN.lock().unwrap().extend(kids);
            return Err("The server is running, but there's no recording for the bots: record a bot clip in game first (F4 > Developer > Record bot clip).".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
        kids.push(spawn(
            vec![
                "bot".into(),
                "--replay".into(),
                rec.to_string_lossy().into(),
                "--server".into(),
                bind_addr.clone(),
                "--count".into(),
                bots.min(4).to_string(),
                "--loss".into(),
                loss.min(50).to_string(),
                "--jitter".into(),
                jitter.min(500).to_string(),
                "--models".into(),
                BOT_MODELS.into(),
            ]
            .into_iter()
            .chain(idle.then(|| "--idle".to_string()))
            .chain(follow.then(|| "--follow".to_string()))
            .collect(),
            "bot",
        )?);
    }
    CHILDREN.lock().unwrap().extend(kids);
    Ok(())
}

fn stop_all() {
    BOUND.lock().unwrap().clear();
    for mut c in CHILDREN.lock().unwrap().drain(..) {
        let _ = c.kill();
        let _ = c.wait();
    }
    // ones started elsewhere (FurrVI-mp\Start-M1-Test.ps1, a terminal)
    let mut cmd = Command::new("taskkill");
    cmd.args(["/F", "/IM", "furrvi-mp.exe"]).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.status();
}

/// Stops the local server and bots.
#[tauri::command]
pub async fn mp_stop() -> Result<(), String> {
    stop_all();
    Ok(())
}

/// Opens FurrVI-mp's logs folder.
#[tauri::command]
pub async fn mp_open_logs(state: State<'_, AppState>) -> Result<(), String> {
    let logs = work_dir(&state).join("logs");
    fs::create_dir_all(&logs).map_err(|e| e.to_string())?;
    let mut cmd = Command::new("explorer");
    cmd.arg(&logs);
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn chrono_stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("launcher-{secs}")
}

/// Asks the game to connect to the local server by itself once the world is up (as the in-game toggle F4 >
/// Developer > Multiplayer (local server) does): `mods\viper-trainer\mp_autoconnect.txt` "connect <unix secs>".
/// The dev menu reads it, deletes it, and connects. `on: false` takes back a request (its launch failed).
#[tauri::command]
pub async fn mp_autoconnect(state: State<'_, AppState>, on: bool) -> Result<(), String> {
    let dir = state.layout().package_dir.join(r"mods\viper-trainer");
    let file = dir.join("mp_autoconnect.txt");
    if !on {
        let _ = fs::remove_file(&file);
        return Ok(());
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    fs::write(&file, format!("connect {secs}")).map_err(|e| e.to_string())
}

/// Puts the multiplayer plugin this launcher carries into the game (`on`), or takes it out again. Returns "dev" on a
/// PC with the multiplayer project (its own build is staged by its scripts and never replaced), else "installed" /
/// "removed". The game has to be closed, unless it already runs with the same plugin.
#[tauri::command]
pub async fn mp_install(state: State<'_, AppState>, on: bool) -> Result<String, String> {
    if mp_dir(&state).is_dir() {
        return Ok("dev".into());
    }
    let package = state.layout().package_dir;
    if on {
        crate::tierbuild::install_multiplayer(&package)?;
        Ok("installed".into())
    } else {
        crate::tierbuild::remove_multiplayer(&package)?;
        Ok("removed".into())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TailscaleStatus {
    pub installed: bool,
    /// signed in and connected (it has a 100.x address)
    pub connected: bool,
    pub ip: Option<String>,
    /// this PC's MagicDNS name ("pc-name.tailnet.ts.net"), if MagicDNS is on
    pub dns_name: Option<String>,
    /// the firewall rule for UDP 7777 from the tailnet exists
    pub firewall: bool,
    /// Cloudflare WARP runs here (it can route the 100.x range away from Tailscale)
    pub warp: bool,
    /// Tailscale's own state: "Running", "NeedsLogin", "Stopped", "NeedsMachineAuth", "Starting", "NoState";
    /// "NoService" when tailscale.exe is there but its service doesn't answer; "" when not installed
    pub state: String,
    /// machines on the tailnet (or shared with this one) that are online now
    pub peers_online: u32,
}

/// `tailscale status --json`, parsed (None when the service doesn't answer).
fn ts_status_json() -> Option<serde_json::Value> {
    let (_, out) = tailscale(&["status", "--json"])?;
    let start = out.find('{')?;
    serde_json::from_str(&out[start..]).ok()
}

/// What "Connect" did: `url` is a sign-in page to open; `message` says what happens next.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TsConnect {
    pub url: Option<String>,
    pub message: String,
}

/// Opens Tailscale's own window (its tray app), starting it if it isn't running.
#[tauri::command]
pub async fn mp_tailscale_open() -> Result<(), String> {
    let exe = tailscale_exe().ok_or("Tailscale isn't installed")?;
    let gui = exe.with_file_name("tailscale-ipn.exe");
    if !gui.is_file() {
        return Err("Tailscale's app (tailscale-ipn.exe) wasn't found next to tailscale.exe".into());
    }
    Command::new(gui).spawn().map_err(|e| format!("couldn't open Tailscale: {e}"))?;
    Ok(())
}

/// One-click connect: signs in (returns the sign-in page to open) or turns Tailscale back on.
#[tauri::command]
pub async fn mp_tailscale_connect() -> Result<TsConnect, String> {
    let exe = tailscale_exe().ok_or("Tailscale isn't installed")?;
    let state = ts_status_json()
        .and_then(|v| v.get("BackendState").and_then(|s| s.as_str()).map(str::to_string))
        .unwrap_or_default();
    match state.as_str() {
        "Running" => Ok(TsConnect { url: None, message: "Tailscale is already connected.".into() }),
        "" => {
            // the service doesn't answer: opening the app starts it
            let _ = mp_tailscale_open().await;
            Ok(TsConnect { url: None, message: "Tailscale's service isn't answering; opened the Tailscale app. Sign in there.".into() })
        }
        "NeedsMachineAuth" => Ok(TsConnect {
            url: Some("https://login.tailscale.com/admin/machines".into()),
            message: "This PC is waiting for approval in your Tailscale admin page.".into(),
        }),
        "Stopped" => {
            let (ok, out) = tailscale(&["up", "--timeout=20s"]).ok_or("couldn't run tailscale")?;
            if ok {
                Ok(TsConnect { url: None, message: "Tailscale is on.".into() })
            } else if let Some(url) = out.split_whitespace().find(|w| w.starts_with("https://login.tailscale.com/")) {
                Ok(TsConnect { url: Some(url.to_string()), message: "Sign in to Tailscale in your browser.".into() })
            } else {
                let _ = mp_tailscale_open().await;
                Ok(TsConnect { url: None, message: "Opened the Tailscale app: switch it on there (Connect).".into() })
            }
        }
        _ => {
            // NeedsLogin / NoState: `tailscale login` prints a sign-in link and waits until it's used
            let mut cmd = Command::new(exe);
            cmd.args(["login", "--timeout=10m"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
            let mut child = hidden(&mut cmd).spawn().map_err(|e| format!("couldn't run tailscale login: {e}"))?;
            let (tx, rx) = std::sync::mpsc::channel::<String>();
            for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>), child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>)]
                .into_iter()
                .flatten()
            {
                let tx = tx.clone();
                std::thread::spawn(move || {
                    use std::io::BufRead;
                    for line in std::io::BufReader::new(pipe).lines().map_while(Result::ok) {
                        if let Some(url) = line.split_whitespace().find(|w| w.starts_with("https://")) {
                            let _ = tx.send(url.to_string());
                        }
                    }
                });
            }
            // the login process keeps running until the sign-in is done; it is reaped by a thread
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            match rx.recv_timeout(std::time::Duration::from_secs(20)) {
                Ok(url) => Ok(TsConnect { url: Some(url), message: "Sign in to Tailscale in your browser; this page updates by itself.".into() }),
                Err(_) => {
                    let _ = mp_tailscale_open().await;
                    Ok(TsConnect { url: None, message: "No sign-in link came back; opened the Tailscale app instead. Sign in there.".into() })
                }
            }
        }
    }
}

#[tauri::command]
pub async fn mp_tailscale() -> Result<TailscaleStatus, String> {
    let installed = tailscale_exe().is_some();
    let ip = if installed { tailscale_ip() } else { None };
    let js = if installed { ts_status_json() } else { None };
    let state = match (&js, installed) {
        (_, false) => String::new(),
        (None, true) => "NoService".to_string(),
        (Some(v), true) => v.get("BackendState").and_then(|s| s.as_str()).unwrap_or("NoState").to_string(),
    };
    // online peers: counted only (their addresses are never read)
    let peers_online = js
        .as_ref()
        .and_then(|v| v.get("Peer")?.as_object().map(|m| m.values().filter(|p| p.get("Online").and_then(|o| o.as_bool()).unwrap_or(false)).count() as u32))
        .unwrap_or(0);
    let dns_name = if ip.is_some() {
        tailscale(&["status", "--json"]).and_then(|(ok, out)| {
            if !ok {
                return None;
            }
            let v: serde_json::Value = serde_json::from_str(&out).ok()?;
            let n = v.get("Self")?.get("DNSName")?.as_str()?.trim_end_matches('.').to_string();
            (!n.is_empty()).then_some(n)
        })
    } else {
        None
    };
    let warp = {
        let mut cmd = Command::new("tasklist");
        cmd.args(["/FI", "IMAGENAME eq warp-svc.exe", "/FO", "CSV", "/NH"]).stdout(Stdio::piped()).stderr(Stdio::null());
        hidden(&mut cmd).output().map(|o| String::from_utf8_lossy(&o.stdout).contains("warp-svc.exe")).unwrap_or(false)
    };
    Ok(TailscaleStatus { installed, connected: ip.is_some() && state == "Running", ip, dns_name, firewall: firewall_rule_exists(), warp, state, peers_online })
}

/// Adds (on) or removes the firewall rule: UDP 7777 in, from tailnet addresses only, for the server exe. The release
/// launcher runs as admin; if this one doesn't, the error carries the command to run in an admin PowerShell.
#[tauri::command]
pub async fn mp_firewall(state: State<'_, AppState>, on: bool) -> Result<bool, String> {
    let bin = server_bin(&state).unwrap_or_else(|| exe(&mp_dir(&state)));
    let mut cmd = Command::new("netsh");
    if on {
        if firewall_rule_exists() {
            return Ok(true);
        }
        cmd.args([
            "advfirewall",
            "firewall",
            "add",
            "rule",
            &format!("name={FW_RULE}"),
            "dir=in",
            "action=allow",
            "protocol=UDP",
            &format!("localport={PORT}"),
            "remoteip=100.64.0.0/10",
            &format!("program={}", bin.to_string_lossy()),
            "enable=yes",
        ]);
    } else {
        cmd.args(["advfirewall", "firewall", "delete", "rule", &format!("name={FW_RULE}")]);
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let o = hidden(&mut cmd).output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(format!(
            "Windows refused ({}). Run this in an admin PowerShell instead: New-NetFirewallRule -DisplayName \"{FW_RULE}\" -Direction Inbound -Protocol UDP -LocalPort {PORT} -RemoteAddress 100.64.0.0/10 -Action Allow",
            String::from_utf8_lossy(&o.stdout).trim()
        ));
    }
    Ok(firewall_rule_exists())
}

/// Points the game at a server: "100.x.y.z", "name" or "name:port" (resolved here). Returns "ip:port".
#[tauri::command]
pub async fn mp_set_server(state: State<'_, AppState>, addr: String) -> Result<String, String> {
    let (ip, port) = resolve(&addr)?;
    write_server_file(&state.layout().package_dir, ip, port)?;
    Ok(format!("{ip}:{port}"))
}

/// `tailscale ping` to the host: whether the path is direct (peer to peer) or relayed (DERP), and the latency.
#[tauri::command]
pub async fn mp_ping(addr: String) -> Result<String, String> {
    let (ip, _) = resolve(&addr)?;
    let target = ip.to_string();
    let (_, out) = tailscale(&["ping", "-c", "5", "--timeout", "3s", &target]).ok_or("Tailscale isn't installed on this PC.")?;
    let lines: Vec<&str> = out.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    Ok(lines.join("\n"))
}

// ---------------------------------------------------------------------------------------------------------------
// Server browser, profile, characters and host settings (2026-12-02).
//
// Privacy: servers are found only on the Tailscale network (this PC and the tailnet machines Tailscale lists). Only
// their 100.x Tailscale addresses and machine names are used and shown; the public endpoints `tailscale status`
// also knows (CurAddr, relays) are never read. The server's INFO answer has names and pings, never addresses.

const T_INFO: u8 = 17;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ServerEntry {
    /// "100.x.y.z:7777" (or 127.0.0.1:7777 for the test server on this PC)
    pub address: String,
    /// the Tailscale machine it runs on ("this PC" for your own)
    pub host: String,
    /// its MagicDNS name, when known
    pub dns_name: Option<String>,
    pub own: bool,
    pub local: bool,
    pub ping_ms: u32,
    /// the server's own INFO answer (name, desc, players, max, spawn, uptime, proto, build)
    pub info: serde_json::Value,
}

struct Target {
    addr: std::net::SocketAddrV4,
    host: String,
    dns: Option<String>,
    own: bool,
    local: bool,
}

/// Asks each target for INFO at once; the ones that answer within `wait`.
fn query(targets: Vec<Target>, wait: std::time::Duration) -> Vec<ServerEntry> {
    use std::net::UdpSocket;
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else { return Vec::new() };
    let _ = sock.set_read_timeout(Some(std::time::Duration::from_millis(60)));
    let t0 = std::time::Instant::now();
    let mut sent = Vec::new();
    for (i, t) in targets.iter().enumerate() {
        let mut p = Vec::with_capacity(16);
        p.extend_from_slice(b"FMP1");
        p.extend_from_slice(&[T_INFO, 0, 0, 0]);
        p.extend_from_slice(&0u32.to_le_bytes());
        p.extend_from_slice(&(0x5000_0000u32 + i as u32).to_le_bytes());
        let _ = sock.send_to(&p, t.addr);
        sent.push(std::time::Instant::now());
    }
    let mut out: Vec<ServerEntry> = Vec::new();
    let mut buf = [0u8; 2048];
    while t0.elapsed() < wait && out.len() < targets.len() {
        let Ok((n, _from)) = sock.recv_from(&mut buf) else { continue };
        if n < 16 || &buf[0..4] != b"FMP1" || buf[4] != T_INFO {
            continue;
        }
        let nonce = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let Some(i) = nonce.checked_sub(0x5000_0000).map(|v| v as usize).filter(|&i| i < targets.len()) else { continue };
        if out.iter().any(|e| e.address == targets[i].addr.to_string()) {
            continue;
        }
        let Ok(info) = serde_json::from_slice::<serde_json::Value>(&buf[16..n]) else { continue };
        let t = &targets[i];
        out.push(ServerEntry {
            address: t.addr.to_string(),
            host: t.host.clone(),
            dns_name: t.dns.clone(),
            own: t.own,
            local: t.local,
            ping_ms: sent[i].elapsed().as_millis().min(9999) as u32,
            info,
        });
    }
    out.sort_by(|a, b| b.own.cmp(&a.own).then(a.ping_ms.cmp(&b.ping_ms)));
    out
}

/// The tailnet: (this PC's 100.x IP, its MagicDNS name, online peers as (100.x IP, machine name, MagicDNS name)).
fn tailnet() -> (Option<String>, Option<String>, Vec<(String, String, Option<String>)>) {
    let Some((true, out)) = tailscale(&["status", "--json"]) else { return (tailscale_ip(), None, Vec::new()) };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&out) else { return (tailscale_ip(), None, Vec::new()) };
    let v4 = |n: &serde_json::Value| -> Option<String> {
        n.get("TailscaleIPs")?.as_array()?.iter().filter_map(|x| x.as_str()).find(|x| x.parse::<std::net::Ipv4Addr>().is_ok()).map(str::to_string)
    };
    let dns = |n: &serde_json::Value| -> Option<String> {
        let d = n.get("DNSName")?.as_str()?.trim_end_matches('.').to_string();
        (!d.is_empty()).then_some(d)
    };
    let me = v.get("Self");
    let my_ip = me.and_then(v4).or_else(tailscale_ip);
    let my_dns = me.and_then(dns);
    let mut peers = Vec::new();
    if let Some(map) = v.get("Peer").and_then(|p| p.as_object()) {
        for n in map.values() {
            if n.get("Online").and_then(|o| o.as_bool()) != Some(true) {
                continue;
            }
            let Some(ip) = v4(n) else { continue };
            let name = n.get("HostName").and_then(|h| h.as_str()).unwrap_or("").to_string();
            peers.push((ip, name, dns(n)));
        }
    }
    (my_ip, my_dns, peers)
}

/// Whether this PC's Tailscale knows the machine at `addr` ("100.x.y.z" or "100.x.y.z:port"): this PC itself, a
/// machine of its network, or one shared with it. The squad lobby asks it about the leader's PC. (Listed is enough,
/// online or not: the address only ever comes from the leader's own running launcher.)
#[tauri::command]
pub async fn mp_reach(addr: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ip = addr.rsplit_once(':').map_or(addr.as_str(), |(h, _)| h).trim().to_string();
        if ip.parse::<std::net::Ipv4Addr>().is_err() {
            return false;
        }
        let Some((true, out)) = tailscale(&["status", "--json"]) else { return false };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&out) else { return false };
        tailnet_knows(&v, &ip)
    })
    .await
    .map_err(|e| e.to_string())
}

/// `tailscale status --json`: is `ip` this PC or one of the machines it lists?
fn tailnet_knows(v: &serde_json::Value, ip: &str) -> bool {
    let has = |n: &serde_json::Value| n.get("TailscaleIPs").and_then(|a| a.as_array()).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(ip)));
    v.get("Self").is_some_and(has) || v.get("Peer").and_then(|p| p.as_object()).is_some_and(|m| m.values().any(has))
}

/// Every server reachable now: the test server on this PC, yours on Tailscale, and one on each online tailnet machine.
#[tauri::command]
pub async fn mp_browse() -> Result<Vec<ServerEntry>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let (my_ip, my_dns, peers) = tailnet();
        let mut targets = vec![Target {
            addr: std::net::SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, PORT),
            host: "This PC".into(),
            dns: None,
            own: true,
            local: true,
        }];
        if let Some(ip) = my_ip.and_then(|i| i.parse::<std::net::Ipv4Addr>().ok()) {
            targets.push(Target { addr: std::net::SocketAddrV4::new(ip, PORT), host: "This PC".into(), dns: my_dns, own: true, local: false });
        }
        for (ip, name, dns) in peers {
            if let Ok(ip) = ip.parse::<std::net::Ipv4Addr>() {
                targets.push(Target { addr: std::net::SocketAddrV4::new(ip, PORT), host: name, dns, own: false, local: false });
            }
        }
        query(targets, std::time::Duration::from_millis(1200))
    })
    .await
    .map_err(|e| e.to_string())
}

/// One server by address ("100.x.y.z", "name", "name:port"): for favorites, history and direct connect.
#[tauri::command]
pub async fn mp_query(addr: String) -> Result<Option<ServerEntry>, String> {
    let (ip, port) = resolve(&addr)?;
    tauri::async_runtime::spawn_blocking(move || {
        let local = ip.is_loopback();
        let t = Target { addr: std::net::SocketAddrV4::new(ip, port), host: addr.trim().to_string(), dns: None, own: local, local };
        query(vec![t], std::time::Duration::from_millis(1500)).into_iter().next()
    })
    .await
    .map_err(|e| e.to_string())
}

// --- profile: the name and character the game uses in multiplayer ---

#[derive(Serialize, serde::Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct MpProfile {
    pub name: String,
    /// the character's slug as the menu's /character knows it (e.g. "lucia", "big_mike"); empty = keep yours
    pub character: String,
    /// its model name (for the portrait), e.g. "cs_lucia"
    pub model: String,
}

fn trainer_dir(state: &AppState) -> PathBuf {
    state.layout().package_dir.join(r"mods\viper-trainer")
}

#[tauri::command]
pub async fn mp_profile_get(state: State<'_, AppState>) -> Result<MpProfile, String> {
    let dir = trainer_dir(&state);
    let name = fs::read_to_string(dir.join("mp_name.txt")).unwrap_or_default().lines().next().unwrap_or("").trim().to_string();
    let prof = fs::read_to_string(dir.join("mp_profile.txt")).unwrap_or_default();
    let field = |k: &str| prof.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim().to_string()).unwrap_or_default();
    Ok(MpProfile { name, character: field("character "), model: field("model ") })
}

/// Saves the profile where the game reads it: mp_name.txt (the plugin, on each connect) and mp_profile.txt (the
/// menu switches to the character before it connects).
#[tauri::command]
pub async fn mp_profile_set(state: State<'_, AppState>, profile: MpProfile) -> Result<MpProfile, String> {
    let dir = trainer_dir(&state);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // the plugin keeps 15 characters of letters, digits, - _ . (spaces become _)
    let name: String = profile
        .name
        .trim()
        .chars()
        .map(|c| if c == ' ' { '_' } else { c })
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .take(15)
        .collect();
    fs::write(dir.join("mp_name.txt"), &name).map_err(|e| e.to_string())?;
    let slug: String = profile.character.trim().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    let model: String = profile.model.trim().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    fs::write(dir.join("mp_profile.txt"), format!("character {slug}\nmodel {model}\n")).map_err(|e| e.to_string())?;
    Ok(MpProfile { name, character: slug, model })
}

// --- characters: the menu's cast list, with portraits rendered from the game's own models ---

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MpCharacter {
    pub slug: String,
    pub name: String,
    pub model: String,
    pub story: bool,
    pub portrait: bool,
}

/// What /character calls a name: lower case, runs of other characters become one underscore.
fn slug(name: &str) -> String {
    let mut o = String::new();
    for c in name.chars().flat_map(|c| c.to_lowercase()) {
        if c.is_ascii_alphanumeric() {
            o.push(c);
        } else if !o.ends_with('_') && !o.is_empty() {
            o.push('_');
        }
    }
    o.trim_end_matches('_').to_string()
}

fn portraits_dir(state: &AppState) -> PathBuf {
    mp_dir(state).join("portraits")
}

#[tauri::command]
pub async fn mp_characters(state: State<'_, AppState>) -> Result<Vec<MpCharacter>, String> {
    let dir = portraits_dir(&state);
    let has = |m: &str| dir.join(format!("{m}.webp")).is_file();
    // the story characters first (their portraits: the matching cast renders)
    let mut out: Vec<MpCharacter> = [("Jason", "cs_jason"), ("Lucia", "cs_lucia"), ("Mandy", "cs_mandy")]
        .iter()
        .map(|(n, m)| MpCharacter { slug: slug(n), name: (*n).into(), model: (*m).into(), story: true, portrait: has(m) })
        .collect();
    let cast: Vec<serde_json::Value> =
        fs::read(dir.join("cast.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    for c in cast {
        let (Some(name), Some(model)) = (c.get("name").and_then(|v| v.as_str()), c.get("model").and_then(|v| v.as_str())) else { continue };
        let sl = slug(name);
        if out.iter().any(|o| o.slug == sl) {
            continue;
        }
        out.push(MpCharacter { slug: sl, name: name.into(), model: model.into(), story: false, portrait: has(model) });
    }
    Ok(out)
}

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(data.len().div_ceil(3) * 4);
    for ch in data.chunks(3) {
        let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if ch.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if ch.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}

/// A character's portrait as a data URL (None while it isn't rendered yet).
#[tauri::command]
pub async fn mp_portrait(state: State<'_, AppState>, model: String) -> Result<Option<String>, String> {
    if !model.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Ok(None);
    }
    let p = portraits_dir(&state).join(format!("{model}.webp"));
    Ok(fs::read(p).ok().map(|b| format!("data:image/webp;base64,{}", b64(&b))))
}

// --- hosting: what your server shows and where players spawn ---

#[derive(Serialize, serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HostSettings {
    pub name: String,
    pub desc: String,
    pub max_players: u32,
    /// [x, y, z, heading]; z = -10000 puts players on the ground there (a point picked on the map)
    pub spawn: Option<[f32; 4]>,
    pub spawn_label: String,
}

impl Default for HostSettings {
    fn default() -> Self {
        Self { name: "FurrVI server".into(), desc: String::new(), max_players: 8, spawn: None, spawn_label: String::new() }
    }
}

fn read_host(dir: &Path) -> HostSettings {
    let mut h: HostSettings = fs::read(dir.join("host.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if h.spawn.is_none() {
        if let Ok(t) = fs::read_to_string(dir.join("spawn.txt")) {
            let v: Vec<f32> = t.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            if v.len() >= 4 {
                h.spawn = Some([v[0], v[1], v[2], v[3]]);
            }
        }
    }
    h
}

#[tauri::command]
pub async fn mp_host_get(state: State<'_, AppState>) -> Result<HostSettings, String> {
    Ok(read_host(&work_dir(&state)))
}

/// Saves the host settings; the spawn point goes to FurrVI-mp\spawn.txt, which a running server picks up by itself
/// (name, description and player limit apply when the server starts).
#[tauri::command]
pub async fn mp_host_set(state: State<'_, AppState>, settings: HostSettings) -> Result<HostSettings, String> {
    let dir = work_dir(&state);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut h = settings;
    h.name = h.name.trim().chars().take(48).collect();
    h.desc = h.desc.trim().chars().take(160).collect();
    h.max_players = h.max_players.clamp(1, 32);
    h.spawn_label = h.spawn_label.trim().chars().take(64).collect();
    if let Some(sp) = h.spawn {
        if sp.iter().any(|f| !f.is_finite()) {
            return Err("Bad spawn point.".into());
        }
        fs::write(dir.join("spawn.txt"), format!("{} {} {} {}\n", sp[0], sp[1], sp[2], sp[3])).map_err(|e| e.to_string())?;
    }
    fs::write(dir.join("host.json"), serde_json::to_vec_pretty(&h).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lobby_knows_which_pcs_tailscale_lists() {
        let v = serde_json::json!({
            "Self": { "TailscaleIPs": ["100.64.0.1", "fd7a:115c:a1e0::1"] },
            "Peer": {
                "a": { "TailscaleIPs": ["100.64.0.2"], "Online": true },
                "b": { "TailscaleIPs": ["100.64.0.3"], "Online": false }
            }
        });
        assert!(tailnet_knows(&v, "100.64.0.1"), "this PC");
        assert!(tailnet_knows(&v, "100.64.0.2"));
        assert!(tailnet_knows(&v, "100.64.0.3"), "listed is enough");
        assert!(!tailnet_knows(&v, "100.64.0.9"));
        assert!(!tailnet_knows(&serde_json::json!({}), "100.64.0.1"));
    }
}

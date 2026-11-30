//! Chaos chat bridge for Kick and Rumble. The mod reads Twitch itself over plain IRC but cannot do
//! TLS, so while a game runs the launcher reads Kick (Pusher websocket) and Rumble (the live chat
//! event stream) and hands messages over through `<package>\shvi\chaos_chat.txt`:
//! created only when it does not exist, one `"<platform>\t<user>\t<text>\r\n"` per message. The mod
//! reads and deletes it about every 100 ms; until then new messages wait in a buffer here.

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const FILE_NAME: &str = "chaos_chat.txt";
const KICK_WS: &str = "wss://ws-us2.pusher.com/app/32cbd69e4b950bf97679?protocol=7&client=js&version=8.4.0&flash=false";
/// Messages kept while the mod has not taken the file yet; the oldest go first past this.
const MAX_BUFFER: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ChatBridgePrefs {
    /// Whether FurrVI reads Kick and Rumble at all (kept for older settings; the launcher no longer
    /// offers it: the trainer's Chat voting switch turns voting on and off).
    pub enabled: bool,
    /// Twitch voting on: the channel is in the package's viper.toml (the trainer reads it). Off takes it
    /// out there; the channel stays here so it comes back with the switch.
    pub twitch_on: bool,
    pub twitch_channel: String,
    /// Rumble voting on: FurrVI reads the Rumble chat while the game runs.
    pub rumble_on: bool,
    /// Kick channel name (as in kick.com/<name>).
    pub kick_channel: String,
    /// Rumble live chat: the chat id, a chat popup/stream URL, or the live video's page URL.
    pub rumble: String,
}

impl Default for ChatBridgePrefs {
    fn default() -> Self {
        Self { enabled: true, twitch_on: true, twitch_channel: String::new(), rumble_on: true, kick_channel: String::new(), rumble: String::new() }
    }
}

impl ChatBridgePrefs {
    pub fn sanitize(&mut self) {
        self.kick_channel = self.kick_channel.trim().trim_start_matches('@').to_string();
        if let Some(rest) = self.kick_channel.rsplit("kick.com/").next() {
            self.kick_channel = rest.trim_matches('/').to_string();
        }
        self.rumble = self.rumble.trim().to_string();
    }
}

/// One line of the hand-over file. Tabs and line breaks inside the text would break the format.
pub fn format_line(platform: &str, user: &str, text: &str) -> String {
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ").trim().to_string();
    format!("{platform}\t{}\t{}\r\n", clean(user), clean(text))
}

// ---- hand-over file --------------------------------------------------------------------------

#[derive(Default)]
pub struct Outbox {
    lines: VecDeque<String>,
    pub dropped: u64,
}

impl Outbox {
    pub fn push(&mut self, line: String) {
        if self.lines.len() >= MAX_BUFFER {
            self.lines.pop_front();
            self.dropped += 1;
        }
        self.lines.push_back(line);
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// Writes everything buffered if the mod has taken the last file. Returns how many went out.
    pub fn flush(&mut self, path: &Path) -> std::io::Result<usize> {
        if self.lines.is_empty() {
            return Ok(0);
        }
        let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(0),
            Err(e) => return Err(e),
        };
        let text: String = self.lines.iter().map(String::as_str).collect();
        f.write_all(text.as_bytes())?;
        let n = self.lines.len();
        self.lines.clear();
        Ok(n)
    }
}

// ---- parsing -----------------------------------------------------------------------------------

/// Kick: the chatroom id behind a channel name, from `kick.com/api/v2/channels/<name>`.
pub fn kick_chatroom_id(channel_json: &str) -> Option<u64> {
    let v: serde_json::Value = serde_json::from_str(channel_json).ok()?;
    v.get("chatroom")?.get("id")?.as_u64()
}

/// Kick: a Pusher frame. `Some((user, text))` for a chat message.
pub fn kick_message(frame: &str) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(frame).ok()?;
    if v.get("event")?.as_str()? != "App\\Events\\ChatMessageEvent" {
        return None;
    }
    // Pusher sends `data` as a JSON string.
    let data = v.get("data")?;
    let data: serde_json::Value = match data.as_str() {
        Some(s) => serde_json::from_str(s).ok()?,
        None => data.clone(),
    };
    let user = data.get("sender")?.get("username")?.as_str()?.to_string();
    let text = data.get("content")?.as_str()?.to_string();
    Some((user, text))
}

static RUMBLE_STREAM_ID: Lazy<Regex> = Lazy::new(|| Regex::new(r"chat/(?:api/chat|popup)/([0-9]+)").unwrap());
static RUMBLE_PAGE_ID: Lazy<Regex> = Lazy::new(|| Regex::new(r#"(?:"video_id"\s*:\s*|data-video-id=")([0-9]+)"#).unwrap());

/// Rumble: the chat id from what the user typed, when it is there without fetching anything.
pub fn rumble_chat_id_direct(input: &str) -> Option<String> {
    let s = input.trim();
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) {
        return Some(s.to_string());
    }
    RUMBLE_STREAM_ID.captures(s).map(|c| c[1].to_string())
}

/// Rumble: the chat id of a live video, from its page.
pub fn rumble_chat_id_from_page(html: &str) -> Option<String> {
    RUMBLE_PAGE_ID.captures(html).map(|c| c[1].to_string())
}

/// Rumble: one `data:` event of the chat stream. History (`init`) only teaches user names; new
/// messages (`messages`) come back as (id, user, text).
pub fn rumble_event(json: &str, users: &mut HashMap<String, String>) -> Vec<(String, String, String)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return vec![] };
    let kind = v.get("type").and_then(|t| t.as_str()).unwrap_or("");
    let Some(data) = v.get("data") else { return vec![] };
    let id_str = |x: &serde_json::Value| x.as_str().map(str::to_string).or_else(|| x.as_u64().map(|n| n.to_string()));
    for u in data.get("users").and_then(|u| u.as_array()).into_iter().flatten() {
        if let (Some(id), Some(name)) = (u.get("id").and_then(id_str), u.get("username").and_then(|n| n.as_str())) {
            users.insert(id, name.to_string());
        }
    }
    if kind != "messages" {
        return vec![];
    }
    data.get("messages")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let id = m.get("id").and_then(id_str)?;
            let text = m.get("text")?.as_str()?.to_string();
            let uid = m.get("user_id").and_then(id_str).unwrap_or_default();
            let user = users.get(&uid).cloned().unwrap_or(uid);
            Some((id, user, text))
        })
        .collect()
}

// ---- runtime ---------------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformStatus {
    /// off, waiting (no game), connecting, live, error.
    pub state: String,
    pub detail: String,
    pub forwarded: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeStatus {
    pub kick: PlatformStatus,
    pub rumble: PlatformStatus,
    pub file: Option<String>,
    pub buffered: usize,
    pub dropped: u64,
}

#[derive(Default)]
pub struct Bridge {
    outbox: Mutex<Outbox>,
    status: Mutex<BridgeStatus>,
}

impl Bridge {
    pub fn status(&self) -> BridgeStatus {
        let mut s = self.status.lock().unwrap().clone();
        let o = self.outbox.lock().unwrap();
        s.buffered = o.len();
        s.dropped = o.dropped;
        s
    }

    fn set(&self, platform: &str, state: &str, detail: impl Into<String>) {
        let mut s = self.status.lock().unwrap();
        let p = if platform == "kick" { &mut s.kick } else { &mut s.rumble };
        p.state = state.into();
        p.detail = detail.into();
    }

    fn forward(&self, platform: &str, user: &str, text: &str) {
        self.outbox.lock().unwrap().push(format_line(platform, user, text));
        let mut s = self.status.lock().unwrap();
        if platform == "kick" { &mut s.kick } else { &mut s.rumble }.forwarded += 1;
    }
}

fn agent() -> Result<ureq::Agent, String> {
    let tls = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    Ok(ureq::AgentBuilder::new()
        .tls_connector(Arc::new(tls))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) FurrVI")
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .build())
}

/// What the supervisor needs each tick, read fresh from the app state.
pub struct Tick {
    pub prefs: ChatBridgePrefs,
    pub game_running: bool,
    pub package_dir: PathBuf,
}

/// Runs for the life of the launcher: starts and stops the readers with the game and the settings,
/// and writes the hand-over file every 100 ms.
pub fn spawn_supervisor(bridge: Arc<Bridge>, tick: impl Fn() -> Tick + Send + 'static) {
    std::thread::Builder::new()
        .name("chat-bridge".into())
        .spawn(move || {
            let mut running: Option<(ChatBridgePrefs, Arc<AtomicBool>)> = None;
            let mut last_check = Instant::now() - Duration::from_secs(10);
            let mut file: Option<PathBuf> = None;
            loop {
                if last_check.elapsed() >= Duration::from_secs(2) {
                    last_check = Instant::now();
                    let t = tick();
                    let wanted = (t.prefs.enabled && t.game_running && (!t.prefs.kick_channel.is_empty() || !t.prefs.rumble.is_empty())).then(|| t.prefs.clone());
                    if running.as_ref().map(|r| &r.0) != wanted.as_ref() {
                        if let Some((_, stop)) = running.take() {
                            stop.store(true, Ordering::Relaxed);
                        }
                        for (p, set) in [("kick", !t.prefs.kick_channel.is_empty()), ("rumble", !t.prefs.rumble.is_empty())] {
                            let (state, detail) = match (set, t.game_running) {
                                (false, _) => ("off", "Not set."),
                                (true, false) => ("waiting", "Starts when the game runs."),
                                (true, true) => ("connecting", "Connecting…"),
                            };
                            bridge.set(p, state, detail);
                        }
                        if let Some(prefs) = wanted {
                            let stop = Arc::new(AtomicBool::new(false));
                            if !prefs.kick_channel.is_empty() {
                                let (b, s, ch) = (bridge.clone(), stop.clone(), prefs.kick_channel.clone());
                                let _ = std::thread::Builder::new().name("chat-kick".into()).spawn(move || run_kick(&b, &s, &ch));
                            }
                            if !prefs.rumble.is_empty() {
                                let (b, s, r) = (bridge.clone(), stop.clone(), prefs.rumble.clone());
                                let _ = std::thread::Builder::new().name("chat-rumble".into()).spawn(move || run_rumble(&b, &s, &r));
                            }
                            running = Some((prefs, stop));
                        } else {
                            // Messages from a finished session must not vote in the next one.
                            *bridge.outbox.lock().unwrap() = Outbox::default();
                        }
                    }
                    let shvi = t.package_dir.join("shvi");
                    file = shvi.is_dir().then(|| shvi.join(FILE_NAME));
                    bridge.status.lock().unwrap().file = file.as_ref().map(|f| f.display().to_string());
                }
                if let Some(f) = &file {
                    let _ = bridge.outbox.lock().unwrap().flush(f);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        })
        .expect("chat bridge thread");
}

/// Sleeps up to `secs`, returning early (true) when asked to stop.
fn wait(stop: &AtomicBool, secs: u64) -> bool {
    for _ in 0..secs * 10 {
        if stop.load(Ordering::Relaxed) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    stop.load(Ordering::Relaxed)
}

fn run_kick(bridge: &Bridge, stop: &AtomicBool, channel: &str) {
    let mut backoff = 3;
    while !stop.load(Ordering::Relaxed) {
        match kick_session(bridge, stop, channel) {
            Ok(()) => backoff = 3,
            Err(e) => {
                bridge.set("kick", "error", format!("{e} Retrying in {backoff} s."));
                if wait(stop, backoff) {
                    break;
                }
                backoff = (backoff * 2).min(60);
            }
        }
    }
}

fn kick_session(bridge: &Bridge, stop: &AtomicBool, channel: &str) -> Result<(), String> {
    let chatroom = if channel.chars().all(|c| c.is_ascii_digit()) {
        channel.parse::<u64>().map_err(|e| e.to_string())?
    } else {
        let body = agent()?
            .get(&format!("https://kick.com/api/v2/channels/{channel}"))
            .set("Accept", "application/json")
            .call()
            .map_err(|e| format!("Kick channel \"{channel}\" was not found ({e})."))?
            .into_string()
            .map_err(|e| e.to_string())?;
        kick_chatroom_id(&body).ok_or_else(|| format!("Kick did not give a chatroom for \"{channel}\"."))?
    };
    let (mut ws, _) = tungstenite::connect(KICK_WS).map_err(|e| format!("Kick chat connection failed: {e}."))?;
    // A read timeout lets the loop notice `stop` and send keep-alive pings.
    if let tungstenite::stream::MaybeTlsStream::NativeTls(s) = ws.get_mut() {
        let _ = s.get_ref().set_read_timeout(Some(Duration::from_secs(1)));
    }
    let subscribe = serde_json::json!({ "event": "pusher:subscribe", "data": { "auth": "", "channel": format!("chatrooms.{chatroom}.v2") } }).to_string();
    ws.send(tungstenite::Message::text(subscribe)).map_err(|e| e.to_string())?;
    let mut last_ping = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        if last_ping.elapsed() > Duration::from_secs(60) {
            last_ping = Instant::now();
            let _ = ws.send(tungstenite::Message::text(r#"{"event":"pusher:ping","data":{}}"#));
        }
        match ws.read() {
            Ok(tungstenite::Message::Text(t)) => {
                let t = t.as_str();
                if t.contains("pusher_internal:subscription_succeeded") {
                    bridge.set("kick", "live", format!("Reading kick.com/{channel} (chatroom {chatroom})."));
                } else if t.contains("\"pusher:ping\"") {
                    let _ = ws.send(tungstenite::Message::text(r#"{"event":"pusher:pong","data":{}}"#));
                } else if t.contains("\"pusher:error\"") {
                    if t.contains("4001") {
                        return Err("Kick no longer accepts the public chat key this bridge uses (Pusher error 4001): Kick chat now needs a signed-in connection, so it cannot be read yet.".into());
                    }
                    return Err(format!("Kick chat refused the connection: {t}"));
                } else if let Some((user, text)) = kick_message(t) {
                    bridge.forward("kick", &user, &text);
                }
            }
            Ok(tungstenite::Message::Close(_)) => return Err("Kick chat closed the connection.".into()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => return Err(format!("Kick chat dropped: {e}.")),
        }
    }
    let _ = ws.close(None);
    Ok(())
}

fn run_rumble(bridge: &Bridge, stop: &AtomicBool, input: &str) {
    let mut backoff = 3;
    let mut seen: HashSet<String> = HashSet::new();
    while !stop.load(Ordering::Relaxed) {
        match rumble_session(bridge, stop, input, &mut seen) {
            Ok(()) => backoff = 3,
            Err(e) => {
                bridge.set("rumble", "error", format!("{e} Retrying in {backoff} s."));
                if wait(stop, backoff) {
                    break;
                }
                backoff = (backoff * 2).min(60);
            }
        }
    }
}

fn rumble_session(bridge: &Bridge, stop: &AtomicBool, input: &str, seen: &mut HashSet<String>) -> Result<(), String> {
    let agent = agent()?;
    let id = match rumble_chat_id_direct(input) {
        Some(id) => id,
        None if input.contains("rumble.com") => {
            let html = agent.get(input).call().map_err(|e| format!("Rumble page could not be read ({e}).")).and_then(|r| r.into_string().map_err(|e| e.to_string()))?;
            rumble_chat_id_from_page(&html).ok_or("That Rumble page has no live chat id.")?
        }
        None => return Err("Enter a Rumble chat id or the live stream's URL.".into()),
    };
    let resp = agent
        .get(&format!("https://web7.rumble.com/chat/api/chat/{id}/stream"))
        .set("Accept", "text/event-stream")
        .call()
        .map_err(|e| format!("Rumble chat {id} could not be opened ({e})."))?;
    if resp.status() == 204 {
        return Err(format!("Rumble chat {id} is not live."));
    }
    bridge.set("rumble", "live", format!("Reading Rumble chat {id}."));
    let mut users = HashMap::new();
    let mut reader = BufReader::new(resp.into_reader());
    let mut line = String::new();
    while !stop.load(Ordering::Relaxed) {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => return Err("Rumble chat stream ended.".into()),
            Ok(_) => {
                if let Some(json) = line.trim_end().strip_prefix("data:") {
                    for (mid, user, text) in rumble_event(json.trim(), &mut users) {
                        if seen.insert(mid) {
                            bridge.forward("rumble", &user, &text);
                        }
                    }
                    if seen.len() > 20_000 {
                        seen.clear();
                    }
                }
            }
            // The stream is quiet: reconnect, which also replays only history (skipped).
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return Ok(()),
            Err(e) => return Err(format!("Rumble chat dropped: {e}.")),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_format_and_handshake() {
        assert_eq!(format_line("kick", "a\tb", "vote\r\n2"), "kick\ta b\tvote  2\r\n");
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join(FILE_NAME);
        let mut o = Outbox::default();
        o.push(format_line("kick", "u1", "1"));
        o.push(format_line("rumble", "u2", "#2"));
        assert_eq!(o.flush(&f).unwrap(), 2);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "kick\tu1\t1\r\nrumble\tu2\t#2\r\n");
        // The mod has not taken it yet: new messages wait.
        o.push(format_line("kick", "u3", "3"));
        assert_eq!(o.flush(&f).unwrap(), 0);
        assert_eq!(o.len(), 1);
        std::fs::remove_file(&f).unwrap();
        assert_eq!(o.flush(&f).unwrap(), 1);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "kick\tu3\t3\r\n");
    }

    #[test]
    fn buffer_drops_oldest_past_the_cap() {
        let mut o = Outbox::default();
        for i in 0..MAX_BUFFER + 5 {
            o.push(format!("{i}\n"));
        }
        assert_eq!((o.len(), o.dropped), (MAX_BUFFER, 5));
    }

    #[test]
    fn kick_parsing() {
        assert_eq!(kick_chatroom_id(r#"{"id":668,"slug":"xqc","chatroom":{"id":668,"chatable_type":"App\\Models\\Channel"}}"#), Some(668));
        let frame = r#"{"event":"App\\Events\\ChatMessageEvent","data":"{\"id\":\"x\",\"chatroom_id\":668,\"content\":\"2\",\"type\":\"message\",\"sender\":{\"id\":1,\"username\":\"fox\",\"slug\":\"fox\"}}","channel":"chatrooms.668.v2"}"#;
        assert_eq!(kick_message(frame), Some(("fox".into(), "2".into())));
        assert_eq!(kick_message(r#"{"event":"pusher:connection_established","data":"{}"}"#), None);
    }

    #[test]
    fn rumble_parsing() {
        assert_eq!(rumble_chat_id_direct("451679162").as_deref(), Some("451679162"));
        assert_eq!(rumble_chat_id_direct("https://rumble.com/chat/popup/451679162").as_deref(), Some("451679162"));
        assert_eq!(rumble_chat_id_direct("https://web7.rumble.com/chat/api/chat/451679162/stream").as_deref(), Some("451679162"));
        assert_eq!(rumble_chat_id_direct("https://rumble.com/v7j3esw-weekends.html"), None);
        assert_eq!(rumble_chat_id_from_page(r#"x {"video_id":451679162,"y":1} data-video-id="451679162""#).as_deref(), Some("451679162"));
        let mut users = HashMap::new();
        let init = r#"{"type":"init","data":{"chat":{"id":"1"},"messages":[{"id":"9","user_id":"5","text":"old 1"}],"users":[{"id":"5","username":"Fox"}]}}"#;
        assert!(rumble_event(init, &mut users).is_empty(), "history does not vote");
        let msg = r#"{"type":"messages","data":{"messages":[{"id":"10","user_id":"5","text":"3"},{"id":"11","user_id":"7","text":"1"}],"users":[{"id":"7","username":"Wolf"}]}}"#;
        assert_eq!(rumble_event(msg, &mut users), vec![("10".into(), "Fox".into(), "3".into()), ("11".into(), "Wolf".into(), "1".into())]);
    }

    #[test]
    fn prefs_sanitize() {
        let mut p = ChatBridgePrefs { kick_channel: " https://kick.com/xqc/ ".into(), rumble: " 123 ".into(), ..Default::default() };
        p.sanitize();
        assert_eq!((p.kick_channel.as_str(), p.rumble.as_str()), ("xqc", "123"));
        let mut p = ChatBridgePrefs { kick_channel: "@fox".into(), rumble: String::new(), ..Default::default() };
        p.sanitize();
        assert_eq!(p.kick_channel, "fox");
    }

    /// Reads real Kick chat for 20 s: `cargo test --lib live_kick_chat -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_kick_chat() {
        let b = Arc::new(Bridge::default());
        let stop = Arc::new(AtomicBool::new(false));
        let (b2, s2) = (b.clone(), stop.clone());
        let h = std::thread::spawn(move || run_kick(&b2, &s2, &std::env::var("KICK_CHANNEL").unwrap_or("xqc".into())));
        std::thread::sleep(Duration::from_secs(20));
        stop.store(true, Ordering::Relaxed);
        let _ = h.join();
        let s = b.status();
        eprintln!("kick: {:?} buffered {}", s.kick, s.buffered);
        assert_eq!(s.kick.state, "live", "{}", s.kick.detail);
    }

    /// Reads a live Rumble chat for 20 s: `RUMBLE_CHAT=<id or url> cargo test --lib live_rumble_chat -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_rumble_chat() {
        let b = Arc::new(Bridge::default());
        let stop = Arc::new(AtomicBool::new(false));
        let (b2, s2) = (b.clone(), stop.clone());
        let h = std::thread::spawn(move || run_rumble(&b2, &s2, &std::env::var("RUMBLE_CHAT").expect("RUMBLE_CHAT")));
        std::thread::sleep(Duration::from_secs(20));
        stop.store(true, Ordering::Relaxed);
        let _ = h.join();
        let s = b.status();
        eprintln!("rumble: {:?} buffered {}", s.rumble, s.buffered);
        assert!(s.rumble.state == "live" || s.rumble.forwarded > 0, "{}", s.rumble.detail);
    }
}

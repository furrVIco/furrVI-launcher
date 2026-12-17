//! Discord Rich Presence while the launcher is open: "Playing FurrVI", what the player is doing (in the launcher,
//! or playing MID / HIGH / a custom build, with the time since it started), the FurrVI logo and a "Join today !"
//! button to the FurrVI Discord. Talks to the Discord app on this PC over its local pipe; nothing goes anywhere
//! else. Without Discord running nothing happens, and it connects by itself when Discord starts. Settings →
//! General has the switch (`app.discordPresenceOff`).

use crate::config::Tier;
use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};

/// The "FurrVI" application on Discord's developer portal (its name is what Discord shows as "Playing ...").
pub const CLIENT_ID: &str = "1577088708811685888";
pub const INVITE: &str = "https://discord.gg/furrVI";
pub const BUTTON: &str = "Join today !";
/// The logo, from the public launcher repository (Discord loads https images for presence).
const LOGO: &str = "https://raw.githubusercontent.com/furrVIco/furrVI-launcher/main/src-tauri/icons/128x128@2x.png";

/// What the presence shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    /// switched off in Settings: nothing shown
    Off,
    /// the launcher is open, no game running
    Launcher,
    /// a game started from FurrVI is running ("MID", "HIGH", "VODKA" or "a custom build")
    Playing(String),
}

/// What runs now, from the game processes FurrVI knows.
pub fn status(off: bool, games: &[crate::processes::GameProcess]) -> Status {
    if off {
        return Status::Off;
    }
    match games.first() {
        None => Status::Launcher,
        Some(g) => Status::Playing(match g.tier {
            Some(Tier::Mid) => "MID".into(),
            Some(Tier::High) => "HIGH".into(),
            None if g.name.to_ascii_lowercase().contains("custom") => "a custom build".into(),
            None if g.name.to_ascii_lowercase().starts_with("vodka") => "VODKA".into(),
            None if g.name.to_ascii_lowercase().starts_with("kelvarok") => "KELVAROK".into(),
            None => "GTA VI".into(),
        }),
    }
}

/// The two lines Discord shows under "Playing FurrVI".
pub fn lines(s: &Status) -> (String, String) {
    match s {
        Status::Playing(what) if what == "GTA VI" => ("Playing GTA VI".into(), "with the FurrVI mod menu".into()),
        Status::Playing(what) => (format!("Playing GTA VI · {what}"), "with the FurrVI mod menu".into()),
        _ => ("In the launcher".into(), format!("FurrVI {}", env!("CARGO_PKG_VERSION"))),
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Runs for the launcher's whole life: every few seconds asks `tick` for whether presence is switched off and
/// which games run, and keeps Discord up to date (connecting when Discord starts, reconnecting after it restarts).
pub fn spawn(tick: impl Fn() -> (bool, Vec<crate::processes::GameProcess>) + Send + 'static) {
    std::thread::Builder::new()
        .name("furrvi-discord".into())
        .spawn(move || {
            let mut client: Option<DiscordIpcClient> = None;
            let mut shown: Option<Status> = None;
            let mut since = now_ms();
            loop {
                let (off, games) = tick();
                let want = status(off, &games);
                if want == Status::Off {
                    if let Some(mut c) = client.take() {
                        let _ = c.clear_activity();
                        let _ = c.close();
                    }
                    shown = None;
                } else {
                    if client.is_none() {
                        let mut c = DiscordIpcClient::new(CLIENT_ID);
                        if c.connect().is_ok() {
                            client = Some(c);
                            shown = None;
                        }
                    }
                    if let Some(c) = client.as_mut() {
                        if shown.as_ref() != Some(&want) {
                            // the clock restarts when a game starts or ends
                            if shown.is_some() {
                                since = now_ms();
                            }
                            let (details, state) = lines(&want);
                            let a = activity::Activity::new()
                                .details(details.as_str())
                                .state(state.as_str())
                                .timestamps(activity::Timestamps::new().start(since))
                                .assets(activity::Assets::new().large_image(LOGO).large_text("FurrVI"))
                                .buttons(vec![activity::Button::new(BUTTON, INVITE)]);
                            if c.set_activity(a).is_ok() {
                                shown = Some(want);
                            } else {
                                // Discord closed or restarted: connect again on the next round
                                let _ = c.close();
                                client = None;
                                shown = None;
                            }
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(if client.is_some() { 5 } else { 15 }));
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::processes::GameProcess;

    fn g(name: &str, tier: Option<Tier>) -> GameProcess {
        GameProcess { pid: 1, name: name.into(), path: None, tier }
    }

    #[test]
    fn what_discord_shows() {
        assert_eq!(status(true, &[g("furrvi-high.exe", Some(Tier::High))]), Status::Off);
        assert_eq!(status(false, &[]), Status::Launcher);
        assert_eq!(status(false, &[g("furrvi-high.exe", Some(Tier::High))]), Status::Playing("HIGH".into()));
        assert_eq!(status(false, &[g("vodka.exe", None)]), Status::Playing("VODKA".into()));
        assert_eq!(status(false, &[g("vodka-furrvi.exe", None)]), Status::Playing("VODKA".into()));
        assert_eq!(status(false, &[g("kelvarok-engine.exe", None)]), Status::Playing("KELVAROK".into()));
        assert_eq!(status(false, &[g("furrvi-custom.exe", None)]), Status::Playing("a custom build".into()));
        assert_eq!(lines(&Status::Playing("MID".into())).0, "Playing GTA VI · MID");
        assert!(lines(&Status::Launcher).1.starts_with("FurrVI "));
        assert!(BUTTON.len() <= 32, "Discord caps button labels at 32 characters");
    }

    /// With Discord running: shows the presence for 20 seconds. `cargo test --lib live_presence -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_presence() {
        let mut c = DiscordIpcClient::new(CLIENT_ID);
        c.connect().expect("Discord is not running (or not reachable)");
        let (details, state) = lines(&Status::Launcher);
        c.set_activity(
            activity::Activity::new()
                .details(details.as_str())
                .state(state.as_str())
                .timestamps(activity::Timestamps::new().start(now_ms()))
                .assets(activity::Assets::new().large_image(LOGO).large_text("FurrVI"))
                .buttons(vec![activity::Button::new(BUTTON, INVITE)]),
        )
        .expect("set_activity");
        eprintln!("presence set; check Discord");
        std::thread::sleep(std::time::Duration::from_secs(20));
        let _ = c.clear_activity();
        let _ = c.close();
    }
}

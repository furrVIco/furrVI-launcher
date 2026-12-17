//! Home's "What's new": the latest releases of the launcher and the builds, from their GitHub release notes, so the
//! news is whatever a release says when it is published (no second place to write it). Kept in `news.json` in the
//! config folder for 30 minutes (GitHub allows 60 unauthenticated requests an hour; one refresh asks 6), and shown
//! from there when GitHub can't be reached.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::Manager;

/// (key, label, repository): the cards on Home, and the launcher itself.
const SOURCES: &[(&str, &str, &str)] = &[
    ("launcher", "Launcher", crate::selfupdate::REPO),
    ("high", "HIGH", "furrVIco/furrVI-high"),
    ("max", "MAX", "furrVIco/furrVI-max"),
    ("astra", "ASTRA", "furrVIco/furrVI-astra"),
    ("potato", "POTATO", "furrVIco/furrvi-potato"),
    ("vodka", "VODKA", "furrVIco/furrvi-VDK"),
];
const FRESH_SECS: i64 = 30 * 60;
const KEEP: usize = 15;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewsItem {
    /// "launcher", "high", "max", "astra", "potato", "vodka"
    pub source: String,
    pub label: String,
    pub tag: String,
    pub title: String,
    pub published_at: String,
    /// the release notes (markdown), cut to a sensible length
    pub body: String,
    pub url: String,
    pub prerelease: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NewsFeed {
    pub items: Vec<NewsItem>,
    /// when GitHub was last read (RFC 3339), empty if never
    pub fetched_at: String,
    /// GitHub couldn't be reached this time: the items are the saved ones
    pub stale: bool,
}

fn cache_path(dir: &Path) -> PathBuf {
    dir.join("news.json")
}

/// Version releases only: a repo's tool downloads (`fsr-2.4.0`, `larp-menu-…`) aren't news.
fn is_version_tag(tag: &str) -> bool {
    let t = tag.trim_start_matches("astra-").trim_start_matches("potato-").trim_start_matches("vodka-").trim_start_matches(['v', 'V']);
    t.chars().next().is_some_and(|c| c.is_ascii_digit())
}

pub fn from_releases(source: &str, label: &str, v: &serde_json::Value) -> Vec<NewsItem> {
    let Some(list) = v.as_array() else { return vec![] };
    list.iter()
        .filter(|r| !r.get("draft").and_then(|d| d.as_bool()).unwrap_or(false))
        .filter_map(|r| {
            let s = |k: &str| r.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
            let tag = s("tag_name");
            if !is_version_tag(&tag) {
                return None;
            }
            let url = s("html_url");
            if !url.starts_with("https://github.com/") {
                return None;
            }
            let mut body = s("body").replace("\r\n", "\n");
            if body.chars().count() > 6000 {
                body = body.chars().take(6000).collect::<String>() + "…";
            }
            let name = s("name");
            Some(NewsItem {
                source: source.into(),
                label: label.into(),
                title: if name.trim().is_empty() { format!("{label} {tag}") } else { name.trim().to_string() },
                tag,
                published_at: s("published_at"),
                body,
                url,
                prerelease: r.get("prerelease").and_then(|p| p.as_bool()).unwrap_or(false),
            })
        })
        .collect()
}

fn fetch_repo(agent: &ureq::Agent, repo: &str) -> Result<serde_json::Value, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases?per_page=6");
    let resp = agent
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(15))
        .call()
        .map_err(|e| e.to_string())?;
    let text = resp.into_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn read_cache(dir: &Path) -> Option<NewsFeed> {
    serde_json::from_str(&std::fs::read_to_string(cache_path(dir)).ok()?).ok()
}

fn age_secs(feed: &NewsFeed) -> Option<i64> {
    let at = chrono::DateTime::parse_from_rfc3339(&feed.fetched_at).ok()?;
    Some((chrono::Utc::now() - at.with_timezone(&chrono::Utc)).num_seconds())
}

pub fn feed(dir: &Path, force: bool) -> NewsFeed {
    let cached = read_cache(dir);
    if let Some(c) = &cached {
        if !force && age_secs(c).is_some_and(|a| (0..FRESH_SECS).contains(&a)) {
            return c.clone();
        }
    }
    let Ok(agent) = crate::tierbuild::agent() else {
        return NewsFeed { stale: true, ..cached.unwrap_or_default() };
    };
    let mut items = Vec::new();
    let mut reached = 0;
    for (key, label, repo) in SOURCES {
        // a repo with no releases yet (404) is simply quiet
        if let Ok(v) = fetch_repo(&agent, repo) {
            reached += 1;
            items.extend(from_releases(key, label, &v));
        }
    }
    if reached == 0 {
        return NewsFeed { stale: true, ..cached.unwrap_or_default() };
    }
    items.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    items.truncate(KEEP);
    let feed = NewsFeed { items, fetched_at: chrono::Utc::now().to_rfc3339(), stale: false };
    if let Ok(s) = serde_json::to_string(&feed) {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(cache_path(dir), s);
    }
    feed
}

#[tauri::command]
pub async fn news_feed(app: tauri::AppHandle, force: Option<bool>) -> Result<NewsFeed, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || feed(&dir, force.unwrap_or(false))).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_version_releases_only() {
        let v = serde_json::json!([
            { "tag_name": "v1.1.3", "name": "ASTRA v1.1.3", "body": "- faster", "html_url": "https://github.com/furrVIco/furrVI-astra/releases/tag/v1.1.3", "published_at": "2026-12-06T10:00:00Z", "draft": false, "prerelease": false },
            { "tag_name": "fsr-2.4.0", "name": "FSR", "body": "", "html_url": "https://github.com/x/y/releases/tag/fsr-2.4.0", "published_at": "2026-12-01T10:00:00Z" },
            { "tag_name": "v1.2.0", "name": "", "body": "", "html_url": "https://github.com/x/y/releases/tag/v1.2.0", "published_at": "2026-12-07T10:00:00Z", "draft": true },
            { "tag_name": "astra-v1.0.0", "name": " ", "body": "", "html_url": "https://evil.example/x", "published_at": "2026-11-01T10:00:00Z" }
        ]);
        let items = from_releases("astra", "ASTRA", &v);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "ASTRA v1.1.3");
        assert_eq!(items[0].body, "- faster");
        // VODKA's releases are tagged `vodka-<version>`; a tool tag is not news
        assert_eq!(SOURCES.iter().filter(|(k, ..)| *k == "vodka").count(), 1, "VODKA is a news source once");
        let blog = |tag: &str| serde_json::json!([{ "tag_name": tag, "name": "", "body": "", "html_url": format!("https://github.com/furrVIco/furrvi-VDK/releases/tag/{tag}"), "published_at": "2026-12-08T10:00:00Z" }]);
        assert_eq!(from_releases("vodka", "VODKA", &blog("vodka-1.2.3")).len(), 1, "a vodka- version tag is news");
        assert!(from_releases("vodka", "VODKA", &blog("vodka-menu-1")).is_empty(), "a tool tag is not");
    }

    #[test]
    fn names_untitled_releases() {
        let v = serde_json::json!([{ "tag_name": "v1.0.53", "name": "", "body": "x", "html_url": "https://github.com/furrVIco/furrVI-launcher/releases/tag/v1.0.53", "published_at": "2026-12-06T10:00:00Z" }]);
        assert_eq!(from_releases("launcher", "Launcher", &v)[0].title, "Launcher v1.0.53");
    }
}

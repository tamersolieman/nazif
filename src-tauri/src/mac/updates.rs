//! Which apps are outdated: Homebrew casks, and apps that publish their own
//! (Sparkle) feed. Only the feed address is contacted, as the app itself does.

use crate::mac::{apps, scan};
use rayon::prelude::*;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

#[derive(Serialize, Clone)]
pub struct Update {
    pub id: usize,
    pub name: String,
    pub from: String,
    pub to: String,
    /// "brew" or "feed"
    pub by: &'static str,
}

#[derive(Serialize)]
pub struct Updates {
    pub found: Vec<Update>,
    pub brew: bool,
    /// App Store apps, which are not checked.
    pub store: usize,
}

/// What "Update" may act on: a cask name, or an app to open.
pub enum Target {
    Cask(String),
    App(PathBuf),
}

#[derive(Default)]
pub struct Listed(pub Mutex<Vec<Target>>);

fn brew() -> Option<&'static str> {
    ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"].into_iter().find(|p| Path::new(p).exists())
}

/// A cask name goes into a command, so only plain names pass.
fn sound_cask(name: &str) -> bool {
    !name.starts_with('-') && !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.@+".contains(c))
}

fn parse_brew(json: &[u8]) -> Vec<(String, String, String)> {
    let value: serde_json::Value = serde_json::from_slice(json).unwrap_or_default();
    value["casks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let from = c["installed_versions"].as_str().or_else(|| c["installed_versions"][0].as_str()).unwrap_or("");
            Some((c["name"].as_str()?.to_string(), from.to_string(), c["current_version"].as_str()?.to_string()))
        })
        .filter(|c| sound_cask(&c.0))
        .collect()
}

/// Compares dotted versions number by number.
fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (mut a, mut b) = (parts(a), parts(b));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

/// The highest release version in an appcast, leaving out test channels.
fn latest(feed: &str) -> Option<String> {
    const KEY: &str = "sparkle:shortVersionString";
    feed.split("<item")
        .skip(1)
        .filter(|item| !item.contains("<sparkle:channel"))
        .filter_map(|item| {
            let rest = &item[item.find(KEY)? + KEY.len()..];
            // Written either as an attribute or as an element.
            let (rest, end) = match rest.strip_prefix("=\"") {
                Some(r) => (r, '"'),
                None => (rest.strip_prefix('>')?, '<'),
            };
            let v = rest[..rest.find(end)?].trim();
            (!v.is_empty() && v.len() < 40).then(|| v.to_string())
        })
        .fold(None, |best, v| match best {
            Some(b) if !newer(&v, &b) => Some(b),
            _ => Some(v),
        })
}

fn fetch(url: &str) -> Option<String> {
    if !url.starts_with("https://") {
        return None;
    }
    let out = Command::new("/usr/bin/curl")
        .args(["--silent", "--fail", "--location", "--proto", "=https", "--proto-redir", "=https", "--max-time", "8", "--max-filesize", "4000000", "--", url])
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Where Nazif looks for its own newer version: a small JSON file such as
/// {"version":"0.3.0","url":"https://example.com/download"}.
/// Not set until there is a public download page, and then nothing is contacted.
const RELEASES: Option<&str> = option_env!("NAZIF_UPDATE_URL");

/// The newer version and where to download it, if the release file names one.
fn release(json: &str, current: &str) -> Option<(String, String)> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let (version, url) = (value["version"].as_str()?, value["url"].as_str()?);
    let plain = !version.is_empty() && version.len() < 20 && version.chars().all(|c| c.is_ascii_digit() || c == '.');
    (plain && url.starts_with("https://") && newer(version, current)).then(|| (version.to_string(), url.to_string()))
}

pub fn own_release(current: &str) -> Option<(String, String)> {
    release(&fetch(RELEASES?)?, current)
}

struct Feed {
    app: PathBuf,
    name: String,
    version: String,
    url: String,
}

/// The app names the given casks install, without ".app".
fn cask_apps(json: &[u8]) -> Vec<String> {
    let value: serde_json::Value = serde_json::from_slice(json).unwrap_or_default();
    let all = |v: &serde_json::Value| v.as_array().cloned().unwrap_or_default();
    all(&value["casks"])
        .iter()
        .flat_map(|c| all(&c["artifacts"]))
        .flat_map(|a| all(&a["app"]))
        .filter_map(|n| n.as_str()?.strip_suffix(".app").map(String::from))
        .collect()
}

pub fn check(home: &Path) -> (Updates, Vec<Target>) {
    let mut found = Vec::new();
    let mut targets = Vec::new();
    let brew = brew();
    if let Some(brew) = brew {
        let out = Command::new(brew).args(["outdated", "--cask", "--json=v2"]).output();
        for (name, from, to) in out.map(|o| parse_brew(&o.stdout)).unwrap_or_default() {
            found.push(Update { id: targets.len(), name: name.clone(), from, to, by: "brew" });
            targets.push(Target::Cask(name));
        }
    }
    let squash = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
    let mut casks: Vec<String> = found.iter().map(|u| squash(&u.name)).collect();
    // A cask is often named differently from the app it installs.
    if let Some(brew) = brew.filter(|_| !found.is_empty()) {
        let out = Command::new(brew).args(["info", "--cask", "--json=v2"]).args(found.iter().map(|u| &u.name)).env("HOMEBREW_NO_AUTO_UPDATE", "1").output();
        casks.extend(out.map(|o| cask_apps(&o.stdout)).unwrap_or_default().iter().map(|n| squash(n)));
    }
    let mut store = 0;
    let mut feeds = Vec::new();
    for dir in [PathBuf::from("/Applications"), "/Applications/Utilities".into(), home.join("Applications")] {
        for app in scan::children(&dir, |n, _| n.ends_with(".app")) {
            if app.join("Contents/_MASReceipt").exists() {
                store += 1;
                continue;
            }
            let Ok(info) = plist::Value::from_file(app.join("Contents/Info.plist")) else { continue };
            let text = |k: &str| info.as_dictionary().and_then(|d| d.get(k)).and_then(|v| v.as_string()).map(String::from);
            let name = app.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if let (Some(url), Some(version)) = (text("SUFeedURL"), text("CFBundleShortVersionString")) {
                if !casks.contains(&squash(&name)) && apps::bundle_id(&app).is_some() {
                    feeds.push(Feed { app, name, version, url });
                }
            }
        }
    }
    let mut newer_feeds: Vec<(Feed, String)> = feeds
        .into_par_iter()
        .filter_map(|f| {
            let to = latest(&fetch(&f.url)?)?;
            newer(&to, &f.version).then_some((f, to))
        })
        .collect();
    newer_feeds.sort_by_key(|f| f.0.name.to_lowercase());
    for (f, to) in newer_feeds {
        found.push(Update { id: targets.len(), name: f.name, from: f.version, to, by: "feed" });
        targets.push(Target::App(f.app));
    }
    (Updates { found, brew: brew.is_some(), store }, targets)
}

/// Lets Homebrew update one cask, or opens an app so it can update itself.
pub fn update(target: &Target) -> Result<(), String> {
    let out = match target {
        Target::Cask(name) => Command::new(brew().ok_or("Homebrew is not installed")?).args(["upgrade", "--cask", name]).output(),
        Target::App(app) => Command::new("/usr/bin/open").arg(app).output(),
    }
    .map_err(|e| e.to_string())?;
    out.status.success().then_some(()).ok_or_else(|| String::from_utf8_lossy(&out.stderr).into_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn app_names_of_casks() {
        let json = br#"{"casks":[{"token":"iterm2","artifacts":[{"app":["iTerm.app"]},{"zap":[]}]}]}"#;
        assert_eq!(super::cask_apps(json), ["iTerm"]);
    }

    use super::*;

    #[test]
    fn versions_and_feeds() {
        assert!(newer("1.10.0", "1.9.9") && !newer("2.0", "2.0.0") && newer("3.5.11", "3.5.4"));
        let feed = r#"<rss><item><enclosure sparkle:shortVersionString="1.2"/></item><item><sparkle:shortVersionString>1.10</sparkle:shortVersionString></item>
            <item><sparkle:channel>beta</sparkle:channel><sparkle:shortVersionString>9.0</sparkle:shortVersionString></item></rss>"#;
        assert_eq!(latest(feed).as_deref(), Some("1.10"));
    }

    #[test]
    fn only_a_newer_release_with_a_safe_address_is_announced() {
        let file = |v: &str, u: &str| format!(r#"{{"version":"{v}","url":"{u}"}}"#);
        assert_eq!(release(&file("0.3.0", "https://a.example/d"), "0.2.0"), Some(("0.3.0".into(), "https://a.example/d".into())));
        assert_eq!(release(&file("0.2.0", "https://a.example/d"), "0.2.0"), None);
        assert_eq!(release(&file("0.3.0", "file:///Applications/x.app"), "0.2.0"), None);
        assert_eq!(release(&file("0.3.0 <b>", "https://a.example/d"), "0.2.0"), None);
        assert_eq!(release("not json", "0.2.0"), None);
    }

    #[test]
    fn only_plain_cask_names_reach_the_command() {
        let json = br#"{"casks":[{"name":"iterm2","installed_versions":["3.5.4"],"current_version":"3.5.11"},{"name":"--force","current_version":"1"},{"name":"a b","current_version":"1"}]}"#;
        assert_eq!(parse_brew(json), [("iterm2".into(), "3.5.4".into(), "3.5.11".into())]);
    }
}

//! What Home shows about the computer. Each system fills in what it can read;
//! anything it cannot is left as `None`, never guessed.

use crate::shared::log::{LogEntry, Mode};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize, Default)]
pub struct Health {
    pub model: Option<String>,
    pub chip: Option<String>,
    pub macos: Option<String>,
    pub storage: Option<Storage>,
    /// `None` on a Mac without a battery.
    pub battery: Option<Battery>,
    pub memory: Option<Memory>,
    pub backup: Backup,
    /// `Some(true)` when the drive reports itself healthy.
    pub disk: Option<bool>,
    pub uptime_days: Option<u64>,
    pub cleared: Cleared,
}

#[derive(Serialize)]
pub struct Storage {
    pub name: String,
    pub free: u64,
    pub total: u64,
    /// Free space counts what macOS can purge, as Finder does.
    pub purgeable: bool,
    /// (day since 1970, free bytes), one reading a day, oldest first.
    pub trend: Vec<(u64, u64)>,
}

#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Battery {
    pub capacity: Option<u8>,
    pub cycles: Option<u32>,
}

#[derive(Serialize)]
pub struct Memory {
    /// "good", "look" or "act"
    pub pressure: &'static str,
    pub used: u64,
    pub total: u64,
    pub heaviest: Vec<(String, u64)>,
}

#[derive(Serialize, Default, Debug, PartialEq)]
#[serde(tag = "state", content = "days", rename_all = "lowercase")]
pub enum Backup {
    Done(u64),
    None,
    #[default]
    Unknown,
}

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Cleared {
    /// When the oldest entry of the history was made.
    pub since: Option<u64>,
    pub cleanup: u64,
    pub apps: u64,
    pub files: u64,
    pub trash: u64,
}

/// Keeps one reading a day for the last 30 days and returns them.
pub fn record(store: &Path, day: u64, free: u64) -> Vec<(u64, u64)> {
    let mut all: Vec<(u64, u64)> = std::fs::read(store).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    all.retain(|&(d, _)| d != day && d + 30 >= day && d < day);
    all.push((day, free));
    all.sort_unstable();
    if let Some(dir) = store.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(store, serde_json::to_vec(&all).unwrap_or_default());
    all
}

/// What has really left the disk: deleted for good, or trashed and since gone
/// from the Trash. Each thing counts once.
pub fn cleared(rows: &[LogEntry], gone: impl Fn(&Path) -> bool) -> Cleared {
    let mut c = Cleared { since: rows.iter().map(|r| r.time).min(), ..Default::default() };
    for r in rows {
        let left = match r.mode {
            Mode::Permanent => r.outcome == "removed" && !r.repeat,
            Mode::Trash => r.outcome == "emptied" || (r.outcome == "removed" && r.trashed.as_deref().is_some_and(&gone)),
        };
        if !left {
            continue;
        }
        // Windows writes the same places with the other slash.
        let path = r.path.to_string_lossy().replace('\\', "/").to_lowercase();
        let has = |parts: &[&str]| parts.iter().any(|p| path.contains(p));
        let part = if path.ends_with(".app") || has(&["/application support/", "/containers/"]) {
            &mut c.apps
        } else if has(&["/.trash/", "/$recycle.bin/"]) {
            &mut c.trash
        } else if has(&["cache", "/logs", "/developer/", "/safari", "/cookies", "/chrome", "/temp/", "/crashdumps/", "/wer/", "/explorer/thumbcache"]) {
            &mut c.cleanup
        } else {
            &mut c.files
        };
        *part += r.bytes;
    }
    c
}

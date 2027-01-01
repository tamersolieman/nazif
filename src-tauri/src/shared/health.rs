//! What Home shows about the computer. Each system fills in what it can read;
//! anything it cannot is left as `None`, never guessed.

use serde::Serialize;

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

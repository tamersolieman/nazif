//! One item of a scan, as both systems send it to the screen.

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Found {
    pub id: u32,
    pub rule: &'static str,
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub files: u64,
    pub days: u64,
    pub selected: bool,
    /// Which app or set of duplicates it belongs to.
    pub group: u32,
    pub label: String,
    /// "", "kept", "name", "unsure", "unused" or "protected"
    pub note: &'static str,
}

//! The removal log: one line per step, written by whichever system removes the file.

use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Trash,
    Permanent,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LogEntry {
    pub time: u64,
    pub path: PathBuf,
    pub bytes: u64,
    pub mode: Mode,
    /// "started", "removed" or "failed"
    pub outcome: String,
    #[serde(default)]
    pub files: Vec<PathBuf>,
    /// How many files there were; only the first of them are listed.
    #[serde(default)]
    pub count: u64,
    /// Emptying something already counted when it went to the Trash.
    #[serde(default)]
    pub repeat: bool,
    /// Where macOS put it in the Trash, so it can be put back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trashed: Option<PathBuf>,
    /// What it was called before the Recycle Bin renamed it. Windows only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<PathBuf>,
}

/// File names kept per removal, so the history file stays small.
pub const LISTED: usize = 200;

pub fn append(log: &Path, entry: &LogEntry) -> io::Result<()> {
    if let Some(dir) = log.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut line = serde_json::to_vec(entry)?;
    line.push(b'\n');
    OpenOptions::new().create(true).append(true).open(log)?.write_all(&line)
}

/// Records a removal done by the system itself, such as a Time Machine snapshot.
pub fn record(log: &Path, name: &str, outcome: &str) -> io::Result<()> {
    let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    append(log, &LogEntry { time, path: name.into(), bytes: 0, mode: Mode::Permanent, outcome: outcome.into(), files: Vec::new(), count: 0, repeat: false, trashed: None, from: None })
}

/// Newest first, one row per removal: the latest outcome, with the file list
/// that was written before the removal started.
pub fn read_log(log: &Path, limit: usize) -> io::Result<Vec<LogEntry>> {
    let text = match fs::read_to_string(log) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut rows: Vec<LogEntry> = Vec::new();
    let mut at = std::collections::HashMap::new();
    for entry in text.lines().filter_map(|l| serde_json::from_str::<LogEntry>(l).ok()) {
        match at.get(&(entry.time, entry.path.clone())) {
            Some(&i) => {
                let row: &mut LogEntry = &mut rows[i as usize];
                row.outcome = entry.outcome;
                row.trashed = entry.trashed.or(row.trashed.take());
            }
            None => {
                at.insert((entry.time, entry.path.clone()), rows.len());
                rows.push(entry);
            }
        }
    }
    settle(&mut rows);
    rows.reverse();
    rows.truncate(limit);
    for row in &mut rows {
        row.count = row.count.max(row.files.len() as u64);
        row.files.truncate(LISTED);
    }
    Ok(rows)
}

/// Rows oldest first. Marks what has since been emptied from the Trash, and the
/// removal that emptied it, so its size is not counted twice. A place in the
/// Trash that is used again means the earlier item there is gone.
fn settle(rows: &mut [LogEntry]) {
    let mut held = std::collections::HashMap::new();
    for i in 0..rows.len() {
        if rows[i].outcome != "removed" {
            continue;
        }
        if rows[i].mode == Mode::Permanent {
            if let Some(earlier) = held.remove(&rows[i].path) {
                let earlier: usize = earlier;
                rows[earlier].outcome = "emptied".into();
                rows[i].repeat = true;
            }
        } else if let Some(place) = rows[i].trashed.clone() {
            if let Some(earlier) = held.insert(place, i) {
                rows[earlier].outcome = "emptied".into();
            }
        }
    }
}

/// The history as a spreadsheet file.
pub fn csv(rows: &[LogEntry]) -> String {
    let quote = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("time_ms,path,bytes,mode,outcome\n");
    for r in rows {
        let mode = if r.mode == Mode::Trash { "trash" } else { "permanent" };
        out += &format!("{},{},{},{mode},{}\n", r.time, quote(&r.from.as_ref().unwrap_or(&r.path).to_string_lossy()), r.bytes, r.outcome);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emptied_items_are_counted_once_and_lists_stay_short() {
        let log = std::env::temp_dir().join(format!("nazif-settle-{}.jsonl", std::process::id()));
        let _ = fs::remove_file(&log);
        let row = |time, path: &str, mode, trashed: Option<&str>, n: usize| LogEntry { time, path: path.into(), bytes: 5, mode, outcome: "removed".into(), files: (0..n).map(|i| i.to_string().into()).collect(), count: 0, repeat: false, trashed: trashed.map(Into::into), from: None };
        append(&log, &row(1, "/u/a", Mode::Trash, Some("/u/.Trash/a"), 300)).unwrap();
        append(&log, &row(2, "/u/.Trash/a", Mode::Permanent, None, 1)).unwrap();
        append(&log, &row(3, "/u/b", Mode::Trash, Some("/u/.Trash/b"), 1)).unwrap();
        append(&log, &row(4, "/u/c", Mode::Trash, Some("/u/.Trash/b"), 1)).unwrap();
        let rows = read_log(&log, 10).unwrap();
        let seen: Vec<_> = rows.iter().rev().map(|r| (r.outcome.as_str(), r.repeat)).collect();
        assert_eq!(seen, [("emptied", false), ("removed", true), ("emptied", false), ("removed", false)]);
        assert_eq!((rows[3].count, rows[3].files.len()), (300, 200));
        fs::remove_file(&log).unwrap();
    }
}

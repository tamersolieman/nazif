//! Home's health view on Windows. Storage, time since restart and what Nazif
//! cleared are read; the other checks show as unreadable until they are built.

use crate::shared::health::{cleared, record, Battery, Health, Storage};
use crate::shared::log::read_log;
use crate::win::disk;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::System::SystemInformation::GetTickCount64;

const DAY: u64 = 86_400;

pub fn check(home: &Path, store: &Path, log: &Path) -> Health {
    let today = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) / DAY;
    let (total, used) = disk::disk(home);
    let storage = (total > 0).then(|| {
        let name = home.to_string_lossy().chars().take(2).collect();
        let free = total - used;
        Storage { name, free, total, purgeable: false, trend: record(store, today, free) }
    });
    let rows = read_log(log, usize::MAX).unwrap_or_default();
    let missing = |p: &Path| std::fs::symlink_metadata(p).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    Health {
        storage,
        // A battery with nothing in it keeps its tile, marked as unreadable.
        battery: Some(Battery::default()),
        // SAFETY: takes nothing and returns milliseconds since Windows started.
        uptime_days: Some(unsafe { GetTickCount64() } / 1000 / DAY),
        cleared: cleared(&rows, missing),
        ..Default::default()
    }
}

/// The Windows Settings page behind each button of the health view.
fn page(id: &str) -> Option<&'static str> {
    Some(match id {
        "timemachine" => "ms-settings:backup",
        "battery" => "ms-settings:batterysaver",
        _ => return None,
    })
}

#[tauri::command]
pub fn open_privacy_pane(pane: String) -> Result<(), String> {
    let url = page(&pane).ok_or("unknown pane")?;
    std::process::Command::new("explorer.exe").arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_pages() {
        assert!(page("battery").is_some() && page("x").is_none());
    }

    #[test]
    fn storage_and_uptime_are_read() {
        let dir = std::env::temp_dir().join(format!("nazif-health-{}", std::process::id()));
        let health = check(&std::env::temp_dir(), &dir.join("trend.json"), &dir.join("none.jsonl"));
        let storage = health.storage.unwrap();
        assert!(storage.free < storage.total && storage.trend.len() == 1 && health.uptime_days.is_some() && health.disk.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}

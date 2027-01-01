//! The app on Windows: safe removal, Cleanup, Downloads, History and the first
//! health checks. The other sections are not built yet.

mod bin;
mod disk;
mod folders;
mod health;
mod safe_delete;
mod scan;
mod shell;

use crate::shared::log::{csv, read_log, LogEntry};
use folders::Folders;
use safe_delete::{Guard, Outcome, RECYCLE_BIN};
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::Manager;

/// Runs slow system work off the interface thread.
async fn background<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

#[derive(Default)]
struct Scans(Mutex<HashMap<String, scan::Scan>>);

fn log_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("removed.jsonl"))
}

/// Opens File Explorer with the item selected.
fn show(path: &Path) -> Result<(), String> {
    std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Looks and measures only. Nothing is changed.
#[tauri::command]
async fn scan_area(app: tauri::AppHandle, area: String) -> Result<Vec<serde_json::Value>, String> {
    if !scan::AREAS.contains(&area.as_str()) {
        return Err("unknown area".into());
    }
    background(move || {
        let result = scan::scan(&area, &Folders::this_pc()?);
        let found = result.found.iter().filter_map(|f| serde_json::to_value(f).ok()).collect();
        app.state::<Scans>().0.lock().map_err(|e| e.to_string())?.insert(area, result);
        Ok(found)
    })
    .await
}

#[derive(serde::Deserialize)]
struct Pick {
    area: String,
    ids: Vec<u32>,
}

#[derive(serde::Serialize)]
struct Done {
    area: String,
    id: u32,
    removed: bool,
    running: bool,
}

/// The interface can only name items from the last scan, never a path.
#[tauri::command]
async fn remove_items(app: tauri::AppHandle, picks: Vec<Pick>, permanent_confirmed: bool) -> Result<Vec<Done>, String> {
    if !permanent_confirmed && picks.iter().any(|p| !p.ids.is_empty() && scan::mode(&p.area) == crate::shared::log::Mode::Permanent) {
        return Err("permanent removal needs confirmation".into());
    }
    let log = log_path(&app)?;
    background(move || {
        let guard = Guard::new(&Folders::this_pc()?);
        let state = app.state::<Scans>();
        let mut scans = state.0.lock().map_err(|e| e.to_string())?;
        let mut done = Vec::new();
        for pick in picks {
            // Taken out, so the same scan can never be used twice.
            let Some(result) = scans.remove(&pick.area) else { continue };
            for id in pick.ids {
                let removed = result.locate(id).is_some_and(|(plan, i)| safe_delete::remove(&guard, plan, i, scan::mode(&pick.area), &log, &RECYCLE_BIN) == Outcome::Removed);
                done.push(Done { area: pick.area.clone(), id, removed, running: false });
            }
        }
        Ok(done)
    })
    .await
}

/// Shows an item of the last scan in File Explorer.
#[tauri::command]
fn reveal(app: tauri::AppHandle, area: String, id: u32) -> Result<(), String> {
    let scans = app.state::<Scans>();
    let scans = scans.0.lock().map_err(|e| e.to_string())?;
    let Some((plan, i)) = scans.get(&area).and_then(|s| s.locate(id)) else { return Ok(()) };
    show(&plan.items[i].path)
}

#[tauri::command]
fn protected_folders() -> Result<Vec<String>, String> {
    let folders = Folders::this_pc()?;
    Ok(Guard::new(&folders).protected().iter().map(|p| if *p == folders.home { "~".into() } else { scan::shown(&folders.home, p) }).collect())
}

#[tauri::command]
async fn removal_log(app: tauri::AppHandle) -> Result<Vec<LogEntry>, String> {
    let log = log_path(&app)?;
    background(move || {
        let mut rows = read_log(&log, 500).map_err(|e| e.to_string())?;
        for row in &mut rows {
            // Gone from the Recycle Bin: it can no longer be put back.
            let gone = |p: &PathBuf| std::fs::symlink_metadata(p).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
            if row.outcome == "removed" && row.trashed.as_ref().is_some_and(gone) {
                row.outcome = "emptied".into();
            }
        }
        Ok(rows)
    })
    .await
}

#[tauri::command]
async fn restore_item(app: tauri::AppHandle, time: u64, path: PathBuf) -> Result<(), String> {
    let log = log_path(&app)?;
    background(move || safe_delete::restore(&Folders::this_pc()?, &log, time, &path).map_err(|e| e.to_string())).await
}

/// Saves the log to Downloads as a spreadsheet file and shows it.
#[tauri::command]
async fn export_log(app: tauri::AppHandle) -> Result<(), String> {
    let log = log_path(&app)?;
    background(move || {
        let rows = read_log(&log, usize::MAX).map_err(|e| e.to_string())?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let file = Folders::this_pc()?.downloads.join(format!("nazif-removal-log-{stamp}.csv"));
        // The mark at the start makes Excel read Arabic names correctly.
        std::fs::write(&file, format!("\u{feff}{}", csv(&rows))).map_err(|e| e.to_string())?;
        show(&file)
    })
    .await
}

#[tauri::command]
async fn health_check(app: tauri::AppHandle) -> Result<crate::shared::health::Health, String> {
    let log = log_path(&app)?;
    let store = log.with_file_name("health-trend.json");
    background(move || Ok(health::check(&Folders::this_pc()?.home, &store, &log))).await
}

#[derive(serde::Serialize)]
struct Trash {
    items: usize,
    bytes: u64,
}

#[tauri::command]
async fn trash_info() -> Result<Trash, String> {
    background(move || {
        let found = scan::scan("trash", &Folders::this_pc()?).found;
        Ok(Trash { items: found.len(), bytes: found.iter().map(|f| f.bytes).sum() })
    })
    .await
}

/// Permanent. Returns the bytes freed and how many items stayed.
#[tauri::command]
async fn empty_trash(app: tauri::AppHandle, permanent_confirmed: bool) -> Result<(u64, usize), String> {
    if !permanent_confirmed {
        return Err("permanent removal needs confirmation".into());
    }
    let log = log_path(&app)?;
    background(move || Ok(scan::empty_trash(&Folders::this_pc()?, &log))).await
}

pub fn run() {
    tauri::Builder::default()
        .manage(Scans::default())
        .invoke_handler(tauri::generate_handler![scan_area, remove_items, reveal, protected_folders, removal_log, restore_item, export_log,
            health_check, health::open_privacy_pane, trash_info, empty_trash])
        .run(crate::context())
        .expect("error while running Nazif");
}

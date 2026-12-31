pub mod safe_delete;
pub mod scan;

use safe_delete::{Guard, LogEntry};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::Manager;

fn home() -> Result<std::path::PathBuf, String> {
    std::env::var_os("HOME").map(Into::into).ok_or_else(|| "HOME is not set".into())
}

/// Places macOS only lets an app read once it has Full Disk Access. Not every Mac
/// has every one of them, so any that opens is enough.
#[tauri::command]
fn has_full_disk_access() -> bool {
    let Ok(home) = home() else { return false };
    std::fs::File::open("/Library/Application Support/com.apple.TCC/TCC.db").is_ok()
        || ["Library/Safari", "Library/Mail", "Library/Messages"].iter().any(|p| std::fs::read_dir(home.join(p)).is_ok())
}

#[tauri::command]
fn open_full_disk_access_settings() -> Result<(), String> {
    std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn protected_folders() -> Result<Vec<String>, String> {
    Ok(Guard::new(&home()?).protected())
}

#[derive(Default)]
struct Scans(Mutex<HashMap<String, scan::Scan>>);

fn log_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("removed.jsonl"))
}

/// Looks and measures only. Nothing is changed.
#[tauri::command]
async fn scan_area(app: tauri::AppHandle, area: String) -> Result<Vec<serde_json::Value>, String> {
    if !scan::AREAS.contains(&area.as_str()) {
        return Err("unknown area".into());
    }
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let result = scan::scan(&area, &home, &std::env::temp_dir());
        let found = result.found.iter().filter_map(|f| serde_json::to_value(f).ok()).collect();
        app.state::<Scans>().0.lock().map_err(|e| e.to_string())?.insert(area, result);
        Ok(found)
    })
    .await
    .map_err(|e| e.to_string())?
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
}

/// The interface can only name items from the last scan, never a path.
#[tauri::command]
async fn remove_items(app: tauri::AppHandle, picks: Vec<Pick>, permanent_confirmed: bool) -> Result<Vec<Done>, String> {
    if !permanent_confirmed && picks.iter().any(|p| !p.ids.is_empty() && scan::mode(&p.area) == safe_delete::Mode::Permanent) {
        return Err("permanent removal needs confirmation".into());
    }
    let home = home()?;
    let log = log_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let guard = Guard::new(&home);
        let state = app.state::<Scans>();
        let mut scans = state.0.lock().map_err(|e| e.to_string())?;
        let mut done = Vec::new();
        for pick in picks {
            // Taken out, so the same scan can never be used twice.
            let Some(result) = scans.remove(&pick.area) else { continue };
            for id in pick.ids {
                let removed = result.locate(id).is_some_and(|(plan, i)| {
                    safe_delete::remove(&guard, plan, &[i], scan::mode(&pick.area), &log, &safe_delete::move_to_trash)
                        .first()
                        .is_some_and(|(_, o)| *o == safe_delete::Outcome::Removed)
                });
                done.push(Done { area: pick.area.clone(), id, removed });
            }
        }
        Ok(done)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn removal_log(app: tauri::AppHandle) -> Result<Vec<LogEntry>, String> {
    safe_delete::read_log(&log_path(&app)?, 500).map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .manage(Scans::default())
        .invoke_handler(tauri::generate_handler![has_full_disk_access, open_full_disk_access_settings, protected_folders, scan_area, remove_items, removal_log])
        .run(tauri::generate_context!())
        .expect("error while running Nazif");
}

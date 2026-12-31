pub mod safe_delete;

use safe_delete::{Guard, LogEntry};
use tauri::Manager;

fn home() -> Result<std::path::PathBuf, String> {
    std::env::var_os("HOME").map(Into::into).ok_or_else(|| "HOME is not set".into())
}

/// The TCC database can only be opened by apps that have Full Disk Access.
#[tauri::command]
fn has_full_disk_access() -> bool {
    home().is_ok_and(|h| std::fs::File::open(h.join("Library/Application Support/com.apple.TCC/TCC.db")).is_ok())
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

#[tauri::command]
fn removal_log(app: tauri::AppHandle) -> Result<Vec<LogEntry>, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    safe_delete::read_log(&dir.join("removed.jsonl"), 200).map_err(|e| e.to_string())
}

// No delete command is exposed to the interface yet. Phase 1 adds scanners that
// build a plan in Rust, so the interface only ever picks items by number.
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![has_full_disk_access, open_full_disk_access_settings, protected_folders, removal_log])
        .run(tauri::generate_context!())
        .expect("error while running Nazif");
}

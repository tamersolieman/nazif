//! The app on Windows.

mod apps;
mod bin;
mod disk;
mod files;
mod folders;
mod health;
mod images;
mod lens;
pub mod organize_os;
mod privacy;
mod reg;
mod run;
mod safe_delete;
mod scan;
mod shell;
mod system;
mod tray;
mod updates;

use crate::shared::log::{csv, read_log, LogEntry};
use crate::shared::organize::{self, move_rows, moves_csv, Folder, MoveRow};
use folders::Folders;
use safe_delete::{Guard, Outcome, RECYCLE_BIN};
use std::collections::{HashMap, HashSet};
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
        let folders = Folders::this_pc()?;
        let result = if area == "leftovers" {
            let removed = app.state::<apps::Listed>().removed.lock().map_err(|e| e.to_string())?.clone();
            apps::leftovers(&folders, &apps::installed(), &removed)
        } else {
            scan::scan(&area, &folders)
        };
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
        let mut gone = Vec::new();
        for pick in picks {
            // Taken out, so the same scan can never be used twice.
            let Some(result) = scans.remove(&pick.area) else { continue };
            let ids = allowed(&pick.area, &result, pick.ids.clone());
            for id in pick.ids.iter().copied().filter(|id| !ids.contains(id)) {
                done.push(Done { area: pick.area.clone(), id, removed: false, running: false });
            }
            for id in ids {
                let target = result.locate(id);
                let removed = target.is_some_and(|(plan, i)| safe_delete::remove(&guard, plan, i, scan::mode(&pick.area), &log, &RECYCLE_BIN) == Outcome::Removed);
                if removed && pick.area == "lens" {
                    gone.extend(target.map(|(plan, i)| (plan.items[i].path.clone(), result.found[id as usize].bytes)));
                }
                done.push(Done { area: pick.area.clone(), id, removed, running: false });
            }
        }
        // The map is locked only after the scans are released; `lens_view` takes them the other way round.
        drop(scans);
        if let Ok(mut lens) = app.state::<Lens>().0.lock() {
            for (path, bytes) in gone {
                lens.map.forget(&path, bytes);
            }
        }
        Ok(done)
    })
    .await
}

/// Duplicates and similar photos always keep one of each set, whatever is asked.
fn allowed(area: &str, scan: &scan::Scan, mut ids: Vec<u32>) -> Vec<u32> {
    if area == "dupes" || area == "similar" {
        let group = |id: u32| scan.found.get(id as usize).map(|f| f.group);
        for g in scan.found.iter().map(|f| f.group).collect::<HashSet<_>>() {
            let survives = scan.found.iter().any(|f| f.group == g && !ids.contains(&f.id) && scan.locate(f.id).is_some_and(|(plan, i)| plan.items[i].path.is_file()));
            if !survives {
                ids.retain(|&id| group(id) != Some(g));
            }
        }
    }
    ids
}

#[derive(Default)]
struct Lens(Mutex<LensState>);

#[derive(Default)]
struct LensState {
    map: lens::Map,
    at: PathBuf,
}

#[derive(serde::Serialize)]
struct LensView {
    crumbs: Vec<String>,
    total: u64,
    disk: (u64, u64),
    items: Vec<serde_json::Value>,
}

fn json(found: &[crate::shared::found::Found]) -> Vec<serde_json::Value> {
    found.iter().filter_map(|f| serde_json::to_value(f).ok()).collect()
}

/// `action` is "scan", "refresh", "open" (a folder id) or "up" (a crumb number).
/// The interface never names a path.
#[tauri::command]
async fn lens_view(app: tauri::AppHandle, action: String, index: u32) -> Result<LensView, String> {
    background(move || {
        let folders = Folders::this_pc()?;
        let lens = app.state::<Lens>();
        let mut state = lens.0.lock().map_err(|e| e.to_string())?;
        let scans = app.state::<Scans>();
        match action.as_str() {
            "scan" => {
                let at = state.at.clone();
                state.map = lens::Map::new(&folders.home);
                state.at = if state.map.contains(&at) { at } else { state.map.home.clone() };
            }
            // Only lists again: removals are already taken out of the totals.
            "refresh" => {}
            "open" => {
                let scans = scans.0.lock().map_err(|e| e.to_string())?;
                let next = scans.get("lens").and_then(|s| s.locate(index)).map(|(plan, i)| plan.items[i].path.clone());
                if let Some(next) = next {
                    if state.map.contains(&next) {
                        state.at = next;
                    }
                }
            }
            "up" => {
                let depth = state.map.home.components().count() + index as usize;
                state.at = state.at.components().take(depth).collect();
            }
            _ => return Err("unknown action".into()),
        }
        let result = state.map.list(&folders, &state.at);
        let mut crumbs = vec![scan::name_of(&state.map.home)];
        crumbs.extend(state.at.strip_prefix(&state.map.home).into_iter().flat_map(|p| p.iter().map(|c| c.to_string_lossy().into_owned())));
        let view = LensView { crumbs, total: state.map.size(&state.at), disk: disk::disk(&folders.home), items: json(&result.found) };
        scans.0.lock().map_err(|e| e.to_string())?.insert("lens".into(), result);
        Ok(view)
    })
    .await
}

/// A small picture of an item of the last scan, as a data URL.
#[tauri::command]
async fn thumbnail(app: tauri::AppHandle, id: u32) -> Result<String, String> {
    background(move || {
        let path = {
            let scans = app.state::<Scans>();
            let scans = scans.0.lock().map_err(|e| e.to_string())?;
            let (plan, i) = scans.get("similar").and_then(|s| s.locate(id)).ok_or("unknown picture")?;
            plan.items[i].path.clone()
        };
        let bytes = images::preview(&path).ok_or("no preview")?;
        use base64::Engine as _;
        Ok(format!("data:image/bmp;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
    })
    .await
}

/// The folder being organized. The screen names entries by id, never by path.
#[derive(Default)]
struct Organize(Mutex<OrganizeState>);

#[derive(Default)]
struct OrganizeState {
    /// Chosen in the folder window or dropped on Nazif's window.
    picked: Option<PathBuf>,
    session: organize::Session,
}

fn journal_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("organize.jsonl"))
}

fn folder_shown(path: &Path) -> Folder {
    let text = Folders::this_pc().map_or_else(|_| path.display().to_string(), |f| scan::shown(&f.home, path));
    Folder { name: scan::name_of(path), path: text }
}

/// Downloads, Documents and Desktop, wherever they really are.
fn standard(name: &str) -> Option<PathBuf> {
    let folders = Folders::this_pc().ok()?;
    match name {
        "downloads" => Some(folders.downloads),
        "documents" => folders::documents(),
        "desktop" => folders::desktop(),
        _ => None,
    }
}

/// How many things are in Downloads, Documents and Desktop.
#[tauri::command]
async fn organize_counts() -> Result<Vec<Option<usize>>, String> {
    background(|| {
        let count = |dir: PathBuf| {
            std::fs::read_dir(dir).ok().map(|d| d.flatten().filter(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                !name.starts_with('.') && !name.starts_with("~$") && e.metadata().is_ok_and(|m| !organize_os::hidden(&name, &m))
            }).count())
        };
        Ok(["downloads", "documents", "desktop"].iter().map(|f| standard(f).and_then(count)).collect())
    })
    .await
}

/// Keeps a folder the person chose, if it may be organized. The error is a reason word.
fn keep(app: &tauri::AppHandle, path: &Path) -> Result<Folder, String> {
    let real = organize::allowed_root(&Folders::this_pc()?.home, path)?;
    let folder = folder_shown(&real);
    app.state::<Organize>().0.lock().map_err(|e| e.to_string())?.picked = Some(real);
    Ok(folder)
}

#[tauri::command]
async fn organize_pick(app: tauri::AppHandle) -> Result<Option<Folder>, String> {
    background(move || {
        use tauri_plugin_dialog::DialogExt as _;
        let Some(chosen) = app.dialog().file().blocking_pick_folder() else { return Ok(None) };
        keep(&app, &chosen.into_path().map_err(|e| e.to_string())?).map(Some)
    })
    .await
}

/// `folder` is "downloads", "documents", "desktop" or "picked".
#[tauri::command]
async fn organize_scan(app: tauri::AppHandle, folder: String) -> Result<Vec<organize::Entry>, String> {
    let journal = journal_path(&app)?;
    background(move || {
        let state = app.state::<Organize>();
        let mut state = state.0.lock().map_err(|e| e.to_string())?;
        let chosen = match folder.as_str() {
            "picked" => state.picked.clone(),
            name => standard(name),
        };
        let root = organize::allowed_root(&Folders::this_pc()?.home, &chosen.ok_or("missing")?)?;
        let open = organize::open_files(&root);
        state.session = organize::Session::scan(root, &open, &journal);
        Ok(state.session.entries.clone())
    })
    .await
}

/// Whether the folder being organized is copied to other devices, as OneDrive does.
#[tauri::command]
fn organize_synced(state: tauri::State<Organize>) -> Result<bool, String> {
    Ok(organize_os::syncs(&state.0.lock().map_err(|e| e.to_string())?.session.root))
}

/// "Sort what is inside": returns the subfolder's own children.
#[tauri::command]
async fn organize_open(app: tauri::AppHandle, id: u32) -> Result<Vec<organize::Entry>, String> {
    let journal = journal_path(&app)?;
    background(move || {
        let state = app.state::<Organize>();
        let mut state = state.0.lock().map_err(|e| e.to_string())?;
        let open = organize::open_files(&state.session.root);
        Ok(state.session.open_folder(id, &open, &journal))
    })
    .await
}

#[tauri::command]
async fn organize_clashes(app: tauri::AppHandle, moves: Vec<organize::Move>) -> Result<Vec<organize::Clash>, String> {
    background(move || {
        let state = app.state::<Organize>();
        let state = state.0.lock().map_err(|e| e.to_string())?;
        Ok(organize::clashes(&state.session, &moves))
    })
    .await
}

/// Call only after the person has approved the list.
#[tauri::command]
async fn organize_move(app: tauri::AppHandle, moves: Vec<organize::Move>) -> Result<organize::Moved, String> {
    let journal = journal_path(&app)?;
    background(move || {
        let state = app.state::<Organize>();
        let mut state = state.0.lock().map_err(|e| e.to_string())?;
        let open = organize::open_files(&state.session.root);
        organize::apply(&mut state.session, &moves, &open, &journal).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn organize_undo(app: tauri::AppHandle, time: u64) -> Result<organize::Undone, String> {
    let journal = journal_path(&app)?;
    background(move || {
        // One change to the folder at a time.
        let state = app.state::<Organize>();
        let _state = state.0.lock().map_err(|e| e.to_string())?;
        organize::undo(&journal, time).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn organize_history(app: tauri::AppHandle) -> Result<Vec<MoveRow>, String> {
    let journal = journal_path(&app)?;
    background(move || Ok(move_rows(&journal, folder_shown))).await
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
    let journal = journal_path(&app)?;
    background(move || {
        let rows = read_log(&log, usize::MAX).map_err(|e| e.to_string())?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let file = Folders::this_pc()?.downloads.join(format!("nazif-removal-log-{stamp}.csv"));
        // The mark at the start makes Excel read Arabic names correctly.
        std::fs::write(&file, format!("\u{feff}{}{}", csv(&rows), moves_csv(&organize::runs(&journal)))).map_err(|e| e.to_string())?;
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

#[tauri::command]
fn set_menu_bar(app: tauri::AppHandle, labels: Option<tray::Labels>) -> Result<(), String> {
    tray::set(&app, labels).map_err(|e| e.to_string())
}

#[tauri::command]
async fn programs(app: tauri::AppHandle) -> Result<Vec<apps::Row>, String> {
    background(move || {
        let found = apps::installed();
        let rows = apps::rows(&found);
        *app.state::<apps::Listed>().programs.lock().map_err(|e| e.to_string())? = found;
        Ok(rows)
    })
    .await
}

/// Runs the program's own uninstaller. Call only after the person has confirmed.
#[tauri::command]
async fn uninstall_program(app: tauri::AppHandle, id: usize, permanent_confirmed: bool) -> Result<apps::Uninstalled, String> {
    if !permanent_confirmed {
        return Err("uninstalling needs confirmation".into());
    }
    let log = log_path(&app)?;
    background(move || {
        let state = app.state::<apps::Listed>();
        let program = state.programs.lock().map_err(|e| e.to_string())?.get(id).cloned().ok_or("unknown program")?;
        let done = apps::uninstall(&program, &log)?;
        if matches!(done, apps::Uninstalled::Gone) {
            state.removed.lock().map_err(|e| e.to_string())?.push(program.name);
        }
        Ok(done)
    })
    .await
}

#[tauri::command]
async fn startup_items(app: tauri::AppHandle) -> Result<system::Startup, String> {
    background(move || {
        let (startup, agents) = system::startup();
        *app.state::<system::Listed>().0.lock().map_err(|e| e.to_string())? = agents;
        Ok(startup)
    })
    .await
}

#[tauri::command]
async fn set_startup_item(app: tauri::AppHandle, id: usize, on: bool) -> Result<(), String> {
    background(move || {
        let agent = app.state::<system::Listed>().0.lock().map_err(|e| e.to_string())?.get(id).cloned();
        system::set_agent(&agent.ok_or("unknown item")?, on)
    })
    .await
}

#[tauri::command]
async fn app_permissions() -> Result<Vec<system::Permission>, String> {
    background(|| Ok(system::permissions())).await
}

#[tauri::command]
async fn run_maintenance(task: String) -> Result<&'static str, String> {
    background(move || system::maintain(&task)).await
}

#[derive(serde::Serialize)]
struct Privacy {
    traces: Vec<privacy::Trace>,
    wifi: usize,
}

#[tauri::command]
async fn privacy_traces(app: tauri::AppHandle) -> Result<Privacy, String> {
    background(move || {
        let (traces, groups) = privacy::scan(&Folders::this_pc()?);
        *app.state::<privacy::Listed>().0.lock().map_err(|e| e.to_string())? = groups;
        Ok(Privacy { traces, wifi: privacy::wifi_networks() })
    })
    .await
}

/// For good. Returns how many of the chosen entries were cleared completely.
#[tauri::command]
async fn clear_traces(app: tauri::AppHandle, ids: Vec<usize>, permanent_confirmed: bool) -> Result<usize, String> {
    if !permanent_confirmed {
        return Err("permanent removal needs confirmation".into());
    }
    let log = log_path(&app)?;
    background(move || {
        let guard = Guard::new(&Folders::this_pc()?);
        let groups = std::mem::take(&mut *app.state::<privacy::Listed>().0.lock().map_err(|e| e.to_string())?);
        let mut cleared = 0;
        for (id, group) in groups.iter().enumerate() {
            if !ids.contains(&id) || group.process.is_some_and(privacy::running) {
                continue;
            }
            let mut whole = true;
            for i in 0..group.plan.items.len() {
                whole &= safe_delete::remove(&guard, &group.plan, i, crate::shared::log::Mode::Permanent, &log, &RECYCLE_BIN) == Outcome::Removed;
            }
            cleared += usize::from(whole);
        }
        Ok(cleared)
    })
    .await
}

#[tauri::command]
async fn check_updates(app: tauri::AppHandle) -> Result<updates::Updates, String> {
    background(move || {
        let (found, ids) = updates::check()?;
        *app.state::<updates::Listed>().0.lock().map_err(|e| e.to_string())? = ids;
        Ok(found)
    })
    .await
}

#[tauri::command]
async fn update_app(app: tauri::AppHandle, id: usize) -> Result<(), String> {
    background(move || {
        let wanted = app.state::<updates::Listed>().0.lock().map_err(|e| e.to_string())?.get(id).cloned();
        updates::update(&wanted.ok_or("unknown program")?)
    })
    .await
}

/// Nazif is laid out for a window of at least 1100 by 720. A smaller screen, or a large text size in
/// Windows, gets the same layout drawn smaller instead of a window that runs off the screen.
fn fit(window: &tauri::WebviewWindow) {
    let Ok(Some(monitor)) = window.current_monitor() else { return };
    let area = monitor.work_area().size.to_logical::<f64>(monitor.scale_factor());
    let zoom = (area.width / 1100.0).min(area.height / 720.0).clamp(0.6, 1.0);
    if zoom < 1.0 {
        let _ = window.set_min_size(Some(tauri::LogicalSize::new(1100.0 * zoom, 720.0 * zoom)));
        let _ = window.set_zoom(zoom);
    }
    if area.width < 1200.0 || area.height < 780.0 {
        let _ = window.maximize();
    }
}

pub fn run() {
    tauri::Builder::default()
        // Opening Nazif again brings the one that is running forward. Must be first.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| tray::show_window(app)))
        .manage(Scans::default())
        .manage(Lens::default())
        .manage(Organize::default())
        .manage(apps::Listed::default())
        .manage(system::Listed::default())
        .manage(privacy::Listed::default())
        .manage(updates::Listed::default())
        .manage(tray::State::default())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                fit(&window);
            }
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        // A folder dropped on the window can be organized; the screen gets its name, not the path.
        .on_window_event(|window, event| {
            // With the icon by the clock on, closing the window only hides it.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<tray::State>().labels.lock().is_ok_and(|l| l.is_some()) {
                    api.prevent_close();
                    tray::hide_window(window.app_handle());
                }
            }
            if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                if let Some(path) = paths.first().filter(|p| p.is_dir()) {
                    let result = keep(window.app_handle(), path);
                    let _ = tauri::Emitter::emit(window, "organize-drop", result.map_or_else(|why| serde_json::json!({ "error": why }), |f| serde_json::json!({ "folder": f })));
                }
            }
        })
        .invoke_handler(tauri::generate_handler![scan_area, remove_items, reveal, protected_folders, removal_log, restore_item, export_log,
            health_check, health::open_privacy_pane, trash_info, empty_trash, lens_view, thumbnail,
            organize_counts, organize_pick, organize_scan, organize_synced, organize_open, organize_clashes, organize_move, organize_undo, organize_history,
            set_menu_bar, programs, uninstall_program, startup_items, set_startup_item, app_permissions, run_maintenance, privacy_traces, clear_traces, check_updates, update_app])
        .run(crate::context())
        .expect("error while running Nazif");
}

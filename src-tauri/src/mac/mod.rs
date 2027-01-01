//! Everything that is written for macOS, and the app as it runs there.

pub mod apps;
pub mod files;
pub mod images;
pub mod privacy;
pub mod tray;
pub mod updates;
pub mod lens;
pub mod health;
pub mod organize;
pub mod safe_delete;
pub mod scan;
pub mod system;
pub mod walk;

use safe_delete::{Guard, LogEntry};
use std::collections::{HashMap, HashSet};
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

#[derive(Default)]
struct Lens(Mutex<LensState>);

#[derive(Default)]
struct LensState {
    map: lens::Map,
    at: std::path::PathBuf,
}

#[derive(serde::Serialize)]
struct LensView {
    crumbs: Vec<String>,
    total: u64,
    disk: (u64, u64),
    items: Vec<serde_json::Value>,
}

fn json(found: &[scan::Found]) -> Vec<serde_json::Value> {
    found.iter().filter_map(|f| serde_json::to_value(f).ok()).collect()
}

/// Total and used bytes of the disk the home folder is on.
pub(crate) fn disk(home: &std::path::Path) -> (u64, u64) {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(home.as_os_str().as_bytes()) else { return (0, 0) };
    // SAFETY: statvfs only writes into the zeroed struct it is given.
    let mut v: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut v) } != 0 {
        return (0, 0);
    }
    // "used" counts everything that is not free.
    let total = v.f_blocks as u64 * v.f_frsize as u64;
    (total, total.saturating_sub(v.f_bavail as u64 * v.f_frsize as u64))
}

/// `action` is "scan", "refresh", "open" (a folder id) or "up" (a crumb number).
/// The interface never names a path.
#[tauri::command]
async fn lens_view(app: tauri::AppHandle, action: String, index: u32) -> Result<LensView, String> {
    let home = home()?;
    tauri::async_runtime::spawn_blocking(move || {
        let lens = app.state::<Lens>();
        let mut state = lens.0.lock().map_err(|e| e.to_string())?;
        let scans = app.state::<Scans>();
        match action.as_str() {
            "scan" => {
                let at = state.at.clone();
                state.map = lens::Map::new(&home);
                state.at = if state.map.contains(&at) { at } else { state.map.home.clone() };
            }
            // Only lists again: removals are already taken out of the totals.
            "refresh" => {}
            "open" => {
                let scans = scans.0.lock().map_err(|e| e.to_string())?;
                let next = scans.get("lens").and_then(|s| s.locate(index)).map(|(plan, i)| plan.items[i].path.clone());
                if let Some(next) = next.map(|n| if n.is_absolute() { n } else { state.map.home.join(n) }) {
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
        let result = state.map.list(&state.at);
        let mut crumbs = vec![scan::name_of(&state.map.home)];
        crumbs.extend(state.at.strip_prefix(&state.map.home).into_iter().flat_map(|p| p.iter().map(|c| c.to_string_lossy().into_owned())));
        let view = LensView { crumbs, total: state.map.size(&state.at), disk: disk(&home), items: json(&result.found) };
        scans.0.lock().map_err(|e| e.to_string())?.insert("lens".into(), result);
        Ok(view)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Shows an item of the last scan in Finder.
#[tauri::command]
fn reveal(app: tauri::AppHandle, area: String, id: u32) -> Result<(), String> {
    let scans = app.state::<Scans>();
    let scans = scans.0.lock().map_err(|e| e.to_string())?;
    let Some((plan, i)) = scans.get(&area).and_then(|s| s.locate(id)) else { return Ok(()) };
    std::process::Command::new("/usr/bin/open").arg("-R").arg(&plan.items[i].path).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// The folder being organized. The screen names entries by id, never by path.
#[derive(Default)]
struct Organize(Mutex<OrganizeState>);

#[derive(Default)]
struct OrganizeState {
    /// Chosen in the folder window or dropped on Nazif's window.
    picked: Option<std::path::PathBuf>,
    session: organize::Session,
}

#[derive(serde::Serialize)]
struct Folder {
    name: String,
    /// For showing only, with the home folder written as "~".
    path: String,
}

fn journal_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("organize.jsonl"))
}

fn shown(path: &std::path::Path) -> Folder {
    let tilde = home().ok().and_then(|h| path.strip_prefix(h).ok().map(|rest| format!("~/{}", rest.display())));
    Folder { name: scan::name_of(path), path: tilde.unwrap_or_else(|| path.display().to_string()) }
}

const STANDARD: [&str; 3] = ["Downloads", "Documents", "Desktop"];

/// How many things are in Downloads, Documents and Desktop.
#[tauri::command]
async fn organize_counts() -> Result<Vec<Option<usize>>, String> {
    let home = home()?;
    background(move || {
        Ok(STANDARD.iter().map(|f| std::fs::read_dir(home.join(f)).ok().map(|d| d.flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count())).collect())
    })
    .await
}

/// Keeps a folder the person chose, if it may be organized. The error is a reason word.
fn keep(app: &tauri::AppHandle, path: &std::path::Path) -> Result<Folder, String> {
    let real = organize::allowed_root(&home()?, path)?;
    let folder = shown(&real);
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
    let home = home()?;
    let journal = journal_path(&app)?;
    background(move || {
        let state = app.state::<Organize>();
        let mut state = state.0.lock().map_err(|e| e.to_string())?;
        let chosen = match STANDARD.iter().find(|f| f.eq_ignore_ascii_case(&folder)) {
            Some(name) => home.join(name),
            None => state.picked.clone().ok_or("missing")?,
        };
        let root = organize::allowed_root(&home, &chosen)?;
        let open = organize::open_files(&root);
        state.session = organize::Session::scan(root, &open, &journal);
        Ok(state.session.entries.clone())
    })
    .await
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

#[derive(serde::Serialize)]
struct MoveRow {
    time: u64,
    folder: Folder,
    bytes: u64,
    /// "name → Folder/name", for showing only.
    files: Vec<String>,
    moved: usize,
    can_undo: bool,
    undone: bool,
}

fn move_rows(journal: &std::path::Path) -> Vec<MoveRow> {
    organize::runs(journal)
        .into_iter()
        .take(100)
        .map(|run| {
            let done: Vec<_> = run.steps.iter().enumerate().filter(|(i, _)| !run.failed.contains(i)).map(|(_, s)| s).collect();
            let inside = |p: &std::path::Path| p.strip_prefix(&run.root).unwrap_or(p).display().to_string();
            MoveRow {
                time: run.time,
                folder: shown(&run.root),
                bytes: done.iter().map(|s| s.bytes).sum(),
                files: done.iter().take(200).map(|s| format!("{} → {}", inside(&s.from), inside(&s.to))).collect(),
                moved: done.len(),
                can_undo: !run.pending().is_empty(),
                undone: !run.restored.is_empty() && run.pending().is_empty(),
            }
        })
        .collect()
}

#[tauri::command]
async fn organize_history(app: tauri::AppHandle) -> Result<Vec<MoveRow>, String> {
    let journal = journal_path(&app)?;
    background(move || Ok(move_rows(&journal))).await
}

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
        let found = json(&result.found);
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
    /// The app is open, so nothing of it was touched.
    running: bool,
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
        let mut gone = Vec::new();
        for pick in picks {
            // Taken out, so the same scan can never be used twice.
            let Some(result) = scans.remove(&pick.area) else { continue };
            let ids = allowed(&pick.area, &result, pick.ids.clone());
            let mut blocked_groups = HashSet::new();
            // An app goes first: if it stays, its files stay too.
            let mut ordered = ids.clone();
            ordered.sort_by_key(|&id| result.found.get(id as usize).is_none_or(|f| f.rule != "app"));
            for id in pick.ids.iter().copied().filter(|id| !ids.contains(id)) {
                done.push(Done { area: pick.area.clone(), id, removed: false, running: false });
            }
            for id in ordered {
                let Some(found) = result.found.get(id as usize) else { continue };
                let target = result.locate(id);
                let running = found.rule == "app" && target.is_some_and(|(plan, i)| apps::is_running(&plan.items[i].path));
                let removed = !running
                    && !blocked_groups.contains(&found.group)
                    && target.is_some_and(|(plan, i)| {
                        safe_delete::remove(&guard, plan, &[i], scan::mode(&pick.area), &log, &safe_delete::move_to_trash)
                            .first()
                            .is_some_and(|(_, o)| *o == safe_delete::Outcome::Removed)
                    });
                if removed && pick.area == "lens" {
                    gone.extend(target.map(|(plan, i)| (plan.items[i].path.clone(), found.bytes)));
                }
                if pick.area == "apps" && found.rule == "app" && !removed {
                    blocked_groups.insert(found.group);
                }
                done.push(Done { area: pick.area.clone(), id, removed, running });
            }
            let mine = || done.iter().filter(|d| d.area == pick.area);
            if pick.area == "apps" && mine().any(|d| d.running) && !mine().any(|d| d.removed) {
                scans.insert(pick.area, result);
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
    .map_err(|e| e.to_string())?
}

/// Limits that hold whatever the interface asks for: duplicates always keep one
/// copy, and one uninstall covers one app.
fn allowed(area: &str, scan: &scan::Scan, mut ids: Vec<u32>) -> Vec<u32> {
    let group = |id: u32| scan.found.get(id as usize).map(|f| f.group);
    match area {
        "apps" => {
            if ids.iter().map(|&id| group(id)).collect::<HashSet<_>>().len() > 1 {
                ids.clear();
            }
        }
        "dupes" | "similar" => {
            for g in scan.found.iter().map(|f| f.group).collect::<HashSet<_>>() {
                let survives = scan.found.iter().any(|f| {
                    f.group == g && !ids.contains(&f.id) && scan.locate(f.id).is_some_and(|(plan, i)| plan.items[i].path.is_file())
                });
                if !survives {
                    ids.retain(|&id| group(id) != Some(g));
                }
            }
        }
        _ => {}
    }
    ids
}

/// Runs slow system work off the interface thread.
async fn background<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn startup_items(app: tauri::AppHandle) -> Result<system::Startup, String> {
    let home = home()?;
    background(move || {
        let (startup, agents) = system::startup(&home);
        *app.state::<system::Listed>().0.lock().map_err(|e| e.to_string())? = agents;
        Ok(startup)
    })
    .await
}

/// Names an item of the last list, never a label or path.
#[tauri::command]
async fn set_startup_item(app: tauri::AppHandle, id: usize, on: bool) -> Result<(), String> {
    let home = home()?;
    background(move || {
        let agent = app.state::<system::Listed>().0.lock().map_err(|e| e.to_string())?.get(id).cloned();
        system::set_agent(&home, &agent.ok_or("unknown item")?, on)
    })
    .await
}

#[tauri::command]
async fn app_permissions() -> Result<Vec<system::Permission>, String> {
    let home = home()?;
    background(move || system::permissions(&home)).await
}

#[tauri::command]
fn open_privacy_pane(pane: String) -> Result<(), String> {
    let url = system::pane(&pane).ok_or("unknown pane")?;
    std::process::Command::new("/usr/bin/open").arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
async fn snapshots() -> Result<Vec<String>, String> {
    background(system::snapshots).await
}

#[tauri::command]
async fn delete_snapshots(app: tauri::AppHandle, dates: Vec<String>, permanent_confirmed: bool) -> Result<usize, String> {
    if !permanent_confirmed {
        return Err("permanent removal needs confirmation".into());
    }
    let log = log_path(&app)?;
    background(move || system::delete_snapshots(&dates, &log)).await
}

/// Returns "done", "cancelled" or "failed".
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
    let home = home()?;
    background(move || {
        let (traces, groups) = privacy::scan(&home);
        *app.state::<privacy::Listed>().0.lock().map_err(|e| e.to_string())? = groups;
        Ok(Privacy { traces, wifi: privacy::wifi_networks() })
    })
    .await
}

/// Permanent. Returns how many of the chosen entries were fully cleared.
#[tauri::command]
async fn clear_traces(app: tauri::AppHandle, ids: Vec<usize>, permanent_confirmed: bool) -> Result<usize, String> {
    if !permanent_confirmed {
        return Err("permanent removal needs confirmation".into());
    }
    let home = home()?;
    let log = log_path(&app)?;
    background(move || {
        let guard = Guard::new(&home);
        // Taken out, so one list is cleared once.
        let groups = std::mem::take(&mut *app.state::<privacy::Listed>().0.lock().map_err(|e| e.to_string())?);
        let mut cleared = 0;
        for (id, group) in groups.iter().enumerate() {
            if !ids.contains(&id) || group.process.is_some_and(privacy::running) {
                continue;
            }
            let all: Vec<usize> = (0..group.plan.items.len()).filter(|&i| group.plan.items[i].blocked.is_none()).collect();
            let done = safe_delete::remove(&guard, &group.plan, &all, safe_delete::Mode::Permanent, &log, &safe_delete::move_to_trash);
            cleared += usize::from(done.iter().all(|(_, o)| *o == safe_delete::Outcome::Removed));
        }
        Ok(cleared)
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

#[tauri::command]
async fn check_updates(app: tauri::AppHandle) -> Result<updates::Updates, String> {
    let home = home()?;
    background(move || {
        let (found, targets) = updates::check(&home);
        *app.state::<updates::Listed>().0.lock().map_err(|e| e.to_string())? = targets;
        Ok(found)
    })
    .await
}

#[tauri::command]
async fn update_app(app: tauri::AppHandle, id: usize) -> Result<(), String> {
    background(move || {
        let state = app.state::<updates::Listed>();
        let targets = state.0.lock().map_err(|e| e.to_string())?;
        updates::update(targets.get(id).ok_or("unknown app")?)
    })
    .await
}

/// The download address of a newer Nazif, kept here so the screen never passes one in.
#[derive(Default)]
struct Release(std::sync::Mutex<Option<String>>);

#[tauri::command]
async fn app_update(app: tauri::AppHandle) -> Result<Option<String>, String> {
    background(move || {
        let found = updates::own_release(&app.package_info().version.to_string());
        let (version, url) = found.unzip();
        *app.state::<Release>().0.lock().map_err(|e| e.to_string())? = url;
        Ok(version)
    })
    .await
}

#[tauri::command]
fn open_app_update(release: tauri::State<Release>) -> Result<(), String> {
    let url = release.0.lock().map_err(|e| e.to_string())?.clone().ok_or("no update")?;
    std::process::Command::new("/usr/bin/open").arg(url).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn set_menu_bar(app: tauri::AppHandle, labels: Option<tray::Labels>) -> Result<(), String> {
    tray::set(&app, labels).map_err(|e| e.to_string())
}

#[tauri::command]
async fn restore_item(app: tauri::AppHandle, time: u64, path: std::path::PathBuf) -> Result<(), String> {
    let home = home()?;
    let log = log_path(&app)?;
    background(move || safe_delete::restore(&home, &log, time, &path).map_err(|e| e.to_string())).await
}

/// Saves the log to Downloads as a spreadsheet file and shows it.
#[tauri::command]
async fn export_log(app: tauri::AppHandle) -> Result<(), String> {
    let home = home()?;
    let log = log_path(&app)?;
    let journal = journal_path(&app)?;
    background(move || {
        let rows = safe_delete::read_log(&log, usize::MAX).map_err(|e| e.to_string())?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let file = home.join(format!("Downloads/nazif-removal-log-{stamp}.csv"));
        std::fs::write(&file, csv(&rows) + &moves_csv(&organize::runs(&journal))).map_err(|e| e.to_string())?;
        std::process::Command::new("/usr/bin/open").arg("-R").arg(&file).spawn().map(|_| ()).map_err(|e| e.to_string())
    })
    .await
}

fn csv(rows: &[safe_delete::LogEntry]) -> String {
    let quote = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("time_ms,path,bytes,mode,outcome\n");
    for r in rows {
        let mode = if r.mode == safe_delete::Mode::Trash { "trash" } else { "permanent" };
        out += &format!("{},{},{},{mode},{}\n", r.time, quote(&r.path.to_string_lossy()), r.bytes, r.outcome);
    }
    out
}

/// Organize's moves, in the same columns: path is where it was.
fn moves_csv(runs: &[organize::Run]) -> String {
    let quote = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::new();
    for run in runs {
        for (i, step) in run.steps.iter().enumerate().filter(|(i, _)| !run.failed.contains(i)) {
            let outcome = if run.restored.contains(&i) { "put back from" } else { "moved to" };
            let cell = format!("{outcome} {}", step.to.to_string_lossy());
            out += &format!("{},{},{},move,{}\n", run.time, quote(&step.from.to_string_lossy()), step.bytes, quote(&cell));
        }
    }
    out
}

#[tauri::command]
async fn removal_log(app: tauri::AppHandle) -> Result<Vec<LogEntry>, String> {
    let log = log_path(&app)?;
    background(move || {
        let mut rows = safe_delete::read_log(&log, 500).map_err(|e| e.to_string())?;
        for row in &mut rows {
            // Gone from the Trash: it can no longer be put back.
            let gone = |p: &std::path::PathBuf| std::fs::symlink_metadata(p).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
            if row.outcome == "removed" && row.trashed.as_ref().is_some_and(gone) {
                row.outcome = "emptied".into();
            }
        }
        Ok(rows)
    })
    .await
}

#[derive(serde::Serialize)]
struct Trash {
    items: usize,
    bytes: u64,
}

/// Reads the Mac's condition for Home. Changes nothing but the day's free-space reading.
#[tauri::command]
async fn health_check(app: tauri::AppHandle) -> Result<health::Health, String> {
    let home = home()?;
    let log = log_path(&app)?;
    let store = log.with_file_name("health-trend.json");
    background(move || Ok(health::check(&home, &store, &log))).await
}

#[tauri::command]
async fn trash_info() -> Result<Trash, String> {
    let home = home()?;
    background(move || {
        let found = scan::scan("trash", &home, &std::env::temp_dir()).found;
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
    let home = home()?;
    let log = log_path(&app)?;
    background(move || Ok(scan::empty_trash(&home, &std::env::temp_dir(), &log))).await
}

pub fn run() {
    tauri::Builder::default()
        .manage(Scans::default())
        .manage(Lens::default())
        .manage(system::Listed::default())
        .manage(privacy::Listed::default())
        .manage(updates::Listed::default())
        .manage(tray::State::default())
        .manage(Release::default())
        .manage(Organize::default())
        .plugin(tauri_plugin_dialog::init())
        // With the menu bar item on, closing the window only hides it.
        .on_window_event(|window, event| {
            // A folder dropped on the window can be organized; the screen gets its name, not the path.
            if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                if let Some(path) = paths.first().filter(|p| p.is_dir()) {
                    let result = keep(window.app_handle(), path);
                    let _ = tauri::Emitter::emit(window, "organize-drop", result.map_or_else(|why| serde_json::json!({ "error": why }), |f| serde_json::json!({ "folder": f })));
                }
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<tray::State>().labels.lock().is_ok_and(|l| l.is_some()) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![has_full_disk_access, open_full_disk_access_settings, protected_folders, scan_area, remove_items, lens_view, reveal, removal_log,
            startup_items, set_startup_item, app_permissions, open_privacy_pane, snapshots, delete_snapshots, run_maintenance,
            privacy_traces, clear_traces, thumbnail, check_updates, update_app, set_menu_bar, restore_item, export_log,
            app_update, open_app_update,
            health_check, trash_info, empty_trash,
            organize_counts, organize_pick, organize_scan, organize_open, organize_clashes, organize_move, organize_undo, organize_history])
        .build(crate::context())
        .expect("error while running Nazif")
        .run(|app, event| {
            if let tauri::RunEvent::Reopen { .. } = event {
                tray::show_window(app);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mac::scan::tests::Fake;

    #[test]
    fn one_copy_and_one_app_whatever_is_asked() {
        let f = Fake::new("limits");
        let home = f.0.canonicalize().unwrap();
        for p in ["a/1", "a/2", "b/1", "b/2"] {
            f.file(p, 0);
        }
        let mut found = scan::Scan::default();
        for (group, dir) in ["a", "b"].iter().enumerate() {
            let paths = [home.join(dir).join("1"), home.join(dir).join("2")];
            let plan = safe_delete::preview_as(safe_delete::Policy::Personal, &safe_delete::Guard::new(&home), &home, &paths);
            found.add(&home, plan, |_, x| {
                x.group = group as u32;
                true
            });
        }
        assert_eq!(allowed("dupes", &found, vec![0, 1, 2]), [2]);
        assert_eq!(allowed("apps", &found, vec![0, 2]), [] as [u32; 0]);
        assert_eq!(allowed("apps", &found, vec![0, 1]), [0, 1]);
    }
}

#[cfg(test)]
mod disk_tests {
    #[test]
    fn the_disk_is_measured() {
        let (total, used) = super::disk(&std::env::temp_dir());
        assert!(used > 0 && used <= total && total > 1 << 30);
    }
}

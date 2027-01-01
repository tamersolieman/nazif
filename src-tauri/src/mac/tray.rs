//! The menu bar item: disk, memory and Trash at a glance.

use crate::mac::walk::disk_bytes;
use serde::Deserialize;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager};

/// The words of the menu, in the interface's language.
#[derive(Deserialize, Clone)]
pub struct Labels {
    disk: String,
    memory: String,
    trash: String,
    smart: String,
    open: String,
    quit: String,
}

#[derive(Default)]
pub struct State {
    pub labels: Mutex<Option<Labels>>,
    /// Bumped on every change, so an old refresher stops.
    turn: AtomicU64,
}

const ID: &str = "nazif";

fn gb(bytes: u64) -> String {
    format!("\u{2066}{:.1} GB\u{2069}", bytes as f64 / 1e9)
}

fn folder_size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.path(), e.metadata().ok()?)))
        .map(|(p, m)| if m.is_dir() { folder_size(&p) } else { disk_bytes(&m) })
        .sum()
}

/// Used and total memory: what apps hold, what is wired and what is compressed.
pub(crate) fn memory() -> (u64, u64) {
    let text = |program: &str, args: &[&str]| Command::new(program).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let total = text("/usr/sbin/sysctl", &["-n", "hw.memsize"]).trim().parse().unwrap_or(0);
    (used_memory(&text("/usr/bin/vm_stat", &[])), total)
}

fn used_memory(vm_stat: &str) -> u64 {
    let page: u64 = vm_stat.split("page size of ").nth(1).and_then(|r| r.split(' ').next()?.parse().ok()).unwrap_or(16_384);
    let count = |name: &str| vm_stat.lines().find_map(|l| l.strip_prefix(name)?.trim().trim_end_matches('.').parse::<u64>().ok()).unwrap_or(0);
    (count("Pages active:") + count("Pages wired down:") + count("Pages occupied by compressor:")) * page
}

fn lines(labels: &Labels) -> [String; 3] {
    let home = std::env::var("HOME").unwrap_or_default();
    let (disk_total, disk_used) = crate::mac::disk(Path::new(&home));
    let (used, total) = memory();
    [
        format!("{}: {} / {}", labels.disk, gb(disk_used), gb(disk_total)),
        format!("{}: {} / {}", labels.memory, gb(used), gb(total)),
        format!("{}: {}", labels.trash, gb(folder_size(&Path::new(&home).join(".Trash")))),
    ]
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Shows, rewrites or (with `None`) removes the menu bar item.
pub fn set(app: &AppHandle, labels: Option<Labels>) -> tauri::Result<()> {
    let state = app.state::<State>();
    let turn = state.turn.fetch_add(1, Ordering::SeqCst) + 1;
    app.remove_tray_by_id(ID);
    if let Ok(mut held) = state.labels.lock() {
        *held = labels.clone();
    }
    let Some(labels) = labels else { return Ok(()) };
    // Measured off the main thread, so a full Trash cannot freeze the window.
    let waiting = |label: &str| MenuItem::new(app, format!("{label}: …"), false, None::<&str>);
    let info = [waiting(&labels.disk)?, waiting(&labels.memory)?, waiting(&labels.trash)?];
    let smart = MenuItem::with_id(app, "smart", &labels.smart, true, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", &labels.open, true, None::<&str>)?;
    let quit = PredefinedMenuItem::quit(app, Some(&labels.quit))?;
    let line = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&info[0], &info[1], &info[2], &line, &smart, &open, &quit])?;
    let mut tray = TrayIconBuilder::with_id(ID).menu(&menu).on_menu_event(|app, event| match event.id().as_ref() {
        "open" => show_window(app),
        "smart" => {
            show_window(app);
            let _ = app.emit("smart", ());
        }
        _ => {}
    });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    let app = app.clone();
    std::thread::spawn(move || loop {
        let texts = lines(&labels);
        if app.state::<State>().turn.load(Ordering::SeqCst) != turn {
            return;
        }
        for (item, text) in info.iter().zip(texts) {
            let _ = item.set_text(text);
        }
        std::thread::sleep(std::time::Duration::from_secs(60));
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn memory_in_use_from_vm_stat() {
        let text = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free: 10.\nPages active: 2.\nPages wired down: 3.\nPages occupied by compressor: 4.\n";
        assert_eq!(super::used_memory(text), 9 * 16_384);
    }
}

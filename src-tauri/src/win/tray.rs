//! The icon by the clock: disk, memory and Recycle Bin at a glance.

use crate::win::folders::Folders;
use crate::win::{disk, health, scan};
use serde::Deserialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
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
    // Kept left to right inside Arabic text.
    format!("\u{2066}{:.1} GB\u{2069}", bytes as f64 / 1e9)
}

fn lines(labels: &Labels) -> Option<[String; 3]> {
    let folders = Folders::this_pc().ok()?;
    let (disk_total, disk_used) = disk::disk(&folders.home);
    let (used, total) = health::memory_in_use().map_or((0, 0), |m| (m.1, m.2));
    let bin: u64 = scan::scan("trash", &folders).found.iter().map(|f| f.bytes).sum();
    Some([
        format!("{}: {} / {}", labels.disk, gb(disk_used), gb(disk_total)),
        format!("{}: {} / {}", labels.memory, gb(used), gb(total)),
        format!("{}: {}", labels.trash, gb(bin)),
    ])
}

/// Hidden pages stop their animations, so nothing is drawn for no one.
fn pause(window: &tauri::WebviewWindow, on: bool) {
    let _ = window.eval(format!("document.documentElement.classList.toggle('paused', {on})"));
}

pub fn hide_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        pause(&window, true);
        let _ = window.hide();
    }
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        pause(&window, false);
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Shows, rewrites or (with `None`) removes the icon.
pub fn set(app: &AppHandle, labels: Option<Labels>) -> tauri::Result<()> {
    let state = app.state::<State>();
    let turn = state.turn.fetch_add(1, Ordering::SeqCst) + 1;
    app.remove_tray_by_id(ID);
    if let Ok(mut held) = state.labels.lock() {
        *held = labels.clone();
    }
    let Some(labels) = labels else { return Ok(()) };
    // Measured off the main thread, so a full bin cannot freeze the window.
    let waiting = |label: &str| MenuItem::new(app, format!("{label}: …"), false, None::<&str>);
    let info = [waiting(&labels.disk)?, waiting(&labels.memory)?, waiting(&labels.trash)?];
    let smart = MenuItem::with_id(app, "smart", &labels.smart, true, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", &labels.open, true, None::<&str>)?;
    let quit = PredefinedMenuItem::quit(app, Some(&labels.quit))?;
    let line = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&info[0], &info[1], &info[2], &line, &smart, &open, &quit])?;
    // A click opens Nazif, as people expect on Windows; the menu is on the right button.
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip("Nazif")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_window(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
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
        for (item, text) in info.iter().zip(texts.into_iter().flatten()) {
            let _ = item.set_text(text);
        }
        std::thread::sleep(std::time::Duration::from_secs(60));
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_lines_carry_real_numbers() {
        let word = |w: &str| w.to_string();
        let labels = Labels { disk: word("Disk"), memory: word("Memory"), trash: word("Recycle Bin"), smart: word("s"), open: word("o"), quit: word("q") };
        let [disk, memory, bin] = lines(&labels).expect("this PC's folders");
        assert!(disk.starts_with("Disk: ") && disk.contains("GB") && !disk.contains("/ \u{2066}0.0 GB"), "{disk}");
        assert!(memory.starts_with("Memory: ") && !memory.contains("/ \u{2066}0.0 GB"), "{memory}");
        assert!(bin.starts_with("Recycle Bin: ") && bin.contains("GB"), "{bin}");
    }
}

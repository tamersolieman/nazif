//! The app on Windows. So far it only opens: nothing is scanned, changed or
//! removed until the Windows safety engine exists.

mod disk;
mod health;

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![health::health_check, health::open_privacy_pane])
        .run(crate::context())
        .expect("error while running Nazif");
}

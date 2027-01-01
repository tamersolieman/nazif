//! Nazif. `shared` is built everywhere; `mac` and `win` only on their own system.
//! Both answer the same interface commands, so the screens are one codebase.

pub mod shared;

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::run;

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::run;

// Built once here: it includes the per-system configuration file.
pub(crate) fn context() -> tauri::Context {
    tauri::generate_context!()
}

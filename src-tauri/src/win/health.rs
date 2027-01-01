//! Home's health view on Windows. No check is read yet, so each one shows as
//! unreadable rather than guessed.

use crate::shared::health::{Battery, Health};

#[tauri::command]
pub fn health_check() -> Health {
    // A battery with nothing in it keeps its tile, marked as unreadable.
    Health { battery: Some(Battery::default()), ..Default::default() }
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
    #[test]
    fn only_known_pages() {
        assert!(super::page("battery").is_some() && super::page("x").is_none());
    }
}

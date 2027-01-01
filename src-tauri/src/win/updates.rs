//! Which programs are outdated, as winget (Windows' own package tool) sees it.

use crate::win::run;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Serialize, Clone)]
pub struct Update {
    pub id: usize,
    pub name: String,
    pub from: String,
    pub to: String,
    pub by: &'static str,
}

#[derive(Serialize)]
pub struct Updates {
    pub found: Vec<Update>,
    /// Whether winget is there to ask. The screen shares the name with the Mac.
    pub brew: bool,
    pub store: usize,
}

/// The package ids of the last list, so the screen can name one by number.
#[derive(Default)]
pub struct Listed(pub Mutex<Vec<String>>);

fn winget() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\WindowsApps\winget.exe");
    path.symlink_metadata().is_ok().then_some(path)
}

/// An id goes into a command, so only plain ones pass. Cut-off ones end in "…".
fn sound_id(id: &str) -> bool {
    !id.starts_with('-') && id.len() > 2 && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c))
}

/// `(name, id, installed, available)` from winget's table. Its headings are
/// translated, so rows are read from the right, after the line of dashes.
fn parse(table: &str) -> Vec<(String, String, String, String)> {
    let mut rows = Vec::new();
    let mut inside = false;
    // Progress marks are overwritten in place; keep what ends each line.
    for line in table.lines().map(|l| l.rsplit('\r').find(|s| !s.trim().is_empty()).unwrap_or("")) {
        if line.len() > 10 && line.chars().all(|c| c == '-') {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        let mut words: Vec<&str> = line.split_whitespace().collect();
        if words.last().is_some_and(|w| ["winget", "msstore"].contains(w)) {
            words.pop();
        }
        let version = |w: &str| w.chars().any(|c| c.is_ascii_digit());
        let Some(to) = words.pop().filter(|w| version(w)) else { inside = false; continue };
        let Some(mut from) = words.pop().map(String::from) else { inside = false; continue };
        if words.last().is_some_and(|w| *w == "<" || *w == ">") {
            from = format!("{} {from}", words.pop().unwrap_or_default());
        }
        let Some(id) = words.pop() else { inside = false; continue };
        if !words.is_empty() && (version(&from) || from == "Unknown") && sound_id(id) {
            rows.push((words.join(" "), id.to_string(), from, to.to_string()));
        }
    }
    rows
}

pub fn check() -> Result<(Updates, Vec<String>), String> {
    let Some(winget) = winget() else { return Ok((Updates { found: Vec::new(), brew: false, store: 0 }, Vec::new())) };
    let out = run::quiet(&winget, &["upgrade", "--accept-source-agreements", "--disable-interactivity"]).map_err(|e| e.to_string())?;
    let rows = parse(&String::from_utf8_lossy(&out.stdout));
    // "Nothing to update" also ends without success, so only silence is a failure.
    if rows.is_empty() && out.stdout.is_empty() {
        return Err("winget did not answer".into());
    }
    let ids = rows.iter().map(|r| r.1.clone()).collect();
    let found = rows.into_iter().enumerate().map(|(id, (name, _, from, to))| Update { id, name, from, to, by: "winget" }).collect();
    Ok((Updates { found, brew: true, store: 0 }, ids))
}

/// Call only after the person has confirmed: it accepts the program's licence terms.
pub fn update(id: &str) -> Result<(), String> {
    let winget = winget().ok_or("winget is not there")?;
    let out = run::quiet(&winget, &["upgrade", "--id", id, "--exact", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"]).map_err(|e| e.to_string())?;
    out.status.success().then_some(()).ok_or_else(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_read_in_any_language() {
        let table = "\r   - \r   \\ \rالاسم   المعرف   الإصدار   متوفر   المصدر\n-------------------------------------\nFoo Player 2 (x64)  Vendor.FooPlayer  2.0.1  2.1.0  winget\nOld Tool            Vendor.Old        < 1.5  1.6    winget\nA very long na…     Vendor.Lon…       1.0    1.1    winget\nBad                 --force           1.0    1.1    winget\n2 upgrades available.\nName Id\nNot.A.Row 1 2\n";
        let got = parse(table);
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0], ("Foo Player 2 (x64)".into(), "Vendor.FooPlayer".into(), "2.0.1".into(), "2.1.0".into()));
        assert_eq!((got[1].1.as_str(), got[1].2.as_str()), ("Vendor.Old", "< 1.5"));
        assert!(parse("No installed package found.").is_empty());
    }
}

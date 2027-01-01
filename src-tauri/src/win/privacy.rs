//! Browsing traces. Each entry is one kind of data of one browser. Bookmarks,
//! passwords and saved logins are never listed.

use crate::win::folders::Folders;
use crate::win::run;
use crate::win::safe_delete::{self, Guard, Plan, Policy};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Serialize)]
pub struct Trace {
    pub id: usize,
    /// A browser's name, or "recent".
    pub source: &'static str,
    /// "history", "cookies", "cache" or "items"
    pub kind: &'static str,
    pub bytes: u64,
    /// The app is open, so it cannot be cleared now.
    pub open: bool,
}

pub struct Group {
    pub plan: Plan,
    pub process: Option<&'static str>,
}

#[derive(Default)]
pub struct Listed(pub Mutex<Vec<Group>>);

const CHROMIUM: &[(&str, &str, &str)] = &[
    ("Google Chrome", r"Google\Chrome", "chrome.exe"),
    ("Microsoft Edge", r"Microsoft\Edge", "msedge.exe"),
    ("Brave", r"BraveSoftware\Brave-Browser", "brave.exe"),
];

fn folders_in(dir: &Path, keep: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().is_dir() && keep(&e.file_name().to_string_lossy())).map(|e| e.path()).collect()
}

type Candidate = (&'static str, &'static str, Option<&'static str>, Vec<PathBuf>);

fn candidates(home: &Path) -> Vec<Candidate> {
    let local = home.join(r"AppData\Local");
    let roaming = home.join(r"AppData\Roaming");
    let mut list: Vec<Candidate> = Vec::new();
    for &(name, data, process) in CHROMIUM {
        let found = folders_in(&local.join(data).join("User Data"), |n| n == "Default" || n.starts_with("Profile "));
        let files = |names: &[&str]| found.iter().flat_map(|p| names.iter().map(|n| p.join(n))).filter(|p| p.exists()).collect::<Vec<_>>();
        list.push((name, "history", Some(process), files(&["History", "History-journal"])));
        list.push((name, "cookies", Some(process), files(&["Cookies", "Cookies-journal", r"Network\Cookies", r"Network\Cookies-journal"])));
        list.push((name, "cache", Some(process), files(&["Cache"])));
    }
    // Firefox keeps history in the same file as bookmarks, so history is left alone.
    let profiles = |base: &Path| folders_in(&base.join(r"Mozilla\Firefox\Profiles"), |_| true);
    let cookies = profiles(&roaming).iter().flat_map(|p| ["cookies.sqlite", "cookies.sqlite-wal", "cookies.sqlite-shm"].map(|n| p.join(n))).filter(|p| p.exists()).collect();
    list.push(("Firefox", "cookies", Some("firefox.exe"), cookies));
    list.push(("Firefox", "cache", Some("firefox.exe"), profiles(&local).iter().map(|p| p.join("cache2")).filter(|p| p.exists()).collect()));
    let recent = fs::read_dir(roaming.join(r"Microsoft\Windows\Recent"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) && p.is_file())
        .collect();
    list.push(("recent", "items", None, recent));
    list
}

/// Says yes if it cannot tell.
pub fn running(process: &str) -> bool {
    run::processes().is_none_or(|all| all.iter().any(|(name, _)| name == process))
}

pub fn scan(folders: &Folders) -> (Vec<Trace>, Vec<Group>) {
    let guard = Guard::new(folders);
    let open = run::processes();
    let (mut traces, mut groups) = (Vec::new(), Vec::new());
    for (source, kind, process, paths) in candidates(&folders.home) {
        let plan = safe_delete::preview_as(Policy::Privacy, &guard, &folders.home, &paths);
        let bytes: u64 = plan.items.iter().filter(|i| i.blocked.is_none()).map(|i| i.bytes).sum();
        if bytes == 0 {
            continue;
        }
        let is_open = process.is_some_and(|p| open.as_ref().is_none_or(|all| all.iter().any(|(name, _)| name == p)));
        traces.push(Trace { id: groups.len(), source, kind, bytes, open: is_open });
        groups.push(Group { plan, process });
    }
    (traces, groups)
}

/// Wi-Fi networks Windows remembers. They are changed in Settings.
pub fn wifi_networks() -> usize {
    let Some(text) = run::text(&run::system32("netsh.exe"), &["wlan", "show", "profiles"]) else { return 0 };
    // "    All User Profile     : name", with the words translated.
    text.lines().filter(|l| l.starts_with("    ") && l.split_once(" : ").is_some_and(|(_, n)| !n.trim().is_empty())).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::log::Mode;
    use crate::win::safe_delete::tests::Fake;
    use crate::win::safe_delete::{Outcome, RECYCLE_BIN};

    #[test]
    fn traces_are_listed_without_bookmarks_and_only_they_are_cleared() {
        let f = Fake::new("traces");
        let chrome = r"AppData\Local\Google\Chrome\User Data\Default";
        for name in ["History", r"Network\Cookies", "Bookmarks", "Login Data"] {
            f.file(&format!(r"{chrome}\{name}"));
        }
        f.file(r"AppData\Roaming\Microsoft\Windows\Recent\note.lnk");
        f.file(r"AppData\Roaming\Microsoft\Windows\Recent\keep.txt");
        let folders = f.folders();
        let (traces, groups) = scan(&folders);
        let got: Vec<_> = traces.iter().map(|t| (t.source, t.kind)).collect();
        assert_eq!(got, [("Google Chrome", "history"), ("Google Chrome", "cookies"), ("recent", "items")]);
        let guard = f.guard();
        for group in &groups {
            for i in 0..group.plan.items.len() {
                assert_eq!(safe_delete::remove(&guard, &group.plan, i, Mode::Permanent, &f.log(), &RECYCLE_BIN), Outcome::Removed);
            }
        }
        for kept in [format!(r"{chrome}\Bookmarks"), format!(r"{chrome}\Login Data"), r"AppData\Roaming\Microsoft\Windows\Recent\keep.txt".into()] {
            assert!(f.path(&kept).exists(), "{kept}");
        }
        assert!(!f.path(&format!(r"{chrome}\History")).exists());
        // Nothing else passes as a trace.
        let plan = safe_delete::preview_as(Policy::Privacy, &guard, &f.home, &[f.path(&format!(r"{chrome}\Bookmarks")), f.path(r"Documents\keep.txt")]);
        assert!(plan.items.iter().all(|i| i.blocked.is_some()));
    }
}

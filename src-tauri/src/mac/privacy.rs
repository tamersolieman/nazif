//! Browsing traces. Each entry is one kind of data of one browser. Bookmarks,
//! passwords and saved logins are never listed.

use crate::mac::safe_delete::{self, Guard, Plan, Policy, SAFARI_HISTORY};
use crate::mac::scan::{children, name_of};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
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
    /// Part of the program's path while it runs.
    pub process: Option<&'static str>,
}

#[derive(Default)]
pub struct Listed(pub Mutex<Vec<Group>>);

/// Chromium browsers: name, data folder, cache folder, running program.
const CHROMIUM: &[(&str, &str, &str, &str)] = &[
    ("Google Chrome", "Google/Chrome", "Google/Chrome", "/Google Chrome.app/"),
    ("Microsoft Edge", "Microsoft Edge", "Microsoft Edge", "/Microsoft Edge.app/"),
    ("Brave", "BraveSoftware/Brave-Browser", "BraveSoftware/Brave-Browser", "/Brave Browser.app/"),
    ("Arc", "Arc/User Data", "Arc/User Data", "/Arc.app/"),
];

fn profiles(base: &Path) -> Vec<PathBuf> {
    children(base, |n, p| p.is_dir() && (n == "Default" || n.starts_with("Profile ")))
}

fn candidates(home: &Path) -> Vec<(&'static str, &'static str, Option<&'static str>, Vec<PathBuf>)> {
    let lib = home.join("Library");
    let support = lib.join("Application Support");
    let caches = lib.join("Caches");
    let safari = Some("/Safari.app/Contents/MacOS/");
    let container = lib.join("Containers/com.apple.Safari/Data/Library");
    let mut list = vec![
        ("Safari", "history", safari, SAFARI_HISTORY.iter().map(|n| lib.join("Safari").join(n)).collect()),
        ("Safari", "cookies", safari, vec![container.join("Cookies/Cookies.binarycookies")]),
        ("Safari", "cache", safari, vec![caches.join("com.apple.Safari"), container.join("Caches/com.apple.Safari")]),
    ];
    for &(name, data, cache, process) in CHROMIUM {
        let found = profiles(&support.join(data));
        let files = |names: &[&str]| found.iter().flat_map(|p| names.iter().map(|n| p.join(n))).collect::<Vec<_>>();
        list.push((name, "history", Some(process), files(&["History", "History-journal"])));
        list.push((name, "cookies", Some(process), files(&["Cookies", "Cookies-journal", "Network/Cookies", "Network/Cookies-journal"])));
        list.push((name, "cache", Some(process), profiles(&caches.join(cache)).iter().map(|p| p.join("Cache")).collect()));
    }
    // Firefox keeps history in the same file as bookmarks, so history is left alone.
    let firefox = Some("/Firefox.app/");
    let each = |dir: PathBuf| children(&dir, |_, p| p.is_dir());
    let cookies = each(support.join("Firefox/Profiles")).iter().flat_map(|p| ["cookies.sqlite", "cookies.sqlite-wal", "cookies.sqlite-shm"].map(|n| p.join(n))).collect();
    list.push(("Firefox", "cookies", firefox, cookies));
    list.push(("Firefox", "cache", firefox, each(caches.join("Firefox/Profiles")).iter().map(|p| p.join("cache2")).collect()));
    let shared = support.join("com.apple.sharedfilelist");
    let mut recent = children(&shared, |n, p| p.is_file() && n.starts_with("com.apple.LSSharedFileList.Recent"));
    recent.extend(children(&shared.join("com.apple.LSSharedFileList.ApplicationRecentDocuments"), |n, _| name_of(Path::new(n)).contains(".sfl")));
    list.push(("recent", "items", None, recent));
    list
}

/// Is a program whose path holds `part` running? Says yes if it cannot tell.
pub fn running(part: &str) -> bool {
    match Command::new("/bin/ps").args(["-axo", "comm="]).output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout).lines().any(|l| l.contains(part)),
        Err(_) => true,
    }
}

pub fn scan(home: &Path) -> (Vec<Trace>, Vec<Group>) {
    let guard = Guard::new(home);
    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    let (mut traces, mut groups) = (Vec::new(), Vec::new());
    for (source, kind, process, paths) in candidates(&home) {
        let plan = safe_delete::preview_as(Policy::Privacy, &guard, &home, &paths);
        let bytes: u64 = plan.items.iter().filter(|i| i.blocked.is_none()).map(|i| i.bytes).sum();
        if bytes == 0 {
            continue;
        }
        traces.push(Trace { id: groups.len(), source, kind, bytes, open: process.is_some_and(running) });
        groups.push(Group { plan, process });
    }
    (traces, groups)
}

/// Wi-Fi networks the Mac remembers. They are changed in System Settings.
pub fn wifi_networks() -> usize {
    let out = Command::new("/usr/sbin/networksetup").args(["-listpreferredwirelessnetworks", "en0"]).output();
    out.map_or(0, |o| String::from_utf8_lossy(&o.stdout).lines().skip(1).filter(|l| l.starts_with('\t')).count())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mac::scan::tests::Fake;

    #[test]
    fn traces_are_listed_without_bookmarks_or_logins() {
        let f = Fake::new("traces");
        for p in ["History", "Cookies", "Bookmarks", "Login Data"] {
            f.file(&format!("Library/Application Support/Google/Chrome/Default/{p}"), 0);
        }
        f.file("Library/Safari/History.db", 0);
        f.file("Library/Safari/Bookmarks.plist", 0);
        let (traces, groups) = scan(&f.0);
        let got: Vec<_> = traces.iter().map(|t| (t.source, t.kind)).collect();
        assert_eq!(got, [("Safari", "history"), ("Google Chrome", "history"), ("Google Chrome", "cookies")]);
        let all = format!("{:?}", candidates(&f.0));
        assert!(!all.contains("Bookmarks") && !all.contains("Login Data") && !all.contains("places.sqlite"));
        assert_eq!(groups.len(), 3);
    }
}

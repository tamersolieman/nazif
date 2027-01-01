//! The only code in Nazif that removes files. Preview first, then remove the
//! chosen items; everything is checked again at removal time and logged.

use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Nothing inside these can be removed, nor the folders themselves.
const SEALED: &[&str] = &[
    "/System", "/usr", "/bin", "/sbin", "/Applications", "/private/etc", "/private/var/db", "/Library/Keychains",
    "~/Documents", "~/Desktop", "~/Pictures", "~/Movies", "~/Music", "~/.ssh", "~/.gnupg",
    "~/Library/Keychains", "~/Library/Preferences", "~/Library/Mobile Documents", "~/Library/CloudStorage",
    "~/Library/Mail", "~/Library/Messages", "~/Library/Safari", "~/Library/Calendars", "~/Library/Photos",
];

/// Sealed for cleaning rules. A single file the person ticks themselves may go to the Trash.
const PERSONAL: &[&str] = &["~/Documents", "~/Desktop", "~/Pictures", "~/Movies", "~/Music"];

/// Folders that are really one document or app. Nothing is picked out of them.
const PACKAGES: &[&str] = &[
    "app", "photoslibrary", "aplibrary", "musiclibrary", "tvlibrary", "imovielibrary", "fcpbundle", "logicx",
    "bundle", "framework", "sparsebundle", "rtfd", "pages", "numbers", "key",
];

pub fn is_package(p: &Path) -> bool {
    p.extension().is_some_and(|e| PACKAGES.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// What kind of choice produced a plan. Each one opens only what it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
pub enum Policy {
    /// Automatic cleaning rules: everything on the blocked lists stays shut.
    #[default]
    Rule,
    /// Files and folders the person picked: single files in personal folders are allowed.
    Personal,
    /// Uninstalling: an app in an Applications folder and its own preference file.
    App,
    /// Leftovers of removed apps: their preference file.
    Leftover,
    /// Clearing browsing traces: Safari's history file, nothing else in its folder.
    Privacy,
}

/// The only files Nazif takes from Safari's folder.
pub const SAFARI_HISTORY: &[&str] = &["History.db", "History.db-wal", "History.db-shm"];

/// These folders stay, but things inside them may be removed.
const KEPT: &[&str] = &[
    "/Library", "/Users", "/Volumes", "/private", "/private/var", "/private/var/folders", "~", "~/Library",
    "~/Library/Application Support", "~/Library/Caches", "~/Library/Containers", "~/Library/Logs", "~/Downloads", "~/.Trash",
];

pub struct Guard {
    home: PathBuf,
}

/// Lower-cased because the Mac file system usually ignores case.
fn key(p: &Path) -> PathBuf {
    PathBuf::from(p.to_string_lossy().to_lowercase())
}

impl Guard {
    pub fn new(home: &Path) -> Self {
        Self { home: home.canonicalize().unwrap_or_else(|_| home.to_path_buf()) }
    }

    fn expand(&self, p: &str) -> PathBuf {
        match p.strip_prefix('~') {
            Some(rest) => self.home.join(rest.trim_start_matches('/')),
            None => PathBuf::from(p),
        }
    }

    pub fn protected(&self) -> Vec<String> {
        SEALED.iter().chain(KEPT).map(|s| s.to_string()).collect()
    }

    /// Returns the real path of `path` if it may be removed by a rule limited to `root`.
    fn check(&self, root: &Path, path: &Path, policy: Policy) -> Result<PathBuf, Blocked> {
        if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) {
            return Err(Blocked::BadPath);
        }
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else { return Err(Blocked::Protected) };
        // Resolve links in the parents only: a link that is itself selected is removed, never followed.
        let real = parent.canonicalize().map_err(|_| Blocked::Missing)?.join(name);
        let meta = fs::symlink_metadata(&real).map_err(|_| Blocked::Missing)?;
        let root = root.canonicalize().map_err(|_| Blocked::OutsideRule)?;
        let k = key(&real);
        if k == key(&root) || !k.starts_with(key(&root)) {
            return Err(Blocked::OutsideRule);
        }
        let inside = |s: &&str| k.starts_with(key(&self.expand(s)));
        let mut sealed = SEALED.iter().any(inside);
        let parent_is = |dir: &str| k.parent() == Some(key(&self.expand(dir)).as_path());
        let has_extension = |e: &str| k.extension().is_some_and(|x| x == e);
        match policy {
            Policy::Rule => {}
            Policy::Privacy => {
                let history = SAFARI_HISTORY.iter().any(|n| parent_is("~/Library/Safari") && k.file_name().is_some_and(|f| f.eq_ignore_ascii_case(n)));
                if history && meta.is_file() {
                    sealed = false;
                }
            }
            Policy::Personal => {
                if real.parent().is_some_and(|p| p.ancestors().any(is_package)) {
                    return Err(Blocked::Protected);
                }
                if sealed && meta.is_file() && PERSONAL.iter().any(inside) {
                    sealed = false;
                }
            }
            Policy::App | Policy::Leftover => {
                let preference = meta.is_file() && has_extension("plist") && parent_is("~/Library/Preferences");
                let app = policy == Policy::App
                    && has_extension("app")
                    && ["/Applications", "/Applications/Utilities", "~/Applications"].iter().any(|d| parent_is(d));
                if preference || app {
                    sealed = false;
                }
            }
        }
        // Also covers any folder that contains a protected one.
        let holds_protected = SEALED.iter().chain(KEPT).any(|s| key(&self.expand(s)).starts_with(&k));
        let other_user = k.starts_with("/users") && !k.starts_with(key(&self.home)) && !k.starts_with("/users/shared");
        if sealed || holds_protected || other_user {
            return Err(Blocked::Protected);
        }
        Ok(real)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Blocked {
    BadPath,
    Missing,
    OutsideRule,
    Protected,
    HasMountedVolume,
}

#[derive(Debug, Serialize)]
pub struct Item {
    pub path: PathBuf,
    pub bytes: u64,
    pub files: u64,
    pub blocked: Option<Blocked>,
    #[serde(skip)]
    id: (u64, u64),
}

/// The result of a preview. Removal only accepts indexes into this list.
#[derive(Debug, Serialize)]
pub struct Plan {
    root: PathBuf,
    policy: Policy,
    pub items: Vec<Item>,
}

#[derive(Default)]
struct Contents {
    bytes: u64,
    files: Vec<PathBuf>,
    other_volume: bool,
}

/// Measures without following links.
fn walk(path: &Path, device: u64, out: &mut Contents) {
    let Ok(meta) = fs::symlink_metadata(path) else { return };
    if meta.dev() != device {
        out.other_volume = true;
        return;
    }
    if meta.is_dir() {
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            walk(&entry.path(), device, out);
        }
    } else {
        // Space on disk, not logical length.
        out.bytes += meta.blocks() * 512;
        out.files.push(path.to_path_buf());
    }
}

fn contents(path: &Path, device: u64) -> Contents {
    let mut c = Contents::default();
    walk(path, device, &mut c);
    c
}

pub fn preview(guard: &Guard, root: &Path, paths: &[PathBuf]) -> Plan {
    preview_as(Policy::Rule, guard, root, paths)
}

pub fn preview_as(policy: Policy, guard: &Guard, root: &Path, paths: &[PathBuf]) -> Plan {
    plan(policy, guard, root, paths, true)
}

/// The same checks without measuring, for lists that already know their sizes.
/// `remove` looks inside again before it touches anything.
pub fn preview_unmeasured(policy: Policy, guard: &Guard, root: &Path, paths: &[PathBuf]) -> Plan {
    plan(policy, guard, root, paths, false)
}

fn plan(policy: Policy, guard: &Guard, root: &Path, paths: &[PathBuf], measure: bool) -> Plan {
    let items = paths
        .iter()
        .map(|p| {
            let refused = |b| Item { path: p.clone(), bytes: 0, files: 0, blocked: Some(b), id: (0, 0) };
            let real = match guard.check(root, p, policy) {
                Ok(real) => real,
                Err(b) => return refused(b),
            };
            let Ok(meta) = fs::symlink_metadata(&real) else { return refused(Blocked::Missing) };
            let c = if measure { contents(&real, meta.dev()) } else { Contents::default() };
            Item {
                path: real,
                bytes: c.bytes,
                files: c.files.len() as u64,
                blocked: c.other_volume.then_some(Blocked::HasMountedVolume),
                id: (meta.dev(), meta.ino()),
            }
        })
        .collect();
    Plan { root: root.to_path_buf(), policy, items }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Trash,
    Permanent,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LogEntry {
    pub time: u64,
    pub path: PathBuf,
    pub bytes: u64,
    pub mode: Mode,
    /// "started", "removed" or "failed"
    pub outcome: String,
    #[serde(default)]
    pub files: Vec<PathBuf>,
    /// How many files there were; only the first of them are listed.
    #[serde(default)]
    pub count: u64,
    /// Emptying something already counted when it went to the Trash.
    #[serde(default)]
    pub repeat: bool,
    /// Where macOS put it in the Trash, so it can be put back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trashed: Option<PathBuf>,
}

/// File names kept per removal, so the history file stays small.
const LISTED: usize = 200;

fn append(log: &Path, entry: &LogEntry) -> io::Result<()> {
    if let Some(dir) = log.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut line = serde_json::to_vec(entry)?;
    line.push(b'\n');
    OpenOptions::new().create(true).append(true).open(log)?.write_all(&line)
}

/// Records a removal done by macOS itself, such as a Time Machine snapshot.
pub fn record(log: &Path, name: &str, outcome: &str) -> io::Result<()> {
    let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    append(log, &LogEntry { time, path: name.into(), bytes: 0, mode: Mode::Permanent, outcome: outcome.into(), files: Vec::new(), count: 0, repeat: false, trashed: None })
}

/// Newest first, one row per removal: the latest outcome, with the file list
/// that was written before the removal started.
pub fn read_log(log: &Path, limit: usize) -> io::Result<Vec<LogEntry>> {
    let text = match fs::read_to_string(log) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut rows: Vec<LogEntry> = Vec::new();
    let mut at = std::collections::HashMap::new();
    for entry in text.lines().filter_map(|l| serde_json::from_str::<LogEntry>(l).ok()) {
        match at.get(&(entry.time, entry.path.clone())) {
            Some(&i) => {
                let row: &mut LogEntry = &mut rows[i as usize];
                row.outcome = entry.outcome;
                row.trashed = entry.trashed.or(row.trashed.take());
            }
            None => {
                at.insert((entry.time, entry.path.clone()), rows.len());
                rows.push(entry);
            }
        }
    }
    settle(&mut rows);
    rows.reverse();
    rows.truncate(limit);
    for row in &mut rows {
        row.count = row.count.max(row.files.len() as u64);
        row.files.truncate(LISTED);
    }
    Ok(rows)
}

/// Rows oldest first. Marks what has since been emptied from the Trash, and the
/// removal that emptied it, so its size is not counted twice. A place in the
/// Trash that is used again means the earlier item there is gone.
fn settle(rows: &mut [LogEntry]) {
    let mut held = std::collections::HashMap::new();
    for i in 0..rows.len() {
        if rows[i].outcome != "removed" {
            continue;
        }
        if rows[i].mode == Mode::Permanent {
            if let Some(earlier) = held.remove(&rows[i].path) {
                let earlier: usize = earlier;
                rows[earlier].outcome = "emptied".into();
                rows[i].repeat = true;
            }
        } else if let Some(place) = rows[i].trashed.clone() {
            if let Some(earlier) = held.insert(place, i) {
                rows[earlier].outcome = "emptied".into();
            }
        }
    }
}

/// Puts a removed item back where it was. Both places come from Nazif's own log.
pub fn restore(home: &Path, log: &Path, time: u64, path: &Path) -> io::Result<()> {
    let entry = read_log(log, usize::MAX)?
        .into_iter()
        .find(|e| e.time == time && e.path == path && e.outcome == "removed")
        .ok_or_else(|| io::Error::other("not in the log"))?;
    let trashed = entry.trashed.ok_or_else(|| io::Error::other("not in the Trash"))?;
    let in_trash = trashed.components().any(|c| c.as_os_str() == ".Trash" || c.as_os_str() == ".Trashes");
    let plain = !entry.path.components().any(|c| c == Component::ParentDir);
    if !in_trash || !plain || !(entry.path.starts_with(home) || entry.path.starts_with("/Applications")) {
        return Err(io::Error::other("this item cannot be put back from here"));
    }
    if fs::symlink_metadata(&entry.path).is_ok() {
        return Err(io::Error::other("something else is there now"));
    }
    if let Some(parent) = entry.path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(&trashed, &entry.path)?;
    append(log, &LogEntry { outcome: "restored".into(), files: Vec::new(), trashed: Some(trashed), ..entry })
}

pub fn move_to_trash(path: &Path) -> io::Result<Option<PathBuf>> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let text = path.to_str().ok_or_else(|| io::Error::other("path is not valid UTF-8"))?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(text));
    let mut moved = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut moved))
        .map_err(|e| io::Error::other(e.localizedDescription().to_string()))?;
    Ok(moved.and_then(|u| u.path()).map(|p| PathBuf::from(p.to_string())))
}

fn delete_forever(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Removed,
    Refused(Blocked),
    Changed,
    Failed(String),
}

/// Removes only the chosen items. `trash` is `move_to_trash` outside tests.
/// The caller must have the person's confirmation before passing `Mode::Permanent`.
pub fn remove(
    guard: &Guard,
    plan: &Plan,
    selected: &[usize],
    mode: Mode,
    log: &Path,
    trash: &dyn Fn(&Path) -> io::Result<Option<PathBuf>>,
) -> Vec<(usize, Outcome)> {
    selected
        .iter()
        .filter_map(|&i| plan.items.get(i).map(|item| (i, item)))
        .map(|(i, item)| (i, remove_one(guard, plan, item, mode, log, trash)))
        .collect()
}

fn remove_one(guard: &Guard, plan: &Plan, item: &Item, mode: Mode, log: &Path, trash: &dyn Fn(&Path) -> io::Result<Option<PathBuf>>) -> Outcome {
    if let Some(b) = item.blocked {
        return Outcome::Refused(b);
    }
    // Only emptying the Trash and clearing browsing traces delete for good.
    if mode == Mode::Permanent && !matches!(plan.policy, Policy::Rule | Policy::Privacy) {
        return Outcome::Refused(Blocked::Protected);
    }
    let real = match guard.check(&plan.root, &item.path, plan.policy) {
        Ok(real) => real,
        Err(b) => return Outcome::Refused(b),
    };
    match fs::symlink_metadata(&real) {
        Ok(m) if (m.dev(), m.ino()) == item.id => {}
        _ => return Outcome::Changed,
    }
    let now = contents(&real, item.id.0);
    if now.other_volume {
        return Outcome::Refused(Blocked::HasMountedVolume);
    }
    let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let mut entry = LogEntry { time, path: real.clone(), bytes: now.bytes, mode, outcome: "started".into(), count: now.files.len() as u64, files: now.files.into_iter().take(LISTED).collect(), repeat: false, trashed: None };
    // No log, no removal.
    if let Err(e) = append(log, &entry) {
        return Outcome::Failed(format!("cannot write the log: {e}"));
    }
    let result = match mode {
        Mode::Trash => trash(&real),
        Mode::Permanent => delete_forever(&real).map(|()| None),
    };
    entry.outcome = if result.is_ok() { "removed" } else { "failed" }.into();
    entry.files = Vec::new();
    entry.trashed = result.as_ref().ok().cloned().flatten();
    let _ = append(log, &entry);
    match result {
        Ok(_) => Outcome::Removed,
        Err(e) => Outcome::Failed(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    /// A fake home folder; no test touches real files or the real Trash.
    struct Fake {
        home: PathBuf,
    }

    impl Fake {
        fn new(name: &str) -> Self {
            let home = std::env::temp_dir().join(format!("nazif-test-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&home);
            fs::create_dir_all(&home).unwrap();
            let fake = Self { home: home.canonicalize().unwrap() };
            fake.file("Library/Caches/app/a.bin");
            fake.file("Library/Caches/app/deep/b.bin");
            fake.file("Documents/keep.txt");
            fake
        }
        fn path(&self, p: &str) -> PathBuf {
            self.home.join(p)
        }
        fn file(&self, p: &str) {
            let p = self.path(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, vec![1u8; 4096]).unwrap();
        }
        fn guard(&self) -> Guard {
            Guard::new(&self.home)
        }
        fn log(&self) -> PathBuf {
            self.path("log/removed.jsonl")
        }
        fn blocked(&self, root: &str, p: &str) -> Option<Blocked> {
            preview(&self.guard(), &self.path(root), &[self.path(p)]).items[0].blocked
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.home);
        }
    }

    fn no_trash(_: &Path) -> io::Result<Option<PathBuf>> {
        panic!("the Trash must not be used here")
    }

    #[test]
    fn preview_measures_and_removes_nothing() {
        let f = Fake::new("preview");
        let plan = preview(&f.guard(), &f.path("Library/Caches"), &[f.path("Library/Caches/app")]);
        assert_eq!((plan.items[0].files, plan.items[0].blocked), (2, None));
        assert!(plan.items[0].bytes >= 8192);
        assert!(f.path("Library/Caches/app/a.bin").exists());
    }

    #[test]
    fn removes_only_what_was_selected_and_logs_every_file() {
        let f = Fake::new("remove");
        f.file("Library/Caches/other/c.bin");
        let plan = preview(&f.guard(), &f.path("Library/Caches"), &[f.path("Library/Caches/app"), f.path("Library/Caches/other")]);
        let done = remove(&f.guard(), &plan, &[0], Mode::Permanent, &f.log(), &no_trash);
        assert_eq!(done, vec![(0, Outcome::Removed)]);
        assert!(!f.path("Library/Caches/app").exists());
        assert!(f.path("Library/Caches/other/c.bin").exists());
        let log = fs::read_to_string(f.log()).unwrap();
        assert!(log.contains("a.bin") && log.contains("b.bin") && !log.contains("c.bin"));
        let rows = read_log(&f.log(), 10).unwrap();
        assert_eq!((rows.len(), rows[0].outcome.as_str()), (1, "removed"));
    }

    #[test]
    fn protected_and_outside_paths_are_refused() {
        let f = Fake::new("protected");
        assert_eq!(f.blocked("", "Documents/keep.txt"), Some(Blocked::Protected));
        assert_eq!(f.blocked("", "documents"), if f.path("documents").exists() { Some(Blocked::Protected) } else { Some(Blocked::Missing) });
        assert_eq!(f.blocked("", "Library"), Some(Blocked::Protected));
        assert_eq!(f.blocked("", "Library/Caches"), Some(Blocked::Protected));
        assert_eq!(f.blocked("Library/Caches", "Documents/keep.txt"), Some(Blocked::OutsideRule));
        assert_eq!(f.blocked("Library/Caches", "Library/Caches"), Some(Blocked::OutsideRule));
        assert_eq!(f.blocked("Library/Caches", "Library/Caches/app/../../../Documents"), Some(Blocked::BadPath));
        let system = preview(&f.guard(), Path::new("/"), &["/System".into(), "/usr/bin".into(), f.home.clone()]);
        assert!(system.items.iter().all(|i| i.blocked == Some(Blocked::Protected)));
    }

    #[test]
    fn links_are_never_followed() {
        let f = Fake::new("links");
        symlink(f.path("Documents"), f.path("Library/Caches/sneaky")).unwrap();
        assert_eq!(f.blocked("Library/Caches", "Library/Caches/sneaky/keep.txt"), Some(Blocked::OutsideRule));
        let plan = preview(&f.guard(), &f.path("Library/Caches"), &[f.path("Library/Caches/sneaky")]);
        assert_eq!(remove(&f.guard(), &plan, &[0], Mode::Permanent, &f.log(), &no_trash), vec![(0, Outcome::Removed)]);
        assert!(f.path("Documents/keep.txt").exists());
    }

    #[test]
    fn a_replaced_item_is_left_alone() {
        let f = Fake::new("changed");
        let plan = preview(&f.guard(), &f.path("Library/Caches"), &[f.path("Library/Caches/app/a.bin")]);
        f.file("Library/Caches/app/new.bin");
        fs::rename(f.path("Library/Caches/app/new.bin"), f.path("Library/Caches/app/a.bin")).unwrap();
        assert_eq!(remove(&f.guard(), &plan, &[0], Mode::Permanent, &f.log(), &no_trash), vec![(0, Outcome::Changed)]);
        assert!(f.path("Library/Caches/app/a.bin").exists());
    }

    #[test]
    fn nothing_is_removed_when_the_log_cannot_be_written() {
        let f = Fake::new("nolog");
        let plan = preview(&f.guard(), &f.path("Library/Caches"), &[f.path("Library/Caches/app")]);
        let bad_log = f.path("Documents/keep.txt/log");
        assert!(matches!(remove(&f.guard(), &plan, &[0], Mode::Permanent, &bad_log, &no_trash)[0].1, Outcome::Failed(_)));
        assert!(f.path("Library/Caches/app/a.bin").exists());
    }

    #[test]
    fn trash_mode_goes_through_the_trash() {
        let f = Fake::new("trash");
        let plan = preview(&f.guard(), &f.path("Library/Caches"), &[f.path("Library/Caches/app")]);
        let fake_trash = |p: &Path| fs::rename(p, f.path("trashed")).map(|()| None);
        assert_eq!(remove(&f.guard(), &plan, &[0], Mode::Trash, &f.log(), &fake_trash), vec![(0, Outcome::Removed)]);
        assert!(f.path("trashed/a.bin").exists());
    }

    #[test]
    fn personal_folders_open_only_for_single_picked_files() {
        let f = Fake::new("personal");
        f.file("Documents/VMs/big.iso");
        f.file("Pictures/Photos.photoslibrary/originals/a.jpg");
        let pick = |p: &str| preview_as(Policy::Personal, &f.guard(), &f.home, &[f.path(p)]);
        assert_eq!(pick("Documents/VMs/big.iso").items[0].blocked, None);
        for p in ["Documents", "Documents/VMs", "Pictures/Photos.photoslibrary/originals/a.jpg"] {
            assert_eq!(pick(p).items[0].blocked, Some(Blocked::Protected), "{p}");
        }
        let plan = pick("Documents/VMs/big.iso");
        assert_eq!(remove(&f.guard(), &plan, &[0], Mode::Permanent, &f.log(), &no_trash)[0].1, Outcome::Refused(Blocked::Protected));
        assert!(f.path("Documents/VMs/big.iso").exists());
    }

    #[test]
    fn uninstalling_opens_apps_and_preference_files_only() {
        let f = Fake::new("app");
        f.file("Applications/Demo.app/Contents/x");
        f.file("Library/Preferences/com.demo.app.plist");
        f.file("Library/Keychains/k.plist");
        let paths = [f.path("Applications/Demo.app"), f.path("Library/Preferences/com.demo.app.plist"), f.path("Library/Keychains/k.plist"), f.path("Library/Preferences")];
        let got: Vec<_> = preview_as(Policy::App, &f.guard(), &f.home, &paths).items.iter().map(|i| i.blocked).collect();
        assert_eq!(got, [None, None, Some(Blocked::Protected), Some(Blocked::Protected)]);
        assert_eq!(f.blocked("", "Library/Preferences/com.demo.app.plist"), Some(Blocked::Protected));
    }

    #[test]
    fn what_went_to_the_trash_can_be_put_back_once() {
        let f = Fake::new("restore");
        let plan = preview(&f.guard(), &f.path("Library/Caches"), &[f.path("Library/Caches/app")]);
        let trash = |p: &Path| {
            let to = f.path(".Trash/app");
            fs::create_dir_all(f.path(".Trash"))?;
            fs::rename(p, &to).map(|()| Some(to))
        };
        remove(&f.guard(), &plan, &[0], Mode::Trash, &f.log(), &trash);
        let row = read_log(&f.log(), 10).unwrap().remove(0);
        restore(&f.home, &f.log(), row.time, &row.path).unwrap();
        assert!(f.path("Library/Caches/app/a.bin").exists());
        assert_eq!(read_log(&f.log(), 10).unwrap()[0].outcome, "restored");
        assert!(restore(&f.home, &f.log(), row.time, &row.path).is_err());
    }

    #[test]
    fn privacy_opens_only_safari_history() {
        let f = Fake::new("privacy");
        f.file("Library/Safari/History.db");
        f.file("Library/Safari/Bookmarks.plist");
        let paths = [f.path("Library/Safari/History.db"), f.path("Library/Safari/Bookmarks.plist"), f.path("Library/Safari")];
        let got: Vec<_> = preview_as(Policy::Privacy, &f.guard(), &f.home, &paths).items.iter().map(|i| i.blocked).collect();
        assert_eq!(got, [None, Some(Blocked::Protected), Some(Blocked::Protected)]);
        assert_eq!(f.blocked("", "Library/Safari/History.db"), Some(Blocked::Protected));
    }

    /// Uses the real Trash, so it only runs when asked: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn the_real_trash_accepts_a_file() {
        let f = Fake::new("realtrash");
        let name = format!("nazif-trash-check-{}.txt", std::process::id());
        f.file(&name);
        move_to_trash(&f.path(&name)).unwrap();
        assert!(!f.path(&name).exists());
        let in_trash = PathBuf::from(std::env::var("HOME").unwrap()).join(".Trash").join(&name);
        let _ = fs::remove_file(in_trash);
    }

    #[test]
    fn emptied_items_are_counted_once_and_lists_stay_short() {
        let log = std::env::temp_dir().join(format!("nazif-settle-{}.jsonl", std::process::id()));
        let _ = fs::remove_file(&log);
        let row = |time, path: &str, mode, trashed: Option<&str>, n: usize| LogEntry { time, path: path.into(), bytes: 5, mode, outcome: "removed".into(), files: (0..n).map(|i| i.to_string().into()).collect(), count: 0, repeat: false, trashed: trashed.map(Into::into) };
        append(&log, &row(1, "/u/a", Mode::Trash, Some("/u/.Trash/a"), 300)).unwrap();
        append(&log, &row(2, "/u/.Trash/a", Mode::Permanent, None, 1)).unwrap();
        append(&log, &row(3, "/u/b", Mode::Trash, Some("/u/.Trash/b"), 1)).unwrap();
        append(&log, &row(4, "/u/c", Mode::Trash, Some("/u/.Trash/b"), 1)).unwrap();
        let rows = read_log(&log, 10).unwrap();
        let seen: Vec<_> = rows.iter().rev().map(|r| (r.outcome.as_str(), r.repeat)).collect();
        assert_eq!(seen, [("emptied", false), ("removed", true), ("emptied", false), ("removed", false)]);
        assert_eq!((rows[3].count, rows[3].files.len()), (300, 200));
        fs::remove_file(&log).unwrap();
    }
}

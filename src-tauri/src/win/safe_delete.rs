//! The only code that removes files on Windows. Preview first, then remove the
//! chosen items; everything is checked again at removal time and logged.

use crate::shared::log::{append, read_log, LogEntry, Mode, LISTED};
use crate::win::folders::{plain, real, Folders};
use crate::win::{bin, shell};
use serde::Serialize;
use std::fs::{self, Metadata};
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A file Windows marks as its own.
const SYSTEM: u32 = 0x4;
/// A link or junction, or a file kept by a cloud service.
const REPARSE_POINT: u32 = 0x400;
/// Reading any of these would download the file: offline, recall on open, recall on access.
const CLOUD: u32 = 0x1000 | 0x0004_0000 | 0x0040_0000;

/// Under the home folder: nothing inside these can be removed, nor the folders themselves.
const SEALED: &[&str] = &[
    "Documents", "Desktop", "Pictures", "Videos", "Music", "OneDrive", ".ssh", ".gnupg",
    r"AppData\Roaming\Microsoft", r"AppData\Local\Microsoft\Credentials", r"AppData\Local\Microsoft\Vault",
    r"AppData\Local\Programs", r"AppData\Roaming\app.nazif.windows", r"AppData\Local\app.nazif.windows", r"AppData\Local\Nazif",
];

/// These folders stay, but things inside them may be removed.
const KEPT: &[&str] = &[
    "", "AppData", r"AppData\Local", r"AppData\LocalLow", r"AppData\Roaming", r"AppData\Local\Temp",
    r"AppData\Local\Microsoft", r"AppData\Local\Packages", "Downloads",
];

pub fn attributes(m: &Metadata) -> u32 {
    m.file_attributes()
}

/// Lower-cased because Windows ignores case.
fn key(p: &Path) -> PathBuf {
    PathBuf::from(p.to_string_lossy().to_lowercase())
}

/// Sealed for cleaning rules. A single file the person ticks themselves may go
/// to the Recycle Bin, wherever these folders really are, OneDrive included.
const PERSONAL: &[&str] = &["Documents", "Desktop", "Pictures", "Videos", "Music"];

/// What kind of choice produced a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Policy {
    /// Automatic cleaning rules: everything sealed stays shut.
    #[default]
    Rule,
    /// Files and folders the person picked: single files in personal folders are allowed.
    Personal,
    /// Browsing traces from a fixed list, removed for good after confirmation.
    Privacy,
}

/// Is this, under the home folder, one of the browsing traces? Lower-case in.
fn is_trace(rest: &Path) -> bool {
    let parts: Vec<String> = rest.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    match parts.as_slice() {
        ["appdata", "local", "google", "chrome", "user data", _, tail @ ..]
        | ["appdata", "local", "microsoft", "edge", "user data", _, tail @ ..]
        | ["appdata", "local", "bravesoftware", "brave-browser", "user data", _, tail @ ..] => matches!(
            tail,
            ["history" | "history-journal" | "cookies" | "cookies-journal" | "cache"] | ["network", "cookies" | "cookies-journal"]
        ),
        ["appdata", "roaming", "mozilla", "firefox", "profiles", _, "cookies.sqlite" | "cookies.sqlite-wal" | "cookies.sqlite-shm"] => true,
        ["appdata", "local", "mozilla", "firefox", "profiles", _, "cache2"] => true,
        ["appdata", "roaming", "microsoft", "windows", "recent", name] => name.ends_with(".lnk"),
        _ => false,
    }
}

/// A file OneDrive or another service keeps online: reading it would download it.
pub fn cloud_only(m: &Metadata) -> bool {
    attributes(m) & CLOUD != 0
}

pub struct Guard {
    personal: Vec<PathBuf>,
    sealed: Vec<PathBuf>,
    kept: Vec<PathBuf>,
    home: PathBuf,
    bins: Vec<PathBuf>,
    /// The protected folders as written, for showing.
    shown: Vec<PathBuf>,
}

impl Guard {
    pub fn new(folders: &Folders) -> Self {
        let home = real(&folders.home);
        let under = |names: &[&str]| names.iter().map(|n| if n.is_empty() { home.clone() } else { home.join(n) }).collect::<Vec<_>>();
        let mut sealed = under(SEALED);
        sealed.extend(folders.personal.iter().chain(&folders.system).map(|p| real(p)));
        let mut personal = under(PERSONAL);
        personal.extend(folders.personal.iter().map(|p| real(p)));
        let mut kept = under(KEPT);
        kept.extend([real(&folders.downloads), real(&folders.temp)]);
        let bins: Vec<PathBuf> = folders.bins.iter().map(|p| real(p)).collect();
        let shown = sealed.iter().chain(&kept).cloned().collect();
        Self { personal: personal.iter().map(|p| key(p)).collect(), shown, sealed: sealed.iter().map(|p| key(p)).collect(), kept: kept.iter().map(|p| key(p)).collect(), home: key(&home), bins: bins.iter().map(|p| key(p)).collect() }
    }

    /// For the Settings screen.
    pub fn protected(&self) -> Vec<PathBuf> {
        let mut all = self.shown.clone();
        all.sort_by_key(|p| key(p));
        all.dedup_by_key(|p| key(p));
        all
    }

    /// Returns the real path of `path` if it may be removed by a rule limited to `root`.
    fn check(&self, root: &Path, path: &Path, policy: Policy) -> Result<PathBuf, Blocked> {
        if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) {
            return Err(Blocked::BadPath);
        }
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else { return Err(Blocked::Protected) };
        // Resolve links in the parents only: the item itself is never followed.
        let real_path = plain(parent.canonicalize().map_err(|_| Blocked::Missing)?).join(name);
        // A drive letter is required: network shares have no Recycle Bin.
        if real_path.to_string_lossy().as_bytes().get(1) != Some(&b':') {
            return Err(Blocked::BadPath);
        }
        let meta = fs::symlink_metadata(&real_path).map_err(|_| Blocked::Missing)?;
        let root = plain(root.canonicalize().map_err(|_| Blocked::OutsideRule)?);
        let k = key(&real_path);
        if k == key(&root) || !k.starts_with(key(&root)) {
            return Err(Blocked::OutsideRule);
        }
        let in_bin = self.bins.iter().any(|b| k.parent() == Some(b.as_path()));
        let in_any_bin = k.components().any(|c| c.as_os_str() == "$recycle.bin");
        let own_file = policy == Policy::Personal && meta.is_file() && self.personal.iter().any(|p| k.starts_with(p));
        let trace = policy == Policy::Privacy && k.strip_prefix(&self.home).is_ok_and(is_trace);
        if policy == Policy::Privacy && !trace {
            return Err(Blocked::Protected);
        }
        let sealed = !own_file && !trace && self.sealed.iter().any(|s| k.starts_with(s));
        // Also covers any folder that contains a protected one.
        let holds_protected = self.sealed.iter().chain(&self.kept).chain(&self.bins).any(|s| s.starts_with(&k));
        let other_user = self.home.parent().is_some_and(|users| users.parent().is_some() && k.starts_with(users) && !k.starts_with(&self.home));
        // Windows' own files in the home folder: the registry and what it writes beside it.
        let windows_file = policy == Policy::Personal
            && meta.is_file()
            && (attributes(&meta) & SYSTEM != 0 || k.parent() == Some(self.home.as_path()) && name.to_string_lossy().to_lowercase().starts_with("ntuser"));
        if sealed || holds_protected || other_user || windows_file || (in_any_bin && !in_bin) {
            return Err(Blocked::Protected);
        }
        // Outside the bin, links and junctions are left as they are.
        // A picked file may carry OneDrive's own mark without being a link.
        let linked = if policy == Policy::Personal && meta.is_file() { meta.file_type().is_symlink() } else { attributes(&meta) & REPARSE_POINT != 0 };
        if !in_bin && linked {
            return Err(Blocked::Protected);
        }
        Ok(real_path)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Blocked {
    BadPath,
    Missing,
    OutsideRule,
    Protected,
    CloudOnly,
    TooBigForBin,
}

/// Tells an item apart from another put in its place.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Identity {
    created: u64,
    written: u64,
    size: u64,
    attributes: u32,
}

fn identity(m: &Metadata) -> Identity {
    // A folder's own times change as things inside it come and go.
    let file = !m.is_dir();
    Identity { created: m.creation_time(), written: if file { m.last_write_time() } else { 0 }, size: if file { m.file_size() } else { 0 }, attributes: attributes(m) & (REPARSE_POINT | 0x10) }
}

#[derive(Debug)]
pub struct Item {
    pub path: PathBuf,
    /// What it was called before it went to the Recycle Bin.
    pub from: Option<PathBuf>,
    pub bytes: u64,
    pub files: u64,
    pub blocked: Option<Blocked>,
    id: Identity,
}

/// The result of a preview. Removal only accepts indexes into this list.
#[derive(Debug)]
pub struct Plan {
    root: PathBuf,
    policy: Policy,
    pub items: Vec<Item>,
}

#[derive(Default)]
struct Contents {
    bytes: u64,
    files: Vec<PathBuf>,
    cloud: bool,
}

/// Measures without following links or junctions.
fn walk(path: &Path, out: &mut Contents) {
    let Ok(meta) = fs::symlink_metadata(path) else { return };
    if attributes(&meta) & CLOUD != 0 {
        out.cloud = true;
    } else if meta.file_type().is_symlink() {
        out.files.push(path.to_path_buf());
    } else if meta.is_dir() {
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            walk(&entry.path(), out);
        }
    } else {
        out.bytes += meta.file_size();
        out.files.push(path.to_path_buf());
    }
}

fn contents(path: &Path) -> Contents {
    let mut c = Contents::default();
    walk(path, &mut c);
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
            let refused = |b| Item { path: p.clone(), from: None, bytes: 0, files: 0, blocked: Some(b), id: Identity::default() };
            let real = match guard.check(root, p, policy) {
                Ok(real) => real,
                Err(b) => return refused(b),
            };
            let Ok(meta) = fs::symlink_metadata(&real) else { return refused(Blocked::Missing) };
            let c = if measure { contents(&real) } else { Contents::default() };
            Item { path: real, from: None, bytes: c.bytes, files: c.files.len() as u64, blocked: c.cloud.then_some(Blocked::CloudOnly), id: identity(&meta) }
        })
        .collect();
    Plan { root: root.to_path_buf(), policy, items }
}

fn delete_forever(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if attributes(&meta) & REPARSE_POINT != 0 {
        // The link only, whichever kind it is.
        return fs::remove_dir(path).or_else(|_| fs::remove_file(path));
    }
    if meta.is_dir() {
        // Does not follow junctions inside.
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

/// How an item leaves for the Recycle Bin, and whether the bin will take it.
pub struct Bin<'a> {
    pub accepts: &'a dyn Fn(&Path, u64) -> bool,
    pub recycle: &'a dyn Fn(&Path) -> io::Result<Option<PathBuf>>,
}

pub const RECYCLE_BIN: Bin<'static> = Bin { accepts: &bin::accepts, recycle: &shell::recycle };

/// Removes one chosen item. Permanent is only for what is already in the
/// Recycle Bin, and the caller must have the person's confirmation.
pub fn remove(guard: &Guard, plan: &Plan, index: usize, mode: Mode, log: &Path, to: &Bin) -> Outcome {
    let Some(item) = plan.items.get(index) else { return Outcome::Changed };
    if let Some(b) = item.blocked {
        return Outcome::Refused(b);
    }
    let real = match guard.check(&plan.root, &item.path, plan.policy) {
        Ok(real) => real,
        Err(b) => return Outcome::Refused(b),
    };
    let in_bin = guard.bins.iter().any(|b| key(&real).parent() == Some(b.as_path()));
    // For good: what is already in the bin, and browsing traces.
    if (mode == Mode::Permanent) != (in_bin || plan.policy == Policy::Privacy) {
        return Outcome::Refused(Blocked::Protected);
    }
    match fs::symlink_metadata(&real) {
        Ok(m) if identity(&m) == item.id => {}
        _ => return Outcome::Changed,
    }
    let now = contents(&real);
    if now.cloud {
        return Outcome::Refused(Blocked::CloudOnly);
    }
    if mode == Mode::Trash && !(to.accepts)(&real, now.bytes) {
        return Outcome::Refused(Blocked::TooBigForBin);
    }
    let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let mut entry = LogEntry { time, path: real.clone(), bytes: now.bytes, mode, outcome: "started".into(), count: now.files.len() as u64, files: now.files.into_iter().take(LISTED).collect(), repeat: false, trashed: None, from: item.from.clone() };
    // No log, no removal.
    if let Err(e) = append(log, &entry) {
        return Outcome::Failed(format!("cannot write the log: {e}"));
    }
    let result = match mode {
        Mode::Trash => (to.recycle)(&real),
        Mode::Permanent => delete_forever(&real).map(|()| None),
    };
    if result.is_ok() && in_bin {
        // The note about the item goes with it.
        if let Some(info) = bin::info_of(&real) {
            let _ = fs::remove_file(info);
        }
    }
    entry.outcome = if result.is_ok() { "removed" } else { "failed" }.into();
    entry.files = Vec::new();
    entry.trashed = result.as_ref().ok().cloned().flatten();
    let _ = append(log, &entry);
    match result {
        Ok(_) => Outcome::Removed,
        Err(e) => Outcome::Failed(e.to_string()),
    }
}

/// Puts a recycled item back where it was. Both places come from Nazif's own log.
pub fn restore(folders: &Folders, log: &Path, time: u64, path: &Path) -> io::Result<()> {
    let entry = read_log(log, usize::MAX)?
        .into_iter()
        .find(|e| e.time == time && e.path == path && e.outcome == "removed")
        .ok_or_else(|| io::Error::other("not in the log"))?;
    let held = entry.trashed.clone().ok_or_else(|| io::Error::other("not in the Recycle Bin"))?;
    let in_bin = held.parent().is_some_and(|p| folders.bins.iter().any(|b| key(b) == key(p)));
    let plain_path = !entry.path.components().any(|c| c == Component::ParentDir);
    // Under the home folder, or a personal folder that lives elsewhere.
    let ours = [&folders.home, &folders.downloads, &folders.temp].into_iter().chain(&folders.personal).any(|p| key(&entry.path).starts_with(key(p)));
    if !in_bin || !plain_path || !ours {
        return Err(io::Error::other("this item cannot be put back from here"));
    }
    if fs::symlink_metadata(&entry.path).is_ok() {
        return Err(io::Error::other("something else is there now"));
    }
    if let Some(parent) = entry.path.parent() {
        fs::create_dir_all(parent)?;
    }
    // Never onto something that appeared in the meantime.
    crate::win::organize_os::rename_new(&held, &entry.path)?;
    if let Some(info) = bin::info_of(&held) {
        let _ = fs::remove_file(info);
    }
    append(log, &LogEntry { outcome: "restored".into(), files: Vec::new(), ..entry })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A made-up home folder; only the test marked for it touches the real Recycle Bin.
    pub struct Fake {
        pub home: PathBuf,
    }

    impl Fake {
        pub fn new(name: &str) -> Self {
            let home = std::env::temp_dir().join(format!("nazif-test-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&home);
            fs::create_dir_all(&home).unwrap();
            let fake = Self { home: real(&home) };
            fake.file(r"AppData\Local\app\Cache\a.bin");
            fake.file(r"AppData\Local\app\Cache\deep\b.bin");
            fake.file(r"Documents\keep.txt");
            fake
        }
        pub fn path(&self, p: &str) -> PathBuf {
            if p.is_empty() { self.home.clone() } else { self.home.join(p) }
        }
        pub fn file(&self, p: &str) {
            let p = self.path(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, vec![1u8; 4096]).unwrap();
        }
        pub fn folders(&self) -> Folders {
            Folders::fake(&self.home)
        }
        pub fn guard(&self) -> Guard {
            Guard::new(&self.folders())
        }
        pub fn log(&self) -> PathBuf {
            self.path(r"log\removed.jsonl")
        }
        /// Stands in for the Recycle Bin by moving into the made-up one.
        pub fn recycle(&self, p: &Path) -> io::Result<Option<PathBuf>> {
            let bin = self.path(r"$Recycle.Bin\S-1-test");
            fs::create_dir_all(&bin)?;
            let to = bin.join(format!("$R{}", p.file_name().unwrap().to_string_lossy()));
            fs::rename(p, &to)?;
            Ok(Some(to))
        }
        fn remove(&self, plan: &Plan, mode: Mode) -> Outcome {
            let recycle = |p: &Path| self.recycle(p);
            remove(&self.guard(), plan, 0, mode, &self.log(), &Bin { accepts: &|_, _| true, recycle: &recycle })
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

    fn junction(link: &Path, to: &Path) {
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(to).output().unwrap();
        assert!(made.status.success());
    }

    const LOCAL: &str = r"AppData\Local";

    #[test]
    fn preview_measures_and_removes_nothing() {
        let f = Fake::new("preview");
        let plan = preview(&f.guard(), &f.path(LOCAL), &[f.path(r"AppData\Local\app\Cache")]);
        assert_eq!((plan.items[0].files, plan.items[0].bytes, plan.items[0].blocked), (2, 8192, None));
        assert!(f.path(r"AppData\Local\app\Cache\a.bin").exists());
    }

    #[test]
    fn protected_and_outside_paths_are_refused() {
        let f = Fake::new("protected");
        assert_eq!(f.blocked("", r"Documents\keep.txt"), Some(Blocked::Protected));
        assert_eq!(f.blocked("", r"DOCUMENTS\keep.txt"), Some(Blocked::Protected));
        assert_eq!(f.blocked("", "AppData"), Some(Blocked::Protected));
        assert_eq!(f.blocked("", LOCAL), Some(Blocked::Protected));
        assert_eq!(f.blocked(LOCAL, r"Documents\keep.txt"), Some(Blocked::OutsideRule));
        assert_eq!(f.blocked(LOCAL, LOCAL), Some(Blocked::OutsideRule));
        assert_eq!(f.blocked(LOCAL, r"AppData\Local\app\..\..\..\Documents"), Some(Blocked::BadPath));
        let this = Guard::new(&Folders::this_pc().unwrap());
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        let drive = PathBuf::from(r"C:\");
        let system = preview(&this, &drive, &[windows.clone(), windows.join("System32"), PathBuf::from(std::env::var_os("ProgramFiles").unwrap()), PathBuf::from(std::env::var_os("USERPROFILE").unwrap())]);
        assert!(system.items.iter().all(|i| i.blocked == Some(Blocked::Protected)), "{system:?}");
    }

    #[test]
    fn a_picked_file_in_a_personal_folder_may_go_but_not_the_folder() {
        let f = Fake::new("personal");
        let pick = |p: &str| preview_as(Policy::Personal, &f.guard(), &f.home, &[f.path(p)]).items[0].blocked;
        f.file(r"Documents\sub\x.bin");
        assert_eq!(pick(r"Documents\keep.txt"), None);
        assert_eq!(pick(r"Documents\sub"), Some(Blocked::Protected));
        assert_eq!(pick("Documents"), Some(Blocked::Protected));
        assert_eq!(pick("AppData"), Some(Blocked::Protected));
        let plan = preview_as(Policy::Personal, &f.guard(), &f.home, &[f.path(r"Documents\keep.txt")]);
        assert_eq!(f.remove(&plan, Mode::Trash), Outcome::Removed);
    }

    #[test]
    fn junctions_are_never_followed() {
        let f = Fake::new("junction");
        junction(&f.path(r"AppData\Local\app\sneaky"), &f.path("Documents"));
        assert_eq!(f.blocked(LOCAL, r"AppData\Local\app\sneaky\keep.txt"), Some(Blocked::OutsideRule));
        assert_eq!(f.blocked(LOCAL, r"AppData\Local\app\sneaky"), Some(Blocked::Protected));
        let plan = preview(&f.guard(), &f.path(LOCAL), &[f.path(r"AppData\Local\app")]);
        assert_eq!(plan.items[0].bytes, 8192);
    }

    #[test]
    fn recycled_items_are_logged_and_can_be_put_back_once() {
        let f = Fake::new("restore");
        let plan = preview(&f.guard(), &f.path(LOCAL), &[f.path(r"AppData\Local\app\Cache")]);
        assert_eq!(f.remove(&plan, Mode::Trash), Outcome::Removed);
        assert!(!f.path(r"AppData\Local\app\Cache").exists());
        let row = read_log(&f.log(), 10).unwrap().remove(0);
        assert_eq!((row.outcome.as_str(), row.count, row.bytes), ("removed", 2, 8192));
        restore(&f.folders(), &f.log(), row.time, &row.path).unwrap();
        assert!(f.path(r"AppData\Local\app\Cache\a.bin").exists());
        assert_eq!(read_log(&f.log(), 10).unwrap()[0].outcome, "restored");
        assert!(restore(&f.folders(), &f.log(), row.time, &row.path).is_err());
    }

    #[test]
    fn permanent_is_only_for_the_bin() {
        let f = Fake::new("permanent");
        let plan = preview(&f.guard(), &f.path(LOCAL), &[f.path(r"AppData\Local\app\Cache")]);
        assert_eq!(f.remove(&plan, Mode::Permanent), Outcome::Refused(Blocked::Protected));
        assert!(f.path(r"AppData\Local\app\Cache\a.bin").exists());
        f.file(r"$Recycle.Bin\S-1-test\$Rold\x");
        f.file(r"$Recycle.Bin\S-1-test\$Iold");
        f.file(r"$Recycle.Bin\S-1-other\$Rtheirs");
        let bin = f.path(r"$Recycle.Bin\S-1-test");
        let held = preview(&f.guard(), &bin, &[bin.join("$Rold")]);
        assert_eq!(f.remove(&held, Mode::Trash), Outcome::Refused(Blocked::Protected));
        assert_eq!(f.remove(&held, Mode::Permanent), Outcome::Removed);
        assert!(!bin.join("$Rold").exists() && !bin.join("$Iold").exists() && bin.exists());
        assert_eq!(f.blocked("", r"$Recycle.Bin\S-1-other\$Rtheirs"), Some(Blocked::Protected));
        assert_eq!(f.blocked("", r"$Recycle.Bin"), Some(Blocked::Protected));
    }

    #[test]
    fn what_the_bin_will_not_keep_stays() {
        let f = Fake::new("toobig");
        let plan = preview(&f.guard(), &f.path(LOCAL), &[f.path(r"AppData\Local\app\Cache")]);
        let never = |_: &Path| -> io::Result<Option<PathBuf>> { panic!("must not be recycled") };
        let done = remove(&f.guard(), &plan, 0, Mode::Trash, &f.log(), &Bin { accepts: &|_, _| false, recycle: &never });
        assert_eq!(done, Outcome::Refused(Blocked::TooBigForBin));
        assert!(f.path(r"AppData\Local\app\Cache\a.bin").exists());
    }

    #[test]
    fn a_replaced_item_is_left_alone() {
        let f = Fake::new("changed");
        let plan = preview(&f.guard(), &f.path(LOCAL), &[f.path(r"AppData\Local\app\Cache\a.bin")]);
        fs::write(f.path(r"AppData\Local\app\Cache\a.bin"), b"new").unwrap();
        assert_eq!(f.remove(&plan, Mode::Trash), Outcome::Changed);
        assert!(f.path(r"AppData\Local\app\Cache\a.bin").exists());
    }

    #[test]
    fn nothing_is_removed_when_the_log_cannot_be_written() {
        let f = Fake::new("nolog");
        let plan = preview(&f.guard(), &f.path(LOCAL), &[f.path(r"AppData\Local\app\Cache")]);
        let never = |_: &Path| -> io::Result<Option<PathBuf>> { panic!("must not be recycled") };
        let bad = f.path(r"Documents\keep.txt\log");
        assert!(matches!(remove(&f.guard(), &plan, 0, Mode::Trash, &bad, &Bin { accepts: &|_, _| true, recycle: &never }), Outcome::Failed(_)));
        assert!(f.path(r"AppData\Local\app\Cache\a.bin").exists());
    }

    /// Recycles made-up files through Windows itself and puts them back. Runs on
    /// the build machine; elsewhere only when asked, as it uses the real bin.
    #[test]
    fn the_real_recycle_bin_takes_and_returns_a_folder() {
        if std::env::var_os("CI").is_none() {
            return;
        }
        let f = Fake::new("realbin");
        let folders = Folders { bins: Folders::this_pc().unwrap().bins, ..f.folders() };
        let guard = Guard::new(&folders);
        let item = f.path(r"AppData\Local\app\Cache");
        let plan = preview(&guard, &f.path(LOCAL), std::slice::from_ref(&item));
        assert_eq!(remove(&guard, &plan, 0, Mode::Trash, &f.log(), &RECYCLE_BIN), Outcome::Removed);
        assert!(!item.exists());
        let row = read_log(&f.log(), 10).unwrap().remove(0);
        let held = row.trashed.clone().expect("where the bin holds it");
        let listed = bin::items(held.parent().unwrap());
        assert!(listed.iter().any(|(h, from)| key(h) == key(&held) && key(from) == key(&item)), "{held:?}");
        restore(&folders, &f.log(), row.time, &row.path).unwrap();
        assert!(item.join("a.bin").exists() && !held.exists());
    }
}

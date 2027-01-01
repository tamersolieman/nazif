//! Tidies one folder into subfolders. It only ever renames inside the chosen
//! folder: nothing is deleted or replaced, every move is written down before it
//! happens, and it can all be put back.

use crate::mac::safe_delete::is_package;
use crate::mac::walk::{cloud_only, disk_bytes};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, Metadata, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The folder names Nazif itself suggests, in both languages. A folder with one
/// of these names is where things go, so it is not moved again.
const OWN_NAMES: &[&str] = &[
    "invoices", "images", "screenshots", "documents", "installers", "audio and video", "archives", "folders", "other",
    "الفواتير", "الصور", "لقطات الشاشة", "المستندات", "ملفات التثبيت", "الصوت والفيديو", "الملفات المضغوطة", "المجلدات", "متفرقات",
];

/// Folders that are really a library or an app. They are never moved or opened.
const LIBRARIES: &[&str] = &[
    "app", "photoslibrary", "aplibrary", "musiclibrary", "tvlibrary", "imovielibrary", "fcpbundle", "logicx",
    "bundle", "framework", "sparsebundle",
];

const UNFINISHED: &[&str] = &["part", "download", "crdownload", "partial", "opdownload", "!ut", "!qb", "aria2"];

const PROJECT_FILES: &[&str] = &[
    ".git", ".hg", ".svn", "package.json", "Cargo.toml", "go.mod", "pyproject.toml", "requirements.txt", "setup.py",
    "Package.swift", "pom.xml", "build.gradle", "build.gradle.kts", "Makefile", "CMakeLists.txt", "composer.json", "Gemfile",
];

fn kind_of(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "heif" | "tif" | "tiff" | "bmp" | "svg" | "raw" | "cr2" | "cr3" | "nef" | "arw" | "dng" | "psd" | "ai" | "avif" | "ico" => "image",
        "pdf" | "doc" | "docx" | "txt" | "rtf" | "rtfd" | "md" | "pages" | "numbers" | "key" | "xls" | "xlsx" | "csv" | "ppt" | "pptx" | "odt" | "ods" | "odp" | "epub" | "html" => "doc",
        "dmg" | "pkg" | "mpkg" | "iso" | "exe" | "msi" => "installer",
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "srt" => "video",
        "mp3" | "wav" | "m4a" | "aac" | "flac" | "aiff" | "ogg" => "audio",
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" => "archive",
        _ => "other",
    }
}

fn has_extension(name: &str, list: &[&str]) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| list.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn holds_project(dir: &Path) -> bool {
    PROJECT_FILES.iter().any(|f| dir.join(f).exists())
        || fs::read_dir(dir).into_iter().flatten().flatten().any(|e| has_extension(&e.file_name().to_string_lossy(), &["xcodeproj", "xcworkspace"]))
}

/// A project here or one or two folders down: moving it would break its paths.
fn is_project(dir: &Path, depth: u8) -> bool {
    holds_project(dir)
        || depth > 0
            && fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
                let path = e.path();
                e.file_type().is_ok_and(|t| t.is_dir()) && !has_extension(&e.file_name().to_string_lossy(), LIBRARIES) && is_project(&path, depth - 1)
            })
}

fn holds_library(dir: &Path) -> bool {
    fs::read_dir(dir).into_iter().flatten().flatten().any(|e| has_extension(&e.file_name().to_string_lossy(), &["photoslibrary", "aplibrary", "musiclibrary", "tvlibrary", "imovielibrary"]))
}

fn synced(dir: &Path, name: &str) -> bool {
    let n = name.to_lowercase();
    ["dropbox", "google drive", "icloud drive", "box", "box sync", "pcloud drive", "mega"].contains(&n.as_str())
        || n.starts_with("onedrive")
        || n.starts_with("creative cloud files")
        || [".dropbox", ".dropbox.cache", ".tmp.drivedownload"].iter().any(|m| dir.join(m).exists())
}

/// Why a folder cannot be organized, as a word the screen translates.
pub fn allowed_root(home: &Path, root: &Path) -> Result<PathBuf, &'static str> {
    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    let real = root.canonicalize().map_err(|_| "missing")?;
    if !real.is_dir() {
        return Err("missing");
    }
    let (under_home, rest) = if let Ok(rest) = real.strip_prefix(&home) {
        (true, rest.to_path_buf())
    } else if let Ok(rest) = real.strip_prefix("/Users/Shared") {
        (false, rest.to_path_buf())
    } else if let Ok(rest) = real.strip_prefix("/Volumes") {
        // The disk itself, then what is on it.
        (false, rest.components().skip(1).collect())
    } else {
        return Err("system");
    };
    let names: Vec<String> = rest.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    if under_home && names.is_empty() {
        return Err("home");
    }
    let first = names.first().map(|n| n.to_lowercase()).unwrap_or_default();
    let reserved: &[&str] = if under_home { &["library", "applications"] } else { &["library", "applications", "system", "users", "private"] };
    if reserved.contains(&first.as_str()) || names.iter().any(|n| n.starts_with('.')) {
        return Err("system");
    }
    if real.ancestors().any(|a| has_extension(&a.file_name().unwrap_or_default().to_string_lossy(), LIBRARIES)) {
        return Err("library");
    }
    if holds_project(&real) || real.ancestors().take_while(|a| *a != home && a.parent().is_some()).any(|a| a.join(".git").exists()) {
        return Err("code");
    }
    Ok(real)
}

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub id: u32,
    pub name: String,
    pub folder: bool,
    pub kind: &'static str,
    pub bytes: u64,
    /// When it arrived, in milliseconds.
    pub added: u64,
    /// Why it stays where it is; nothing with a reason is ever moved.
    pub stay: Option<&'static str>,
    /// The subfolder it was found in, after "sort what is inside".
    pub parent: Option<String>,
    #[serde(skip)]
    pub path: PathBuf,
    #[serde(skip)]
    seen: (u64, u64),
}

/// The folder being looked at. The screen only ever names entries by id.
#[derive(Default)]
pub struct Session {
    pub root: PathBuf,
    pub entries: Vec<Entry>,
    next: u32,
}

fn millis(t: io::Result<SystemTime>) -> Option<u64> {
    t.ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as u64)
}

fn size_of(path: &Path, meta: &Metadata) -> u64 {
    if !meta.is_dir() {
        return disk_bytes(meta);
    }
    // Another disk mounted inside is not part of this folder.
    fs::read_dir(path).into_iter().flatten().flatten().filter_map(|e| fs::symlink_metadata(e.path()).ok().filter(|m| m.dev() == meta.dev()).map(|m| size_of(&e.path(), &m))).sum()
}

fn reason(path: &Path, name: &str, meta: &Metadata, device: u64, open: &HashSet<PathBuf>, made: &HashSet<PathBuf>) -> Option<&'static str> {
    if meta.file_type().is_symlink() {
        return Some("link");
    }
    if meta.dev() != device {
        return Some("disk");
    }
    if has_extension(name, UNFINISHED) || sibling(path, ".part").exists() || sibling(path, ".aria2").exists() {
        return Some("part");
    }
    if meta.is_dir() {
        if has_extension(name, LIBRARIES) || holds_library(path) {
            return Some("library");
        }
        let lower = name.to_lowercase();
        if OWN_NAMES.contains(&lower.as_str()) || is_month(name) || made.contains(path) {
            return Some("sorted");
        }
        if synced(path, name) {
            return Some("cloud");
        }
        if is_project(path, 2) {
            return Some("code");
        }
    } else if PROJECT_FILES.contains(&name) {
        return Some("code");
    }
    // Office apps leave a "~$name" file beside what they have open.
    let locked = path.with_file_name(format!("~${name}")).exists();
    (locked || open.iter().any(|o| o.starts_with(path))).then_some("open")
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    name.into()
}

/// "2026-03 March": a folder made by grouping by month.
fn is_month(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() > 8 && b[..4].iter().all(u8::is_ascii_digit) && b[4] == b'-' && b[5..7].iter().all(u8::is_ascii_digit) && b[7] == b' '
}

impl Session {
    /// Reads the direct children of `dir`. Nothing is changed.
    fn read(&mut self, dir: &Path, parent: Option<&str>, open: &HashSet<PathBuf>, made: &HashSet<PathBuf>) -> Vec<Entry> {
        let Ok(device) = fs::symlink_metadata(&self.root).map(|m| m.dev()) else { return Vec::new() };
        let mut found: Vec<Entry> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                let name = e.file_name().to_str()?.to_string();
                // Hidden files, and Office's lock files, are left alone and not listed.
                if name.starts_with('.') || name.starts_with("~$") || name == "Icon\r" {
                    return None;
                }
                let meta = fs::symlink_metadata(&path).ok()?;
                let stay = reason(&path, &name, &meta, device, open, made);
                let library = has_extension(&name, LIBRARIES);
                Some(Entry {
                    id: 0,
                    folder: meta.is_dir() && !is_package(&path),
                    kind: if meta.is_dir() && !is_package(&path) { "folder" } else if library { "other" } else { kind_of(&name) },
                    bytes: size_of(&path, &meta),
                    added: millis(meta.created()).or_else(|| millis(meta.modified())).unwrap_or(0),
                    stay,
                    parent: parent.map(str::to_string),
                    seen: (meta.dev(), meta.ino()),
                    name,
                    path,
                })
            })
            .collect();
        found.sort_by_key(|e| e.name.to_lowercase());
        for e in &mut found {
            e.id = self.next;
            self.next += 1;
        }
        found
    }

    pub fn scan(root: PathBuf, open: &HashSet<PathBuf>, journal: &Path) -> Self {
        let mut session = Session { root: root.clone(), ..Default::default() };
        session.entries = session.read(&root, None, open, &made_folders(journal));
        session
    }

    /// "Sort what is inside": a subfolder's own children take its place.
    pub fn open_folder(&mut self, id: u32, open: &HashSet<PathBuf>, journal: &Path) -> Vec<Entry> {
        let Some(at) = self.entries.iter().position(|e| e.id == id && e.folder && e.stay.is_none()) else { return Vec::new() };
        let folder = self.entries.remove(at);
        let inside = self.read(&folder.path, Some(&folder.name), open, &made_folders(journal));
        self.entries.extend(inside.clone());
        inside
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Move {
    pub id: u32,
    /// A folder name inside the chosen folder, never a path.
    pub folder: String,
    /// When the name is taken: leave it where it is instead of keeping both.
    #[serde(default)]
    pub leave: bool,
}

pub fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name == name.trim() && !name.starts_with('.') && name.len() <= 200 && !name.contains(['/', ':', '\0']) && !has_extension(name, LIBRARIES)
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn same_content(a: &Path, b: &Path) -> bool {
    let (Ok(x), Ok(y)) = (fs::symlink_metadata(a), fs::symlink_metadata(b)) else { return false };
    // Reading a file that only lives in iCloud would download it.
    if !x.is_file() || !y.is_file() || x.len() != y.len() || cloud_only(&x) || cloud_only(&y) {
        return false;
    }
    let hash = |p: &Path| {
        let mut h = blake3::Hasher::new();
        io::copy(&mut fs::File::open(p)?, &mut h)?;
        Ok::<_, io::Error>(h.finalize())
    };
    matches!((hash(a), hash(b)), (Ok(x), Ok(y)) if x == y)
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Clash {
    pub id: u32,
    /// The file already there holds exactly the same bytes.
    pub same: bool,
}

/// Which of the planned moves would find their name taken.
pub fn clashes(session: &Session, moves: &[Move]) -> Vec<Clash> {
    // Where each earlier move is going, so two things of one name are shown too.
    let mut taken: HashMap<String, PathBuf> = HashMap::new();
    let mut found = Vec::new();
    for m in moves.iter().filter(|m| valid_name(&m.folder)) {
        let Some(e) = session.entries.iter().find(|e| e.id == m.id) else { continue };
        let there = session.root.join(&m.folder).join(&e.name);
        let place = there.to_string_lossy().to_lowercase();
        if there != e.path && exists(&there) {
            found.push(Clash { id: m.id, same: same_content(&e.path, &there) });
        } else if let Some(first) = taken.get(&place) {
            found.push(Clash { id: m.id, same: same_content(&e.path, first) });
        } else {
            taken.insert(place, e.path.clone());
        }
    }
    found
}

/// "report.pdf" becomes "report 2.pdf".
fn numbered(name: &str, folder: bool, n: u32) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !folder && !stem.is_empty() => format!("{stem} {n}.{ext}"),
        _ => format!("{name} {n}"),
    }
}

/// Renames without ever replacing what is already at `to`.
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(io::Error::other);
    let (from, to) = (c(from)?, c(to)?);
    // SAFETY: both are valid NUL-terminated strings that outlive the call.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    pub from: PathBuf,
    pub to: PathBuf,
    pub bytes: u64,
    folder: bool,
    dev: u64,
    ino: u64,
    len: u64,
    mtime: i64,
}

impl Step {
    /// Is what sits at `path` still exactly what was moved?
    fn is_at(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok_and(|m| (m.dev(), m.ino()) == (self.dev, self.ino) && (self.folder || (m.len(), m.mtime()) == (self.len, self.mtime)))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "line", rename_all = "camelCase")]
enum Line {
    /// Written before anything moves.
    Run { time: u64, root: PathBuf, steps: Vec<Step>, created: Vec<PathBuf> },
    End { time: u64, failed: Vec<usize> },
    Undo { time: u64, restored: Vec<usize> },
}

fn append(journal: &Path, line: &Line) -> io::Result<()> {
    if let Some(dir) = journal.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut text = serde_json::to_vec(line)?;
    text.push(b'\n');
    let mut file = OpenOptions::new().create(true).append(true).open(journal)?;
    file.write_all(&text)?;
    file.sync_data()
}

#[derive(Debug, Clone)]
pub struct Run {
    pub time: u64,
    pub root: PathBuf,
    pub steps: Vec<Step>,
    created: Vec<PathBuf>,
    pub failed: HashSet<usize>,
    pub restored: HashSet<usize>,
    /// False when Nazif stopped in the middle of the move.
    pub finished: bool,
}

/// Newest first.
pub fn runs(journal: &Path) -> Vec<Run> {
    let text = fs::read_to_string(journal).unwrap_or_default();
    let mut all: Vec<Run> = Vec::new();
    let mut at = HashMap::new();
    for line in text.lines().filter_map(|l| serde_json::from_str::<Line>(l).ok()) {
        match line {
            Line::Run { time, root, steps, created } => {
                at.insert(time, all.len());
                all.push(Run { time, root, steps, created, failed: HashSet::new(), restored: HashSet::new(), finished: false });
            }
            Line::End { time, failed } => {
                if let Some(&i) = at.get(&time) {
                    all[i].failed.extend(failed);
                    all[i].finished = true;
                }
            }
            Line::Undo { time, restored } => {
                if let Some(&i) = at.get(&time) {
                    all[i].restored.extend(restored);
                }
            }
        }
    }
    all.reverse();
    all
}

fn made_folders(journal: &Path) -> HashSet<PathBuf> {
    runs(journal).into_iter().flat_map(|r| r.created).collect()
}

#[derive(Debug, Serialize, Default)]
pub struct Moved {
    pub time: u64,
    pub moved: usize,
    pub folders: usize,
    pub stayed: usize,
    /// Names that could not be moved.
    pub failed: Vec<String>,
}

/// Moves the chosen entries. `open` is what apps have open right now.
pub fn apply(session: &mut Session, moves: &[Move], open: &HashSet<PathBuf>, journal: &Path) -> io::Result<Moved> {
    let root = session.root.clone();
    if root.canonicalize()? != root {
        return Err(io::Error::other("the folder has changed"));
    }
    let time = millis(Ok(SystemTime::now())).unwrap_or(0).max(runs(journal).first().map_or(0, |r| r.time + 1));
    let mut steps = Vec::new();
    let mut created = Vec::new();
    let mut failed_names = Vec::new();
    let mut taken = HashSet::new();
    let mut done = HashSet::new();
    let mut folders = HashSet::new();
    for m in moves {
        let Some(e) = session.entries.iter().find(|e| e.id == m.id) else { continue };
        if e.stay.is_some() || !done.insert(m.id) {
            continue;
        }
        let dir = root.join(&m.folder);
        let unchanged = fs::symlink_metadata(&e.path).is_ok_and(|x| (x.dev(), x.ino()) == e.seen)
            && e.path.parent().is_some_and(|p| p.canonicalize().is_ok_and(|real| real == p && real.starts_with(&root)));
        // The target is a plain folder in the chosen one: not a link, project or library.
        let target = valid_name(&m.folder)
            && match fs::symlink_metadata(&dir) {
                Ok(d) => d.is_dir() && d.dev() == e.seen.0 && !holds_project(&dir) && !holds_library(&dir),
                Err(x) => x.kind() == io::ErrorKind::NotFound,
            };
        let busy = open.iter().any(|o| o.starts_with(&e.path));
        if !unchanged || !target || busy || dir.starts_with(&e.path) {
            failed_names.push(e.name.clone());
            continue;
        }
        if e.path.parent() == Some(dir.as_path()) {
            continue;
        }
        let mut to = dir.join(&e.name);
        let free = |p: &Path, taken: &HashSet<String>| !exists(p) && !taken.contains(&p.to_string_lossy().to_lowercase());
        if !free(&to, &taken) {
            if m.leave {
                continue;
            }
            match (2..1000).map(|n| dir.join(numbered(&e.name, e.folder, n))).find(|p| free(p, &taken)) {
                Some(p) => to = p,
                None => {
                    failed_names.push(e.name.clone());
                    continue;
                }
            }
        }
        taken.insert(to.to_string_lossy().to_lowercase());
        let meta = fs::symlink_metadata(&e.path)?;
        if !exists(&dir) && !created.contains(&dir) {
            created.push(dir.clone());
        }
        folders.insert(m.folder.to_lowercase());
        steps.push(Step { from: e.path.clone(), to, bytes: e.bytes, folder: meta.is_dir(), dev: meta.dev(), ino: meta.ino(), len: meta.len(), mtime: meta.mtime() });
    }
    let listed = session.entries.len();
    session.entries.clear();
    if steps.is_empty() {
        return Ok(Moved { time, stayed: listed, failed: failed_names, ..Default::default() });
    }
    // No journal, no move.
    append(journal, &Line::Run { time, root, steps: steps.clone(), created: created.clone() })?;
    for dir in &created {
        let _ = fs::create_dir(dir);
    }
    let mut failed = Vec::new();
    for (i, s) in steps.iter().enumerate() {
        if !s.is_at(&s.from) || rename_new(&s.from, &s.to).is_err() {
            failed.push(i);
            failed_names.push(s.from.file_name().unwrap_or_default().to_string_lossy().into_owned());
        }
    }
    for dir in &created {
        // Only succeeds if nothing arrived.
        let _ = fs::remove_dir(dir);
    }
    let moved = steps.len() - failed.len();
    append(journal, &Line::End { time, failed })?;
    Ok(Moved { time, moved, folders: folders.len(), stayed: listed - moved, failed: failed_names })
}

impl Run {
    /// The steps that can still be put back.
    pub fn pending(&self) -> Vec<usize> {
        (0..self.steps.len()).filter(|i| !self.restored.contains(i) && !self.failed.contains(i) && exists(&self.steps[*i].to)).collect()
    }
}

#[derive(Debug, Serialize, Default)]
pub struct Undone {
    pub restored: usize,
    /// Names that were changed, moved or replaced since, and so were left.
    pub skipped: Vec<String>,
}

/// Puts one move back. Both places come from Nazif's own journal.
pub fn undo(journal: &Path, time: u64) -> io::Result<Undone> {
    let run = runs(journal).into_iter().find(|r| r.time == time).ok_or_else(|| io::Error::other("not in the journal"))?;
    let plain = |p: &Path| p.starts_with(&run.root) && !p.components().any(|c| c == Component::ParentDir);
    let mut out = Undone::default();
    let mut restored = Vec::new();
    for i in (0..run.steps.len()).rev() {
        let s = &run.steps[i];
        if run.restored.contains(&i) || run.failed.contains(&i) {
            continue;
        }
        // Never moved, because Nazif stopped before reaching it.
        if !run.finished && s.is_at(&s.from) {
            continue;
        }
        let ok = plain(&s.from) && plain(&s.to) && s.is_at(&s.to) && !exists(&s.from) && {
            if let Some(parent) = s.from.parent() {
                let _ = fs::create_dir_all(parent);
            }
            rename_new(&s.to, &s.from).is_ok()
        };
        if ok {
            restored.push(i);
        } else {
            out.skipped.push(s.from.file_name().unwrap_or_default().to_string_lossy().into_owned());
        }
    }
    out.restored = restored.len();
    append(journal, &Line::Undo { time, restored })?;
    // Only folders Nazif made, and only once they are empty.
    for dir in run.created.iter().filter(|d| plain(d)) {
        let only_finder_file = fs::read_dir(dir).is_ok_and(|d| d.flatten().all(|e| e.file_name() == ".DS_Store"));
        if only_finder_file {
            let _ = fs::remove_file(dir.join(".DS_Store"));
            let _ = fs::remove_dir(dir);
        }
    }
    Ok(out)
}

/// Programs that only look at files, for previews and search.
const LOOKERS: &[&str] = &["Finder", "mds", "mds_stores", "mdworker", "mdworker_shared", "quicklookd", "QuickLookUIService", "fseventsd"];

/// The paths under `root` that some app has open.
pub fn open_files(root: &Path) -> HashSet<PathBuf> {
    // SAFETY: getuid cannot fail.
    let user = unsafe { libc::getuid() }.to_string();
    let Ok(out) = std::process::Command::new("/usr/sbin/lsof").args(["-w", "-n", "-P", "-u", &user, "-F", "pcn"]).env("LC_ALL", "en_US.UTF-8").output() else {
        return HashSet::new();
    };
    let own = std::process::id().to_string();
    let (mut skip_process, mut skip_name) = (false, false);
    let mut open = HashSet::new();
    for line in out.stdout.split(|&b| b == b'\n') {
        let Some((&tag, value)) = line.split_first() else { continue };
        match tag {
            b'p' => skip_process = value == own.as_bytes(),
            b'c' => skip_name = LOOKERS.iter().any(|l| l.as_bytes() == value),
            b'n' if !skip_process && !skip_name => {
                let path = Path::new(std::ffi::OsStr::from_bytes(value));
                if path != root && path.starts_with(root) {
                    open.insert(path.to_path_buf());
                }
            }
            _ => {}
        }
    }
    open
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mac::scan::tests::Fake;

    fn setup(name: &str, files: &[&str]) -> (Fake, PathBuf, PathBuf, PathBuf) {
        let f = Fake::new(name);
        let home = f.0.canonicalize().unwrap();
        for p in files {
            f.file(p, 0);
        }
        let root = home.join("Downloads");
        fs::create_dir_all(&root).unwrap();
        let journal = home.join("data/organize.jsonl");
        (f, home, root, journal)
    }

    fn scan(root: &Path, journal: &Path) -> Session {
        Session::scan(root.to_path_buf(), &HashSet::new(), journal)
    }

    fn to(s: &Session, name: &str, folder: &str) -> Move {
        Move { id: s.entries.iter().find(|e| e.name == name).unwrap().id, folder: folder.into(), leave: false }
    }

    fn listing(root: &Path) -> Vec<String> {
        fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
            for e in fs::read_dir(dir).unwrap().flatten() {
                out.push(e.path().strip_prefix(root).unwrap().to_string_lossy().into_owned());
                if e.file_type().unwrap().is_dir() {
                    walk(&e.path(), root, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(root, root, &mut out);
        out.sort();
        out
    }

    #[test]
    fn two_things_of_one_name_going_to_one_folder_are_shown() {
        let (_f, _, root, journal) = setup("org-twice", &["Downloads/photo.jpg", "Downloads/trip/photo.jpg"]);
        let mut s = scan(&root, &journal);
        let folder = s.entries.iter().find(|e| e.name == "trip").unwrap().id;
        s.open_folder(folder, &HashSet::new(), &journal);
        let moves: Vec<_> = s.entries.iter().map(|e| Move { id: e.id, folder: "Images".into(), leave: false }).collect();
        assert_eq!(clashes(&s, &moves).len(), 1);
    }

    #[test]
    fn only_the_persons_own_folders_can_be_chosen() {
        let (_f, home, root, _) = setup("org-roots", &["Library/x", "code/app/package.json", "repo/.git/x", "repo/sub/x", "Pictures/P.photoslibrary/x", ".config/x"]);
        assert_eq!(allowed_root(&home, &root), Ok(root.clone()));
        for (path, why) in [("", "home"), ("Library", "system"), (".config", "system"), ("code/app", "code"), ("repo/sub", "code"), ("Pictures/P.photoslibrary", "library"), ("nope", "missing")] {
            assert_eq!(allowed_root(&home, &home.join(path)), Err(why), "{path}");
        }
        for path in ["/", "/System", "/Applications", "/private"] {
            assert_eq!(allowed_root(&home, Path::new(path)), Err("system"), "{path}");
        }
    }

    #[test]
    fn what_must_stay_is_marked_and_never_moved() {
        let (f, _home, root, journal) = setup(
            "org-stay",
            &[
                "Downloads/site/.git/x", "Downloads/work/api/Cargo.toml", "Downloads/Tool.app/x", "Downloads/film.mp4.part", "Downloads/film.mp4",
                "Downloads/x.crdownload", "Downloads/OneDrive/a", "Downloads/Images/a.png", "Downloads/2026-03 March/a", "Downloads/Music/Music Library.musiclibrary/x",
                "Downloads/~$plan.docx", "Downloads/plan.docx", "Downloads/busy.pdf", "Downloads/.hidden", "Downloads/ok.pdf",
            ],
        );
        std::os::unix::fs::symlink(f.0.join("Documents"), root.join("shortcut")).unwrap();
        let open = HashSet::from([root.join("busy.pdf")]);
        let mut s = Session::scan(root.clone(), &open, &journal);
        let stays: HashMap<&str, Option<&str>> = s.entries.iter().map(|e| (e.name.as_str(), e.stay)).collect();
        for (name, why) in [
            ("site", "code"), ("work", "code"), ("Tool.app", "library"), ("film.mp4.part", "part"), ("film.mp4", "part"), ("x.crdownload", "part"),
            ("OneDrive", "cloud"), ("Images", "sorted"), ("2026-03 March", "sorted"), ("Music", "library"), ("plan.docx", "open"), ("busy.pdf", "open"), ("shortcut", "link"),
        ] {
            assert_eq!(stays[name], Some(why), "{name}");
        }
        assert_eq!(stays["ok.pdf"], None);
        assert!(!stays.contains_key(".hidden") && !stays.contains_key("~$plan.docx"));
        let moves: Vec<Move> = s.entries.iter().map(|e| Move { id: e.id, folder: "Documents".into(), leave: false }).collect();
        assert_eq!(apply(&mut s, &moves, &open, &journal).unwrap().moved, 1);
        assert!(root.join("Documents/ok.pdf").exists() && root.join("site/.git/x").exists() && root.join("busy.pdf").exists());
    }

    #[test]
    fn a_move_can_be_put_back_exactly() {
        let (_f, _home, root, journal) = setup("org-undo", &["Downloads/a.pdf", "Downloads/b.png", "Downloads/فاتورة.pdf", "Downloads/old/c.txt"]);
        let before = listing(&root);
        let mut s = scan(&root, &journal);
        let moves = [to(&s, "a.pdf", "Documents"), to(&s, "b.png", "Images"), to(&s, "فاتورة.pdf", "الفواتير"), to(&s, "old", "Folders")];
        let done = apply(&mut s, &moves, &HashSet::new(), &journal).unwrap();
        assert_eq!((done.moved, done.folders, done.failed.len()), (4, 4, 0));
        assert_eq!(listing(&root), ["Documents", "Documents/a.pdf", "Folders", "Folders/old", "Folders/old/c.txt", "Images", "Images/b.png", "الفواتير", "الفواتير/فاتورة.pdf"]);
        // A Finder file in a new folder does not keep it alive.
        fs::write(root.join("Images/.DS_Store"), "x").unwrap();
        assert_eq!(runs(&journal)[0].pending().len(), 4);
        let back = undo(&journal, done.time).unwrap();
        assert_eq!((back.restored, back.skipped.len()), (4, 0));
        assert_eq!(listing(&root), before);
        assert!(runs(&journal)[0].pending().is_empty());
        assert_eq!(undo(&journal, done.time).unwrap().restored, 0);
    }

    #[test]
    fn nothing_is_ever_replaced() {
        let (f, _home, root, journal) = setup("org-clash", &["Downloads/a.pdf", "Downloads/b.pdf", "Downloads/Documents/c"]);
        fs::write(root.join("Documents/a.pdf"), "older").unwrap();
        f.file("Downloads/Documents/b.pdf", 0);
        let mut s = scan(&root, &journal);
        let mut moves = vec![to(&s, "a.pdf", "Documents"), to(&s, "b.pdf", "Documents")];
        let mut found = clashes(&s, &moves);
        found.sort_by_key(|c| c.id);
        assert_eq!(found, [Clash { id: moves[0].id, same: false }, Clash { id: moves[1].id, same: true }]);
        moves[1].leave = true;
        assert_eq!(apply(&mut s, &moves, &HashSet::new(), &journal).unwrap().moved, 1);
        assert_eq!(fs::read_to_string(root.join("Documents/a.pdf")).unwrap(), "older");
        assert!(root.join("Documents/a 2.pdf").exists() && root.join("b.pdf").exists());
        assert!(rename_new(&root.join("b.pdf"), &root.join("Documents/a.pdf")).is_err());
    }

    #[test]
    fn undo_leaves_what_changed_since() {
        let (f, _home, root, journal) = setup("org-changed", &["Downloads/a.pdf", "Downloads/b.pdf", "Downloads/c.pdf"]);
        let mut s = scan(&root, &journal);
        let moves = [to(&s, "a.pdf", "Documents"), to(&s, "b.pdf", "Documents"), to(&s, "c.pdf", "Documents")];
        let done = apply(&mut s, &moves, &HashSet::new(), &journal).unwrap();
        fs::write(root.join("Documents/a.pdf"), "edited and longer than before, on purpose").unwrap();
        f.file("Downloads/b.pdf", 0);
        let back = undo(&journal, done.time).unwrap();
        assert_eq!((back.restored, back.skipped.len()), (1, 2));
        assert!(root.join("c.pdf").exists() && root.join("Documents/a.pdf").exists() && root.join("Documents/b.pdf").exists());
    }

    #[test]
    fn names_from_the_screen_cannot_leave_the_folder() {
        let (_f, home, root, journal) = setup("org-names", &["Downloads/a.pdf", "Downloads/code/package.json", "elsewhere/x"]);
        std::os::unix::fs::symlink(home.join("elsewhere"), root.join("out")).unwrap();
        for folder in ["..", "../elsewhere", "/tmp", ".hidden", "a:b", " ", "Evil.app", "out", "code"] {
            let mut s = scan(&root, &journal);
            let moves = [to(&s, "a.pdf", folder)];
            assert_eq!(apply(&mut s, &moves, &HashSet::new(), &journal).unwrap().moved, 0, "{folder}");
            assert!(root.join("a.pdf").exists(), "{folder}");
        }
    }

    #[test]
    fn nothing_moves_when_the_journal_cannot_be_written() {
        let (_f, _home, root, _) = setup("org-nojournal", &["Downloads/a.pdf"]);
        let mut s = scan(&root, Path::new("/nonexistent"));
        let moves = [to(&s, "a.pdf", "Documents")];
        assert!(apply(&mut s, &moves, &HashSet::new(), &root.join("a.pdf/journal")).is_err());
        assert!(root.join("a.pdf").exists() && !root.join("Documents").exists());
    }

    #[test]
    fn a_move_cut_short_can_still_be_undone() {
        let (_f, _home, root, journal) = setup("org-crash", &["Downloads/a.pdf", "Downloads/b.pdf"]);
        let mut s = scan(&root, &journal);
        let moves = [to(&s, "a.pdf", "Documents"), to(&s, "b.pdf", "Documents")];
        let done = apply(&mut s, &moves, &HashSet::new(), &journal).unwrap();
        // As if Nazif had stopped after the first file: no end line, the second not moved.
        let first = fs::read_to_string(&journal).unwrap().lines().next().unwrap().to_string();
        fs::write(&journal, format!("{first}\n")).unwrap();
        fs::rename(root.join("Documents/b.pdf"), root.join("b.pdf")).unwrap();
        let back = undo(&journal, done.time).unwrap();
        assert_eq!((back.restored, back.skipped.len()), (1, 0));
        assert!(root.join("a.pdf").exists() && root.join("b.pdf").exists() && !root.join("Documents").exists());
    }

    #[test]
    fn a_subfolder_can_be_sorted_from_inside() {
        let (_f, _home, root, journal) = setup("org-inside", &["Downloads/trip/a.jpg", "Downloads/trip/b.pdf"]);
        let mut s = scan(&root, &journal);
        let id = s.entries[0].id;
        let inside = s.open_folder(id, &HashSet::new(), &journal);
        assert_eq!(inside.iter().map(|e| (e.name.as_str(), e.parent.as_deref())).collect::<Vec<_>>(), [("a.jpg", Some("trip")), ("b.pdf", Some("trip"))]);
        let moves = [to(&s, "a.jpg", "Images"), to(&s, "b.pdf", "Documents")];
        let done = apply(&mut s, &moves, &HashSet::new(), &journal).unwrap();
        assert!(root.join("Images/a.jpg").exists() && root.join("trip").is_dir());
        assert_eq!(undo(&journal, done.time).unwrap().restored, 2);
        assert_eq!(listing(&root), ["trip", "trip/a.jpg", "trip/b.pdf"]);
    }

    #[test]
    fn an_open_file_is_seen_even_with_an_arabic_name() {
        let (_f, _home, root, _) = setup("org-lsof", &[]);
        let path = root.join("تقرير مفتوح.txt");
        fs::write(&path, "x").unwrap();
        let mut other = std::process::Command::new("/usr/bin/tail").arg("-f").arg(&path).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(500));
        let open = open_files(&root);
        let _ = other.kill();
        let _ = other.wait();
        assert!(open.contains(&path), "{open:?}");
    }
}

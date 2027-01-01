//! What Organize does the Windows way.

use crate::shared::organize::{has_extension, holds_project, synced, LIBRARIES};
use crate::win::disk::wide;
use crate::win::folders::{plain, real};
use crate::win::safe_delete::attributes;
use std::collections::HashSet;
use std::fs::{self, Metadata};
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_SHARING_VIOLATION, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetFileInformationByHandle, MoveFileExW, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

/// A path as the system calls take it, long ones included.
fn long(p: &Path) -> Vec<u16> {
    let text = p.to_string_lossy();
    if text.len() > 240 && text.as_bytes().get(1) == Some(&b':') { wide(format!(r"\\?\{text}")) } else { wide(p) }
}

fn open(path: &Path, access: u32, share: u32) -> Option<HANDLE> {
    let name = long(path);
    // SAFETY: the name is NUL-terminated; the handle is closed by the caller.
    let handle = unsafe { CreateFileW(name.as_ptr(), access, share, std::ptr::null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, std::ptr::null_mut()) };
    (handle != INVALID_HANDLE_VALUE).then_some(handle)
}

pub fn canonical(p: &Path) -> io::Result<PathBuf> {
    p.canonicalize().map(plain)
}

/// The drive, the file's number on it, its length and when it was last written.
pub fn stamp(path: &Path, m: &Metadata) -> Option<(u64, u64, u64, i64)> {
    // Asks about the file without reading it, so nothing is downloaded.
    let handle = open(path, 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)?;
    // SAFETY: the structure is only written into, and the handle is closed once.
    unsafe {
        let mut info: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        let ok = GetFileInformationByHandle(handle, &mut info) != 0;
        CloseHandle(handle);
        ok.then(|| (u64::from(info.dwVolumeSerialNumber), u64::from(info.nFileIndexHigh) << 32 | u64::from(info.nFileIndexLow), m.len(), m.last_write_time() as i64))
    }
}

/// Another drive shows up as a junction, which is a link and left alone already.
pub fn same_disk(a: &Metadata, _: &Metadata) -> bool {
    !a.file_type().is_symlink()
}

pub fn cloud_only(m: &Metadata) -> bool {
    crate::win::safe_delete::cloud_only(m)
}

pub fn disk_bytes(m: &Metadata) -> u64 {
    if cloud_only(m) { 0 } else { m.len() }
}

/// An online-only file, or a folder with one inside.
pub fn online_only(path: &Path, m: &Metadata) -> bool {
    cloud_only(m)
        || m.is_dir()
            && !m.file_type().is_symlink()
            && fs::read_dir(path).into_iter().flatten().flatten().any(|e| fs::symlink_metadata(e.path()).is_ok_and(|m| online_only(&e.path(), &m)))
}

pub fn is_package(_: &Path) -> bool {
    false
}

/// A folder holding a program, which its shortcuts expect to stay whole: a
/// program and its libraries side by side. Installers alone do not count.
pub fn app_folder(dir: &Path) -> bool {
    let names: Vec<String> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.iter().any(|n| has_extension(n, &["exe"])) && names.iter().any(|n| has_extension(n, &["dll"]))
}

pub fn hidden(name: &str, m: &Metadata) -> bool {
    attributes(m) & (0x2 | 0x4) != 0 || name.eq_ignore_ascii_case("desktop.ini") || name.eq_ignore_ascii_case("thumbs.db")
}

/// Names Windows will not give a folder.
pub fn valid_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit());
    !device && !name.ends_with('.') && !name.contains(['\\', '<', '>', '"', '|', '?', '*']) && !name.chars().any(char::is_control)
}

fn lower(p: &Path) -> PathBuf {
    PathBuf::from(p.to_string_lossy().to_lowercase())
}

/// Why a folder cannot be organized, as a word the screen translates.
pub fn allowed_root(home: &Path, root: &Path) -> Result<PathBuf, &'static str> {
    let home = real(home);
    let there = canonical(root).map_err(|_| "missing")?;
    if !there.is_dir() {
        return Err("missing");
    }
    // A drive letter is required: network folders cannot be undone reliably.
    if there.to_string_lossy().as_bytes().get(1) != Some(&b':') {
        return Err("system");
    }
    let (k, h) = (lower(&there), lower(&home));
    if k == h {
        return Err("home");
    }
    // A whole drive.
    if k.parent().is_none() {
        return Err("system");
    }
    let system = ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"].iter().filter_map(std::env::var_os).any(|v| k.starts_with(lower(&real(Path::new(&v)))));
    let other_user = h.parent().is_some_and(|users| users.parent().is_some() && k.starts_with(users) && !k.starts_with(&h) && !k.starts_with(users.join("public")));
    let names: Vec<String> = k.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    // The temp folder of the tests is inside AppData, so only what is under home counts.
    let app_data = k.strip_prefix(&h).is_ok_and(|rest| rest.starts_with("appdata"));
    if system || other_user || app_data || names.iter().any(|n| n.starts_with('.') || n == "$recycle.bin" || n == "system volume information") {
        return Err("system");
    }
    if there.ancestors().any(|a| has_extension(&a.file_name().unwrap_or_default().to_string_lossy(), LIBRARIES)) {
        return Err("library");
    }
    if app_folder(&there) {
        return Err("library");
    }
    if holds_project(&there) || there.ancestors().take_while(|a| lower(a) != h && a.parent().is_some()).any(|a| a.join(".git").exists()) {
        return Err("code");
    }
    Ok(there)
}

/// Whether moves in this folder are copied to the person's other devices.
pub fn syncs(root: &Path) -> bool {
    root.ancestors().any(|a| a.file_name().is_some_and(|n| synced(a, &n.to_string_lossy())))
}

/// Renames without ever replacing what is already at `to`.
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (long(from), long(to));
    // SAFETY: both are NUL-terminated. Without the replace flag an existing name makes it fail.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } != 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// Whether some program has the file open: Windows then refuses to give it to us alone.
fn in_use(path: &Path) -> bool {
    const DELETE: u32 = 0x0001_0000;
    match open(path, DELETE, 0) {
        // SAFETY: a handle just opened, closed once.
        Some(handle) => {
            unsafe { CloseHandle(handle) };
            false
        }
        None => unsafe { GetLastError() == ERROR_SHARING_VIOLATION },
    }
}

/// The files under `root` that some program has open, looking a few folders down.
/// A folder with an open file deeper than that is refused by Windows at the move.
pub fn open_files(root: &Path) -> HashSet<PathBuf> {
    fn look(dir: &Path, depth: u8, left: &mut u32, out: &mut HashSet<PathBuf>) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(m) = fs::symlink_metadata(&path) else { continue };
            if *left == 0 || m.file_type().is_symlink() || cloud_only(&m) {
                continue;
            }
            if m.is_dir() {
                if depth > 0 {
                    look(&path, depth - 1, left, out);
                }
            } else {
                *left -= 1;
                if in_use(&path) {
                    out.insert(path);
                }
            }
        }
    }
    let mut out = HashSet::new();
    look(root, 2, &mut 5000, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::organize::{apply, clashes, runs, undo, Move, Session};
    use crate::win::safe_delete::tests::Fake;
    use std::collections::HashMap;

    fn setup(name: &str, files: &[&str]) -> (Fake, PathBuf, PathBuf) {
        let f = Fake::new(name);
        for p in files {
            f.file(p);
        }
        fs::create_dir_all(f.path("Downloads")).unwrap();
        let (root, journal) = (f.path("Downloads"), f.path(r"data\organize.jsonl"));
        (f, root, journal)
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
    fn a_move_can_be_put_back_exactly() {
        let (_f, root, journal) = setup("org-undo", &[r"Downloads\a.pdf", r"Downloads\b.png", r"Downloads\فاتورة.pdf", r"Downloads\old\c.txt"]);
        let before = listing(&root);
        let mut s = Session::scan(root.clone(), &HashSet::new(), &journal);
        let moves = [to(&s, "a.pdf", "Documents"), to(&s, "b.png", "Images"), to(&s, "فاتورة.pdf", "الفواتير"), to(&s, "old", "Folders")];
        let done = apply(&mut s, &moves, &HashSet::new(), &journal).unwrap();
        assert_eq!((done.moved, done.folders, done.failed.len()), (4, 4, 0), "{:?}", done.failed);
        assert_eq!(listing(&root), [r"Documents", r"Documents\a.pdf", r"Folders", r"Folders\old", r"Folders\old\c.txt", r"Images", r"Images\b.png", r"الفواتير", r"الفواتير\فاتورة.pdf"]);
        let back = undo(&journal, done.time).unwrap();
        assert_eq!((back.restored, back.skipped.len()), (4, 0));
        assert_eq!(listing(&root), before);
        assert!(runs(&journal)[0].pending().is_empty());
    }

    #[test]
    fn nothing_is_ever_replaced() {
        let (_f, root, journal) = setup("org-clash", &[r"Downloads\a.pdf", r"Downloads\b.pdf", r"Downloads\Documents\b.pdf"]);
        fs::write(root.join(r"Documents\a.pdf"), "older").unwrap();
        let mut s = Session::scan(root.clone(), &HashSet::new(), &journal);
        let mut moves = vec![to(&s, "a.pdf", "Documents"), to(&s, "b.pdf", "Documents")];
        assert_eq!(clashes(&s, &moves).len(), 2);
        moves[1].leave = true;
        assert_eq!(apply(&mut s, &moves, &HashSet::new(), &journal).unwrap().moved, 1);
        assert_eq!(fs::read_to_string(root.join(r"Documents\a.pdf")).unwrap(), "older");
        assert!(root.join(r"Documents\a 2.pdf").exists() && root.join("b.pdf").exists());
        assert!(rename_new(&root.join("b.pdf"), &root.join(r"Documents\a.pdf")).is_err());
    }

    #[test]
    fn what_must_stay_is_marked_and_names_are_checked() {
        let (f, root, journal) = setup(
            "org-stay",
            &[r"Downloads\site\.git\x", r"Downloads\Tool\tool.exe", r"Downloads\Tool\tool.dll", r"Downloads\film.mp4.part", r"Downloads\OneDrive\a", r"Downloads\Images\a.png", r"Downloads\busy.pdf", r"Downloads\desktop.ini", r"Downloads\ok.pdf"],
        );
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(root.join("shortcut")).arg(f.path("Documents")).output().unwrap();
        assert!(made.status.success());
        let held = fs::File::open(root.join("busy.pdf")).unwrap();
        let open = open_files(&root);
        drop(held);
        let mut s = Session::scan(root.clone(), &open, &journal);
        let stays: HashMap<&str, Option<&str>> = s.entries.iter().map(|e| (e.name.as_str(), e.stay)).collect();
        for (name, why) in [("site", "code"), ("Tool", "library"), ("film.mp4.part", "part"), ("OneDrive", "cloud"), ("Images", "sorted"), ("busy.pdf", "open"), ("shortcut", "link")] {
            assert_eq!(stays.get(name), Some(&Some(why)), "{name}");
        }
        assert_eq!(stays["ok.pdf"], None);
        assert!(!stays.contains_key("desktop.ini"));
        for folder in ["..", r"..\elsewhere", "CON", "nul.txt", "a.", "a*b", "shortcut"] {
            let moves = [to(&s, "ok.pdf", folder)];
            assert_eq!(apply(&mut s, &moves, &HashSet::new(), &journal).unwrap().moved, 0, "{folder}");
            assert!(root.join("ok.pdf").exists(), "{folder}");
            s = Session::scan(root.clone(), &open, &journal);
        }
    }

    #[test]
    fn only_the_persons_own_folders_can_be_chosen() {
        let (f, root, _) = setup("org-roots", &[r"Downloads\setup.exe", r"AppData\Local\x", r"code\app\package.json", r"repo\.git\x", r"repo\sub\x", r".config\x"]);
        assert_eq!(allowed_root(&f.home, &root), Ok(root.clone()));
        for (path, why) in [("", "home"), ("AppData", "system"), (".config", "system"), (r"code\app", "code"), (r"repo\sub", "code"), ("nope", "missing")] {
            assert_eq!(allowed_root(&f.home, &f.path(path)), Err(why), "{path}");
        }
        for path in [r"C:\", r"C:\Windows", r"C:\Program Files"] {
            assert_eq!(allowed_root(&f.home, Path::new(path)), Err("system"), "{path}");
        }
    }
}

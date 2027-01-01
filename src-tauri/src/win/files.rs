//! Large and old files, and duplicates, and the walk through the person's own
//! files that they and Similar photos share. Read-only.

use crate::win::folders::{real, Folders};
use crate::win::organize_os;
use crate::win::safe_delete::{self, attributes, cloud_only, Guard, Policy};
use crate::win::scan::{name_of, synced, Scan};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const LARGE: u64 = 100_000_000;
const DUPLICATE_MIN: u64 = 1_000_000;

fn starts(path: &Path, base: &Path) -> bool {
    PathBuf::from(path.to_string_lossy().to_lowercase()).starts_with(base.to_string_lossy().to_lowercase())
}

/// Hidden from the person in Explorer: a dot name, or the hidden or system mark.
pub fn unlisted(name: &str, m: &Metadata) -> bool {
    name.starts_with('.') || attributes(m) & (0x2 | 0x4) != 0
}

/// The folders holding the person's own files: what is in the home folder apart
/// from app data and OneDrive, plus Documents, Pictures and the rest wherever
/// they really are.
pub fn roots(folders: &Folders) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(&folders.home)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = name_of(p).to_lowercase();
            let shown = fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink() && !unlisted(&n, &m));
            shown && n != "appdata" && !n.starts_with("onedrive")
        })
        .collect();
    for extra in folders.personal.iter().chain([&folders.downloads]) {
        let extra = real(extra);
        if !out.iter().any(|r| starts(&extra, r)) {
            out.retain(|r| !starts(r, &extra));
            out.push(extra);
        }
    }
    out
}

/// Every ordinary file under `dir` that is safe to suggest to the person: no
/// hidden items, code projects, links or online-only files.
pub fn personal_files(dir: &Path, each: &mut dyn FnMut(&Path, &Metadata)) {
    let Ok(here) = fs::symlink_metadata(dir) else { return };
    if !here.is_dir() || cloud_only(&here) || dir.join(".git").exists() {
        return;
    }
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Ok(m) = fs::symlink_metadata(&path) else { continue };
        if unlisted(&name, &m) || name == "node_modules" || m.file_type().is_symlink() || cloud_only(&m) {
            continue;
        }
        if m.is_dir() {
            personal_files(&path, each);
        } else if m.is_file() {
            each(&path, &m);
        }
    }
}

pub fn large(folders: &Folders) -> Scan {
    let guard = Guard::new(folders);
    let mut out = Scan::default();
    for root in roots(folders) {
        let mut paths = Vec::new();
        personal_files(&root, &mut |p, m| {
            if m.len() >= LARGE {
                paths.push(p.to_path_buf());
            }
        });
        // These are the person's own files, so nothing is ever pre-selected.
        let plan = safe_delete::preview_as(Policy::Personal, &guard, &root, &paths);
        out.add_if(&folders.home, plan, false, |_, f, _| f.rule = "large");
    }
    out.found.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    out
}

fn digest(path: &Path, limit: u64) -> io::Result<blake3::Hash> {
    let mut hasher = blake3::Hasher::new();
    let mut file = File::open(path)?.take(limit);
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(hasher.finalize());
        }
        hasher.update(&buffer[..n]);
    }
}

fn split(paths: Vec<PathBuf>, limit: u64) -> impl Iterator<Item = Vec<PathBuf>> {
    let mut by: HashMap<blake3::Hash, Vec<PathBuf>> = HashMap::new();
    for p in paths {
        if let Ok(h) = digest(&p, limit) {
            by.entry(h).or_default().push(p);
        }
    }
    by.into_values().filter(|v| v.len() > 1)
}

/// Lower is a better copy to keep.
fn keep_rank(downloads: &Path, p: &Path) -> (bool, bool, usize, PathBuf) {
    let name = p.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let looks_copied = name.ends_with(')') || name.ends_with(" copy") || name.contains("copy ") || name.contains(" - نسخة");
    (starts(p, downloads), looks_copied, p.components().count(), p.to_path_buf())
}

pub fn duplicates(folders: &Folders) -> Scan {
    let guard = Guard::new(folders);
    let mut by_size: HashMap<u64, Vec<(PathBuf, PathBuf)>> = HashMap::new();
    let mut seen = HashSet::new();
    for root in roots(folders) {
        personal_files(&root, &mut |p, m| {
            // Two names for one file are not two copies.
            if m.len() >= DUPLICATE_MIN && organize_os::stamp(p, m).is_some_and(|(disk, file, ..)| seen.insert((disk, file))) {
                by_size.entry(m.len()).or_default().push((p.to_path_buf(), root.clone()));
            }
        });
    }
    let mut root_of: HashMap<PathBuf, PathBuf> = HashMap::new();
    let mut groups: Vec<Vec<PathBuf>> = by_size
        .into_values()
        .filter(|v| v.len() > 1)
        .map(|v| {
            root_of.extend(v.iter().cloned());
            v.into_iter().map(|(p, _)| p).collect::<Vec<_>>()
        })
        .flat_map(|v| split(v, 1 << 16))
        .flat_map(|v| split(v, u64::MAX))
        .collect();
    groups.sort_by_key(|g| std::cmp::Reverse(fs::metadata(&g[0]).map_or(0, |m| m.len() * (g.len() as u64 - 1))));
    let downloads = real(&folders.downloads);
    let mut out = Scan::default();
    for (n, mut group) in groups.into_iter().enumerate() {
        group.sort_by_key(|p| keep_rank(&downloads, p));
        let mut first = true;
        // One plan a file: the copies can be in different folders.
        for path in group {
            let plan = safe_delete::preview_as(Policy::Personal, &guard, &root_of[&path], std::slice::from_ref(&path));
            out.add_if(&folders.home, plan, false, |_, f, _| {
                f.rule = "dupes";
                f.group = n as u32;
                // A synced copy would leave the other devices too, so it is not ticked.
                f.selected = !first && !synced(&path);
                if first {
                    f.note = "kept";
                }
                first = false;
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::safe_delete::tests::Fake;

    #[test]
    fn duplicates_match_by_content_and_keep_the_original() {
        let f = Fake::new("dupes");
        let write = |p: &str, byte: u8| {
            let p = f.path(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, vec![byte; 1_100_000]).unwrap();
        };
        write(r"Documents\guide.pdf", 1);
        write(r"Downloads\guide.pdf", 1);
        write(r"Desktop\guide (1).pdf", 1);
        write(r"Desktop\other.pdf", 2);
        write(r"code\.git\x", 1);
        write(r"code\guide.pdf", 1);
        write(r"AppData\Local\guide.pdf", 1);
        let got: Vec<_> = duplicates(&f.folders()).found.into_iter().map(|x| (x.path, x.selected)).collect();
        assert_eq!(got.len(), 3, "{got:?}");
        assert!(got.contains(&(r"~\Documents\guide.pdf".into(), false)));
        assert_eq!(got.iter().filter(|(_, s)| *s).count(), 2);
    }
}

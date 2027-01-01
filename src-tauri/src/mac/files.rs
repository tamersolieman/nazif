//! Large and old files, and duplicates. Read-only.

use crate::mac::safe_delete::{self, Guard, Policy};
use crate::mac::scan::{days_old, name_of, Scan};
use crate::mac::walk::{disk_bytes, personal_files};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

const LARGE: u64 = 100_000_000;
const DUPLICATE_MIN: u64 = 1_000_000;

/// Home folders that hold the person's own files.
pub fn roots(home: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(home)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = name_of(p);
            !n.starts_with('.') && n != "Library" && n != "Applications"
        })
        .collect()
}

pub fn large(home: &Path) -> Scan {
    let guard = Guard::new(home);
    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    let mut paths = Vec::new();
    for root in roots(&home) {
        personal_files(&root, &mut |p, m| {
            if disk_bytes(m) >= LARGE {
                paths.push(p.to_path_buf());
            }
        });
    }
    let mut out = Scan::default();
    let plan = safe_delete::preview_as(Policy::Personal, &guard, &home, &paths);
    // These are the person's own files, so nothing is ever pre-selected.
    out.add(&home, plan, |_, f| {
        f.rule = "large";
        f.days = days_old(&home.join(f.path.trim_start_matches("~/")));
        true
    });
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
fn keep_rank(home: &Path, p: &Path) -> (bool, bool, usize, PathBuf) {
    let name = p.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let looks_copied = name.ends_with(')') || name.ends_with(" copy") || name.contains("copy ");
    (p.starts_with(home.join("Downloads")), looks_copied, p.components().count(), p.to_path_buf())
}

pub fn duplicates(home: &Path) -> Scan {
    let guard = Guard::new(home);
    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut seen = std::collections::HashSet::new();
    for root in roots(&home) {
        personal_files(&root, &mut |p, m| {
            // Two names for one file are not two copies.
            if m.len() >= DUPLICATE_MIN && seen.insert((m.dev(), m.ino())) {
                by_size.entry(m.len()).or_default().push(p.to_path_buf());
            }
        });
    }
    let mut groups: Vec<Vec<PathBuf>> = by_size
        .into_values()
        .filter(|v| v.len() > 1)
        .flat_map(|v| split(v, 1 << 16))
        .flat_map(|v| split(v, u64::MAX))
        .collect();
    groups.sort_by_key(|g| std::cmp::Reverse(std::fs::metadata(&g[0]).map_or(0, |m| m.len() * (g.len() as u64 - 1))));
    let mut out = Scan::default();
    for (n, mut group) in groups.into_iter().enumerate() {
        group.sort_by_key(|p| keep_rank(&home, p));
        let plan = safe_delete::preview_as(Policy::Personal, &guard, &home, &group);
        let mut first = true;
        out.add(&home, plan, |_, f| {
            f.rule = "dupes";
            f.group = n as u32;
            f.selected = !first;
            if first {
                f.note = "kept";
            }
            first = false;
            true
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mac::scan::tests::Fake;

    #[test]
    fn duplicates_match_by_content_and_keep_the_original() {
        let f = Fake::new("dupes");
        let write = |p: &str, byte: u8| {
            let p = f.0.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, vec![byte; 1_100_000]).unwrap();
        };
        write("Documents/guide.pdf", 1);
        write("Downloads/guide.pdf", 1);
        write("Desktop/guide (1).pdf", 1);
        write("Desktop/other.pdf", 2);
        write("code/.git/x", 1);
        write("code/guide.pdf", 1);
        let got: Vec<_> = duplicates(&f.0).found.into_iter().map(|x| (x.path, x.selected)).collect();
        assert_eq!(got.len(), 3);
        assert!(got.contains(&("~/Documents/guide.pdf".into(), false)));
        assert!(got.iter().filter(|(_, s)| *s).count() == 2);
    }
}

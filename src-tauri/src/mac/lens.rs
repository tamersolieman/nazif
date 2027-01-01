//! Space Lens: how big each folder in the home folder is. Read-only.

use crate::mac::safe_delete::{self, Guard, Policy};
use crate::mac::scan::{name_of, Scan};
use crate::mac::walk::{cloud_only, disk_bytes};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Default)]
pub struct Map {
    pub home: PathBuf,
    sizes: HashMap<PathBuf, u64>,
}

/// Folders are measured side by side; a home folder has millions of files.
fn measure(dir: &Path, device: u64, seen: &Mutex<HashSet<u64>>, sizes: &Mutex<HashMap<PathBuf, u64>>) -> u64 {
    let entries: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().collect();
    let total = entries
        .par_iter()
        .map(|entry| {
            let path = entry.path();
            let Ok(m) = fs::symlink_metadata(&path) else { return 0 };
            if m.dev() != device || cloud_only(&m) {
                0
            } else if m.is_dir() {
                measure(&path, device, seen, sizes)
            } else if m.nlink() == 1 || seen.lock().is_ok_and(|mut s| s.insert(m.ino())) {
                disk_bytes(&m)
            } else {
                0
            }
        })
        .sum();
    if let Ok(mut sizes) = sizes.lock() {
        sizes.insert(dir.to_path_buf(), total);
    }
    total
}

impl Map {
    pub fn new(home: &Path) -> Self {
        let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
        let sizes = Mutex::new(HashMap::new());
        if let Ok(m) = fs::metadata(&home) {
            measure(&home, m.dev(), &Mutex::default(), &sizes);
        }
        Self { home, sizes: sizes.into_inner().unwrap_or_default() }
    }

    /// Takes something that was just removed out of the totals.
    pub fn forget(&mut self, path: &Path, bytes: u64) {
        self.sizes.retain(|p, _| !p.starts_with(path));
        for parent in path.ancestors().skip(1) {
            if let Some(size) = self.sizes.get_mut(parent) {
                *size = size.saturating_sub(bytes);
            }
        }
    }

    pub fn size(&self, dir: &Path) -> u64 {
        self.sizes.get(dir).copied().unwrap_or(0)
    }

    pub fn contains(&self, dir: &Path) -> bool {
        self.sizes.contains_key(dir)
    }

    /// The biggest things directly inside `dir`. Those that may not be removed are marked.
    pub fn list(&self, dir: &Path) -> Scan {
        let mut all: Vec<(u64, PathBuf, bool)> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let m = fs::symlink_metadata(&p).ok()?;
                let bytes = if m.is_dir() { self.size(&p) } else { disk_bytes(&m) };
                (bytes > 0).then_some((bytes, p, m.is_dir()))
            })
            .collect();
        all.sort_by(|a, b| b.0.cmp(&a.0));
        all.truncate(60);
        let paths: Vec<PathBuf> = all.iter().map(|a| a.1.clone()).collect();
        let guard = Guard::new(&self.home);
        let plan = safe_delete::preview_unmeasured(Policy::Personal, &guard, &self.home, &paths);
        let mut out = Scan::default();
        out.add_all(&self.home, plan, |i, f| {
            f.rule = if all[i].2 { "folder" } else { "file" };
            f.name = name_of(&all[i].1);
            f.bytes = all[i].0;
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mac::scan::tests::Fake;

    #[test]
    fn folder_sizes_add_up_and_protected_folders_are_marked() {
        let f = Fake::new("lens");
        f.file("Documents/a", 0);
        f.file("Projects/deep/b", 0);
        let map = Map::new(&f.0);
        assert!(map.size(&map.home) >= 8192);
        let got: HashMap<_, _> = map.list(&map.home).found.into_iter().map(|x| (x.name, x.note)).collect();
        assert_eq!((got["Documents"], got["Projects"]), ("protected", ""));
        let mut map = map;
        let (all, projects) = (map.size(&map.home), map.size(&map.home.join("Projects")));
        map.forget(&map.home.join("Projects"), projects);
        assert_eq!(map.size(&map.home), all - projects);
        assert!(!map.contains(&map.home.join("Projects")));
    }
}

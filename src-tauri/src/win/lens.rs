//! Space: how big each folder in the home folder is. Read-only.

use crate::win::folders::{real, Folders};
use crate::win::safe_delete::{self, cloud_only, Guard, Policy};
use crate::win::scan::{name_of, Scan};
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Default)]
pub struct Map {
    pub home: PathBuf,
    sizes: HashMap<PathBuf, u64>,
}

/// Links, junctions and online-only files take no space here.
fn own_bytes(m: &Metadata) -> u64 {
    if m.file_type().is_symlink() || cloud_only(m) { 0 } else { m.len() }
}

/// Folders are measured side by side; a home folder has hundreds of thousands of files.
fn measure(dir: &Path, sizes: &Mutex<HashMap<PathBuf, u64>>) -> u64 {
    let entries: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().collect();
    let total = entries
        .par_iter()
        .map(|entry| {
            let path = entry.path();
            let Ok(m) = fs::symlink_metadata(&path) else { return 0 };
            if m.is_dir() && !m.file_type().is_symlink() && !cloud_only(&m) {
                measure(&path, sizes)
            } else {
                own_bytes(&m)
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
        let home = real(home);
        let sizes = Mutex::new(HashMap::new());
        measure(&home, &sizes);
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
    pub fn list(&self, folders: &Folders, dir: &Path) -> Scan {
        let mut all: Vec<(u64, PathBuf, bool)> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let m = fs::symlink_metadata(&p).ok()?;
                let folder = m.is_dir() && !m.file_type().is_symlink();
                let bytes = if folder { self.size(&p) } else { own_bytes(&m) };
                (bytes > 0).then_some((bytes, p, folder))
            })
            .collect();
        all.sort_by(|a, b| b.0.cmp(&a.0));
        all.truncate(60);
        let paths: Vec<PathBuf> = all.iter().map(|a| a.1.clone()).collect();
        let guard = Guard::new(folders);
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
    use crate::win::safe_delete::tests::Fake;

    #[test]
    fn folder_sizes_add_up_and_protected_folders_are_marked() {
        let f = Fake::new("lens");
        f.file(r"Projects\deep\b");
        f.file("NTUSER.DAT");
        f.file("marked.bin");
        assert!(std::process::Command::new("attrib").args(["+s", "+h"]).arg(f.path("marked.bin")).status().unwrap().success());
        let mut map = Map::new(&f.home);
        assert!(map.size(&map.home) >= 24576);
        let got: HashMap<_, _> = map.list(&f.folders(), &map.home).found.into_iter().map(|x| (x.name, x.note)).collect();
        for (name, note) in [("Documents", "protected"), ("AppData", "protected"), ("NTUSER.DAT", "protected"), ("marked.bin", "protected"), ("Projects", "")] {
            assert_eq!(got[name], note, "{name}");
        }
        let (all, projects) = (map.size(&map.home), map.size(&map.home.join("Projects")));
        map.forget(&map.home.join("Projects"), projects);
        assert_eq!(map.size(&map.home), all - projects);
        assert!(!map.contains(&map.home.join("Projects")));
    }
}

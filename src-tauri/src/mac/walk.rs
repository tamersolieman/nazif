//! Read-only helpers for looking through the home folder.

use crate::mac::safe_delete::is_package;
use std::fs::{self, Metadata};
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// A file kept in iCloud only. Reading it would download it.
pub fn cloud_only(m: &Metadata) -> bool {
    const SF_DATALESS: u32 = 0x4000_0000;
    m.st_flags() & SF_DATALESS != 0
}

pub fn disk_bytes(m: &Metadata) -> u64 {
    m.blocks() * 512
}

/// Every ordinary file under `dir` that is safe to suggest to the person: no
/// hidden items, packages, code projects, links, cloud-only files or other disks.
pub fn personal_files(dir: &Path, each: &mut dyn FnMut(&Path, &Metadata)) {
    let Ok(here) = fs::symlink_metadata(dir) else { return };
    if !here.is_dir() || cloud_only(&here) || is_package(dir) || dir.join(".git").exists() {
        return;
    }
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name == "node_modules" {
            continue;
        }
        let Ok(m) = fs::symlink_metadata(&path) else { continue };
        if m.dev() != here.dev() || cloud_only(&m) {
            continue;
        }
        if m.is_dir() {
            personal_files(&path, each);
        } else if m.is_file() {
            each(&path, &m);
        }
    }
}

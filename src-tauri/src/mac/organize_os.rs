//! What Organize does the Mac's way.

use crate::mac::walk::{cloud_only as dataless, disk_bytes as blocks};
use crate::shared::organize::{has_extension, holds_project, LIBRARIES};
use std::collections::HashSet;
use std::fs::Metadata;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub fn canonical(p: &Path) -> io::Result<PathBuf> {
    p.canonicalize()
}

pub fn stamp(_: &Path, m: &Metadata) -> Option<(u64, u64, u64, i64)> {
    Some((m.dev(), m.ino(), m.len(), m.mtime()))
}

pub fn same_disk(a: &Metadata, b: &Metadata) -> bool {
    a.dev() == b.dev()
}

pub fn cloud_only(m: &Metadata) -> bool {
    dataless(m)
}

pub fn disk_bytes(m: &Metadata) -> u64 {
    blocks(m)
}

/// iCloud files move without being downloaded, so none has to stay for that.
pub fn online_only(_: &Path, _: &Metadata) -> bool {
    false
}

pub fn is_package(p: &Path) -> bool {
    crate::mac::safe_delete::is_package(p)
}

/// Mac apps are packages, which are libraries already.
pub fn app_folder(_: &Path) -> bool {
    false
}

pub fn hidden(name: &str, _: &Metadata) -> bool {
    name == "Icon\r"
}

pub fn valid_name(_: &str) -> bool {
    true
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

/// Renames without ever replacing what is already at `to`.
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(io::Error::other);
    let (from, to) = (c(from)?, c(to)?);
    // SAFETY: both are valid NUL-terminated strings that outlive the call.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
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

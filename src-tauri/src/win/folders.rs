//! Where this person's and Windows' own folders are. Tests make up a set.

use crate::win::{bin, disk};
use std::path::{Path, PathBuf};
use windows_sys::core::{GUID, PWSTR};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos, SHGetKnownFolderPath};

#[derive(Clone)]
pub struct Folders {
    pub home: PathBuf,
    pub temp: PathBuf,
    pub downloads: PathBuf,
    /// Documents, Desktop, Pictures, Videos and Music, wherever they really are.
    pub personal: Vec<PathBuf>,
    /// Windows, Program Files, ProgramData and OneDrive.
    pub system: Vec<PathBuf>,
    /// This person's Recycle Bin on each built-in drive.
    pub bins: Vec<PathBuf>,
}

fn known(id: &GUID) -> Option<PathBuf> {
    let mut text: PWSTR = std::ptr::null_mut();
    // SAFETY: on success `text` is a NUL-terminated string that we free afterwards.
    unsafe {
        let ok = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut text) >= 0;
        let path = (ok && !text.is_null()).then(|| {
            let len = (0..).take_while(|&i| *text.add(i) != 0).count();
            PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(text, len)))
        });
        CoTaskMemFree(text as _);
        path
    }
}

pub fn documents() -> Option<PathBuf> {
    known(&FOLDERID_Documents)
}

pub fn desktop() -> Option<PathBuf> {
    known(&FOLDERID_Desktop)
}

/// `canonicalize` answers with a "\\?\C:\…" form that the shell does not take.
pub fn plain(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path,
    }
}

/// The real spelling of a folder, short names and links resolved.
pub fn real(path: &Path) -> PathBuf {
    path.canonicalize().map(plain).unwrap_or_else(|_| path.to_path_buf())
}

impl Folders {
    pub fn this_pc() -> Result<Self, String> {
        let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let home = real(&var("USERPROFILE").ok_or("USERPROFILE is not set")?);
        let downloads = known(&FOLDERID_Downloads).unwrap_or_else(|| home.join("Downloads"));
        let personal = [&FOLDERID_Documents, &FOLDERID_Desktop, &FOLDERID_Pictures, &FOLDERID_Videos, &FOLDERID_Music].iter().filter_map(|id| known(id)).collect();
        let system = ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData", "OneDrive", "OneDriveConsumer", "OneDriveCommercial"].iter().filter_map(|n| var(n)).collect();
        let bins = bin::folders(&disk::fixed_drives());
        Ok(Self { temp: real(&std::env::temp_dir()), downloads: real(&downloads), personal, system, bins, home })
    }

    /// A made-up PC inside `home`.
    #[cfg(test)]
    pub fn fake(home: &Path) -> Self {
        Self {
            temp: home.join(r"AppData\Local\Temp"),
            downloads: home.join("Downloads"),
            personal: Vec::new(),
            system: Vec::new(),
            bins: vec![home.join(r"$Recycle.Bin\S-1-test")],
            home: home.to_path_buf(),
        }
    }
}

//! Drives: their size, their kind and the folder each keeps its Recycle Bin in.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeNameForVolumeMountPointW};

pub fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

/// Total and used bytes, or zeros if it cannot be read.
pub fn disk(folder: &Path) -> (u64, u64) {
    let path = wide(folder);
    let (mut available, mut total) = (0u64, 0u64);
    // SAFETY: the path is NUL-terminated and both numbers outlive the call.
    if unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut available, &mut total, std::ptr::null_mut()) } == 0 {
        return (0, 0);
    }
    (total, total.saturating_sub(available))
}

/// Drives built into the PC, as "C:\". Only these are sure to have a Recycle Bin.
pub fn fixed_drives() -> Vec<PathBuf> {
    // SAFETY: takes nothing and returns one bit per drive letter.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| format!("{}:\\", (b'A' + i) as char))
        // 3 is DRIVE_FIXED.
        .filter(|root| unsafe { GetDriveTypeW(wide(root).as_ptr()) } == 3)
        .map(PathBuf::from)
        .collect()
}

/// The "{…}" name Windows gives a drive, used in the Recycle Bin's settings.
pub fn volume_id(root: &Path) -> Option<String> {
    let mut name = [0u16; 64];
    // SAFETY: the buffer's length is passed with it.
    if unsafe { GetVolumeNameForVolumeMountPointW(wide(root).as_ptr(), name.as_mut_ptr(), name.len() as u32) } == 0 {
        return None;
    }
    let text = String::from_utf16_lossy(&name);
    Some(text[text.find('{')?..=text.find('}')?].to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_disk_is_measured() {
        let (total, used) = super::disk(&std::env::temp_dir());
        assert!(used > 0 && used <= total && total > 1 << 30);
    }

    #[test]
    fn the_system_drive_is_fixed_and_named() {
        let root = super::fixed_drives().into_iter().find(|d| d.starts_with("C:\\")).expect("C: is a fixed drive");
        assert!(super::volume_id(&root).is_some_and(|id| id.starts_with('{')));
    }
}

//! Size of the disk a folder is on.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

/// Total and used bytes, or zeros if it cannot be read. Home's storage tile uses
/// it from the next phase.
#[cfg_attr(not(test), allow(dead_code))]
pub fn disk(folder: &Path) -> (u64, u64) {
    let path: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let (mut available, mut total) = (0u64, 0u64);
    // SAFETY: the path is NUL-terminated and both numbers outlive the call.
    if unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut available, &mut total, std::ptr::null_mut()) } == 0 {
        return (0, 0);
    }
    (total, total.saturating_sub(available))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_disk_is_measured() {
        let (total, used) = super::disk(&std::env::temp_dir());
        assert!(used > 0 && used <= total && total > 1 << 30);
    }
}

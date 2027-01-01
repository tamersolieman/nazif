//! The Recycle Bin on disk. Each item is a pair: `$R…` holds it, `$I…` says what
//! it was called and where it came from.

use crate::win::disk::{self, wide};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// The account's security number, which names its folder in each Recycle Bin.
fn sid() -> Option<String> {
    // SAFETY: the token is closed and the text freed; the buffer is sized by the first call.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut size = 0;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut size);
        // u64s, so the structure inside is aligned.
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let ok = GetTokenInformation(token, TokenUser, buffer.as_mut_ptr().cast(), size, &mut size);
        CloseHandle(token);
        if ok == 0 {
            return None;
        }
        let user = &*(buffer.as_ptr() as *const TOKEN_USER);
        let mut text: *mut u16 = std::ptr::null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
            return None;
        }
        let len = (0..).take_while(|&i| *text.add(i) != 0).count();
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        LocalFree(text.cast());
        Some(sid)
    }
}

pub fn folders(drives: &[PathBuf]) -> Vec<PathBuf> {
    let Some(sid) = sid() else { return Vec::new() };
    drives.iter().map(|d| d.join("$Recycle.Bin").join(&sid)).collect()
}

/// Where the item came from, as its `$I` file records it.
pub fn original(info: &[u8]) -> Option<PathBuf> {
    let version = u64::from_le_bytes(info.get(..8)?.try_into().ok()?);
    let text = match version {
        // Windows 10 and later: the length, then the path.
        2 => {
            let len = u32::from_le_bytes(info.get(24..28)?.try_into().ok()?) as usize;
            info.get(28..28usize.checked_add(len.checked_mul(2)?)?)?
        }
        // Earlier: a fixed space for the path.
        1 => info.get(24..544)?,
        _ => return None,
    };
    let units: Vec<u16> = text.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
    (!units.is_empty()).then(|| PathBuf::from(String::from_utf16_lossy(&units)))
}

/// The `$I` file that goes with a `$R` item.
pub fn info_of(held: &Path) -> Option<PathBuf> {
    let name = held.file_name()?.to_str()?.strip_prefix("$R")?;
    Some(held.with_file_name(format!("$I{name}")))
}

/// Everything in one bin folder: where it is held and what it was.
pub fn items(folder: &Path) -> Vec<(PathBuf, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    entries
        .flatten()
        .map(|e| e.path())
        .filter_map(|held| {
            let from = original(&std::fs::read(info_of(&held)?).ok()?)?;
            Some((held, from))
        })
        .collect()
}

fn setting(volume: &str, name: &str) -> Option<u32> {
    let key = wide(format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{volume}"));
    let (mut value, mut size) = (0u32, 4u32);
    // SAFETY: a DWORD is asked for and its size given.
    let status = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), wide(name).as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut value as *mut u32).cast(), &mut size) };
    (status == 0).then_some(value)
}

/// Whether the bin would keep an item this big. Windows deletes for good what
/// does not fit. With no setting stored, allows a cautious twentieth of the drive.
fn fits(bytes: u64, off: Option<u32>, limit_mb: Option<u32>, total: u64) -> bool {
    let limit = limit_mb.map_or(total / 20, |mb| u64::from(mb) << 20);
    off.unwrap_or(0) == 0 && bytes <= limit
}

/// Checked before anything is handed to the shell.
pub fn accepts(path: &Path, bytes: u64) -> bool {
    let Some(root) = disk::fixed_drives().into_iter().find(|d| path.to_string_lossy().to_lowercase().starts_with(&d.to_string_lossy().to_lowercase())) else { return false };
    let volume = disk::volume_id(&root);
    let read = |name| volume.as_deref().and_then(|v| setting(v, name));
    fits(bytes, read("NukeOnDelete"), read("MaxCapacity"), disk::disk(&root).0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(version: u64, path: &str) -> Vec<u8> {
        let units: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut out = [version.to_le_bytes(), 5u64.to_le_bytes(), 0u64.to_le_bytes()].concat();
        if version == 2 {
            out.extend((units.len() as u32).to_le_bytes());
        }
        out.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        if version == 1 {
            out.resize(544, 0);
        }
        out
    }

    #[test]
    fn reads_where_an_item_came_from() {
        let path = r"C:\Users\x\Downloads\ملف.zip";
        for version in [1, 2] {
            assert_eq!(original(&record(version, path)), Some(PathBuf::from(path)), "{version}");
        }
        assert_eq!(original(&record(3, path)), None);
        assert_eq!(original(&record(2, path)[..30]), None);
        assert_eq!(info_of(Path::new(r"C:\$Recycle.Bin\S\$RAB12.zip")), Some(PathBuf::from(r"C:\$Recycle.Bin\S\$IAB12.zip")));
        assert_eq!(info_of(Path::new(r"C:\$Recycle.Bin\S\$IAB12.zip")), None);
    }

    #[test]
    fn what_does_not_fit_is_not_taken() {
        assert!(fits(5 << 20, None, Some(10), 0));
        assert!(!fits(11 << 20, None, Some(10), u64::MAX));
        assert!(!fits(1, Some(1), Some(10), 0));
        assert!(fits(5, None, None, 100) && !fits(6, None, None, 100));
    }

    #[test]
    fn this_account_has_a_bin() {
        assert!(sid().is_some_and(|s| s.starts_with("S-1-")));
    }
}

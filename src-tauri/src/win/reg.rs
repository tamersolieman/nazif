//! The little of the registry Nazif needs: listing, reading, and writing one value.

use std::ptr::null_mut;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::*;

pub type Root = HKEY;
pub use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER as USER, HKEY_LOCAL_MACHINE as MACHINE};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn text(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
}

/// Which view of the registry: 32-bit programs on 64-bit Windows have their own.
#[derive(Clone, Copy)]
pub enum View {
    Native,
    Old,
}

pub struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: opened by us and closed once.
        unsafe { RegCloseKey(self.0) };
    }
}

pub struct Value {
    pub kind: u32,
    pub bytes: Vec<u8>,
}

impl Value {
    pub fn string(&self) -> Option<String> {
        matches!(self.kind, REG_SZ | REG_EXPAND_SZ).then(|| text(&self.bytes))
    }
    pub fn number(&self) -> Option<u64> {
        match self.kind {
            REG_DWORD => Some(u32::from_le_bytes(self.bytes.get(..4)?.try_into().ok()?) as u64),
            REG_QWORD => Some(u64::from_le_bytes(self.bytes.get(..8)?.try_into().ok()?)),
            _ => None,
        }
    }
}

impl Key {
    pub fn open(root: HKEY, path: &str, view: View) -> Option<Key> {
        let view = match view {
            View::Native => KEY_WOW64_64KEY,
            View::Old => KEY_WOW64_32KEY,
        };
        let mut key: HKEY = null_mut();
        // SAFETY: the path is NUL-terminated and `key` receives the handle.
        let done = unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_READ | view, &mut key) };
        (done == ERROR_SUCCESS).then_some(Key(key))
    }

    /// Opens a key for writing, making it if it is not there.
    pub fn create(root: HKEY, path: &str) -> Option<Key> {
        let mut key: HKEY = null_mut();
        // SAFETY: as above; the optional parameters are null.
        let done = unsafe { RegCreateKeyExW(root, wide(path).as_ptr(), 0, null_mut(), 0, KEY_READ | KEY_SET_VALUE | KEY_WOW64_64KEY, null_mut(), &mut key, null_mut()) };
        (done == ERROR_SUCCESS).then_some(Key(key))
    }

    pub fn subkeys(&self) -> Vec<String> {
        let mut out = Vec::new();
        for index in 0.. {
            let mut name = [0u16; 512];
            let mut len = name.len() as u32;
            // SAFETY: `len` is the room in `name`, and receives its length.
            let done = unsafe { RegEnumKeyExW(self.0, index, name.as_mut_ptr(), &mut len, null_mut(), null_mut(), null_mut(), null_mut()) };
            if done != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        out
    }

    pub fn child(&self, name: &str) -> Option<Key> {
        let mut key: HKEY = null_mut();
        // SAFETY: the name is NUL-terminated and `key` receives the handle.
        let done = unsafe { RegOpenKeyExW(self.0, wide(name).as_ptr(), 0, KEY_READ, &mut key) };
        (done == ERROR_SUCCESS).then_some(Key(key))
    }

    /// The names of the values held here.
    pub fn names(&self) -> Vec<String> {
        let mut out = Vec::new();
        for index in 0.. {
            let mut name = vec![0u16; 16384];
            let mut len = name.len() as u32;
            // SAFETY: only the name is asked for; `len` is the room in it.
            let done = unsafe { RegEnumValueW(self.0, index, name.as_mut_ptr(), &mut len, null_mut(), null_mut(), null_mut(), null_mut()) };
            if done != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        out
    }

    pub fn value(&self, name: &str) -> Option<Value> {
        let name = wide(name);
        let (mut kind, mut len) = (0u32, 0u32);
        // SAFETY: first call asks for the size only.
        let done = unsafe { RegQueryValueExW(self.0, name.as_ptr(), null_mut(), &mut kind, null_mut(), &mut len) };
        if done != ERROR_SUCCESS || len > 1 << 20 {
            return None;
        }
        let mut bytes = vec![0u8; len as usize];
        // SAFETY: `bytes` has room for `len` bytes.
        let done = unsafe { RegQueryValueExW(self.0, name.as_ptr(), null_mut(), &mut kind, bytes.as_mut_ptr(), &mut len) };
        bytes.truncate(len as usize);
        (done == ERROR_SUCCESS).then_some(Value { kind, bytes })
    }

    pub fn string(&self, name: &str) -> Option<String> {
        self.value(name)?.string().filter(|s| !s.is_empty())
    }

    pub fn number(&self, name: &str) -> Option<u64> {
        self.value(name)?.number()
    }

    pub fn set_binary(&self, name: &str, bytes: &[u8]) -> bool {
        // SAFETY: the data pointer and length describe `bytes`.
        unsafe { RegSetValueExW(self.0, wide(name).as_ptr(), 0, REG_BINARY, bytes.as_ptr(), bytes.len() as u32) == ERROR_SUCCESS }
    }
}

//! Running Windows' own programs and another program's uninstaller.

use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};

/// No console window flashes up.
const NO_WINDOW: u32 = 0x0800_0000;

pub fn system32(program: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32").join(program)
}

pub fn quiet(program: &Path, args: &[&str]) -> std::io::Result<Output> {
    Command::new(program).args(args).creation_flags(NO_WINDOW).stdin(std::process::Stdio::null()).output()
}

/// The output of a program that ran and succeeded.
pub fn text(program: &Path, args: &[&str]) -> Option<String> {
    let out = quiet(program, args).ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[derive(Debug, PartialEq)]
pub enum Ended {
    With(u32),
    /// The person said no to Windows' permission question.
    Cancelled,
    Failed,
}

/// Starts a program as a double click would, so Windows can ask for permission,
/// and waits for it to end.
pub fn launch(program: &Path, args: &str, as_admin: bool) -> Ended {
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let file = wide(program.as_os_str());
    let args = wide(std::ffi::OsStr::new(args));
    let verb = wide(std::ffi::OsStr::new(if as_admin { "runas" } else { "open" }));
    // SAFETY: the struct is zeroed, then given NUL-terminated strings that outlive the call.
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = args.as_ptr();
        info.nShow = 1;
        if ShellExecuteExW(&mut info) == 0 {
            return if GetLastError() == ERROR_CANCELLED { Ended::Cancelled } else { Ended::Failed };
        }
        if info.hProcess.is_null() {
            return Ended::Failed;
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        Ended::With(code)
    }
}

/// The programs running now, by file name in lower case, with the memory each holds.
pub fn processes() -> Option<Vec<(String, u64)>> {
    Some(parse_tasks(&text(&system32("tasklist.exe"), &["/fo", "csv", "/nh"])?))
}

/// `"name.exe","123","Console","1","12,345 K"`
fn parse_tasks(csv: &str) -> Vec<(String, u64)> {
    csv.lines()
        .filter_map(|l| {
            let cells: Vec<&str> = l.trim().strip_prefix('"')?.strip_suffix('"')?.split("\",\"").collect();
            // The thousands mark depends on the language, so only digits are read.
            let kb: u64 = cells.get(4)?.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok()?;
            Some((cells.first()?.to_lowercase(), kb * 1024))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_task_list_is_read() {
        let got = parse_tasks("\"Chrome.exe\",\"12\",\"Console\",\"1\",\"1.234 K\"\r\nnoise\r\n");
        assert_eq!(got, [("chrome.exe".to_string(), 1234 * 1024)]);
        assert!(processes().unwrap().iter().any(|(n, _)| n.ends_with(".exe")));
    }
}

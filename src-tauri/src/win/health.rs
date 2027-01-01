//! Home's health view on Windows. Anything that cannot be read stays unknown.

use crate::shared::health::{cleared, record, Backup, Battery, Health, Memory, Storage};
use crate::shared::log::read_log;
use crate::win::reg::{self, Key, View};
use crate::win::{disk, run};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};

const DAY: u64 = 86_400;

pub fn check(home: &Path, store: &Path, log: &Path) -> Health {
    let today = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) / DAY;
    let (total, used) = disk::disk(home);
    let storage = (total > 0).then(|| {
        let name = home.to_string_lossy().chars().take(2).collect();
        let free = total - used;
        Storage { name, free, total, purgeable: false, trend: record(store, today, free) }
    });
    let rows = read_log(log, usize::MAX).unwrap_or_default();
    let missing = |p: &Path| std::fs::symlink_metadata(p).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    let (model, chip) = machine();
    Health {
        model,
        chip,
        storage,
        battery: battery(),
        memory: memory(),
        backup: backup(today),
        disk: disk_healthy(),
        // SAFETY: takes nothing and returns milliseconds since Windows started.
        uptime_days: Some(unsafe { GetTickCount64() } / 1000 / DAY),
        cleared: cleared(&rows, missing),
        ..Default::default()
    }
}

fn machine() -> (Option<String>, Option<String>) {
    let read = |path: &str, name: &str| Key::open(reg::MACHINE, path, View::Native).and_then(|k| k.string(name)).map(|s| s.trim().to_string());
    (read(r"HARDWARE\DESCRIPTION\System\BIOS", "SystemProductName"), read(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString"))
}

/// `None` on a computer without a battery.
fn battery() -> Option<Battery> {
    // SAFETY: the struct is filled by the call.
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // Flag 128 is "no system battery".
    if unsafe { GetSystemPowerStatus(&mut status) } != 0 && status.BatteryFlag & 128 != 0 && status.BatteryFlag != 255 {
        return None;
    }
    let report = std::env::temp_dir().join(format!("nazif-battery-{}.xml", std::process::id()));
    let made = run::quiet(&run::system32("powercfg.exe"), &["/batteryreport", "/xml", "/output", &report.to_string_lossy()]);
    let text = made.ok().and_then(|_| std::fs::read_to_string(&report).ok()).unwrap_or_default();
    let _ = std::fs::remove_file(&report);
    Some(read_battery(&text))
}

fn read_battery(xml: &str) -> Battery {
    let number = |tag: &str| -> Option<u64> { xml.split_once(&format!("<{tag}>"))?.1.split_once('<')?.0.trim().parse().ok() };
    let capacity = match (number("FullChargeCapacity"), number("DesignCapacity")) {
        (Some(full), Some(design)) if design > 0 => Some((full * 100 / design).min(100) as u8),
        _ => None,
    };
    // Many makers report no count, as zero.
    Battery { capacity, cycles: number("CycleCount").filter(|&n| n > 0).map(|n| n as u32) }
}

/// The share in use as Windows reports it, then bytes used and installed.
pub(crate) fn memory_in_use() -> Option<(u32, u64, u64)> {
    // SAFETY: `dwLength` is set, as the call requires; it fills the rest.
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return None;
    }
    Some((status.dwMemoryLoad, status.ullTotalPhys - status.ullAvailPhys, status.ullTotalPhys))
}

fn memory() -> Option<Memory> {
    let (load, used, total) = memory_in_use()?;
    let pressure = match load {
        0..80 => "good",
        80..90 => "look",
        _ => "act",
    };
    let mut held: std::collections::HashMap<String, u64> = Default::default();
    for (name, bytes) in run::processes().unwrap_or_default() {
        *held.entry(name.trim_end_matches(".exe").to_string()).or_default() += bytes;
    }
    let mut heaviest: Vec<_> = held.into_iter().filter(|(n, _)| n != "memory compression").collect();
    heaviest.sort_by(|a, b| b.1.cmp(&a.1));
    heaviest.truncate(3);
    Some(Memory { pressure, used, total, heaviest })
}

/// What the drives report about themselves.
fn disk_healthy() -> Option<bool> {
    let shell = run::system32(r"WindowsPowerShell\v1.0\powershell.exe");
    let text = run::text(&shell, &["-NoProfile", "-NonInteractive", "-Command", "(Get-PhysicalDisk).HealthStatus"])?;
    read_disks(&text)
}

fn read_disks(text: &str) -> Option<bool> {
    let states: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if states.iter().any(|s| matches!(*s, "Warning" | "Unhealthy")) {
        Some(false)
    } else {
        (!states.is_empty() && states.iter().all(|s| *s == "Healthy")).then_some(true)
    }
}

/// File History only. A time that makes no sense is left unread.
fn backup(today: u64) -> Backup {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return Backup::Unknown };
    let set_up = std::path::Path::new(&local).join(r"Microsoft\Windows\FileHistory\Configuration").exists();
    if !set_up {
        return Backup::None;
    }
    let time = Key::open(reg::USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\FileHistory", View::Native).and_then(|k| k.number("ProtectedUpToTime"));
    // Windows counts in 100-nanosecond steps from 1601.
    let day = time.and_then(|t| t.checked_sub(116_444_736_000_000_000)).map(|t| t / 10_000_000 / DAY);
    match day {
        Some(day) if day > 14_000 && day <= today + 1 => Backup::Done(today.saturating_sub(day)),
        _ => Backup::Unknown,
    }
}

#[tauri::command]
pub fn open_privacy_pane(pane: String) -> Result<(), String> {
    let url = crate::win::system::page(&pane).ok_or("unknown pane")?;
    std::process::Command::new("explorer.exe").arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_and_disks_are_read() {
        let xml = "<Battery><DesignCapacity>50000</DesignCapacity><FullChargeCapacity>40000</FullChargeCapacity><CycleCount>0</CycleCount></Battery>";
        assert_eq!(read_battery(xml), Battery { capacity: Some(80), cycles: None });
        assert_eq!(read_battery(""), Battery::default());
        assert_eq!((read_disks("Healthy\r\nHealthy\r\n"), read_disks("Healthy\nWarning"), read_disks("")), (Some(true), Some(false), None));
    }

    #[test]
    fn storage_and_uptime_are_read() {
        let dir = std::env::temp_dir().join(format!("nazif-health-{}", std::process::id()));
        let health = check(&std::env::temp_dir(), &dir.join("trend.json"), &dir.join("none.jsonl"));
        let storage = health.storage.unwrap();
        assert!(storage.free < storage.total && storage.trend.len() == 1 && health.uptime_days.is_some() && health.memory.is_some());
        let _ = std::fs::remove_dir_all(dir);
    }
}

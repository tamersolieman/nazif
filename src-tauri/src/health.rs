//! What Home shows about the Mac. Reads only; anything that cannot be read is
//! left as `None`, never guessed.

use crate::safe_delete::{LogEntry, Mode};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const DAY: u64 = 86_400;

#[derive(Serialize, Default)]
pub struct Health {
    model: Option<String>,
    chip: Option<String>,
    macos: Option<String>,
    storage: Option<Storage>,
    /// `None` on a Mac without a battery.
    battery: Option<Battery>,
    memory: Option<Memory>,
    backup: Backup,
    /// `Some(true)` when the drive reports itself healthy.
    disk: Option<bool>,
    uptime_days: Option<u64>,
    cleared: Cleared,
}

#[derive(Serialize)]
struct Storage {
    name: String,
    free: u64,
    total: u64,
    /// Free space counts what macOS can purge, as Finder does.
    purgeable: bool,
    /// (day since 1970, free bytes), one reading a day, oldest first.
    trend: Vec<(u64, u64)>,
}

#[derive(Serialize, Debug, PartialEq, Default)]
struct Battery {
    capacity: Option<u8>,
    cycles: Option<u32>,
}

#[derive(Serialize)]
struct Memory {
    /// "good", "look" or "act"
    pressure: &'static str,
    used: u64,
    total: u64,
    heaviest: Vec<(String, u64)>,
}

#[derive(Serialize, Default, Debug, PartialEq)]
#[serde(tag = "state", content = "days", rename_all = "lowercase")]
enum Backup {
    Done(u64),
    None,
    #[default]
    Unknown,
}

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Cleared {
    /// When the oldest entry of the history was made.
    since: Option<u64>,
    cleanup: u64,
    apps: u64,
    files: u64,
    trash: u64,
}

fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn sysctl(name: &str) -> Option<String> {
    run("/usr/sbin/sysctl", &["-n", name]).map(|s| s.trim().to_string())
}

/// `None` when the Mac has no battery; empty fields when it could not be read.
fn battery(json: Option<&str>) -> Option<Battery> {
    let Some(value) = json.and_then(|j| serde_json::from_str::<serde_json::Value>(j).ok()) else { return Some(Battery::default()) };
    let all = value["SPPowerDataType"].as_array()?;
    let health = &all.iter().find(|x| x["_name"] == "spbattery_information")?["sppower_battery_health_info"];
    Some(Battery {
        capacity: health["sppower_battery_health_maximum_capacity"].as_str().and_then(|s| s.trim_end_matches('%').parse().ok()),
        cycles: health["sppower_battery_cycle_count"].as_u64().map(|n| n as u32),
    })
}

fn smart(diskutil: &str) -> Option<bool> {
    let status = diskutil.lines().find_map(|l| l.trim().strip_prefix("SMART Status:"))?.trim();
    match status {
        "Verified" => Some(true),
        "Failing" => Some(false),
        _ => None,
    }
}

/// Memory per app from `ps -axo rss=,comm=`, its helpers counted with it.
fn heaviest(ps: &str) -> Vec<(String, u64)> {
    let mut apps: HashMap<&str, u64> = HashMap::new();
    for line in ps.lines() {
        let Some((rss, path)) = line.trim().split_once(' ') else { continue };
        let Some(end) = path.find(".app/") else { continue };
        let name = path[..end].rsplit('/').next().unwrap_or_default();
        *apps.entry(name).or_default() += rss.parse::<u64>().unwrap_or(0) * 1024;
    }
    let mut all: Vec<(String, u64)> = apps.into_iter().map(|(n, b)| (n.to_string(), b)).collect();
    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    all.truncate(2);
    all
}

fn memory() -> Option<Memory> {
    let pressure = match sysctl("kern.memorystatus_vm_pressure_level")?.as_str() {
        "1" => "good",
        "2" => "look",
        "4" => "act",
        _ => return None,
    };
    let (used, total) = crate::tray::memory();
    let heaviest = run("/bin/ps", &["-axo", "rss=,comm="]).map(|s| heaviest(&s)).unwrap_or_default();
    Some(Memory { pressure, used, total, heaviest })
}

/// The newest backup Time Machine's own settings file records.
fn newest_backup(settings: &plist::Value) -> Option<SystemTime> {
    settings.as_dictionary()?.get("Destinations")?.as_array()?.iter()
        .filter_map(|d| d.as_dictionary()?.get("SnapshotDates")?.as_array())
        .flatten()
        .filter_map(|v| v.as_date().map(SystemTime::from))
        .max()
}

fn backup() -> Backup {
    let Ok(destinations) = Command::new("/usr/bin/tmutil").arg("destinationinfo").output() else { return Backup::Unknown };
    let text = [destinations.stdout, destinations.stderr].concat();
    if String::from_utf8_lossy(&text).contains("No destinations configured") {
        return Backup::None;
    }
    // Needs Full Disk Access. The settings file answers even when the backup disk is away.
    let Ok(settings) = plist::Value::from_file("/Library/Preferences/com.apple.TimeMachine.plist") else { return Backup::Unknown };
    match newest_backup(&settings) {
        Some(t) => Backup::Done(SystemTime::now().duration_since(t).map_or(0, |d| d.as_secs() / DAY)),
        None => Backup::Unknown,
    }
}

/// Total and free bytes of the startup disk, as Finder counts them when it can.
fn volume(home: &Path) -> Option<(String, u64, u64, bool)> {
    use objc2_foundation::{NSArray, NSNumber, NSString, NSURL, NSURLVolumeAvailableCapacityForImportantUsageKey as FREE, NSURLVolumeNameKey as NAME, NSURLVolumeTotalCapacityKey as TOTAL};
    let url = NSURL::fileURLWithPath(&NSString::from_str(home.to_str()?));
    // SAFETY: these are constants Foundation defines for the life of the program.
    let (free_key, name_key, total_key) = unsafe { (FREE, NAME, TOTAL) };
    let values = url.resourceValuesForKeys_error(&NSArray::from_slice(&[free_key, name_key, total_key])).ok()?;
    let number = |key| values.objectForKey(key).and_then(|v| v.downcast::<NSNumber>().ok()).map(|n| n.unsignedLongLongValue());
    let name = values.objectForKey(name_key).and_then(|v| v.downcast::<NSString>().ok()).map(|s| s.to_string()).unwrap_or_default();
    let total = number(total_key)?;
    match number(free_key).filter(|&f| f > 0) {
        Some(free) => Some((name, free, total, true)),
        None => {
            let (total, used) = crate::disk(home);
            (total > 0).then(|| (name, total - used, total, false))
        }
    }
}

/// Keeps one reading a day for the last 30 days and returns them.
fn record(store: &Path, day: u64, free: u64) -> Vec<(u64, u64)> {
    let mut all: Vec<(u64, u64)> = std::fs::read(store).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    all.retain(|&(d, _)| d != day && d + 30 >= day && d < day);
    all.push((day, free));
    all.sort_unstable();
    if let Some(dir) = store.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(store, serde_json::to_vec(&all).unwrap_or_default());
    all
}

/// What has really left the disk: deleted for good, or trashed and since gone
/// from the Trash. Each thing counts once.
pub fn cleared(rows: &[LogEntry], gone: impl Fn(&Path) -> bool) -> Cleared {
    let mut c = Cleared { since: rows.iter().map(|r| r.time).min(), ..Default::default() };
    for r in rows {
        let left = match r.mode {
            Mode::Permanent => r.outcome == "removed" && !r.repeat,
            Mode::Trash => r.outcome == "emptied" || (r.outcome == "removed" && r.trashed.as_deref().is_some_and(&gone)),
        };
        if !left {
            continue;
        }
        let path = r.path.to_string_lossy();
        let has = |parts: &[&str]| parts.iter().any(|p| path.contains(p));
        let part = if path.ends_with(".app") || has(&["/Application Support/", "/Containers/"]) {
            &mut c.apps
        } else if has(&["/.Trash/"]) {
            &mut c.trash
        } else if has(&["/Caches", "/Logs", "/Developer/", "/Safari", "/Cookies", "/Chrome"]) {
            &mut c.cleanup
        } else {
            &mut c.files
        };
        *part += r.bytes;
    }
    c
}

#[derive(Deserialize, Default)]
struct Hardware {
    machine_name: Option<String>,
    chip_type: Option<String>,
    cpu_type: Option<String>,
}

fn hardware() -> Hardware {
    run("/usr/sbin/system_profiler", &["SPHardwareDataType", "-json"])
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| serde_json::from_value(v["SPHardwareDataType"][0].clone()).ok())
        .unwrap_or_default()
}

/// Runs the checks side by side, so the slowest one sets the wait.
pub fn check(home: &Path, store: &Path, log: &Path) -> Health {
    std::thread::scope(|s| {
        let hardware = s.spawn(hardware);
        let power = s.spawn(|| battery(run("/usr/sbin/system_profiler", &["SPPowerDataType", "-json"]).as_deref()));
        let memory = s.spawn(memory);
        let backup = s.spawn(backup);
        let disk = s.spawn(|| run("/usr/sbin/diskutil", &["info", "/"]).and_then(|t| smart(&t)));
        let cleared = s.spawn(|| {
            let rows = crate::safe_delete::read_log(log, usize::MAX).unwrap_or_default();
            let missing = |p: &Path| std::fs::symlink_metadata(p).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
            cleared(&rows, missing)
        });
        let storage = volume(home).map(|(name, free, total, purgeable)| Storage { name, free, total, purgeable, trend: record(store, now() / DAY, free) });
        // "{ sec = 1798488436, usec = 766998 } ..."
        let booted = sysctl("kern.boottime").and_then(|t| t.split("sec = ").nth(1)?.split(',').next()?.parse::<u64>().ok());
        let hardware = hardware.join().unwrap_or_default();
        Health {
            model: hardware.machine_name,
            chip: hardware.chip_type.or(hardware.cpu_type),
            macos: run("/usr/bin/sw_vers", &["-productVersion"]).map(|v| v.trim().to_string()),
            storage,
            battery: power.join().unwrap_or_default(),
            memory: memory.join().unwrap_or_default(),
            backup: backup.join().unwrap_or_default(),
            disk: disk.join().unwrap_or_default(),
            uptime_days: booted.map(|b| now().saturating_sub(b) / DAY),
            cleared: cleared.join().unwrap_or_default(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_battery_disk_and_apps() {
        let json = r#"{"SPPowerDataType":[{"_name":"spbattery_information","sppower_battery_health_info":{"sppower_battery_cycle_count":585,"sppower_battery_health_maximum_capacity":"82%"}}]}"#;
        assert_eq!(battery(Some(json)), Some(Battery { capacity: Some(82), cycles: Some(585) }));
        assert_eq!(battery(Some(r#"{"SPPowerDataType":[{"_name":"sppower_information"}]}"#)), None);
        assert_eq!(battery(None), Some(Battery::default()));
        assert_eq!(smart("   SMART Status:              Verified\n"), Some(true));
        assert_eq!(smart("   SMART Status:  Failing\n"), Some(false));
        assert_eq!(smart("   SMART Status:  Not Supported\n"), None);
        let ps = "  10 /Applications/A.app/Contents/MacOS/A\n 30 /Applications/A.app/Contents/Frameworks/Helper.app/Contents/MacOS/Helper\n 20 /Applications/B C.app/Contents/MacOS/B\n 99 /usr/sbin/thing\n";
        assert_eq!(heaviest(ps), [("A".to_string(), 40 * 1024), ("B C".to_string(), 20 * 1024)]);
    }

    #[test]
    fn newest_backup_of_any_destination() {
        let at = |s: u64| plist::Value::Date((UNIX_EPOCH + std::time::Duration::from_secs(s)).into());
        let disk = |dates| plist::Value::Dictionary([("SnapshotDates".to_string(), plist::Value::Array(dates))].into_iter().collect());
        let settings = plist::Value::Dictionary([("Destinations".to_string(), plist::Value::Array(vec![disk(vec![at(5), at(9)]), disk(vec![at(7)])]))].into_iter().collect());
        assert_eq!(newest_backup(&settings), Some(UNIX_EPOCH + std::time::Duration::from_secs(9)));
    }

    #[test]
    fn cleared_counts_only_what_left_the_disk_once() {
        let row = |time, path: &str, mode, outcome: &str, repeat, bytes| LogEntry { time, path: path.into(), bytes, mode, outcome: outcome.into(), files: Vec::new(), count: 0, repeat, trashed: Some(format!("/t{path}").into()) };
        let rows = [
            row(9, "/u/Library/Caches/a", Mode::Trash, "emptied", false, 1),
            row(8, "/u/.Trash/a", Mode::Permanent, "removed", true, 1),
            row(7, "/Applications/X.app", Mode::Trash, "removed", false, 2), // gone from the Trash
            row(6, "/u/Downloads/kept", Mode::Trash, "removed", false, 4),   // still there
            row(5, "/u/Downloads/back", Mode::Trash, "restored", false, 8),
            row(4, "/u/.Trash/own", Mode::Permanent, "removed", false, 16),
            row(3, "/u/Downloads/no", Mode::Permanent, "failed", false, 32),
        ];
        let c = cleared(&rows, |p| p.ends_with("X.app"));
        assert_eq!(c, Cleared { since: Some(3), cleanup: 1, apps: 2, files: 0, trash: 16 });
    }

    #[test]
    fn one_reading_a_day_for_thirty_days() {
        let store = std::env::temp_dir().join(format!("nazif-trend-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&store);
        record(&store, 100, 1);
        record(&store, 100, 2);
        assert_eq!(record(&store, 101, 3), [(100, 2), (101, 3)]);
        assert_eq!(record(&store, 131, 4), [(101, 3), (131, 4)]);
        std::fs::remove_file(&store).unwrap();
    }
}

#[cfg(test)]
mod real {
    /// Reads this Mac and prints what Home would show. The day's reading goes to a temporary file.
    #[test]
    #[ignore = "reads the real Mac"]
    fn this_mac() {
        let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
        let store = std::env::temp_dir().join("nazif-real-trend.json");
        let log = home.join("Library/Application Support/app.nazif.mac/removed.jsonl");
        let started = std::time::Instant::now();
        let health = super::check(&home, &store, &log);
        println!("{}\n{:?}", serde_json::to_string_pretty(&health).unwrap(), started.elapsed());
        let _ = std::fs::remove_file(store);
    }
}

//! Startup items, what apps were allowed to use, and maintenance tasks.
//! Every command here is a fixed program with fixed arguments.

use crate::win::folders::Folders;
use crate::win::reg::{self, Key, View};
use crate::win::run::{self, Ended};
use crate::win::scan::name_of;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

// ---------- Startup items ----------

const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager keeps what it switched off. The entry itself stays.
const APPROVED: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

/// An item of this person's own, which Nazif may switch.
#[derive(Clone)]
pub struct Agent {
    /// "Run" or "StartupFolder"
    list: &'static str,
    name: String,
}

#[derive(Default)]
pub struct Listed(pub Mutex<Vec<Agent>>);

#[derive(Serialize)]
pub struct Background {
    id: Option<usize>,
    label: String,
    folder: String,
    on: bool,
    /// The program it starts is no longer there.
    leftover: bool,
}

#[derive(Serialize)]
pub struct Startup {
    /// Windows has one list, so this is always empty.
    login: Option<Vec<()>>,
    background: Vec<Background>,
}

/// An even first byte means on. Nothing written means it was never switched off.
fn is_on(root: reg::Root, list: &str, name: &str) -> bool {
    Key::open(root, &format!(r"{APPROVED}\{list}"), View::Native).and_then(|k| k.value(name)).is_none_or(|v| v.bytes.first().is_none_or(|b| b % 2 == 0))
}

fn gone(line: &str) -> bool {
    crate::win::apps::command(line).is_some_and(|(program, _)| matches!(program.try_exists(), Ok(false)))
}

pub fn startup() -> (Startup, Vec<Agent>) {
    let mut agents = Vec::new();
    let mut background = Vec::new();
    let mut add = |label: String, folder: &str, on: bool, leftover: bool, agent: Option<Agent>| {
        let id = agent.map(|a| {
            agents.push(a);
            agents.len() - 1
        });
        background.push(Background { id, label, folder: folder.into(), on, leftover });
    };
    for (root, view, list, shown, mine) in [
        (reg::USER, View::Native, "Run", r"HKCU\…\Run", true),
        // These run for every person and need an administrator: shown, not switched.
        (reg::MACHINE, View::Native, "Run", r"HKLM\…\Run", false),
        (reg::MACHINE, View::Old, "Run32", r"HKLM\…\Run (32-bit)", false),
    ] {
        let Some(key) = Key::open(root, RUN, view) else { continue };
        for name in key.names().into_iter().filter(|n| !n.is_empty()) {
            let Some(line) = key.string(&name) else { continue };
            let agent = (mine && !name.to_lowercase().starts_with("nazif")).then(|| Agent { list: "Run", name: name.clone() });
            add(name.clone(), shown, is_on(root, list, &name), gone(&line), agent);
        }
    }
    let folder = |variable: &str| std::env::var_os(variable).map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Start Menu\Programs\Startup"));
    for (dir, root, shown, mine) in [(folder("APPDATA"), reg::USER, "Startup folder", true), (folder("ProgramData"), reg::MACHINE, "Startup folder (all users)", false)] {
        for entry in dir.and_then(|d| fs::read_dir(d).ok()).into_iter().flatten().flatten() {
            let name = name_of(&entry.path());
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let label = Path::new(&name).file_stem().map_or_else(|| name.clone(), |s| s.to_string_lossy().into_owned());
            let agent = mine.then(|| Agent { list: "StartupFolder", name: name.clone() });
            add(label, shown, is_on(root, "StartupFolder", &name), false, agent);
        }
    }
    background.sort_by_key(|b| b.label.to_lowercase());
    (Startup { login: Some(Vec::new()), background }, agents)
}

/// Writes what Task Manager writes: 02 for on, 03 and the time for off.
pub fn set_agent(agent: &Agent, on: bool) -> Result<(), String> {
    let key = Key::create(reg::USER, &format!(r"{APPROVED}\{}", agent.list)).ok_or("cannot open the startup list")?;
    let mut data = [0u8; 12];
    data[0] = if on { 2 } else { 3 };
    if !on {
        // Windows counts in 100-nanosecond steps from 1601.
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() / 100) as u64;
        data[4..].copy_from_slice(&(since + 116_444_736_000_000_000).to_le_bytes());
    }
    key.set_binary(&agent.name, &data).then_some(()).ok_or_else(|| "Windows did not accept the change".into())
}

// ---------- What apps may use ----------

#[derive(Serialize)]
pub struct Permission {
    name: String,
    services: Vec<&'static str>,
    /// "", "missing" or "unused"
    review: &'static str,
}

const CONSENT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
const CAPABILITIES: &[(&str, &str)] = &[("webcam", "camera"), ("microphone", "microphone"), ("location", "location"), ("broadFileSystemAccess", "files")];

/// Days since a Windows time.
fn days_since(filetime: u64) -> Option<u64> {
    let then = filetime.checked_sub(116_444_736_000_000_000)? / 10_000_000;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(now.saturating_sub(then) / 86_400)
}

/// `C:#Program Files#Foo#foo.exe` is how a program's path is written as a key name.
fn program_path(key: &str) -> PathBuf {
    PathBuf::from(key.replace('#', "\\"))
}

/// A Store app is named `Publisher.AppName_code`.
fn package_name(key: &str) -> String {
    let name = key.split('_').next().unwrap_or(key);
    name.rsplit('.').next().unwrap_or(name).to_string()
}

pub fn permissions() -> Vec<Permission> {
    // name -> (services, missing, latest use in days)
    let mut apps: std::collections::BTreeMap<String, (Vec<&'static str>, bool, Option<u64>)> = Default::default();
    let mut add = |name: String, service: &'static str, missing: bool, used: Option<u64>| {
        let entry = apps.entry(name).or_insert((Vec::new(), false, None));
        if !entry.0.contains(&service) {
            entry.0.push(service);
        }
        entry.1 |= missing;
        entry.2 = [entry.2, used].into_iter().flatten().min();
    };
    let used = |k: &Key| k.number("LastUsedTimeStop").or_else(|| k.number("LastUsedTimeStart")).and_then(days_since);
    for &(capability, service) in CAPABILITIES {
        let Some(all) = Key::open(reg::USER, &format!(r"{CONSENT}\{capability}"), View::Native) else { continue };
        for name in all.subkeys() {
            let Some(key) = all.child(&name) else { continue };
            if name == "NonPackaged" {
                // Desktop programs are listed once they have used it.
                for program in key.subkeys() {
                    let Some(one) = key.child(&program) else { continue };
                    let path = program_path(&program);
                    let shown = path.file_stem().map_or_else(|| program.clone(), |s| s.to_string_lossy().into_owned());
                    if !shown.to_lowercase().starts_with("nazif") {
                        add(shown, service, matches!(path.try_exists(), Ok(false)), used(&one));
                    }
                }
            } else if key.string("Value").is_some_and(|v| v == "Allow") {
                add(package_name(&name), service, false, used(&key));
            }
        }
    }
    let mut list: Vec<Permission> = apps
        .into_iter()
        .map(|(name, (services, missing, used))| {
            let review = if missing { "missing" } else if used.is_some_and(|d| d >= 182) { "unused" } else { "" };
            Permission { name, services, review }
        })
        .collect();
    list.sort_by_key(|p| (p.review.is_empty(), p.name.to_lowercase()));
    list
}

/// The Windows Settings pages Nazif links to.
pub fn page(id: &str) -> Option<&'static str> {
    Some(match id {
        "camera" => "ms-settings:privacy-webcam",
        "microphone" => "ms-settings:privacy-microphone",
        "location" => "ms-settings:privacy-location",
        "files" => "ms-settings:privacy-broadfilesystemaccess",
        "wifi" => "ms-settings:network-wifi",
        "login" => "ms-settings:startupapps",
        "timemachine" => "ms-settings:backup",
        "battery" => "ms-settings:batterysaver",
        _ => return None,
    })
}

// ---------- Maintenance ----------

/// The program, what it is told, and whether it needs an administrator.
fn task(id: &str, drive: &str) -> Option<(&'static str, String, bool)> {
    Some(match id {
        "dns" => ("ipconfig.exe", "/flushdns".into(), false),
        "disk" => ("chkdsk.exe", format!("{drive} /scan"), true),
        "files" => ("sfc.exe", "/scannow".into(), true),
        "optimize" => ("defrag.exe", format!("{drive} /O"), true),
        _ => return None,
    })
}

/// Windows asks for the administrator itself, so Nazif never sees a password.
pub fn maintain(id: &str) -> Result<&'static str, String> {
    let home = Folders::this_pc()?.home;
    let drive: String = home.to_string_lossy().chars().take(2).collect();
    let (program, args, admin) = task(id, &drive).ok_or("unknown task")?;
    let program = run::system32(program);
    let ended = if admin {
        run::launch(&program, &args, true)
    } else {
        match run::quiet(&program, &args.split(' ').collect::<Vec<_>>()) {
            Ok(out) => Ended::With(out.status.code().unwrap_or(1) as u32),
            Err(_) => Ended::Failed,
        }
    };
    Ok(match ended {
        Ended::With(0) => "done",
        Ended::Cancelled => "cancelled",
        _ => "failed",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_tasks_and_pages() {
        assert!(task("dns", "C:").is_some() && task("format", "C:").is_none());
        assert!(page("login").is_some() && page("x").is_none());
        assert_eq!(program_path("C:#A#b.exe"), PathBuf::from(r"C:\A\b.exe"));
        assert_eq!(package_name("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "WindowsCamera");
        assert_eq!(days_since(0), None);
    }

    #[test]
    fn startup_lists_answer() {
        let (startup, agents) = startup();
        assert!(agents.len() <= startup.background.len());
        permissions();
    }
}

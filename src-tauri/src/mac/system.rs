//! Startup items, app permissions, Time Machine snapshots and maintenance tasks.
//! Every command here is a fixed program with fixed or re-checked arguments.

use crate::mac::{apps, safe_delete, scan};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

fn output(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program).args(args).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn user_id(home: &Path) -> u32 {
    fs::metadata(home).map_or(501, |m| m.uid())
}

// ---------- Startup items ----------

#[derive(Clone)]
pub struct Agent {
    label: String,
    plist: PathBuf,
}

/// The agents of the last list, so the interface can name one by number.
#[derive(Default)]
pub struct Listed(pub Mutex<Vec<Agent>>);

#[derive(Serialize)]
pub struct Background {
    /// Present only for items Nazif can switch.
    id: Option<usize>,
    label: String,
    folder: String,
    on: bool,
    /// The program it starts is no longer there.
    leftover: bool,
}

#[derive(Serialize)]
pub struct Login {
    name: String,
}

#[derive(Serialize)]
pub struct Startup {
    /// None when the list could not be read.
    login: Option<Vec<Login>>,
    background: Vec<Background>,
}

/// A string in the archive, followed through its reference.
fn text<'a>(objects: &'a [plist::Value], value: Option<&'a plist::Value>) -> Option<&'a str> {
    match value? {
        plist::Value::Uid(u) => objects.get(u.get() as usize)?.as_string(),
        other => other.as_string(),
    }
}

/// Apps that open at login, from macOS's background items database.
fn login_items(database: &Path) -> Option<Vec<Login>> {
    let root = plist::Value::from_file(database).ok()?;
    let objects = root.as_dictionary()?.get("$objects")?.as_array()?;
    let mut found = std::collections::BTreeSet::new();
    for item in objects.iter().filter_map(|o| o.as_dictionary()) {
        const APP: u64 = 0x2;
        const ENABLED: u64 = 0x1;
        let number = |k: &str| item.get(k).and_then(|v| v.as_unsigned_integer());
        // Entries that are not switched on are apps macOS merely knows about.
        if number("type") != Some(APP) || number("disposition").is_none_or(|d| d & ENABLED == 0) {
            continue;
        }
        if let Some(name) = text(objects, item.get("name")).filter(|n| !n.is_empty() && *n != "$null") {
            found.insert(name.to_string());
        }
    }
    Some(found.into_iter().map(|name| Login { name }).collect())
}

fn btm_database() -> Option<PathBuf> {
    let user = std::env::var("USER").ok()?;
    let id = output("/usr/bin/dscl", &[".", "-read", &format!("/Users/{user}"), "GeneratedUID"]).ok()?;
    let id = id.split_whitespace().nth(1)?;
    let dir = Path::new("/private/var/db/com.apple.backgroundtaskmanagement");
    scan::children(dir, |n, _| n.starts_with("BackgroundItems-v") && n.ends_with(&format!("-{id}.btm"))).into_iter().max()
}

/// Labels that launchd has been told about, with whether each is off.
fn overrides(domain: &str) -> HashMap<String, bool> {
    parse_overrides(&output("/bin/launchctl", &["print-disabled", domain]).unwrap_or_default())
}

fn parse_overrides(text: &str) -> HashMap<String, bool> {
    text.lines()
        .filter_map(|l| {
            let (label, state) = l.trim().split_once(" => ")?;
            Some((label.trim_matches('"').to_string(), matches!(state.trim(), "disabled" | "true")))
        })
        .collect()
}

/// A label goes into a launchctl argument, so only plain names are switched.
fn sound_label(label: &str) -> bool {
    !label.is_empty()
        && !label.starts_with("com.apple.")
        && !label.starts_with("app.nazif.")
        && label.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

struct Job {
    label: String,
    program: Option<PathBuf>,
    disabled: bool,
    plist: PathBuf,
}

fn jobs(dir: &Path) -> Vec<Job> {
    let mut jobs: Vec<Job> = scan::children(dir, |n, _| n.ends_with(".plist"))
        .into_iter()
        .filter_map(|path| {
            let value = plist::Value::from_file(&path).ok()?;
            let d = value.as_dictionary()?;
            let program = d.get("Program").and_then(|v| v.as_string()).or_else(|| d.get("ProgramArguments")?.as_array()?.first()?.as_string());
            Some(Job {
                label: d.get("Label")?.as_string()?.to_string(),
                program: program.map(PathBuf::from),
                disabled: d.get("Disabled").and_then(|v| v.as_boolean()).unwrap_or(false),
                plist: path,
            })
        })
        .filter(|j| !j.label.starts_with("com.apple."))
        .collect();
    jobs.sort_by(|a, b| a.label.cmp(&b.label));
    jobs
}

pub fn startup(home: &Path) -> (Startup, Vec<Agent>) {
    let mut agents = Vec::new();
    let mut background = Vec::new();
    let user = overrides(&format!("gui/{}", user_id(home)));
    let system = overrides("system");
    let folders = [
        (home.join("Library/LaunchAgents"), "~/Library/LaunchAgents", &user, true),
        (PathBuf::from("/Library/LaunchAgents"), "/Library/LaunchAgents", &user, true),
        // Daemons run for the whole Mac and need an administrator: shown, not switched.
        (PathBuf::from("/Library/LaunchDaemons"), "/Library/LaunchDaemons", &system, false),
    ];
    for (dir, folder, state, switchable) in folders {
        for job in jobs(&dir) {
            let on = !state.get(&job.label).copied().unwrap_or(job.disabled);
            let id = (switchable && sound_label(&job.label)).then(|| {
                agents.push(Agent { label: job.label.clone(), plist: job.plist.clone() });
                agents.len() - 1
            });
            let leftover = job.program.is_some_and(|p| p.is_absolute() && matches!(p.try_exists(), Ok(false)));
            background.push(Background { id, label: job.label, folder: folder.into(), on, leftover });
        }
    }
    (Startup { login: btm_database().and_then(|d| login_items(&d)), background }, agents)
}

/// Switching off only tells launchd not to start it; the file stays.
pub fn set_agent(home: &Path, agent: &Agent, on: bool) -> Result<(), String> {
    let domain = format!("gui/{}", user_id(home));
    let service = format!("{domain}/{}", agent.label);
    let launchctl = "/bin/launchctl";
    if on {
        output(launchctl, &["enable", &service])?;
        // Fails harmlessly if it is already loaded.
        let _ = output(launchctl, &["bootstrap", &domain, &agent.plist.to_string_lossy()]);
    } else {
        output(launchctl, &["disable", &service])?;
        let _ = output(launchctl, &["bootout", &service]);
    }
    Ok(())
}

// ---------- App permissions ----------

#[derive(Serialize)]
pub struct Permission {
    name: String,
    services: Vec<&'static str>,
    /// "", "missing" or "unused"
    review: &'static str,
}

fn service(raw: &str) -> Option<&'static str> {
    Some(match raw {
        "kTCCServiceSystemPolicyAllFiles" => "files",
        "kTCCServiceScreenCapture" => "screen",
        "kTCCServiceAccessibility" => "accessibility",
        "kTCCServiceListenEvent" => "input",
        "kTCCServicePostEvent" => "control",
        _ => return None,
    })
}

/// Grants macOS keeps for the whole Mac. Reading them needs Full Disk Access.
pub fn permissions(home: &Path) -> Result<Vec<Permission>, String> {
    let rows = output(
        "/usr/bin/sqlite3",
        &["-readonly", "-separator", "\t", "/Library/Application Support/com.apple.TCC/TCC.db", "select client, client_type, service from access where auth_value = 2"],
    )?;
    let mut clients: BTreeMap<(String, bool), HashSet<&'static str>> = BTreeMap::new();
    for row in rows.lines() {
        let mut cols = row.split('\t');
        let (Some(client), Some(kind), Some(raw)) = (cols.next(), cols.next(), cols.next()) else { continue };
        if let Some(s) = service(raw) {
            clients.entry((client.to_string(), kind == "1")).or_default().insert(s);
        }
    }
    let installed: HashMap<String, PathBuf> = apps::installed_apps(home).into_iter().filter_map(|a| Some((apps::bundle_id(&a)?, a))).collect();
    let mut list: Vec<Permission> = clients
        .into_iter()
        .filter(|((client, _), _)| !client.starts_with("app.nazif."))
        .map(|((client, is_path), services)| {
            let app = if is_path { Some(PathBuf::from(&client)).filter(|p| p.exists()) } else { installed.get(&client).cloned() };
            let name = match &app {
                Some(a) => a.file_stem().map_or_else(|| client.clone(), |s| s.to_string_lossy().into_owned()),
                None => scan::name_of(Path::new(&client)),
            };
            let review = match &app {
                // Parts of macOS are not listed as apps, so their absence says nothing.
                None if client.starts_with("com.apple.") => "",
                None => "missing",
                Some(a) if apps::last_used_days(a).is_some_and(|d| d >= 182) => "unused",
                Some(_) => "",
            };
            let mut services: Vec<_> = services.into_iter().collect();
            services.sort_unstable();
            Permission { name, services, review }
        })
        .collect();
    list.sort_by_key(|p| (p.review.is_empty(), p.name.to_lowercase()));
    Ok(list)
}

/// The System Settings pages Nazif links to.
pub fn pane(id: &str) -> Option<String> {
    const PRIVACY: &[(&str, &str)] = &[
        ("files", "Privacy_AllFiles"),
        ("screen", "Privacy_ScreenCapture"),
        ("accessibility", "Privacy_Accessibility"),
        ("input", "Privacy_ListenEvent"),
        ("control", "Privacy_Accessibility"),
        ("camera", "Privacy_Camera"),
        ("microphone", "Privacy_Microphone"),
        ("location", "Privacy_LocationServices"),
        ("folders", "Privacy_FilesAndFolders"),
    ];
    if id == "wifi" {
        return Some("x-apple.systempreferences:com.apple.wifi-settings-extension".into());
    }
    if id == "timemachine" {
        return Some("x-apple.systempreferences:com.apple.Time-Machine-Settings.extension".into());
    }
    if id == "battery" {
        return Some("x-apple.systempreferences:com.apple.Battery-Settings.extension".into());
    }
    if id == "login" {
        return Some("x-apple.systempreferences:com.apple.LoginItems-Settings.extension".into());
    }
    PRIVACY.iter().find(|p| p.0 == id).map(|p| format!("x-apple.systempreferences:com.apple.preference.security?{}", p.1))
}

// ---------- Time Machine snapshots ----------

/// `com.apple.TimeMachine.2026-12-31-090000.local` becomes `2026-12-31-090000`.
fn parse_snapshots(text: &str) -> Vec<String> {
    let mut dates: Vec<String> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("com.apple.TimeMachine.")?.strip_suffix(".local"))
        .filter(|d| d.len() == 17 && d.chars().enumerate().all(|(i, c)| if matches!(i, 4 | 7 | 10) { c == '-' } else { c.is_ascii_digit() }))
        .map(String::from)
        .collect();
    dates.sort_by(|a, b| b.cmp(a));
    dates
}

pub fn snapshots() -> Result<Vec<String>, String> {
    Ok(parse_snapshots(&output("/usr/bin/tmutil", &["listlocalsnapshots", "/"])?))
}

/// Deletes only dates that are in the list right now. Returns how many went.
pub fn delete_snapshots(dates: &[String], log: &Path) -> Result<usize, String> {
    let present = snapshots()?;
    let mut removed = 0;
    for date in dates.iter().filter(|d| present.contains(d)) {
        let name = format!("Time Machine snapshot {date}");
        // No log, no removal.
        safe_delete::record(log, &name, "started").map_err(|e| e.to_string())?;
        let ok = output("/usr/bin/tmutil", &["deletelocalsnapshots", date]).is_ok();
        let _ = safe_delete::record(log, &name, if ok { "removed" } else { "failed" });
        removed += usize::from(ok);
    }
    Ok(removed)
}

// ---------- Maintenance ----------

/// The command and whether it needs an administrator.
fn task(id: &str) -> Option<(&'static str, bool)> {
    Some(match id {
        "dns" => ("/usr/bin/dscacheutil -flushcache; /usr/bin/killall -HUP mDNSResponder", true),
        "spotlight" => ("/usr/bin/mdutil -E /", true),
        "memory" => ("/usr/sbin/purge", true),
        "disk" => ("/usr/sbin/diskutil verifyVolume /", false),
        _ => return None,
    })
}

/// macOS shows its own password window, so Nazif never sees the password.
pub fn maintain(id: &str) -> Result<&'static str, String> {
    let (command, admin) = task(id).ok_or("unknown task")?;
    let out = if admin {
        let script = format!("do shell script \"{command}\" with administrator privileges");
        Command::new("/usr/bin/osascript").args(["-e", &script]).output()
    } else {
        Command::new("/bin/sh").args(["-c", command]).output()
    }
    .map_err(|e| e.to_string())?;
    Ok(if out.status.success() {
        "done"
    } else if String::from_utf8_lossy(&out.stderr).contains("-128") {
        "cancelled"
    } else {
        "failed"
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mac::scan::tests::Fake;

    #[test]
    fn only_well_formed_snapshot_names_are_read() {
        let text = "Snapshots for disk /:\ncom.apple.TimeMachine.2026-12-30-090000.local\ncom.apple.TimeMachine.2026-12-31-090000.local\ncom.apple.TimeMachine.; rm -rf ~.local\ncom.apple.os.update-ABC\n";
        assert_eq!(parse_snapshots(text), ["2026-12-31-090000", "2026-12-30-090000"]);
    }

    #[test]
    fn launchd_state_and_labels() {
        let got = parse_overrides("\tdisabled services = {\n\t\t\"com.a.off\" => disabled\n\t\t\"com.a.on\" => enabled\n\t}\n");
        assert_eq!((got.get("com.a.off"), got.get("com.a.on"), got.len()), (Some(&true), Some(&false), 2));
        assert!(sound_label("com.example.helper"));
        for bad in ["com.apple.x", "app.nazif.mac", "a b", "a/b", ""] {
            assert!(!sound_label(bad), "{bad}");
        }
    }

    #[test]
    fn jobs_are_read_from_plists() {
        let f = Fake::new("jobs");
        fs::write(f.0.join("a.plist"), r#"<plist version="1.0"><dict><key>Label</key><string>com.x.y</string><key>ProgramArguments</key><array><string>/gone/tool</string></array></dict></plist>"#).unwrap();
        let got = jobs(&f.0);
        assert_eq!((got[0].label.as_str(), got[0].program.clone()), ("com.x.y", Some(PathBuf::from("/gone/tool"))));
    }

    #[test]
    fn only_known_tasks_and_panes() {
        assert!(task("dns").is_some() && task("rm").is_none() && pane("login").is_some() && pane("x").is_none());
    }
}

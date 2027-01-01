//! Installed programs, and folders left behind by programs that are gone.
//! A program is removed only by its own uninstaller.

use crate::win::folders::Folders;
use crate::win::reg::{self, Key, View};
use crate::win::run::{self, Ended};
use crate::win::safe_delete::{self, attributes, Guard};
use crate::win::scan::{name_of, Scan};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

#[derive(Debug, Clone, Default)]
pub struct Program {
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub bytes: u64,
    pub location: String,
    /// The command its own uninstaller is started with.
    command: String,
}

#[derive(Serialize)]
pub struct Row {
    id: usize,
    name: String,
    publisher: String,
    version: String,
    bytes: u64,
}

/// The programs of the last list, so the screen can name one by number, and the
/// names of those uninstalled since Nazif opened.
#[derive(Default)]
pub struct Listed {
    pub programs: Mutex<Vec<Program>>,
    pub removed: Mutex<Vec<String>>,
}

/// What Windows' own list of programs shows: no updates, parts or hidden entries.
fn read(key: &Key) -> Option<Program> {
    let name = key.string("DisplayName")?;
    let update = key.string("ParentKeyName").is_some()
        || key.string("ReleaseType").is_some_and(|t| t.contains("Update") || t == "Hotfix");
    if update || key.number("SystemComponent") == Some(1) || name.to_lowercase().starts_with("nazif") {
        return None;
    }
    Some(Program {
        name,
        publisher: key.string("Publisher").unwrap_or_default(),
        version: key.string("DisplayVersion").unwrap_or_default(),
        bytes: key.number("EstimatedSize").unwrap_or(0) * 1024,
        location: key.string("InstallLocation").unwrap_or_default(),
        command: key.string("UninstallString")?,
    })
}

pub fn installed() -> Vec<Program> {
    let mut out: Vec<Program> = Vec::new();
    for (root, view) in [(reg::MACHINE, View::Native), (reg::MACHINE, View::Old), (reg::USER, View::Native)] {
        let Some(all) = Key::open(root, UNINSTALL, view) else { continue };
        out.extend(all.subkeys().iter().filter_map(|n| read(&all.child(n)?)));
    }
    out.sort_by_key(|p| (p.name.to_lowercase(), p.version.clone()));
    out.dedup_by(|a, b| a.name == b.name && a.version == b.version);
    out
}

pub fn rows(programs: &[Program]) -> Vec<Row> {
    programs.iter().enumerate().map(|(id, p)| Row { id, name: p.name.clone(), publisher: p.publisher.clone(), version: p.version.clone(), bytes: p.bytes }).collect()
}

fn expand(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        let Some((name, after)) = after.split_once('%') else { break };
        out.push_str(before);
        match std::env::var(name) {
            Ok(value) => out.push_str(&value),
            Err(_) => out.push_str(&format!("%{name}%")),
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Splits a command line from the registry into the program and what it is told.
pub fn command(line: &str) -> Option<(PathBuf, String)> {
    let line = expand(line.trim());
    let (program, args) = if let Some(rest) = line.strip_prefix('"') {
        let (program, args) = rest.split_once('"')?;
        (program.to_string(), args.trim().to_string())
    } else {
        // Unquoted paths may hold spaces, so the program ends at its extension.
        let lower = line.to_ascii_lowercase();
        let end = [".exe", ".bat", ".cmd"].iter().filter_map(|x| lower.match_indices(x).map(|(i, _)| i + x.len()).find(|&e| matches!(lower.as_bytes().get(e), None | Some(b' ')))).min()?;
        (line[..end].to_string(), line[end..].trim().to_string())
    };
    let bare = program.to_ascii_lowercase();
    if bare == "msiexec" || bare == "msiexec.exe" || bare.ends_with(r"\msiexec.exe") {
        // "/I" opens the installer's repair screen; "/X" is the removal.
        let args = match args.get(..2) {
            Some(flag) if args.len() > 2 && flag.eq_ignore_ascii_case("/i") => format!("/X{}", &args[2..]),
            _ => args,
        };
        return Some((run::system32("msiexec.exe"), args));
    }
    let program = PathBuf::from(program);
    // A full path only: a bare name could be found anywhere.
    program.is_absolute().then_some((program, args))
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Uninstalled {
    Gone,
    /// The uninstaller ended, or handed over to another, and the program is still listed.
    Listed,
    Cancelled,
}

/// Runs the program's own uninstaller. It cannot be undone, so the caller must
/// have the person's confirmation.
pub fn uninstall(program: &Program, log: &Path) -> Result<Uninstalled, String> {
    let (exe, args) = command(&program.command).ok_or("its uninstaller cannot be started")?;
    let name = format!("Uninstaller of {} {}", program.name, program.version);
    // No log, no removal.
    crate::shared::log::record(log, &name, "started").map_err(|e| e.to_string())?;
    let ended = run::launch(&exe, &args, false);
    let gone = !installed().iter().any(|p| p.name == program.name && p.version == program.version);
    let _ = crate::shared::log::record(log, &name, if gone { "removed" } else { "failed" });
    match ended {
        _ if gone => Ok(Uninstalled::Gone),
        Ended::Cancelled => Ok(Uninstalled::Cancelled),
        Ended::With(_) => Ok(Uninstalled::Listed),
        Ended::Failed => Err("the uninstaller did not start".into()),
    }
}

/// Letters and digits only, so "Foo Player 2" and "foo-player2" compare equal.
fn squash(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn related(folder: &str, other: &str) -> bool {
    other.len() >= 3 && (folder.contains(other) || other.contains(folder))
}

/// Folders Windows and common tools keep that belong to no listed program.
const NOT_LEFTOVERS: &[&str] = &[
    "microsoft", "windows", "packages", "temp", "programs", "nazif", "appnazifwindows", "comms", "connecteddevicesplatform",
    "crashdumps", "d3dscache", "publishers", "virtualstore", "placeholdertilelogofolder", "peerdistrepub", "history",
    "applicationdata", "temporaryinternetfiles", "onedrive", "penworkspace", "speech", "npm", "npmcache", "pip", "nuget",
    "cache", "identities", "adobe", "nvidia", "nvidiacorporation", "intel", "amd", "sunjava", "packagecache", "inetcache",
];

/// Was anything inside changed in the last `days`? Says yes when it cannot tell.
fn used_within(dir: &Path, days: u64, budget: &mut u32) -> bool {
    let recent = |t: SystemTime| SystemTime::now().duration_since(t).is_ok_and(|d| d < Duration::from_secs(days * 86_400));
    let Ok(entries) = fs::read_dir(dir) else { return true };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { return true };
        if *budget == 0 || meta.modified().is_ok_and(recent) {
            return true;
        }
        *budget -= 1;
        if meta.is_dir() && attributes(&meta) & 0x400 == 0 && used_within(&entry.path(), days, budget) {
            return true;
        }
    }
    false
}

/// Folders under AppData that no listed program answers to. Every one is a guess,
/// so nothing is ticked. `removed` are programs just uninstalled: theirs are
/// listed however fresh they are.
pub fn leftovers(folders: &Folders, installed: &[Program], removed: &[String]) -> Scan {
    let guard = Guard::new(folders);
    let mut known: Vec<String> = Vec::new();
    for p in installed {
        known.push(squash(&p.name));
        // "Foo 3.2" and "Foo Ltd" are also found by their first word.
        for words in [&p.name, &p.publisher] {
            known.extend(words.split_whitespace().next().map(squash).filter(|w| w.len() >= 4));
        }
        known.push(squash(&p.publisher));
        known.extend(Path::new(&p.location).components().filter_map(|c| c.as_os_str().to_str()).map(squash).filter(|w| w != "programfiles" && w != "programfilesx86" && w != "users" && w != "appdata" && w != "local"));
    }
    let removed: Vec<String> = removed.iter().map(|n| squash(n)).collect();
    let mut out = Scan::default();
    for base in [r"AppData\Local", r"AppData\Roaming", r"AppData\LocalLow"] {
        let root = folders.home.join(base);
        let paths: Vec<PathBuf> = fs::read_dir(&root)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let name = name_of(p);
                let key = squash(&name);
                if name.starts_with('.') || name.starts_with('{') || key.len() < 3 || NOT_LEFTOVERS.contains(&key.as_str()) {
                    return false;
                }
                if !fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && attributes(&m) & 0x400 == 0) {
                    return false;
                }
                if known.iter().any(|k| related(&key, k)) {
                    return false;
                }
                removed.iter().any(|r| related(&key, r)) || !used_within(p, 90, &mut 20_000)
            })
            .collect();
        let plan = safe_delete::preview(&guard, &root, &paths);
        out.add_if(&folders.home, plan, false, |_, f, name| {
            f.rule = "leftovers";
            f.label = name_of(name);
            f.note = "unsure";
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_split() {
        let split = |line: &str| command(line).map(|(p, a)| (p.to_string_lossy().into_owned(), a));
        assert_eq!(split(r#""C:\A B\un.exe" /x"#), Some((r"C:\A B\un.exe".into(), "/x".into())));
        assert_eq!(split(r"C:\A B\un.exe /x /y"), Some((r"C:\A B\un.exe".into(), "/x /y".into())));
        let msi = split("MsiExec.exe /I{1234}").unwrap();
        assert!(msi.0.to_lowercase().ends_with(r"system32\msiexec.exe") && msi.1 == "/X{1234}");
        // A flag that is not plain letters is passed on as it is.
        assert_eq!(split("msiexec.exe /é").unwrap().1, "/é");
        for bad in ["un.exe /x", "rundll32 thing", ""] {
            assert!(command(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_unclaimed_and_stale_folders_are_offered() {
        let f = crate::win::safe_delete::tests::Fake::new("leftovers");
        f.file(r"AppData\Local\GonePlayer\data.bin");
        f.file(r"AppData\Local\KeptEditor\data.bin");
        f.file(r"AppData\Roaming\JustRemoved\data.bin");
        f.file(r"AppData\Roaming\Microsoft\x");
        let old = SystemTime::now() - Duration::from_secs(200 * 86_400);
        for p in [r"AppData\Local\GonePlayer\data.bin", r"AppData\Local\KeptEditor\data.bin"] {
            fs::File::options().write(true).open(f.path(p)).unwrap().set_modified(old).unwrap();
        }
        let installed = [Program { name: "Kept Editor 4".into(), ..Default::default() }];
        let names = |removed: &[String]| {
            let mut got: Vec<String> = leftovers(&f.folders(), &installed, removed).found.iter().map(|x| x.name.clone()).collect();
            got.sort();
            got
        };
        assert_eq!(names(&[]), ["GonePlayer"]);
        assert_eq!(names(&["Just Removed".into()]), ["GonePlayer", "JustRemoved"]);
    }
}

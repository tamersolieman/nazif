//! Installed apps with the files that belong to them, and leftovers of removed
//! apps. Read-only. Matching is by the app's bundle identifier.

use crate::mac::safe_delete::{self, Guard, Policy};
use crate::mac::scan::{children, days_old, name_of, Scan};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn bundle_id(app: &Path) -> Option<String> {
    let value = plist::Value::from_file(app.join("Contents/Info.plist")).ok()?;
    Some(value.as_dictionary()?.get("CFBundleIdentifier")?.as_string()?.to_string())
}

fn app_folders(home: &Path) -> [PathBuf; 3] {
    ["/Applications".into(), "/Applications/Utilities".into(), home.join("Applications")]
}

fn is_app(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))
}

/// An identifier is used to build file names, so it must be a plain reverse-domain name.
fn sound_id(id: &str) -> bool {
    id.split('.').count() >= 2 && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) && !id.starts_with('.')
}

/// Places that hold one app's own files, with how each entry is named there.
const PLACES: &[(&str, &str, &str)] = &[
    ("support", "Application Support", ""),
    ("caches", "Caches", ""),
    ("containers", "Containers", ""),
    ("preferences", "Preferences", ".plist"),
    ("logs", "Logs", ""),
    ("state", "Saved Application State", ".savedState"),
    ("web", "HTTPStorages", ""),
    ("web", "WebKit", ""),
    ("agents", "LaunchAgents", ".plist"),
    ("scripts", "Application Scripts", ""),
];

pub fn apps(home: &Path) -> Scan {
    let guard = Guard::new(home);
    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    let lib = home.join("Library");
    let mut list: Vec<(PathBuf, String)> = app_folders(&home)
        .iter()
        .flat_map(|d| children(d, |_, p| is_app(p) && !p.is_symlink()))
        .filter_map(|p| bundle_id(&p).map(|id| (p, id)))
        // macOS's own apps and Nazif itself are never offered.
        .filter(|(_, id)| sound_id(id) && !id.starts_with("com.apple.") && !id.starts_with("app.nazif."))
        .collect();
    list.sort_by_key(|(p, _)| name_of(p).to_lowercase());
    let mut out = Scan::default();
    for (group, (app, id)) in list.iter().enumerate() {
        let name = app.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        // Two copies of one app share their files, so those stay with neither.
        let shared = list.iter().filter(|(_, other)| other == id).count() > 1;
        let mut wanted: Vec<(&'static str, PathBuf, bool)> = vec![("app", app.clone(), false)];
        if !shared {
            for (kind, dir, suffix) in PLACES {
                wanted.push((kind, lib.join(dir).join(format!("{id}{suffix}")), false));
            }
            // A folder named after the app is only a likely match, so it starts unticked.
            for (kind, dir) in [("support", "Application Support"), ("caches", "Caches"), ("logs", "Logs")] {
                wanted.push((kind, lib.join(dir).join(&name), true));
            }
        }
        let paths: Vec<PathBuf> = wanted.iter().map(|w| w.1.clone()).collect();
        let used = last_used_days(app);
        let plan = safe_delete::preview_as(Policy::App, &guard, Path::new("/"), &paths);
        // Without the app itself there is nothing to uninstall.
        if plan.items[0].blocked.is_some() {
            continue;
        }
        out.add(&home, plan, |i, f| {
            f.rule = wanted[i].0;
            f.group = group as u32;
            f.label = name.clone();
            f.days = used.unwrap_or(0);
            f.note = if wanted[i].2 { "name" } else if i == 0 && used.is_none() { "unused" } else { "" };
            f.selected = !wanted[i].2;
            true
        });
    }
    out
}

/// Days since Spotlight last saw the app opened.
pub fn last_used_days(app: &Path) -> Option<u64> {
    let out = Command::new("/usr/bin/mdls").args(["-name", "kMDItemLastUsedDate", "-raw"]).arg(app).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let date = text.get(..10)?;
    let mut parts = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64 / 86_400;
    Some((now - epoch_days(y, m, d)).max(0) as u64)
}

fn epoch_days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// Is a program from inside this app running?
pub fn is_running(app: &Path) -> bool {
    let Ok(out) = Command::new("/bin/ps").args(["-axo", "comm="]).output() else { return true };
    let prefix = format!("{}/", app.display());
    String::from_utf8_lossy(&out.stdout).lines().any(|l| l.starts_with(&prefix))
}

/// Identifiers of every app Spotlight or the usual folders know about.
pub fn installed_ids(home: &Path) -> HashSet<String> {
    installed_apps(home).iter().filter_map(|a| bundle_id(a)).map(|id| id.to_lowercase()).collect()
}

pub fn installed_apps(home: &Path) -> Vec<PathBuf> {
    let mut apps: Vec<PathBuf> = app_folders(home)
        .iter()
        .chain([PathBuf::from("/System/Applications"), PathBuf::from("/System/Library/CoreServices")].iter())
        .flat_map(|d| children(d, |_, p| is_app(p)))
        .collect();
    if let Ok(out) = Command::new("/usr/bin/mdfind").arg("kMDItemContentType == 'com.apple.application-bundle'").output() {
        apps.extend(String::from_utf8_lossy(&out.stdout).lines().map(PathBuf::from));
    }
    apps
}

pub fn leftovers(home: &Path, installed: &HashSet<String>) -> Scan {
    let guard = Guard::new(home);
    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    let lib = home.join("Library");
    let vendor = |id: &str| id.split('.').take(2).collect::<Vec<_>>().join(".");
    let vendors: HashSet<String> = installed.iter().map(|i| vendor(i)).collect();
    let mut out = Scan::default();
    for (_, dir, suffix) in PLACES {
        let root = lib.join(dir);
        let mut found: Vec<(String, PathBuf)> = children(&root, |n, _| n.ends_with(suffix))
            .into_iter()
            .filter_map(|p| {
                let name = name_of(&p);
                let id = name.strip_suffix(suffix).unwrap_or(&name).to_string();
                Some((id, p))
            })
            // Only names shaped like an identifier; plain folder names are too easy to get wrong.
            .filter(|(id, _)| sound_id(id) && id.split('.').count() >= 3 && ["com", "org", "net", "io", "app", "co", "de", "me", "ai", "us", "uk"].contains(&id.split('.').next().unwrap_or("")))
            .filter(|(id, _)| {
                let id = id.to_lowercase();
                !id.starts_with("com.apple.") && !id.starts_with("app.nazif.")
                    // Helpers are named after their app: com.example.app.helper.
                    && !installed.iter().any(|i| id == *i || id.starts_with(&format!("{i}.")) || i.starts_with(&format!("{id}.")))
            })
            .collect();
        found.sort();
        let paths: Vec<PathBuf> = found.iter().map(|f| f.1.clone()).collect();
        let plan = safe_delete::preview_as(Policy::Leftover, &guard, &lib, &paths);
        out.add(&home, plan, |i, f| {
            f.rule = "leftovers";
            f.label = found[i].0.clone();
            f.days = days_old(&found[i].1);
            f.note = if vendors.contains(&vendor(&found[i].0.to_lowercase())) { "unsure" } else { "" };
            true
        });
    }
    out.found.sort_by(|a, b| (a.note == "unsure", std::cmp::Reverse(a.bytes)).cmp(&(b.note == "unsure", std::cmp::Reverse(b.bytes))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mac::scan::tests::Fake;

    #[test]
    fn leftovers_skip_installed_apps_and_preselect_nothing() {
        let f = Fake::new("leftovers");
        for p in ["Library/Caches/com.gone.tool/x", "Library/Caches/com.here.app/x", "Library/Caches/com.here.app.helper/x", "Library/Caches/com.here.other/x", "Library/Caches/com.apple.thing/x", "Library/Caches/Plain Name/x"] {
            f.file(p, 0);
        }
        let s = leftovers(&f.0, &HashSet::from(["com.here.app".to_string()]));
        let got: Vec<_> = s.found.iter().map(|x| (x.label.as_str(), x.note, x.selected)).collect();
        assert_eq!(got, [("com.gone.tool", "", false), ("com.here.other", "unsure", false)]);
    }

    #[test]
    fn dates_count_from_1970() {
        assert_eq!((epoch_days(1970, 1, 1), epoch_days(2000, 3, 1), epoch_days(2026, 12, 31)), (0, 11_017, 20_818));
    }
}

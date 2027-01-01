//! Read-only scanners. Each rule names one folder and which things inside it may
//! be offered. Removal is done elsewhere, by `safe_delete`.

use crate::shared::found::Found;
use crate::shared::log::Mode;
use crate::win::{bin, files, images};
use crate::win::folders::Folders;
use crate::win::safe_delete::{self, attributes, Guard, Item, Outcome, Plan, RECYCLE_BIN};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const AREAS: [&str; 8] = ["junk", "ai", "trash", "downloads", "large", "dupes", "similar", "leftovers"];

/// What a scan saw. Removal refers to items by `id` only.
#[derive(Default)]
pub struct Scan {
    pub found: Vec<Found>,
    plans: Vec<Plan>,
    index: Vec<(usize, usize)>,
}

impl Scan {
    pub fn locate(&self, id: u32) -> Option<(&Plan, usize)> {
        self.index.get(id as usize).map(|&(plan, item)| (&self.plans[plan], item))
    }

    /// Lists what may be removed from a plan.
    fn add(&mut self, home: &Path, rule: &'static str, plan: Plan, keep_empty: bool, selected: fn(&Path, u64) -> bool) {
        self.add_if(home, plan, keep_empty, |_, f, name| {
            f.rule = rule;
            f.selected = selected(name, f.days);
        });
    }

    /// `dress` gets the item's place in the plan and the name it is listed under.
    pub fn add_if(&mut self, home: &Path, plan: Plan, keep_empty: bool, mut dress: impl FnMut(usize, &mut Found, &Path)) {
        for (i, item) in plan.items.iter().enumerate() {
            if item.blocked.is_some() || (item.bytes == 0 && !keep_empty) {
                continue;
            }
            let (mut found, name) = self.describe(home, item);
            dress(i, &mut found, &name);
            self.found.push(found);
            self.index.push((self.plans.len(), i));
        }
        self.plans.push(plan);
    }

    /// Lists every item, marking those that may not be removed.
    pub fn add_all(&mut self, home: &Path, plan: Plan, mut dress: impl FnMut(usize, &mut Found)) {
        for (i, item) in plan.items.iter().enumerate() {
            let (mut found, _) = self.describe(home, item);
            if item.blocked.is_some() {
                found.note = "protected";
            }
            dress(i, &mut found);
            self.found.push(found);
            self.index.push((self.plans.len(), i));
        }
        self.plans.push(plan);
    }

    fn describe(&self, home: &Path, item: &Item) -> (Found, PathBuf) {
        let name = item.from.clone().unwrap_or_else(|| item.path.clone());
        let found = Found {
            id: self.index.len() as u32,
            rule: "",
            name: name_of(&name),
            path: shown(home, &name),
            bytes: item.bytes,
            files: item.files,
            days: days_old(&item.path),
            selected: false,
            group: 0,
            // Removing it also removes it from the person's other devices.
            label: if synced(&item.path) { "synced".into() } else { String::new() },
            note: "",
        };
        (found, name)
    }
}

/// Inside a OneDrive folder.
pub fn synced(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str().to_string_lossy().to_lowercase().starts_with("onedrive"))
}

pub fn shown(home: &Path, path: &Path) -> String {
    path.strip_prefix(home).map_or_else(|_| path.display().to_string(), |p| format!("~\\{}", p.display()))
}

pub fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Entries of a folder, leaving out hidden ones and Explorer's own notes.
fn children(dir: &Path, keep: impl Fn(&str, &Path) -> bool) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = name_of(p);
            !name.starts_with('.') && !name.eq_ignore_ascii_case("desktop.ini") && keep(&name, p)
        })
        .collect()
}

pub fn days_old(p: &Path) -> u64 {
    fs::symlink_metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .map_or(0, |d| d.as_secs() / 86_400)
}

/// A real folder: not a file, link or junction.
fn folder(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && attributes(&m) & 0x400 == 0)
}

fn extension(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn is_installer(p: &Path) -> bool {
    matches!(extension(p).as_str(), "exe" | "msi" | "msix" | "msixbundle" | "appx")
}

fn is_ai(name: &str) -> bool {
    let n = name.to_lowercase();
    ["claude", "anthropic", "openai", "codex", "cursor", "perplexity", "ollama", "lm-studio", "lmstudio"].iter().any(|p| n.starts_with(p))
}

/// Folder names apps built on Chrome's engine use for what they can fetch again.
const CACHES: &[&str] = &["Cache", "Code Cache", "GPUCache", "DawnCache", "ShaderCache", "CachedData"];

/// `app\<name>` and `vendor\app\<name>` under one of the app data folders.
fn inside_apps(base: &Path, names: &[&str], skip: &dyn Fn(&str) -> bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let wanted = |n: &str| names.iter().any(|x| x.eq_ignore_ascii_case(n));
    for app in children(base, |n, p| folder(p) && !skip(n)) {
        for child in children(&app, |n, p| folder(p) && !skip(n)) {
            if wanted(&name_of(&child)) {
                out.push(child);
            } else {
                out.extend(children(&child, |n, p| wanted(n) && folder(p)));
            }
        }
    }
    out
}

fn browser_caches(local: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for browser in [r"Google\Chrome", r"Microsoft\Edge", r"BraveSoftware\Brave-Browser"] {
        for profile in children(&local.join(browser).join("User Data"), |n, p| (n == "Default" || n.starts_with("Profile ")) && folder(p)) {
            out.extend(children(&profile, |n, p| CACHES.contains(&n) && folder(p)));
        }
    }
    for profile in children(&local.join(r"Mozilla\Firefox\Profiles"), |_, p| folder(p)) {
        out.extend(children(&profile, |n, p| n == "cache2" && folder(p)));
    }
    out
}

fn yes(_: &Path, _: u64) -> bool {
    true
}
fn no(_: &Path, _: u64) -> bool {
    false
}
/// Downloads: only install packages left alone for a month, and archives already
/// unpacked. A lone .exe may be a program the person runs, so it is not ticked.
fn stale_download(p: &Path, days: u64) -> bool {
    (is_installer(p) && extension(p) != "exe" && days >= 30) || (extension(p) == "zip" && p.with_extension("").is_dir())
}

type Rule = (&'static str, PathBuf, Vec<PathBuf>, fn(&Path, u64) -> bool);

fn rules(area: &str, f: &Folders) -> Vec<Rule> {
    let home = &f.home;
    let local = home.join(r"AppData\Local");
    let roaming = home.join(r"AppData\Roaming");
    // Browsers and Windows have rules of their own; AI tools are listed apart.
    let skip = |n: &str| is_ai(n) || ["microsoft", "temp", "programs", "packages", "nazif", "app.nazif.windows", "google", "bravesoftware", "mozilla", "user data"].contains(&n.to_lowercase().as_str());
    let all = |id, root: PathBuf, selected: fn(&Path, u64) -> bool| {
        let paths = children(&root, |_, _| true);
        (id, root, paths, selected)
    };
    match area {
        "junk" => {
            let mut out: Vec<Rule> = Vec::new();
            for base in [&local, &roaming] {
                out.push(("caches", base.clone(), inside_apps(base, CACHES, &skip), yes));
                out.push(("logs", base.clone(), inside_apps(base, &["logs"], &skip), yes));
            }
            out.push(("browser", local.clone(), browser_caches(&local), yes));
            let explorer = local.join(r"Microsoft\Windows\Explorer");
            let thumbs = children(&explorer, |n, _| n.starts_with("thumbcache_") && n.ends_with(".db"));
            out.push(("thumbnails", explorer, thumbs, no));
            out.push(all("crashes", local.join("CrashDumps"), yes));
            for queue in ["ReportArchive", "ReportQueue"] {
                out.push(all("crashes", local.join(r"Microsoft\Windows\WER").join(queue), yes));
            }
            let old = children(&f.temp, |n, p| !n.starts_with("nazif") && days_old(p) >= 3);
            out.push(("temp", f.temp.clone(), old, yes));
            let installers = children(&f.downloads, |_, p| is_installer(p));
            out.push(("installers", f.downloads.clone(), installers, no));
            out
        }
        // Nothing here is ever pre-selected. Chats, settings and sessions are not listed at all.
        "ai" => {
            let mut out: Vec<Rule> = Vec::new();
            for app in ["Claude", "Cursor"] {
                let root = roaming.join(app);
                let paths = children(&root, |n, _| CACHES.contains(&n) || n == "logs");
                out.push(("aiCaches", root, paths, no));
            }
            for (dir, names) in [(".claude", &["cache", "debug", "paste-cache"][..]), (".codex", &["log", "cache"][..])] {
                let root = home.join(dir);
                let paths = children(&root, |n, _| names.contains(&n));
                out.push(("aiLogs", root, paths, no));
            }
            for dir in [r".ollama\models", r".lmstudio\models"] {
                out.push(all("aiModels", home.join(dir), no));
            }
            let cache = home.join(".cache");
            let models = children(&cache, |n, _| ["huggingface", "whisper", "lm-studio"].contains(&n));
            out.push(("aiModels", cache, models, no));
            out
        }
        "downloads" => {
            let paths = children(&f.downloads, |_, _| true);
            vec![("downloads", f.downloads.clone(), paths, stale_download)]
        }
        _ => Vec::new(),
    }
}

/// What the Recycle Bin holds, under the names the items had.
fn recycled(f: &Folders, guard: &Guard, out: &mut Scan) {
    for folder in &f.bins {
        let items = bin::items(folder);
        let paths: Vec<PathBuf> = items.iter().map(|(held, _)| held.clone()).collect();
        let mut plan = safe_delete::preview(guard, folder, &paths);
        for (item, (_, from)) in plan.items.iter_mut().zip(items) {
            let item: &mut Item = item;
            item.from = Some(from);
        }
        out.add(&f.home, "trash", plan, true, yes);
    }
}

pub fn scan(area: &str, folders: &Folders) -> Scan {
    match area {
        "large" => return files::large(folders),
        "dupes" => return files::duplicates(folders),
        "similar" => return images::similar(folders),
        _ => {}
    }
    let guard = Guard::new(folders);
    let mut out = Scan::default();
    if area == "trash" {
        recycled(folders, &guard, &mut out);
    }
    for (rule, root, paths, selected) in rules(area, folders) {
        if !paths.is_empty() {
            out.add(&folders.home, rule, safe_delete::preview(&guard, &root, &paths), false, selected);
        }
    }
    // Biggest first; in Downloads, the longest untouched first.
    if area == "downloads" {
        out.found.sort_by(|a, b| b.days.cmp(&a.days).then(b.bytes.cmp(&a.bytes)));
    } else {
        out.found.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    }
    out
}

/// Emptying the Recycle Bin is the only removal that cannot be undone.
pub fn mode(area: &str) -> Mode {
    if area == "trash" { Mode::Permanent } else { Mode::Trash }
}

/// Deletes everything in the Recycle Bin for good, with the same checks and log as
/// any removal. Returns the bytes freed and how many items stayed. The caller
/// must have the person's confirmation.
pub fn empty_trash(folders: &Folders, log: &Path) -> (u64, usize) {
    let found = scan("trash", folders);
    let guard = Guard::new(folders);
    let (mut freed, mut left) = (0, 0);
    for item in &found.found {
        let removed = found.locate(item.id).is_some_and(|(plan, i)| safe_delete::remove(&guard, plan, i, Mode::Permanent, log, &RECYCLE_BIN) == Outcome::Removed);
        if removed {
            freed += item.bytes;
        } else {
            left += 1;
        }
    }
    (freed, left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::safe_delete::tests::Fake;

    fn listed(f: &Fake, area: &str) -> Vec<(String, bool)> {
        let mut v: Vec<_> = scan(area, &f.folders()).found.into_iter().map(|x| (x.path, x.selected)).collect();
        v.sort();
        v
    }

    fn expect(v: &[(&str, bool)]) -> Vec<(String, bool)> {
        let mut v: Vec<_> = v.iter().map(|(p, s)| (p.to_string(), *s)).collect();
        v.sort();
        v
    }

    #[test]
    fn junk_lists_caches_and_logs_and_leaves_the_rest() {
        let f = Fake::new("junk");
        for p in [
            r"AppData\Local\Vendor\Tool\logs\x.log",
            r"AppData\Local\Google\Chrome\User Data\Default\Cache\c",
            r"AppData\Local\Google\Chrome\User Data\Default\Cookies",
            r"AppData\Roaming\Claude\Cache\c",
            r"AppData\Roaming\Microsoft\Word\Cache\c",
            r"AppData\Local\Temp\fresh.tmp",
            r"Downloads\setup.exe",
            r"Downloads\notes.pdf",
        ] {
            f.file(p);
        }
        assert_eq!(listed(&f, "junk"), expect(&[
            (r"~\AppData\Local\app\Cache", true),
            (r"~\AppData\Local\Vendor\Tool\logs", true),
            (r"~\AppData\Local\Google\Chrome\User Data\Default\Cache", true),
            (r"~\Downloads\setup.exe", false),
        ]));
        assert_eq!(listed(&f, "ai"), expect(&[(r"~\AppData\Roaming\Claude\Cache", false)]));
    }

    #[test]
    fn downloads_ticks_only_unpacked_archives_until_installers_age() {
        let f = Fake::new("downloads");
        for p in [r"Downloads\new.msi", r"Downloads\a.zip", r"Downloads\a\file", r"Downloads\b.zip"] {
            f.file(p);
        }
        let ticked: Vec<_> = listed(&f, "downloads").into_iter().filter(|(_, s)| *s).map(|(p, _)| p).collect();
        assert_eq!(ticked, [r"~\Downloads\a.zip"]);
        assert!(stale_download(Path::new("x.msi"), 30) && !stale_download(Path::new("x.exe"), 400));
    }

    #[test]
    fn emptying_takes_what_the_bin_lists_and_nothing_else() {
        let f = Fake::new("empty");
        f.file(r"$Recycle.Bin\S-1-test\$Rone.txt");
        f.file(r"$Recycle.Bin\S-1-test\$Rstray.txt");
        let from = r"C:\somewhere\one.txt";
        let units: Vec<u16> = from.encode_utf16().chain([0]).collect();
        let mut info = [2u64.to_le_bytes(), 4096u64.to_le_bytes(), 0u64.to_le_bytes()].concat();
        info.extend((units.len() as u32).to_le_bytes());
        info.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        fs::write(f.path(r"$Recycle.Bin\S-1-test\$Ione.txt"), info).unwrap();
        assert_eq!(listed(&f, "trash"), expect(&[(from, true)]));
        assert_eq!(empty_trash(&f.folders(), &f.log()), (4096, 0));
        assert!(!f.path(r"$Recycle.Bin\S-1-test\$Rone.txt").exists());
        assert!(f.path(r"$Recycle.Bin\S-1-test\$Rstray.txt").exists() && f.path(r"Documents\keep.txt").exists());
    }
}

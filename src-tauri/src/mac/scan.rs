//! Read-only scanners. Each rule names one folder and which things directly
//! inside it may be offered. Removal is done elsewhere, by `safe_delete`.

use crate::mac::safe_delete::{self, Guard, Mode, Plan};
use crate::mac::{apps, files, images};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const AREAS: [&str; 10] = ["junk", "ai", "mail", "trash", "downloads", "large", "dupes", "similar", "apps", "leftovers"];

struct Rule {
    id: &'static str,
    root: PathBuf,
    paths: Vec<PathBuf>,
    selected: fn(&Path, u64) -> bool,
}

#[derive(Debug, Serialize)]
pub struct Found {
    pub id: u32,
    pub rule: &'static str,
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub files: u64,
    pub days: u64,
    pub selected: bool,
    /// Which app or set of duplicates it belongs to.
    pub group: u32,
    pub label: String,
    /// "", "kept", "name", "unsure", "unused" or "protected"
    pub note: &'static str,
}

/// What a scan saw. Removal refers to items by `id` only.
#[derive(Default)]
pub struct Scan {
    pub found: Vec<Found>,
    plans: Vec<Plan>,
    index: Vec<(usize, usize)>,
    /// List items that take no space too: emptying the Trash has to take them.
    keep_empty: bool,
}

impl Scan {
    pub fn locate(&self, id: u32) -> Option<(&Plan, usize)> {
        self.index.get(id as usize).map(|&(plan, item)| (&self.plans[plan], item))
    }

    /// Lists what may be removed from a plan. `dress` gets the item's place in the
    /// plan and may drop it by returning false.
    pub fn add(&mut self, home: &Path, plan: Plan, mut dress: impl FnMut(usize, &mut Found) -> bool) {
        for (i, item) in plan.items.iter().enumerate() {
            if item.blocked.is_some() || (item.bytes == 0 && !self.keep_empty) {
                continue;
            }
            let mut found = self.describe(home, item);
            if dress(i, &mut found) {
                self.found.push(found);
                self.index.push((self.plans.len(), i));
            }
        }
        self.plans.push(plan);
    }

    /// Lists every item, marking those that may not be removed.
    pub fn add_all(&mut self, home: &Path, plan: Plan, mut dress: impl FnMut(usize, &mut Found)) {
        for (i, item) in plan.items.iter().enumerate() {
            let mut found = self.describe(home, item);
            if item.blocked.is_some() {
                found.note = "protected";
            }
            dress(i, &mut found);
            self.found.push(found);
            self.index.push((self.plans.len(), i));
        }
        self.plans.push(plan);
    }

    fn describe(&self, home: &Path, item: &safe_delete::Item) -> Found {
        Found {
            id: self.index.len() as u32,
            rule: "",
            name: name_of(&item.path),
            path: item.path.strip_prefix(home).map_or_else(|_| item.path.display().to_string(), |p| format!("~/{}", p.display())),
            bytes: item.bytes,
            files: item.files,
            days: 0,
            selected: false,
            group: 0,
            label: String::new(),
            note: "",
        }
    }
}

/// Emptying the Trash is the only removal that cannot be undone.
pub fn mode(area: &str) -> Mode {
    if area == "trash" { Mode::Permanent } else { Mode::Trash }
}

/// Deletes everything in the Trash for good, with the same checks and log as any
/// removal. Returns the bytes freed and how many items stayed. The caller must
/// have the person's confirmation.
pub fn empty_trash(home: &Path, temp: &Path, log: &Path) -> (u64, usize) {
    let found = scan("trash", home, temp);
    let guard = crate::mac::safe_delete::Guard::new(home);
    let (mut freed, mut left) = (0, 0);
    for item in &found.found {
        let removed = found.locate(item.id).is_some_and(|(plan, i)| {
            let done = crate::mac::safe_delete::remove(&guard, plan, &[i], Mode::Permanent, log, &crate::mac::safe_delete::move_to_trash);
            done.first().is_some_and(|(_, o)| *o == crate::mac::safe_delete::Outcome::Removed)
        });
        if removed {
            freed += item.bytes;
        } else {
            left += 1;
        }
    }
    (freed, left)
}

pub fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn children(dir: &Path, keep: impl Fn(&str, &Path) -> bool) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries.flatten().map(|e| e.path()).filter(|p| keep(&name_of(p), p)).collect()
}

pub fn days_old(p: &Path) -> u64 {
    fs::symlink_metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .map_or(0, |d| d.as_secs() / 86_400)
}

fn extension(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn is_installer(p: &Path) -> bool {
    matches!(extension(p).as_str(), "dmg" | "pkg")
}

fn is_ai_cache(name: &str) -> bool {
    let n = name.to_lowercase();
    ["claude", "com.anthropic", "com.openai", "codex", "cursor", "com.todesktop", "ai.perplexity", "ollama", "lm-studio", "ai.elementlabs"]
        .iter()
        .any(|p| n.starts_with(p))
}

fn yes(_: &Path, _: u64) -> bool {
    true
}
fn no(_: &Path, _: u64) -> bool {
    false
}
/// Downloads: only installers left alone for a month, and archives already unpacked.
fn stale_download(p: &Path, days: u64) -> bool {
    (is_installer(p) && days >= 30) || (extension(p) == "zip" && p.with_extension("").is_dir())
}

fn rules(area: &str, home: &Path, temp: &Path) -> Vec<Rule> {
    let lib = home.join("Library");
    let rule = |id, root: PathBuf, paths, selected| Rule { id, root, paths, selected };
    let all = |id, root: PathBuf, selected: fn(&Path, u64) -> bool| {
        let paths = children(&root, |n, _| n != ".DS_Store" && n != ".localized");
        Rule { id, root, paths, selected }
    };
    match area {
        "junk" => {
            let caches = lib.join("Caches");
            // Apple's own caches are left alone: macOS manages them.
            let apps = children(&caches, |n, _| {
                let n_low = n.to_lowercase();
                !(n_low.starts_with("com.apple.") || n_low.starts_with("app.nazif") || is_ai_cache(n) || n.starts_with('.')
                    || ["cloudkit", "familycircle", "passkit", "askpermissiond"].contains(&n_low.as_str()))
            });
            let old_temp = children(temp, |n, p| !n.starts_with("com.apple.") && !n.starts_with("app.nazif") && days_old(p) >= 3);
            let downloads = home.join("Downloads");
            let installers = children(&downloads, |n, p| !n.starts_with('.') && is_installer(p));
            vec![
                rule("caches", caches, apps, yes),
                all("xcode", lib.join("Developer/Xcode/DerivedData"), yes),
                all("logs", lib.join("Logs"), yes),
                rule("temp", temp.to_path_buf(), old_temp, yes),
                rule("installers", downloads, installers, no),
            ]
        }
        // Nothing here is ever pre-selected. Chats, settings and sessions are not listed at all.
        "ai" => {
            let mut out = Vec::new();
            let caches = lib.join("Caches");
            let ai_caches = children(&caches, |n, _| is_ai_cache(n));
            out.push(rule("aiCaches", caches, ai_caches, no));
            for app in ["Claude", "Cursor"] {
                let root = lib.join("Application Support").join(app);
                let paths = children(&root, |n, _| ["Cache", "Code Cache", "GPUCache", "CachedData", "logs"].contains(&n));
                out.push(rule("aiCaches", root, paths, no));
            }
            for (dir, names) in [(".claude", &["cache", "debug", "paste-cache"][..]), (".codex", &["log", "cache"][..])] {
                let root = home.join(dir);
                let paths = children(&root, |n, _| names.contains(&n));
                out.push(rule("aiLogs", root, paths, no));
            }
            for dir in [".ollama/models", ".lmstudio/models"] {
                out.push(all("aiModels", home.join(dir), no));
            }
            let cache = home.join(".cache");
            let models = children(&cache, |n, _| ["huggingface", "whisper", "lm-studio"].contains(&n));
            out.push(rule("aiModels", cache, models, no));
            out
        }
        "mail" => vec![all("mail", lib.join("Containers/com.apple.mail/Data/Library/Mail Downloads"), yes)],
        "trash" => vec![all("trash", home.join(".Trash"), yes)],
        "downloads" => {
            let root = home.join("Downloads");
            let paths = children(&root, |n, _| !n.starts_with('.'));
            vec![rule("downloads", root, paths, stale_download)]
        }
        _ => Vec::new(),
    }
}

pub fn scan(area: &str, home: &Path, temp: &Path) -> Scan {
    match area {
        "large" => return files::large(home),
        "dupes" => return files::duplicates(home),
        "similar" => return images::similar(home),
        "apps" => return apps::apps(home),
        "leftovers" => return apps::leftovers(home, &apps::installed_ids(home)),
        _ => {}
    }
    let guard = Guard::new(home);
    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    let mut out = Scan::default();
    out.keep_empty = area == "trash";
    for rule in rules(area, &home, temp) {
        let plan = safe_delete::preview(&guard, &rule.root, &rule.paths);
        let paths: Vec<PathBuf> = plan.items.iter().map(|i| i.path.clone()).collect();
        out.add(&home, plan, |i, f| {
            f.rule = rule.id;
            f.days = days_old(&paths[i]);
            f.selected = (rule.selected)(&paths[i], f.days);
            true
        });
    }
    // Biggest first; in Downloads, the longest untouched first.
    if area == "downloads" {
        out.found.sort_by(|a, b| b.days.cmp(&a.days).then(b.bytes.cmp(&a.bytes)));
    } else {
        out.found.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::fs::File;
    use std::time::Duration;

    pub struct Fake(pub PathBuf);
    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    impl Fake {
        pub fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("nazif-scan-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("tmp")).unwrap();
            Self(dir.canonicalize().unwrap())
        }
        pub fn file(&self, p: &str, days: u64) {
            let p = self.0.join(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, vec![1u8; 4096]).unwrap();
            let then = SystemTime::now() - Duration::from_secs(days * 86_400 + 60);
            File::options().write(true).open(&p).unwrap().set_modified(then).unwrap();
        }
        fn scan(&self, area: &str) -> Vec<(String, bool)> {
            let mut v: Vec<_> = scan(area, &self.0, &self.0.join("tmp")).found.into_iter().map(|f| (f.path, f.selected)).collect();
            v.sort();
            v
        }
    }

    fn listed(v: &[(&str, bool)]) -> Vec<(String, bool)> {
        let mut v: Vec<_> = v.iter().map(|(p, s)| (p.to_string(), *s)).collect();
        v.sort();
        v
    }

    #[test]
    fn junk_skips_apple_and_ai_caches_and_fresh_temp_files() {
        let f = Fake::new("junk");
        for p in ["Library/Caches/com.figma/a", "Library/Caches/com.apple.Safari/a", "Library/Caches/com.openai.chat/a", "Library/Logs/x.log"] {
            f.file(p, 0);
        }
        f.file("tmp/old.bin", 5);
        f.file("tmp/new.bin", 0);
        f.file("Downloads/App.dmg", 90);
        f.file("Downloads/notes.pdf", 90);
        assert_eq!(f.scan("junk"), listed(&[("~/Library/Caches/com.figma", true), ("~/Library/Logs/x.log", true), ("~/tmp/old.bin", true), ("~/Downloads/App.dmg", false)]));
    }

    #[test]
    fn ai_never_lists_history_and_never_preselects() {
        let f = Fake::new("ai");
        for p in [".claude/debug/a", ".claude/projects/chat.jsonl", ".claude/settings.json", ".codex/sessions/s", ".cache/huggingface/m", ".cache/uv/x"] {
            f.file(p, 0);
        }
        assert_eq!(f.scan("ai"), listed(&[("~/.claude/debug", false), ("~/.cache/huggingface", false)]));
    }

    #[test]
    fn downloads_preselects_only_old_installers_and_unpacked_archives() {
        let f = Fake::new("downloads");
        for (p, d) in [("Downloads/old.dmg", 60), ("Downloads/new.dmg", 1), ("Downloads/a.zip", 9), ("Downloads/a/file", 9), ("Downloads/b.zip", 400), ("Downloads/.hidden", 400)] {
            f.file(p, d);
        }
        let selected: Vec<_> = f.scan("downloads").into_iter().filter(|(_, s)| *s).map(|(p, _)| p).collect();
        assert_eq!(selected, vec!["~/Downloads/a.zip", "~/Downloads/old.dmg"]);
        assert!(f.scan("downloads").iter().all(|(p, _)| !p.ends_with(".hidden")));
    }

    #[test]
    fn scanned_items_can_be_removed_through_the_engine() {
        let f = Fake::new("remove");
        f.file(".Trash/old.mov", 1);
        let s = scan("trash", &f.0, &f.0.join("tmp"));
        let (plan, i) = s.locate(0).unwrap();
        let none = |_: &Path| -> std::io::Result<Option<PathBuf>> { panic!("not the Trash") };
        let done = safe_delete::remove(&Guard::new(&f.0), plan, &[i], mode("trash"), &f.0.join("log"), &none);
        assert_eq!(done[0].1, safe_delete::Outcome::Removed);
        assert!(!f.0.join(".Trash/old.mov").exists() && f.0.join(".Trash").exists());
    }

    #[test]
    fn emptying_takes_the_trash_and_nothing_else() {
        let f = Fake::new("empty");
        f.file(".Trash/old.mov", 1);
        f.file(".Trash/folder/a.txt", 1);
        f.file("Documents/keep.txt", 1);
        let (freed, left) = empty_trash(&f.0, &f.0.join("tmp"), &f.0.join("log"));
        assert!(freed >= 8192 && left == 0);
        assert!(f.0.join(".Trash").exists() && std::fs::read_dir(f.0.join(".Trash")).unwrap().next().is_none());
        assert!(f.0.join("Documents/keep.txt").exists());
    }

    #[test]
    fn emptying_takes_empty_files_folders_and_links() {
        let f = Fake::new("empty-zero");
        f.file("Documents/keep/a.txt", 1);
        std::fs::create_dir_all(f.0.join(".Trash/folder/inner")).unwrap();
        std::fs::write(f.0.join(".Trash/nothing"), b"").unwrap();
        std::os::unix::fs::symlink(f.0.join("Documents/keep"), f.0.join(".Trash/folder-link")).unwrap();
        std::os::unix::fs::symlink(f.0.join("Documents/keep/a.txt"), f.0.join(".Trash/file-link")).unwrap();
        let (_, left) = empty_trash(&f.0, &f.0.join("tmp"), &f.0.join("log"));
        assert_eq!(left, 0);
        assert!(std::fs::read_dir(f.0.join(".Trash")).unwrap().next().is_none());
        assert!(f.0.join("Documents/keep/a.txt").exists());
    }
}

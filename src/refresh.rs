//! Scanning the disks, on a second thread so the window never freezes.

use crate::apps::find_ides;
use crate::cache;
use crate::item::{Item, ItemKind};
use crate::scanner::{Discovered, Rules, discover, find_code, find_files};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

/// The most files and folders the `files` settings keep.
const FILE_LIMIT: usize = 50_000;
/// The most code files taken from all projects together.
const CODE_LIMIT: usize = 100_000;

/// What to search.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Roots {
    /// Folders from the settings, searched for projects.
    pub projects: Vec<PathBuf>,
    /// Folders from the settings, searched for any file or folder.
    pub files: Vec<PathBuf>,
    /// Whole drives, searched automatically.
    pub drives: Vec<PathBuf>,
    /// The user's own folder, searched before the drives.
    pub home: Option<PathBuf>,
    /// The drive Windows is on.
    pub system_drive: Option<PathBuf>,
    /// Start menu folders, searched for editors.
    pub menus: Vec<PathBuf>,
}

impl Roots {
    /// One line that changes whenever the folders change. The cache stores it.
    pub fn key(&self) -> String {
        let join = |paths: &[PathBuf]| {
            let names: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
            names.join("|")
        };
        format!(
            "{}||{}||{}",
            join(&self.projects),
            join(&self.files),
            join(&self.drives)
        )
    }
}

#[derive(Debug)]
pub struct Scan {
    /// Projects come first, so they win ties in the search.
    pub items: Vec<Item>,
    /// Problems worth showing to the user.
    pub warnings: Vec<String>,
}

/// Searches everything. A folder that cannot be read becomes a warning, so one
/// bad line in the settings does not hide everything else.
pub fn scan(roots: &Roots) -> Scan {
    let mut warnings = Vec::new();
    let mut found = Discovered::default();

    // The order matters: the folders most likely to hold the user's work come
    // first, so they are never the ones cut off by a limit.
    let automatic = roots.home.iter().chain(&roots.drives);
    let mut rules = Rules {
        containers: automatic.clone().cloned().collect(),
        done: Vec::new(),
        system_drive: roots.system_drive.clone(),
        home: roots.home.clone(),
    };
    for root in &roots.projects {
        if let Err(e) = discover(root, &rules, &mut found) {
            warnings.push(format!("Could not scan {}: {e}", root.display()));
        }
        rules.done.push(root.clone());
    }
    for root in automatic {
        // A drive that cannot be read, such as an empty one, is not worth
        // a warning: the user did not ask for it by name.
        let _ = discover(root, &rules, &mut found);
        rules.done.push(root.clone());
    }

    let mut code = Vec::new();
    for project in &found.projects {
        find_code(&project.path, &mut code, CODE_LIMIT);
    }

    let mut items: Vec<Item> = found.projects.into_iter().map(Item::from).collect();
    items.extend(find_ides(&roots.menus));

    // The folders named in the settings can be searched for too. They come
    // after the projects, so one that is itself a project stays a project.
    items.extend(
        roots
            .projects
            .iter()
            .chain(&roots.files)
            .filter(|root| root.is_dir())
            .map(|root| Item::new(root.clone(), ItemKind::Folder)),
    );

    let mut files = Vec::new();
    for root in &roots.files {
        if let Err(e) = find_files(root, &mut files, FILE_LIMIT) {
            warnings.push(format!("Could not scan {}: {e}", root.display()));
        }
    }
    items.append(&mut files);
    items.append(&mut code);
    items.append(&mut found.loose);

    // Overlapping folders find the same thing twice. The first one is kept.
    let mut seen = HashSet::new();
    items.retain(|item| seen.insert(item.path.clone()));

    Scan { items, warnings }
}

/// Scans and then saves the result for the next start.
fn scan_and_save(roots: &Roots, cache_file: Option<PathBuf>) -> Scan {
    let mut result = scan(roots);
    if let Some(path) = cache_file
        && let Err(e) = cache::save(&path, &roots.key(), &result.items)
    {
        result
            .warnings
            .push(format!("Could not save the cache: {e}"));
    }
    result
}

/// Starts a scan and returns at once. The result arrives on the receiver, and
/// `notify` is called so the window knows to look.
pub fn scan_in_background(
    roots: Roots,
    cache_file: Option<PathBuf>,
    notify: impl FnOnce() + Send + 'static,
) -> Receiver<Scan> {
    let (sender, receiver) = mpsc::channel();

    // `move` hands everything to the thread, which may outlive this function.
    thread::spawn(move || {
        // Sending fails only if nobody is listening any more.
        let _ = sender.send(scan_and_save(&roots, cache_file));
        notify();
    });

    receiver
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;
    use std::time::Duration;

    /// A temporary folder that holds one Rust project and one note.
    fn temp_folder(name: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!("quick-launch-refresh-{name}"));
        let _ = fs::remove_dir_all(&folder);
        let app = folder.join("code").join("app");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("Cargo.toml"), "").unwrap();
        fs::create_dir_all(folder.join("notes")).unwrap();
        fs::write(folder.join("notes").join("todo.txt"), "").unwrap();
        folder
    }

    fn roots(folder: &std::path::Path) -> Roots {
        Roots {
            projects: vec![folder.join("code")],
            files: vec![folder.join("notes")],
            ..Roots::default()
        }
    }

    fn names(result: &Scan) -> Vec<&str> {
        result.items.iter().map(Item::name).collect()
    }

    #[test]
    fn scan_lists_projects_before_files_and_code() {
        let folder = temp_folder("scan_lists_projects_before_files_and_code");

        let result = scan(&roots(&folder));

        assert_eq!(
            names(&result),
            ["app", "code", "notes", "todo.txt", "Cargo.toml"]
        );
        assert!(result.warnings.is_empty());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_whole_drive_needs_no_settings() {
        let folder = temp_folder("a_whole_drive_needs_no_settings");
        // A stray marker at the top must not hide the projects below it.
        fs::write(folder.join("package.json"), "").unwrap();
        let roots = Roots {
            drives: vec![folder.clone()],
            ..Roots::default()
        };

        let result = scan(&roots);

        assert!(names(&result).contains(&"app"));
        assert!(names(&result).contains(&"package.json"));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn user_folder_and_drive_do_not_repeat_anything() {
        let folder = temp_folder("user_folder_and_drive_do_not_repeat_anything");
        let roots = Roots {
            home: Some(folder.join("code")),
            drives: vec![folder.clone()],
            ..Roots::default()
        };

        let result = scan(&roots);

        assert_eq!(names(&result).iter().filter(|n| **n == "app").count(), 1);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn editors_are_listed() {
        let folder = temp_folder("editors_are_listed");
        fs::write(folder.join("RustRover.lnk"), "").unwrap();
        let roots = Roots {
            menus: vec![folder.clone()],
            ..Roots::default()
        };

        let result = scan(&roots);

        assert_eq!(names(&result), ["RustRover"]);
        assert_eq!(result.items[0].kind, ItemKind::App);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_project_is_not_listed_twice() {
        let folder = temp_folder("a_project_is_not_listed_twice");
        let both = Roots {
            projects: vec![folder.join("code")],
            files: vec![folder.join("code")],
            ..Roots::default()
        };

        let result = scan(&both);

        let apps: Vec<&Item> = result.items.iter().filter(|i| i.name() == "app").collect();
        assert_eq!(apps.len(), 1);
        assert_ne!(apps[0].kind, ItemKind::Folder);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_root_that_is_a_project_stays_a_project() {
        let folder = temp_folder("a_root_that_is_a_project_stays_a_project");
        let app = folder.join("code").join("app");
        let both = Roots {
            projects: vec![app.clone()],
            files: vec![app],
            ..Roots::default()
        };

        let result = scan(&both);

        let apps: Vec<&Item> = result.items.iter().filter(|i| i.name() == "app").collect();
        assert_eq!(apps.len(), 1);
        assert_ne!(apps[0].kind, ItemKind::Folder);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn missing_folder_is_a_warning() {
        let folder = temp_folder("missing_folder_is_a_warning");
        let mut roots = roots(&folder);
        roots.projects.push(folder.join("nope"));

        let result = scan(&roots);

        assert_eq!(result.warnings.len(), 1);
        // The missing folder is not listed as something to open.
        assert!(!names(&result).contains(&"nope"));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn key_changes_with_the_folders() {
        let one = Roots {
            projects: vec![PathBuf::from("a")],
            ..Roots::default()
        };
        let other = Roots {
            files: vec![PathBuf::from("a")],
            ..Roots::default()
        };

        assert_ne!(one.key(), other.key());
    }

    #[test]
    fn background_scan_sends_items_and_saves_them() {
        let folder = temp_folder("background_scan_sends_items_and_saves_them");
        let roots = roots(&folder);
        let cache_file = folder.join("cache.txt");

        let receiver = scan_in_background(roots.clone(), Some(cache_file.clone()), || {});
        let result = receiver.recv_timeout(Duration::from_secs(5)).unwrap();

        let saved = cache::load(&cache_file, &roots.key()).unwrap();
        assert_eq!(saved, Some(result.items));
        let _ = fs::remove_dir_all(&folder);
    }
}

//! Scanning the folders, on a second thread so the window never freezes.

use crate::cache;
use crate::item::Item;
use crate::scanner::{find_files, find_projects};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

/// The most files and folders the file search keeps.
const FILE_LIMIT: usize = 50_000;

/// The folders to search.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Roots {
    /// Searched for coding projects.
    pub projects: Vec<PathBuf>,
    /// Searched for any file or folder.
    pub files: Vec<PathBuf>,
}

impl Roots {
    /// One line that changes whenever the folders change. The cache stores it.
    pub fn key(&self) -> String {
        let join = |paths: &[PathBuf]| {
            let names: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
            names.join("|")
        };
        format!("{}||{}", join(&self.projects), join(&self.files))
    }
}

#[derive(Debug)]
pub struct Scan {
    /// Projects come first, so they win ties in the search.
    pub items: Vec<Item>,
    /// Problems worth showing to the user.
    pub warnings: Vec<String>,
}

/// Scans every folder. A folder that cannot be read becomes a warning, so one
/// bad line in the settings does not hide everything else.
pub fn scan(roots: &Roots) -> Scan {
    let mut warnings = Vec::new();

    let mut projects = Vec::new();
    for root in &roots.projects {
        if let Err(e) = find_projects(root, &mut projects) {
            warnings.push(format!("Could not scan {}: {e}", root.display()));
        }
    }
    let mut items: Vec<Item> = projects.into_iter().map(Item::from).collect();

    let mut files = Vec::new();
    for root in &roots.files {
        if let Err(e) = find_files(root, &mut files, FILE_LIMIT) {
            warnings.push(format!("Could not scan {}: {e}", root.display()));
        }
    }
    items.append(&mut files);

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
    use crate::item::ItemKind;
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
        fs::write(folder.join("notes").join("todo.md"), "").unwrap();
        folder
    }

    fn roots(folder: &std::path::Path) -> Roots {
        Roots {
            projects: vec![folder.join("code")],
            files: vec![folder.join("notes")],
        }
    }

    #[test]
    fn scan_finds_projects_before_files() {
        let folder = temp_folder("scan_finds_projects_before_files");

        let result = scan(&roots(&folder));

        let names: Vec<&str> = result.items.iter().map(Item::name).collect();
        assert_eq!(names, ["app", "todo.md"]);
        assert!(result.warnings.is_empty());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_project_is_not_listed_twice() {
        let folder = temp_folder("a_project_is_not_listed_twice");
        let both = Roots {
            projects: vec![folder.join("code")],
            files: vec![folder.join("code")],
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
        assert_eq!(result.items.len(), 2);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn key_changes_with_the_folders() {
        let one = Roots {
            projects: vec![PathBuf::from("a")],
            files: vec![],
        };
        let other = Roots {
            projects: vec![],
            files: vec![PathBuf::from("a")],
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

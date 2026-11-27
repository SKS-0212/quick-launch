//! Walking the disks: finding projects, code files and ordinary files.

use crate::code::is_code;
use crate::item::{Item, ItemKind};
use crate::project::{Project, kind_from_names};
use std::fs::{self, DirEntry, FileType};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Folders that never hold anything worth finding (compared ignoring case).
const SKIP: &[&str] = &[
    "target",
    "node_modules",
    ".git",
    "appdata",
    "$recycle.bin",
    "system volume information",
    "windows",
    "windows.old",
    "program files",
    "program files (x86)",
    "programdata",
    "perflogs",
    "site-packages",
    "__pycache__",
    "venv",
    "anaconda3",
    "miniconda3",
    "msys64",
    "steamapps",
    "steamlibrary",
    "xboxgames",
];

/// Inside a project these hold build output or other people's code.
const BUILD_OUTPUT: &[&str] = &[
    "build",
    "dist",
    "out",
    "bin",
    "obj",
    "vendor",
    "pods",
    "generated",
    "coverage",
];

/// How many folder levels the file search goes down.
const MAX_DEPTH: usize = 6;
/// How many folder levels of one project are searched for code.
const CODE_DEPTH: usize = 10;
/// The most code files taken from one project, so no project crowds out others.
const FILES_PER_PROJECT: usize = 5_000;
/// The most code files kept that belong to no project.
const LOOSE_LIMIT: usize = 20_000;

// Windows marks files it wants out of sight with these.
const HIDDEN: u32 = 0x2;
const SYSTEM: u32 = 0x4;

/// Dot names are hidden by convention, and listed names are never useful.
fn is_ignored(entry: &DirEntry) -> bool {
    let name = entry.file_name();
    let name = name.to_string_lossy();
    if name.starts_with('.') || SKIP.iter().any(|skip| name.eq_ignore_ascii_case(skip)) {
        return true;
    }
    // On Windows this costs nothing: listing a folder already returned it.
    entry
        .metadata()
        .is_ok_and(|data| data.file_attributes() & (HIDDEN | SYSTEM) != 0)
}

/// True for an installed language kit. Its examples and tests look like
/// projects, but they are not the user's.
fn is_toolchain(dir: &Path, names: &[String]) -> bool {
    let has = |wanted: &str| names.iter().any(|name| name.eq_ignore_ascii_case(wanted));
    let tool = |path: &str| dir.join(path).is_file();

    (has("bin") && has("packages") && tool(r"bin\flutter.bat"))
        || (has("bin") && has("lib") && tool(r"bin\dart.exe"))
        || (has("bin") && has("src") && tool(r"bin\go.exe"))
        || (has("bin") && has("release") && tool(r"bin\javac.exe"))
        || (has("python.exe") && has("lib"))
        || (has("platform-tools") && has("platforms"))
}

/// How a search for projects should treat what it meets.
#[derive(Debug, Default)]
pub struct Rules {
    /// Searched inside even if they look like a project, such as a drive or the
    /// user's folder, where a stray `package.json` would hide everything.
    pub containers: Vec<PathBuf>,
    /// Folders that were already searched.
    pub done: Vec<PathBuf>,
    /// Code files outside projects are not collected on this drive...
    pub system_drive: Option<PathBuf>,
    /// ...except inside the user's own folder.
    pub home: Option<PathBuf>,
}

impl Rules {
    fn wants_loose_files(&self, dir: &Path) -> bool {
        let on_system = self
            .system_drive
            .as_ref()
            .is_some_and(|drive| dir.starts_with(drive));
        !on_system || self.home.as_ref().is_some_and(|home| dir.starts_with(home))
    }
}

#[derive(Debug, Default)]
pub struct Discovered {
    pub projects: Vec<Project>,
    /// Code files that belong to no project.
    pub loose: Vec<Item>,
}

/// Searches `dir` for projects. A project is not searched any further. Only a
/// problem with `dir` itself is an error; other folders are skipped quietly.
pub fn discover(dir: &Path, rules: &Rules, found: &mut Discovered) -> std::io::Result<()> {
    // The folder is listed once, and every question is answered from the list.
    let mut entries: Vec<(DirEntry, FileType)> = Vec::new();
    for entry in fs::read_dir(dir)?.flatten() {
        if let Ok(file_type) = entry.file_type() {
            entries.push((entry, file_type));
        }
    }
    let names: Vec<String> = entries
        .iter()
        .map(|(entry, _)| entry.file_name().to_string_lossy().into_owned())
        .collect();

    if !rules.containers.iter().any(|container| container == dir) {
        if is_toolchain(dir, &names) {
            return Ok(());
        }
        if let Some(kind) = kind_from_names(&names) {
            found.projects.push(Project::new(dir.to_path_buf(), kind));
            return Ok(());
        }
    }

    let wants_loose = rules.wants_loose_files(dir);
    for (entry, file_type) in entries {
        // A link is neither a file nor a folder here, so loops cannot happen.
        if file_type.is_dir() {
            let path = entry.path();
            if !is_ignored(&entry) && !rules.done.contains(&path) {
                let _ = discover(&path, rules, found);
            }
        } else if file_type.is_file() && wants_loose && found.loose.len() < LOOSE_LIMIT {
            let path = entry.path();
            if is_code(&path) && !is_ignored(&entry) {
                found.loose.push(Item::new(path, ItemKind::File));
            }
        }
    }
    Ok(())
}

/// Collects the code files of one project, until `found` holds `limit` items.
pub fn find_code(project: &Path, found: &mut Vec<Item>, limit: usize) {
    let limit = limit.min(found.len() + FILES_PER_PROJECT);
    walk_code(project, 1, found, limit);
}

fn walk_code(dir: &Path, depth: usize, found: &mut Vec<Item>, limit: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if found.len() >= limit {
            return;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if is_ignored(&entry) {
            continue;
        }
        let path = entry.path();
        if file_type.is_file() {
            if is_code(&path) {
                found.push(Item::new(path, ItemKind::File));
            }
        } else if file_type.is_dir() && depth < CODE_DEPTH {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !BUILD_OUTPUT.iter().any(|b| name.eq_ignore_ascii_case(b)) {
                walk_code(&path, depth + 1, found, limit);
            }
        }
    }
}

/// Collects the files and folders under `dir`, until `found` holds `limit` items.
pub fn find_files(dir: &Path, found: &mut Vec<Item>, limit: usize) -> std::io::Result<()> {
    walk(dir, 1, found, limit)
}

fn walk(dir: &Path, depth: usize, found: &mut Vec<Item>, limit: usize) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        if found.len() >= limit {
            break;
        }
        let Ok(entry) = entry else {
            continue;
        };
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if is_ignored(&entry) {
            continue;
        }

        if file_type.is_file() {
            found.push(Item::new(entry.path(), ItemKind::File));
        } else if file_type.is_dir() {
            let path = entry.path();
            found.push(Item::new(path.clone(), ItemKind::Folder));
            if depth < MAX_DEPTH {
                // One unreadable folder must not end the whole search.
                let _ = walk(&path, depth + 1, found, limit);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::ProjectKind;

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("quick-launch-test-{name}"));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }

        fn file(&self, relative: &str) {
            let full = self.path.join(relative);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(full, "").unwrap();
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    /// Runs the scanner on the temp folder and returns the projects it found.
    fn scan(dir: &TempDir) -> Vec<Project> {
        let mut found = Discovered::default();
        discover(&dir.path, &Rules::default(), &mut found).unwrap();
        found.projects
    }

    fn names(items: &[Item]) -> Vec<&str> {
        let mut names: Vec<&str> = items.iter().map(Item::name).collect();
        names.sort_unstable();
        names
    }

    #[test]
    fn finds_project_in_subfolder() {
        let dir = TempDir::new("finds_project_in_subfolder");
        dir.file("a/Cargo.toml");

        let found = scan(&dir);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name(), "a");
    }

    #[test]
    fn finds_root_when_it_is_a_project() {
        let dir = TempDir::new("finds_root_when_it_is_a_project");
        dir.file("Cargo.toml");

        let found = scan(&dir);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, dir.path);
    }

    #[test]
    fn a_container_is_searched_even_with_a_marker() {
        let dir = TempDir::new("a_container_is_searched_even_with_a_marker");
        dir.file("package.json");
        dir.file("app/Cargo.toml");
        let rules = Rules {
            containers: vec![dir.path.clone()],
            ..Rules::default()
        };

        let mut found = Discovered::default();
        discover(&dir.path, &rules, &mut found).unwrap();

        assert_eq!(found.projects.len(), 1);
        assert_eq!(found.projects[0].name(), "app");
    }

    #[test]
    fn finished_folders_are_not_searched_again() {
        let dir = TempDir::new("finished_folders_are_not_searched_again");
        dir.file("a/Cargo.toml");
        dir.file("b/Cargo.toml");
        let rules = Rules {
            done: vec![dir.path.join("a")],
            ..Rules::default()
        };

        let mut found = Discovered::default();
        discover(&dir.path, &rules, &mut found).unwrap();

        assert_eq!(found.projects.len(), 1);
        assert_eq!(found.projects[0].name(), "b");
    }

    #[test]
    fn does_not_descend_into_a_project() {
        let dir = TempDir::new("does_not_descend_into_a_project");
        dir.file("app/Cargo.toml");
        dir.file("app/inner/Cargo.toml");

        let found = scan(&dir);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name(), "app");
    }

    #[test]
    fn skips_a_flutter_kit_and_its_examples() {
        let dir = TempDir::new("skips_a_flutter_kit_and_its_examples");
        dir.file("sdk/bin/flutter.bat");
        dir.file("sdk/packages/core/pubspec.yaml");
        dir.file("sdk/examples/demo/pubspec.yaml");
        dir.file("mine/pubspec.yaml");

        let found = scan(&dir);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name(), "mine");
    }

    #[test]
    fn skips_hidden_folders() {
        let dir = TempDir::new("skips_hidden_folders");
        dir.file(".hidden/Cargo.toml");

        assert!(scan(&dir).is_empty());
    }

    #[test]
    fn skips_folders_windows_marks_as_hidden() {
        let dir = TempDir::new("skips_folders_windows_marks_as_hidden");
        dir.file("secret/Cargo.toml");
        let status = std::process::Command::new("attrib")
            .arg("+h")
            .arg(dir.path.join("secret"))
            .status()
            .unwrap();
        assert!(status.success());

        assert!(scan(&dir).is_empty());
    }

    #[test]
    fn skips_listed_folders() {
        let dir = TempDir::new("skips_listed_folders");
        dir.file("node_modules/pkg/package.json");
        dir.file("target/x/Cargo.toml");

        assert!(scan(&dir).is_empty());
    }

    #[test]
    fn skip_list_ignores_case() {
        let dir = TempDir::new("skip_list_ignores_case");
        dir.file("AppData/x/Cargo.toml");

        assert!(scan(&dir).is_empty());
    }

    #[test]
    fn detects_each_kind() {
        let dir = TempDir::new("detects_each_kind");
        dir.file("r/Cargo.toml");
        dir.file("f/pubspec.yaml");
        dir.file("n/package.json");

        let found = scan(&dir);

        assert_eq!(found.len(), 3);

        // Directory listing order is not guaranteed, so look each one up by name.
        let find = |name: &str| found.iter().find(|p| p.name() == name).unwrap();
        assert!(matches!(find("r").kind, ProjectKind::Rust));
        assert!(matches!(find("f").kind, ProjectKind::Flutter));
        assert!(matches!(find("n").kind, ProjectKind::Node));
    }

    #[test]
    fn collects_code_outside_projects() {
        let dir = TempDir::new("collects_code_outside_projects");
        dir.file("scripts/tool.py");
        dir.file("scripts/photo.png");
        dir.file("app/Cargo.toml");
        dir.file("app/main.rs");

        let mut found = Discovered::default();
        discover(&dir.path, &Rules::default(), &mut found).unwrap();

        // The project's own files are collected separately.
        assert_eq!(names(&found.loose), ["tool.py"]);
    }

    #[test]
    fn system_drive_keeps_only_the_users_loose_code() {
        let dir = TempDir::new("system_drive_keeps_only_the_users_loose_code");
        dir.file("me/mine.py");
        dir.file("other/theirs.py");
        let rules = Rules {
            system_drive: Some(dir.path.clone()),
            home: Some(dir.path.join("me")),
            ..Rules::default()
        };

        let mut found = Discovered::default();
        discover(&dir.path, &rules, &mut found).unwrap();

        assert_eq!(names(&found.loose), ["mine.py"]);
    }

    #[test]
    fn project_code_leaves_out_build_output() {
        let dir = TempDir::new("project_code_leaves_out_build_output");
        dir.file("src/main.rs");
        dir.file("target/debug/gen.rs");
        dir.file("build/out.js");
        dir.file("logo.png");

        let mut found = Vec::new();
        find_code(&dir.path, &mut found, 100);

        assert_eq!(names(&found), ["main.rs"]);
    }

    #[test]
    fn project_code_stops_at_the_limit() {
        let dir = TempDir::new("project_code_stops_at_the_limit");
        dir.file("a.rs");
        dir.file("b.rs");
        dir.file("c.rs");

        let mut found = Vec::new();
        find_code(&dir.path, &mut found, 2);

        assert_eq!(found.len(), 2);
    }

    #[test]
    fn file_search_lists_files_and_folders() {
        let dir = TempDir::new("file_search_lists_files_and_folders");
        dir.file("docs/notes.md");

        let mut found = Vec::new();
        find_files(&dir.path, &mut found, 100).unwrap();

        assert_eq!(names(&found), ["docs", "notes.md"]);
    }

    #[test]
    fn file_search_skips_hidden_and_listed_names() {
        let dir = TempDir::new("file_search_skips_hidden_and_listed_names");
        dir.file(".hidden/a.txt");
        dir.file("node_modules/b.txt");
        dir.file(".env");

        let mut found = Vec::new();
        find_files(&dir.path, &mut found, 100).unwrap();

        assert!(found.is_empty());
    }

    #[test]
    fn file_search_stops_at_the_limit() {
        let dir = TempDir::new("file_search_stops_at_the_limit");
        dir.file("a.txt");
        dir.file("b.txt");
        dir.file("c.txt");

        let mut found = Vec::new();
        find_files(&dir.path, &mut found, 2).unwrap();

        assert_eq!(found.len(), 2);
    }

    #[test]
    fn file_search_has_a_depth_limit() {
        let dir = TempDir::new("file_search_has_a_depth_limit");
        dir.file("1/2/3/4/5/6/7/deep.txt");

        let mut found = Vec::new();
        find_files(&dir.path, &mut found, 100).unwrap();

        assert!(found.iter().all(|item| item.name() != "deep.txt"));
    }

    #[test]
    fn missing_folder_is_an_error() {
        let dir = TempDir::new("missing_folder_is_an_error");
        let mut found = Discovered::default();

        let result = discover(&dir.path.join("nope"), &Rules::default(), &mut found);

        assert!(result.is_err());
    }
}

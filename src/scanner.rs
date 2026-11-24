use crate::project::{Project, detect_kind};
use std::fs;
use std::path::Path;

const SKIP: &[&str] = &["target", "node_modules", ".git", "appdata"];

pub fn find_projects(dir: &Path, found: &mut Vec<Project>) -> std::io::Result<()> {
    if let Some(kind) = detect_kind(dir) {
        found.push(Project::new(dir.to_path_buf(), kind));
        return Ok(());
    }

    for entry in fs::read_dir(dir)? {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();

        let Ok(file_type) = entry.file_type() else {
            continue;
        };

        if !file_type.is_dir() {
            continue;
        }

        let name = entry.file_name();
        let name = name.to_string_lossy();
        if SKIP.iter().any(|skip| name.eq_ignore_ascii_case(skip)) || name.starts_with('.') {
            continue;
        }

        if let Err(e) = find_projects(&path, found) {
            eprintln!("Warning: skipped {}: {e}", path.display());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::ProjectKind;
    use std::path::PathBuf;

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

    /// Runs the scanner on the temp folder and returns what it found.
    fn scan(dir: &TempDir) -> Vec<Project> {
        let mut found = Vec::new();
        find_projects(&dir.path, &mut found).unwrap();
        found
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
    fn does_not_descend_into_a_project() {
        let dir = TempDir::new("does_not_descend_into_a_project");
        dir.file("app/Cargo.toml");
        dir.file("app/inner/Cargo.toml");

        let found = scan(&dir);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name(), "app");
    }

    #[test]
    fn skips_hidden_folders() {
        let dir = TempDir::new("skips_hidden_folders");
        dir.file(".hidden/Cargo.toml");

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
    fn missing_folder_is_an_error() {
        let dir = TempDir::new("missing_folder_is_an_error");
        let mut found = Vec::new();

        let result = find_projects(&dir.path.join("nope"), &mut found);

        assert!(result.is_err());
    }
}

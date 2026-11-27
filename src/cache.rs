use crate::project::{Project, ProjectKind};
use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub fn to_text(root: &Path, projects: &[Project]) -> String {
    let mut text = format!("{}\n", root.display());
    for project in projects {
        text.push_str(&format!(
            "{}|{}\n",
            project.kind.label(),
            project.path.display()
        ));
    }
    text
}

pub fn from_text(text: &str, root: &Path) -> Option<Vec<Project>> {
    let mut lines = text.lines();
    let saved_root = lines.next()?;
    if Path::new(saved_root) != root {
        return None;
    }
    Some(lines.filter_map(parse_line).collect())
}

fn parse_line(line: &str) -> Option<Project> {
    let (kind, path) = line.split_once('|')?;
    let kind = ProjectKind::from_label(kind)?;
    if path.is_empty() {
        return None;
    }
    Some(Project::new(PathBuf::from(path), kind))
}

pub fn load(path: &Path, root: &Path) -> std::io::Result<Option<Vec<Project>>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(from_text(&text, root)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn save(path: &Path, root: &Path, project: &[Project]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, to_text(root, project))
}

pub fn cache_path() -> Option<PathBuf> {
    let appdata = env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join("quick-launch")
            .join("cache.txt"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(path: &str, kind: ProjectKind) -> Project {
        Project::new(PathBuf::from(path), kind)
    }

    #[test]
    fn empty_list_keeps_only_root() {
        let text = to_text(Path::new(r"D:\Code"), &[]);

        assert_eq!(text, "D:\\Code\n");
    }

    #[test]
    fn writes_one_line_per_project() {
        let projects = [project(r"D:\Code\app", ProjectKind::Rust)];

        let text = to_text(Path::new(r"D:\Code"), &projects);

        assert_eq!(text, "D:\\Code\nRust|D:\\Code\\app\n");
    }

    #[test]
    fn cache_round_trip() {
        let root = Path::new(r"D:\Code");
        let projects = vec![
            project(r"D:\Code\app", ProjectKind::Rust),
            project(r"D:\Code\site", ProjectKind::Node),
        ];

        let loaded = from_text(&to_text(root, &projects), root);

        assert_eq!(loaded, Some(projects));
    }

    #[test]
    fn different_root_gives_none() {
        let projects = [project(r"D:\Code\app", ProjectKind::Rust)];
        let text = to_text(Path::new(r"D:\Code"), &projects);

        assert_eq!(from_text(&text, Path::new(r"D:\Other")), None);
    }

    #[test]
    fn empty_text_gives_none() {
        assert_eq!(from_text("", Path::new(r"D:\Code")), None);
    }

    #[test]
    fn bad_lines_are_skipped() {
        let text = "D:\\Code\n\
                    garbage\n\
                    Python|x\n\
                    Rust|\n\
                    Rust|D:\\Code\\app\n";

        let loaded = from_text(text, Path::new(r"D:\Code"));

        assert_eq!(
            loaded,
            Some(vec![project(r"D:\Code\app", ProjectKind::Rust)])
        );
    }

    /// A file location inside a temporary folder that does not exist yet.
    fn temp_file(name: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!("quick-launch-cache-{name}"));
        let _ = fs::remove_dir_all(&folder);
        folder.join("cache.txt")
    }

    /// Removes the temporary folder that `temp_file` pointed into.
    fn clean_up(path: &Path) {
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn missing_cache_file_gives_none() {
        let path = temp_file("missing_cache_file_gives_none");

        let loaded = load(&path, Path::new(r"D:\Code")).unwrap();

        assert_eq!(loaded, None);
    }

    #[test]
    fn save_creates_missing_folder() {
        let path = temp_file("save_creates_missing_folder");

        save(&path, Path::new(r"D:\Code"), &[]).unwrap();

        assert!(path.exists());
        clean_up(&path);
    }

    #[test]
    fn save_then_load_keeps_projects() {
        let path = temp_file("save_then_load_keeps_projects");
        let root = Path::new(r"D:\Code");
        let projects = vec![project(r"D:\Code\app", ProjectKind::Rust)];
        save(&path, root, &projects).unwrap();

        let loaded = load(&path, root).unwrap();

        assert_eq!(loaded, Some(projects));
        clean_up(&path);
    }

    #[test]
    fn cache_for_other_root_is_ignored() {
        let path = temp_file("cache_for_other_root_is_ignored");
        let projects = [project(r"D:\Code\app", ProjectKind::Rust)];
        save(&path, Path::new(r"D:\Code"), &projects).unwrap();

        let loaded = load(&path, Path::new(r"D:\Other")).unwrap();

        assert_eq!(loaded, None);
        clean_up(&path);
    }

    #[test]
    fn folder_instead_of_cache_is_error() {
        let path = temp_file("folder_instead_of_cache_is_error");
        // A folder where the file should be cannot be read as text.
        fs::create_dir_all(&path).unwrap();

        assert!(load(&path, Path::new(r"D:\Code")).is_err());
        clean_up(&path);
    }

    #[test]
    fn path_keeps_spaces() {
        let root = Path::new(r"D:\My Code");
        let projects = vec![project(r"D:\My Code\my app", ProjectKind::Flutter)];

        let loaded = from_text(&to_text(root, &projects), root);

        assert_eq!(loaded, Some(projects));
    }
}

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub fn find_in(command: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    let path = Path::new(command);

    if path.is_absolute() {
        if path.is_file() {
            return Some(path.to_path_buf());
        }
        return None;
    }
    folders
        .iter()
        .map(|folder| folder.join(command))
        .find(|candidate| candidate.is_file())
}

/// Looks for `<root>\<any folder>\bin\<command>`. Many editors install this way,
/// with the version in the folder name, and never add themselves to `PATH`.
pub fn find_installed(command: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    for root in roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        let mut folders: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        // Newest version first, going by the folder name.
        folders.sort_by(|a, b| b.cmp(a));

        let found = folders
            .iter()
            .map(|folder| folder.join("bin").join(command))
            .find(|candidate| candidate.is_file());
        if found.is_some() {
            return found;
        }
    }
    None
}

fn install_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Programs"));
    }
    if let Some(programs) = env::var_os("ProgramFiles") {
        let programs = PathBuf::from(programs);
        roots.push(programs.join("JetBrains"));
        roots.push(programs.join("Android"));
        roots.push(programs);
    }
    roots
}

/// Finds a program: first on `PATH`, then in the usual install folders.
pub fn find(command: &str) -> Option<PathBuf> {
    let value = env::var_os("PATH").unwrap_or_default();
    let folders: Vec<PathBuf> = env::split_paths(&value).collect();
    find_in(command, &folders).or_else(|| find_installed(command, &install_roots()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_folder(name: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!("quick-launch-locate-{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn finds_the_newest_installed_version() {
        let root = temp_folder("finds_the_newest_installed_version");
        for version in ["Tool 2025.1", "Tool 2026.2"] {
            let bin = root.join(version).join("bin");
            fs::create_dir_all(&bin).unwrap();
            fs::write(bin.join("tool.exe"), "").unwrap();
        }

        let result = find_installed("tool.exe", std::slice::from_ref(&root));

        let newest = root.join("Tool 2026.2").join("bin").join("tool.exe");
        assert_eq!(result, Some(newest));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_install_folder_is_none() {
        let root = temp_folder("missing_install_folder_is_none");

        let result = find_installed("tool.exe", &[root.join("nothing")]);

        assert_eq!(result, None);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn finds_file_in_folder() {
        let folder = temp_folder("finds_file_in_folder");
        fs::write(folder.join("tool.exe"), "").unwrap();

        let result = find_in("tool.exe", std::slice::from_ref(&folder));

        assert_eq!(result, Some(folder.join("tool.exe")));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn first_folder_wins() {
        let first = temp_folder("first_folder_wins_a");
        let second = temp_folder("first_folder_wins_b");
        fs::write(first.join("tool.exe"), "").unwrap();
        fs::write(second.join("tool.exe"), "").unwrap();

        let result = find_in("tool.exe", &[first.clone(), second.clone()]);

        assert_eq!(result, Some(first.join("tool.exe")));
        let _ = fs::remove_dir_all(&first);
        let _ = fs::remove_dir_all(&second);
    }

    #[test]
    fn missing_command_is_none() {
        let folder = temp_folder("missing_command_is_none");

        let result = find_in("tool.exe", std::slice::from_ref(&folder));

        assert_eq!(result, None);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn folder_with_same_name_is_ignored() {
        let folder = temp_folder("folder_with_same_name_is_ignored");
        fs::create_dir(folder.join("tool.exe")).unwrap();

        let result = find_in("tool.exe", std::slice::from_ref(&folder));

        assert_eq!(result, None);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn full_path_that_exists_is_found() {
        let folder = temp_folder("full_path_that_exists_is_found");
        let file = folder.join("tool.exe");
        fs::write(&file, "").unwrap();

        let result = find_in(file.to_str().unwrap(), &[]);

        assert_eq!(result, Some(file));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn full_path_that_is_missing_is_none() {
        let folder = temp_folder("full_path_that_is_missing_is_none");
        let file = folder.join("tool.exe");

        let result = find_in(file.to_str().unwrap(), &[]);

        assert_eq!(result, None);
        let _ = fs::remove_dir_all(&folder);
    }
}

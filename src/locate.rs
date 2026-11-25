use std::env;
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

pub fn find(command: &str) -> Option<PathBuf> {
    let value = env::var_os("PATH")?;
    let folders: Vec<PathBuf> = env::split_paths(&value).collect();
    find_in(command, &folders)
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

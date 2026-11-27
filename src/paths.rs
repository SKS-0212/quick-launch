//! Where quick-launch keeps its files.

use crate::win;
use std::env;
use std::path::{Path, PathBuf};

/// The folder for settings, the search list and usage counts.
///
/// Normally `%APPDATA%\quick-launch`. A Microsoft Store app uses its package's
/// own folder instead: Windows may redirect what such an app writes elsewhere,
/// and then Notepad could not find the settings file.
pub fn data_dir() -> Option<PathBuf> {
    match win::package_family() {
        Some(family) => {
            let local = env::var_os("LOCALAPPDATA")?;
            Some(package_data_dir(Path::new(&local), &family))
        }
        None => {
            let appdata = env::var_os("APPDATA")?;
            Some(PathBuf::from(appdata).join("quick-launch"))
        }
    }
}

/// The folder Windows gives a package, and removes when it is uninstalled.
fn package_data_dir(local: &Path, family: &str) -> PathBuf {
    local.join("Packages").join(family).join("LocalState")
}

/// The user's profile folder, such as `C:\Users\Name`.
pub fn home_dir() -> Option<PathBuf> {
    env::var_os("USERPROFILE").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_keeps_its_files_in_its_own_folder() {
        let folder = package_data_dir(Path::new(r"C:\Local"), "Publisher.App_abc");

        assert_eq!(
            folder,
            PathBuf::from(r"C:\Local\Packages\Publisher.App_abc\LocalState")
        );
    }
}

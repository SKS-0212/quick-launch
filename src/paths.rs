//! Where quick-launch keeps its files.

use std::env;
use std::path::PathBuf;

/// `%APPDATA%\quick-launch`, the usual Windows place for a program's data.
pub fn data_dir() -> Option<PathBuf> {
    let appdata = env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("quick-launch"))
}

/// The user's profile folder, such as `C:\Users\Name`.
pub fn home_dir() -> Option<PathBuf> {
    env::var_os("USERPROFILE").map(PathBuf::from)
}

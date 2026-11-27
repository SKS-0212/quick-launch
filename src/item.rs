//! One searchable thing: a project, a folder or a file.

use crate::project::{Project, ProjectKind};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Project(ProjectKind),
    /// An installed editor or IDE.
    App,
    Folder,
    File,
}

impl ItemKind {
    /// The word used on screen and in the cache file.
    pub fn label(self) -> &'static str {
        match self {
            ItemKind::Project(kind) => kind.label(),
            ItemKind::App => "App",
            ItemKind::Folder => "Folder",
            ItemKind::File => "File",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "App" => Some(ItemKind::App),
            "Folder" => Some(ItemKind::Folder),
            "File" => Some(ItemKind::File),
            _ => ProjectKind::from_label(label).map(ItemKind::Project),
        }
    }

    /// Lower ranks come first when two results score the same.
    pub fn rank(self) -> u8 {
        match self {
            ItemKind::Project(_) => 0,
            ItemKind::App => 1,
            ItemKind::Folder => 2,
            ItemKind::File => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub path: PathBuf,
    pub kind: ItemKind,
    // Worked out once, because the search reads it on every key press.
    name: String,
}

impl Item {
    pub fn new(path: PathBuf, kind: ItemKind) -> Self {
        // An app is found through its shortcut, whose `.lnk` ending is noise.
        let shown = match kind {
            ItemKind::App => path.file_stem(),
            _ => path.file_name(),
        };
        let name = match shown {
            Some(name) => name.to_string_lossy().into_owned(),
            // A drive root such as `D:\` has no file name.
            None => path.display().to_string(),
        };
        Self { path, kind, name }
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

impl From<Project> for Item {
    fn from(project: Project) -> Self {
        Item::new(project.path, ItemKind::Project(project.kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_is_the_last_part_of_the_path() {
        let item = Item::new(PathBuf::from(r"D:\Code\app"), ItemKind::Folder);

        assert_eq!(item.name(), "app");
    }

    #[test]
    fn app_name_drops_the_shortcut_ending() {
        let item = Item::new(PathBuf::from(r"C:\Menu\Android Studio.lnk"), ItemKind::App);

        assert_eq!(item.name(), "Android Studio");
    }

    #[test]
    fn drive_root_uses_the_whole_path() {
        let item = Item::new(PathBuf::from(r"D:\"), ItemKind::Folder);

        assert_eq!(item.name(), r"D:\");
    }

    #[test]
    fn every_label_round_trips() {
        let mut kinds = vec![ItemKind::App, ItemKind::Folder, ItemKind::File];
        kinds.extend(ProjectKind::ALL.map(ItemKind::Project));

        for kind in kinds {
            assert_eq!(ItemKind::from_label(kind.label()), Some(kind));
        }
    }
}

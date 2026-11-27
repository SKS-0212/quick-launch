//! One searchable thing: a project, a folder or a file.

use crate::project::{Project, ProjectKind};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Project(ProjectKind),
    Folder,
    File,
}

impl ItemKind {
    /// The word used on screen and in the cache file.
    pub fn label(self) -> &'static str {
        match self {
            ItemKind::Project(kind) => kind.label(),
            ItemKind::Folder => "Folder",
            ItemKind::File => "File",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "Folder" => Some(ItemKind::Folder),
            "File" => Some(ItemKind::File),
            _ => ProjectKind::from_label(label).map(ItemKind::Project),
        }
    }

    /// Lower ranks come first when two results score the same.
    pub fn rank(self) -> u8 {
        match self {
            ItemKind::Project(_) => 0,
            ItemKind::Folder => 1,
            ItemKind::File => 2,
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
        let name = match path.file_name() {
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
    fn drive_root_uses_the_whole_path() {
        let item = Item::new(PathBuf::from(r"D:\"), ItemKind::Folder);

        assert_eq!(item.name(), r"D:\");
    }

    #[test]
    fn every_label_round_trips() {
        let mut kinds = vec![ItemKind::Folder, ItemKind::File];
        kinds.extend(ProjectKind::ALL.map(ItemKind::Project));

        for kind in kinds {
            assert_eq!(ItemKind::from_label(kind.label()), Some(kind));
        }
    }
}

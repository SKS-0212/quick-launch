use std::path::{Path, PathBuf};

const MARKERS: &[(&str, ProjectKind)] = &[
    ("Cargo.toml", ProjectKind::Rust),
    ("pubspec.yaml", ProjectKind::Flutter),
    ("package.json", ProjectKind::Node),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectKind {
    Rust,
    Flutter,
    Node,
}

#[derive(Debug)]
pub struct Project {
    pub path: PathBuf,
    pub kind: ProjectKind,
}

impl Project {
    pub fn new(path: PathBuf, kind: ProjectKind) -> Self {
        Self { path, kind }
    }

    pub fn name(&self) -> String {
        match self.path.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => String::from("?"),
        }
    }
}

pub fn detect_kind(dir: &Path) -> Option<ProjectKind> {
    for (file, kind) in MARKERS {
        if dir.join(file).exists() {
            return Some(*kind);
        }
    }
    None
}

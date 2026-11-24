use crate::Editor;
use std::path::{Path, PathBuf};

const MARKERS: &[(&str, ProjectKind)] = &[
    ("Cargo.toml", ProjectKind::Rust),
    ("pubspec.yaml", ProjectKind::Flutter),
    ("package.json", ProjectKind::Node),
];

const VS_CODE: Editor = Editor {
    name: "VS Code",
    command: "code.cmd",
};
const RUSTROVER: Editor = Editor {
    name: "RustRover",
    command: "rustrover.exe",
};
const ANDROID_STUDIO: Editor = Editor {
    name: "Android Studio",
    command: r"C:\Program Files\Android\Android Studio\bin\studio64.exe",
};

#[derive(Debug, Clone, Copy)]
pub enum ProjectKind {
    Rust,
    Flutter,
    Node,
}

impl ProjectKind {
    pub fn editors(self) -> &'static [Editor] {
        match self {
            ProjectKind::Rust => &[VS_CODE, RUSTROVER],
            ProjectKind::Flutter => &[VS_CODE, ANDROID_STUDIO],
            ProjectKind::Node => &[VS_CODE],
        }
    }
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

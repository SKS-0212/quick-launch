//! What counts as a coding project.

use std::path::PathBuf;

/// A folder holding one of these files is a project. Earlier lines win, so a
/// Flutter app that also has a `package.json` is still Flutter.
const MARKERS: &[(&str, ProjectKind)] = &[
    ("Cargo.toml", ProjectKind::Rust),
    ("pubspec.yaml", ProjectKind::Flutter),
    ("go.mod", ProjectKind::Go),
    ("pom.xml", ProjectKind::Java),
    ("build.gradle", ProjectKind::Java),
    ("build.gradle.kts", ProjectKind::Java),
    ("settings.gradle", ProjectKind::Java),
    ("settings.gradle.kts", ProjectKind::Java),
    ("package.json", ProjectKind::Node),
    ("pyproject.toml", ProjectKind::Python),
    ("requirements.txt", ProjectKind::Python),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectKind {
    Rust,
    Flutter,
    Node,
    Python,
    Java,
    Go,
}

impl ProjectKind {
    /// Every kind, so tests cannot forget one.
    #[cfg(test)]
    pub const ALL: [ProjectKind; 6] = [
        ProjectKind::Rust,
        ProjectKind::Flutter,
        ProjectKind::Node,
        ProjectKind::Python,
        ProjectKind::Java,
        ProjectKind::Go,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ProjectKind::Rust => "Rust",
            ProjectKind::Flutter => "Flutter",
            ProjectKind::Node => "Node",
            ProjectKind::Python => "Python",
            ProjectKind::Java => "Java",
            ProjectKind::Go => "Go",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "Rust" => Some(ProjectKind::Rust),
            "Flutter" => Some(ProjectKind::Flutter),
            "Node" => Some(ProjectKind::Node),
            "Python" => Some(ProjectKind::Python),
            "Java" => Some(ProjectKind::Java),
            "Go" => Some(ProjectKind::Go),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Project {
    pub path: PathBuf,
    pub kind: ProjectKind,
}

impl Project {
    pub fn new(path: PathBuf, kind: ProjectKind) -> Self {
        Self { path, kind }
    }

    #[cfg(test)]
    pub fn name(&self) -> String {
        match self.path.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => String::from("?"),
        }
    }
}

/// The kind of project a folder is, judging by the names of what it holds.
/// Windows ignores case in file names, so this does too.
pub fn kind_from_names(names: &[String]) -> Option<ProjectKind> {
    MARKERS
        .iter()
        .find(|(file, _)| names.iter().any(|name| name.eq_ignore_ascii_case(file)))
        .map(|(_, kind)| *kind)
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn label_round_trip() {
        for kind in ProjectKind::ALL {
            assert_eq!(ProjectKind::from_label(kind.label()), Some(kind))
        }
    }

    #[test]
    fn earlier_markers_win_whatever_the_case() {
        let names = ["Package.JSON".to_string(), "PUBSPEC.yaml".to_string()];

        assert_eq!(kind_from_names(&names), Some(ProjectKind::Flutter));
        assert_eq!(kind_from_names(&["readme.md".to_string()]), None);
    }

    #[test]
    fn every_kind_has_a_marker_file() {
        for kind in ProjectKind::ALL {
            assert!(MARKERS.iter().any(|(_, marked)| *marked == kind));
        }
    }
}

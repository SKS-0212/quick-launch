//! Which files count as code, and which kind of project each type belongs to.

use crate::project::ProjectKind;
use std::path::Path;

const EXTENSIONS: &[&str] = &[
    "rs", "dart", "js", "mjs", "cjs", "ts", "jsx", "tsx", "py", "java", "kt", "kts", "go", "c",
    "h", "cpp", "hpp", "cc", "cs", "swift", "rb", "php", "lua", "sql", "sh", "ps1", "bat", "cmd",
    "html", "css", "scss", "vue", "svelte", "toml", "yaml", "yml", "json", "md", "gradle",
];

/// Windows or a language tool may run these on a double click, so quick-launch
/// never opens them that way.
const RUNNABLE: &[&str] = &[
    "bat", "cmd", "ps1", "py", "js", "sh", "rb", "php", "lua", "go",
];

/// Files that tools write. Nobody searches for them, and there are many.
const GENERATED: &[&str] = &[
    ".g.dart",
    ".freezed.dart",
    ".min.js",
    ".min.css",
    "-lock.json",
];

/// The file type in lower case, without the dot.
pub fn extension(path: &Path) -> String {
    path.extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

pub fn is_code(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if GENERATED.iter().any(|ending| name.ends_with(ending)) {
        return false;
    }
    matches!(name.as_str(), "dockerfile" | "makefile")
        || EXTENSIONS.contains(&extension(path).as_str())
}

pub fn is_runnable(extension: &str) -> bool {
    RUNNABLE.contains(&extension)
}

/// The kind of project a file type usually belongs to.
pub fn project_kind(extension: &str) -> Option<ProjectKind> {
    match extension {
        "rs" => Some(ProjectKind::Rust),
        "dart" => Some(ProjectKind::Flutter),
        "js" | "mjs" | "cjs" | "ts" | "jsx" | "tsx" => Some(ProjectKind::Node),
        "py" => Some(ProjectKind::Python),
        "java" | "kt" | "kts" | "gradle" => Some(ProjectKind::Java),
        "go" => Some(ProjectKind::Go),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_files_are_code() {
        for name in ["main.rs", "App.TSX", "Dockerfile", "notes.md"] {
            assert!(is_code(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn other_files_are_not_code() {
        for name in ["photo.png", "setup.exe", "report.pdf", "LICENSE"] {
            assert!(!is_code(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn generated_files_are_left_out() {
        for name in ["user.g.dart", "app.min.js", "package-lock.json"] {
            assert!(!is_code(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn file_type_picks_a_project_kind() {
        assert_eq!(project_kind("dart"), Some(ProjectKind::Flutter));
        assert_eq!(project_kind("md"), None);
    }

    #[test]
    fn scripts_are_runnable() {
        assert!(is_runnable("ps1"));
        assert!(!is_runnable("rs"));
    }
}

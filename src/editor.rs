use crate::config::EditorEntry;
use crate::project::ProjectKind;

#[derive(Debug, Clone, PartialEq)]
pub struct Editor {
    pub name: String,
    pub command: String,
}

impl Editor {
    pub fn new(name: &str, command: &str) -> Self {
        Self {
            name: name.to_string(),
            command: command.to_string(),
        }
    }
}

pub fn vs_code() -> Editor {
    Editor::new("VS Code", "code.cmd")
}

fn rustrover() -> Editor {
    Editor::new("RustRover", "rustrover.exe")
}

fn android_studio() -> Editor {
    Editor::new(
        "Android Studio",
        r"C:\Program Files\Android\Android Studio\bin\studio64.exe",
    )
}

fn intellij() -> Editor {
    Editor::new("IntelliJ IDEA", "idea64.exe")
}

fn pycharm() -> Editor {
    Editor::new("PyCharm", "pycharm64.exe")
}

fn goland() -> Editor {
    Editor::new("GoLand", "goland64.exe")
}

pub fn editors_for(kind: ProjectKind) -> Vec<Editor> {
    match kind {
        ProjectKind::Rust => vec![vs_code(), rustrover()],
        ProjectKind::Flutter => vec![vs_code(), android_studio()],
        ProjectKind::Node => vec![vs_code()],
        ProjectKind::Python => vec![vs_code(), pycharm()],
        ProjectKind::Java => vec![vs_code(), intellij(), android_studio()],
        ProjectKind::Go => vec![vs_code(), goland()],
    }
}

pub fn all_editors(kind: ProjectKind, custom: &[EditorEntry]) -> Vec<Editor> {
    let mut editors = editors_for(kind);

    for entry in custom.iter().filter(|entry| entry.kind == kind) {
        match editors.iter_mut().find(|editor| editor.name == entry.name) {
            Some(existing) => existing.command = entry.command.clone(),
            None => editors.push(Editor::new(&entry.name, &entry.command)),
        }
    }
    editors
}

pub fn installed(editors: &[Editor], exists: impl Fn(&str) -> bool) -> Vec<Editor> {
    editors
        .iter()
        .filter(|editor| exists(&editor.command))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(kind: ProjectKind, name: &str, command: &str) -> EditorEntry {
        EditorEntry {
            kind,
            name: name.to_string(),
            command: command.to_string(),
        }
    }
    #[test]
    fn every_kind_has_at_least_one_editor() {
        for kind in ProjectKind::ALL {
            assert!(!editors_for(kind).is_empty());
        }
    }

    #[test]
    fn editor_commands_are_not_empty() {
        for kind in ProjectKind::ALL {
            for editor in editors_for(kind) {
                assert!(!editor.command.is_empty());
                assert!(!editor.name.is_empty());
            }
        }
    }

    #[test]
    fn installed_keeps_only_found_editors() {
        let result = installed(&editors_for(ProjectKind::Rust), |command| {
            command == "rustrover.exe"
        });

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].name, "RustRover");
    }

    #[test]
    fn installed_keeps_order() {
        let defaults = editors_for(ProjectKind::Rust);

        let result = installed(&defaults, |_| true);

        assert_eq!(result.len(), defaults.len());
        assert_eq!(result[0].name, "VS Code");
        assert_eq!(result[1].name, "RustRover");
    }

    #[test]
    fn nothing_found_gives_empty_list() {
        let result = installed(&editors_for(ProjectKind::Rust), |_| false);

        assert!(result.is_empty());
    }

    #[test]
    fn no_custom_editors_gives_builtins() {
        let result = all_editors(ProjectKind::Rust, &[]);

        assert_eq!(result.len(), 2);
    }

    #[test]
    fn custom_editor_is_added_last() {
        let custom = [entry(ProjectKind::Rust, "Zed", "zed.exe")];

        let result = all_editors(ProjectKind::Rust, &custom);

        assert_eq!(result.len(), 3);
        assert_eq!(result[2].name, "Zed");
        assert_eq!(result[2].command, "zed.exe");
    }

    #[test]
    fn custom_editor_only_for_its_kind() {
        let custom = [entry(ProjectKind::Rust, "Zed", "zed.exe")];

        let result = all_editors(ProjectKind::Node, &custom);

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].name, "VS Code");
    }

    #[test]
    fn custom_editor_replaces_same_name() {
        let custom = [entry(ProjectKind::Rust, "VS Code", "other.exe")];

        let result = all_editors(ProjectKind::Rust, &custom);

        assert_eq!(result.len(), 2);
        assert_eq!(result[0].name, "VS Code");
        assert_eq!(result[0].command, "other.exe");
    }
}

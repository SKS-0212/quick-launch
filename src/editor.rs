use crate::project::{Project, ProjectKind};
use std::process::Command;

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
pub struct Editor {
    pub name: &'static str,
    pub command: &'static str,
}

pub fn open(project: &Project, editor: &Editor) -> std::io::Result<()> {
    Command::new(editor.command).arg(&project.path).spawn()?;
    Ok(())
}

pub fn editors_for(kind: ProjectKind) -> &'static [Editor] {
    match kind {
        ProjectKind::Rust => &[VS_CODE, RUSTROVER],
        ProjectKind::Flutter => &[VS_CODE, ANDROID_STUDIO],
        ProjectKind::Node => &[VS_CODE],
    }
}

pub fn installed(editors: &[Editor], exists: impl Fn(&str) -> bool) -> Vec<Editor> {
    editors
        .iter()
        .copied()
        .filter(|editor| exists(editor.command))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_at_least_one_editor() {
        let kinds = [ProjectKind::Rust, ProjectKind::Flutter, ProjectKind::Node];
        for kind in kinds {
            assert!(!editors_for(kind).is_empty());
        }
    }

    #[test]
    fn editor_commands_are_not_empty() {
        for kind in [ProjectKind::Rust, ProjectKind::Flutter, ProjectKind::Node] {
            for editor in editors_for(kind) {
                assert!(!editor.command.is_empty());
                assert!(!editor.name.is_empty());
            }
        }
    }

    #[test]
    fn installed_keeps_only_found_editors() {
        let result = installed(editors_for(ProjectKind::Rust), |command| {
            command == "rustrover.exe"
        });

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].name, "RustRover");
    }

    #[test]
    fn installed_keeps_order() {
        let defaults = editors_for(ProjectKind::Rust);

        let result = installed(defaults, |_| true);

        assert_eq!(result.len(), defaults.len());
        assert_eq!(result[0].name, "VS Code");
        assert_eq!(result[1].name, "RustRover");
    }

    #[test]
    fn nothing_found_gives_empty_list() {
        let result = installed(editors_for(ProjectKind::Rust), |_| false);

        assert!(result.is_empty());
    }
}

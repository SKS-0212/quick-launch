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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::ProjectKind;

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
}

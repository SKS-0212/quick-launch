//! The ways one item can be opened, and opening it.

use crate::code;
use crate::config::Config;
use crate::editor::{Editor, all_editors, installed, vs_code};
use crate::item::{Item, ItemKind};
use crate::locate::find;
use crate::usage::Usage;
use crate::win;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

/// Windows flag: start the program without a console window.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, PartialEq)]
pub enum Opener {
    /// A particular program.
    Editor(Editor),
    /// Whatever Windows uses for it. For a folder that is File Explorer.
    Default,
    /// Open the containing folder with the item selected.
    Reveal,
}

impl Opener {
    pub fn label(&self, kind: ItemKind) -> &str {
        match self {
            Opener::Editor(editor) => &editor.name,
            Opener::Default if kind == ItemKind::File => "Default app",
            Opener::Default if kind == ItemKind::App => "Open",
            Opener::Default => "File Explorer",
            Opener::Reveal => "Show in folder",
        }
    }
}

/// Every way to open `item`, the preferred one first. `exists` says whether a
/// program is installed, so tests do not depend on the PC they run on.
pub fn openers(
    item: &Item,
    config: &Config,
    usage: &Usage,
    exists: impl Fn(&str) -> bool,
) -> Vec<Opener> {
    match item.kind {
        ItemKind::Project(kind) => {
            let found = installed(&all_editors(kind, &config.editors), exists);
            let mut list: Vec<Opener> = usage
                .sorted(kind, &found)
                .into_iter()
                .map(Opener::Editor)
                .collect();
            list.push(Opener::Default);
            list
        }
        ItemKind::Folder => {
            let mut list = vec![Opener::Default];
            list.extend(
                installed(&[vs_code()], exists)
                    .into_iter()
                    .map(Opener::Editor),
            );
            list
        }
        ItemKind::App => vec![Opener::Default],
        ItemKind::File => file_openers(item, config, usage, exists),
    }
}

fn file_openers(
    item: &Item,
    config: &Config,
    usage: &Usage,
    exists: impl Fn(&str) -> bool,
) -> Vec<Opener> {
    let extension = code::extension(&item.path);
    // Programs the user chose for this file type come first.
    let mut list: Vec<Opener> = config
        .tools
        .iter()
        .filter(|tool| tool.extension == extension && exists(&tool.command))
        .map(|tool| {
            let name = Path::new(&tool.command)
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| tool.command.clone());
            Opener::Editor(Editor::new(&name, &tool.command))
        })
        .collect();

    if !code::is_code(&item.path) {
        list.push(Opener::Default);
        list.push(Opener::Reveal);
        return list;
    }

    // Code opens in an editor: the ones for its language, or VS Code.
    let editors = match code::project_kind(&extension) {
        Some(kind) => usage.sorted(
            kind,
            &installed(&all_editors(kind, &config.editors), &exists),
        ),
        None => installed(&[vs_code()], &exists),
    };
    list.extend(editors.into_iter().map(Opener::Editor));
    // Notepad is part of Windows, so there is always a safe way to read code.
    if list.is_empty() {
        list.push(Opener::Editor(Editor::new("Notepad", "notepad.exe")));
    }
    list.push(Opener::Reveal);
    // The "default app" for a script is often to run it, which is never offered.
    if !code::is_runnable(&extension) {
        list.push(Opener::Default);
    }
    list
}

/// Starts `editor` with `path` as its argument.
fn run(editor: &Editor, path: &Path) -> std::io::Result<()> {
    let program = find(&editor.command).unwrap_or_else(|| editor.command.clone().into());
    let is_script = program.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("cmd") || extension.eq_ignore_ascii_case("bat")
    });

    let mut command = Command::new(&program);
    command.arg(path);
    // `code.cmd` is a script, and would flash a black console window.
    if is_script {
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.spawn()?;
    Ok(())
}

pub fn open(path: &Path, opener: &Opener) -> std::io::Result<()> {
    match opener {
        Opener::Editor(editor) => run(editor, path),
        Opener::Default => win::shell_open(path),
        Opener::Reveal => {
            // Explorer wants exactly this shape, so the quoting is done by hand.
            Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{}\"", path.display()))
                .spawn()?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::parse_config;
    use crate::project::ProjectKind;
    use std::path::PathBuf;

    fn item(path: &str, kind: ItemKind) -> Item {
        Item::new(PathBuf::from(path), kind)
    }

    fn labels(openers: &[Opener], kind: ItemKind) -> Vec<&str> {
        openers.iter().map(|opener| opener.label(kind)).collect()
    }

    #[test]
    fn project_offers_editors_then_explorer() {
        let kind = ItemKind::Project(ProjectKind::Rust);

        let list = openers(
            &item("app", kind),
            &Config::default(),
            &Usage::default(),
            |_| true,
        );

        assert_eq!(
            labels(&list, kind),
            ["VS Code", "RustRover", "File Explorer"]
        );
    }

    #[test]
    fn most_used_editor_comes_first() {
        let kind = ItemKind::Project(ProjectKind::Rust);
        let mut usage = Usage::default();
        usage.record(ProjectKind::Rust, "RustRover");

        let list = openers(&item("app", kind), &Config::default(), &usage, |_| true);

        assert_eq!(list[0].label(kind), "RustRover");
    }

    #[test]
    fn project_without_editors_can_still_open() {
        let kind = ItemKind::Project(ProjectKind::Go);

        let list = openers(
            &item("app", kind),
            &Config::default(),
            &Usage::default(),
            |_| false,
        );

        assert_eq!(list, [Opener::Default]);
    }

    #[test]
    fn folder_opens_in_explorer_first() {
        let list = openers(
            &item("docs", ItemKind::Folder),
            &Config::default(),
            &Usage::default(),
            |_| true,
        );

        assert_eq!(
            labels(&list, ItemKind::Folder),
            ["File Explorer", "VS Code"]
        );
    }

    #[test]
    fn chosen_tool_comes_first_for_its_file_type() {
        let (config, _) = parse_config(r"open|.pdf|C:\Tools\reader.exe");
        let file = item("Notes.PDF", ItemKind::File);

        let list = openers(&file, &config, &Usage::default(), |_| true);

        assert_eq!(
            labels(&list, ItemKind::File),
            ["reader", "Default app", "Show in folder"]
        );
    }

    #[test]
    fn code_opens_in_an_editor_first() {
        let file = item("main.rs", ItemKind::File);

        let list = openers(&file, &Config::default(), &Usage::default(), |_| true);

        assert_eq!(
            labels(&list, ItemKind::File),
            ["VS Code", "RustRover", "Show in folder", "Default app"]
        );
    }

    #[test]
    fn a_script_is_never_run_by_opening_it() {
        for name in ["setup.ps1", "run.bat", "tool.py"] {
            let file = item(name, ItemKind::File);

            let list = openers(&file, &Config::default(), &Usage::default(), |_| false);

            assert_eq!(
                labels(&list, ItemKind::File),
                ["Notepad", "Show in folder"],
                "{name}"
            );
        }
    }

    #[test]
    fn an_editor_just_opens() {
        let app = item("RustRover.lnk", ItemKind::App);

        let list = openers(&app, &Config::default(), &Usage::default(), |_| true);

        assert_eq!(labels(&list, ItemKind::App), ["Open"]);
    }

    #[test]
    fn tool_for_another_type_is_not_offered() {
        let (config, _) = parse_config("open|.md|editor.exe");
        let file = item("photo.png", ItemKind::File);

        let list = openers(&file, &config, &Usage::default(), |_| true);

        assert_eq!(list, [Opener::Default, Opener::Reveal]);
    }
}

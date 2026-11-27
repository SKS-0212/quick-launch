//! The installed editors and IDEs, found through their Start menu shortcuts.
//! A shortcut exists wherever the program was installed, so no path is guessed.

use crate::item::{Item, ItemKind};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Shortcut names start with one of these (compared ignoring case).
const IDES: &[&str] = &[
    "android studio",
    "antigravity",
    "apache netbeans",
    "arduino ide",
    "clion",
    "code::blocks",
    "cursor",
    "datagrip",
    "dev-c++",
    "eclipse",
    "goland",
    "intellij idea",
    "jetbrains toolbox",
    "kiro",
    "netbeans",
    "notepad++",
    "phpstorm",
    "pycharm",
    "qt creator",
    "rider",
    "rstudio",
    "rubymine",
    "rustrover",
    "spyder",
    "sublime text",
    "thonny",
    "trae",
    "visual studio",
    "vscodium",
    "webstorm",
    "windsurf",
    "zed",
];

/// Shortcuts that come with an editor but do not open it.
const NOT_AN_IDE: &[&str] = &["uninstall", "installer", "help", "reset", "readme"];

fn is_ide(name: &str) -> bool {
    let name = name.to_lowercase();
    if NOT_AN_IDE.iter().any(|word| name.contains(word)) {
        return false;
    }
    IDES.iter().any(|ide| {
        // The name must end after the match, or continue with a new word.
        name.strip_prefix(ide)
            .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    })
}

/// The Start menu of all users and of this user.
pub fn start_menu_folders() -> Vec<PathBuf> {
    ["ProgramData", "APPDATA"]
        .iter()
        .filter_map(env::var_os)
        .map(|base| PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs"))
        .collect()
}

fn walk(folder: &Path, depth: usize, found: &mut Vec<Item>) {
    // A missing or unreadable menu folder simply has no editors in it.
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth < 4 {
                walk(&path, depth + 1, found);
            }
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
        {
            let item = Item::new(path, ItemKind::App);
            if is_ide(item.name()) {
                found.push(item);
            }
        }
    }
}

/// One entry for each editor, even if both menus have a shortcut for it.
pub fn find_ides(folders: &[PathBuf]) -> Vec<Item> {
    let mut found = Vec::new();
    for folder in folders {
        walk(folder, 1, &mut found);
    }
    let mut seen = HashSet::new();
    found.retain(|item| seen.insert(item.name().to_lowercase()));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_editors() {
        for name in [
            "Visual Studio Code",
            "Visual Studio",
            "IntelliJ IDEA 2026.2.3",
            "RustRover 2026.2.3",
            "Notepad++",
            "Zed",
        ] {
            assert!(is_ide(name), "{name}");
        }
    }

    #[test]
    fn ignores_other_shortcuts() {
        for name in [
            "Visual Studio Installer",
            "Uninstall Cursor",
            "Zedge",
            "Calculator",
        ] {
            assert!(!is_ide(name), "{name}");
        }
    }

    #[test]
    fn finds_each_editor_once() {
        let root = env::temp_dir().join("quick-launch-apps-finds_each_editor_once");
        let _ = fs::remove_dir_all(&root);
        for menu in ["all", "mine"] {
            let folder = root.join(menu).join("Tools");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("Android Studio.lnk"), "").unwrap();
            fs::write(folder.join("Calculator.lnk"), "").unwrap();
        }

        let found = find_ides(&[root.join("all"), root.join("mine"), root.join("none")]);

        let names: Vec<&str> = found.iter().map(Item::name).collect();
        assert_eq!(names, ["Android Studio"]);
        let _ = fs::remove_dir_all(&root);
    }
}

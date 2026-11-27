//! The saved list of search results, so the window has something to show at once.
//!
//! The first line is a key that describes what was scanned. Every other line is
//! one item, written as `kind|path`.

use crate::item::{Item, ItemKind};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub fn to_text(key: &str, items: &[Item]) -> String {
    let mut text = format!("{key}\n");
    for item in items {
        text.push_str(&format!("{}|{}\n", item.kind.label(), item.path.display()));
    }
    text
}

/// `None` means the cache cannot be used: it is empty, or it was made for
/// different folders.
pub fn from_text(text: &str, key: &str) -> Option<Vec<Item>> {
    let mut lines = text.lines();
    if lines.next()? != key {
        return None;
    }
    Some(lines.filter_map(parse_line).collect())
}

fn parse_line(line: &str) -> Option<Item> {
    let (kind, path) = line.split_once('|')?;
    let kind = ItemKind::from_label(kind)?;
    if path.is_empty() {
        return None;
    }
    Some(Item::new(PathBuf::from(path), kind))
}

pub fn load(path: &Path, key: &str) -> std::io::Result<Option<Vec<Item>>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(from_text(&text, key)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Writes to a second file first and then renames it, so that closing the
/// program halfway through never leaves a half written cache.
pub fn save(path: &Path, key: &str, items: &[Item]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let unfinished = path.with_extension("tmp");
    fs::write(&unfinished, to_text(key, items))?;
    fs::rename(&unfinished, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::ProjectKind;

    const KEY: &str = r"D:\Code";

    fn item(path: &str, kind: ItemKind) -> Item {
        Item::new(PathBuf::from(path), kind)
    }

    fn rust(path: &str) -> Item {
        item(path, ItemKind::Project(ProjectKind::Rust))
    }

    #[test]
    fn empty_list_keeps_only_the_key() {
        assert_eq!(to_text(KEY, &[]), "D:\\Code\n");
    }

    #[test]
    fn writes_one_line_per_item() {
        let text = to_text(KEY, &[rust(r"D:\Code\app")]);

        assert_eq!(text, "D:\\Code\nRust|D:\\Code\\app\n");
    }

    #[test]
    fn round_trip_keeps_every_kind() {
        let items = vec![
            rust(r"D:\Code\app"),
            item(r"D:\Code\docs", ItemKind::Folder),
            item(r"D:\Code\my notes.md", ItemKind::File),
        ];

        assert_eq!(from_text(&to_text(KEY, &items), KEY), Some(items));
    }

    #[test]
    fn different_key_gives_none() {
        let text = to_text(KEY, &[rust(r"D:\Code\app")]);

        assert_eq!(from_text(&text, r"D:\Other"), None);
    }

    #[test]
    fn empty_text_gives_none() {
        assert_eq!(from_text("", KEY), None);
    }

    #[test]
    fn bad_lines_are_skipped() {
        let text = "D:\\Code\ngarbage\nCobol|x\nRust|\nRust|D:\\Code\\app\n";

        assert_eq!(from_text(text, KEY), Some(vec![rust(r"D:\Code\app")]));
    }

    /// A file location inside a temporary folder that does not exist yet.
    fn temp_file(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("quick-launch-cache-{name}"));
        let _ = fs::remove_dir_all(&folder);
        folder.join("cache.txt")
    }

    /// Removes the temporary folder that `temp_file` pointed into.
    fn clean_up(path: &Path) {
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn missing_cache_file_gives_none() {
        let path = temp_file("missing_cache_file_gives_none");

        assert_eq!(load(&path, KEY).unwrap(), None);
    }

    #[test]
    fn save_then_load_keeps_items() {
        let path = temp_file("save_then_load_keeps_items");
        let items = vec![rust(r"D:\Code\app")];

        save(&path, KEY, &items).unwrap();

        assert_eq!(load(&path, KEY).unwrap(), Some(items));
        clean_up(&path);
    }

    #[test]
    fn saving_twice_replaces_the_file() {
        let path = temp_file("saving_twice_replaces_the_file");
        save(&path, KEY, &[rust(r"D:\Code\old")]).unwrap();

        save(&path, KEY, &[rust(r"D:\Code\new")]).unwrap();

        let loaded = load(&path, KEY).unwrap();
        assert_eq!(loaded, Some(vec![rust(r"D:\Code\new")]));
        clean_up(&path);
    }

    #[test]
    fn folder_instead_of_cache_is_error() {
        let path = temp_file("folder_instead_of_cache_is_error");
        // A folder where the file should be cannot be read as text.
        fs::create_dir_all(&path).unwrap();

        assert!(load(&path, KEY).is_err());
        clean_up(&path);
    }
}

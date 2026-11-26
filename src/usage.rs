use crate::editor::Editor;
use crate::project::ProjectKind;
use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::{env, fs};

#[derive(Default)]
pub struct Usage {
    counts: HashMap<(ProjectKind, String), u32>,
}

impl Usage {
    pub fn record(&mut self, kind: ProjectKind, editor: &str) {
        *self.counts.entry((kind, editor.to_string())).or_insert(0) += 1;
    }

    pub fn count(&self, kind: ProjectKind, editor: &str) -> u32 {
        self.counts
            .get(&(kind, editor.to_string()))
            .copied()
            .unwrap_or(0)
    }

    pub fn sorted(&self, kind: ProjectKind, editors: &[Editor]) -> Vec<Editor> {
        let mut list = editors.to_vec();
        list.sort_by_key(|e| std::cmp::Reverse(self.count(kind, &e.name)));
        list
    }

    pub fn to_text(&self) -> String {
        let mut lines: Vec<String> = self
            .counts
            .iter()
            .map(|((kind, editor), count)| format!("{}|{editor}|{count}\n", kind.label()))
            .collect();
        lines.sort();
        lines.concat()
    }

    pub fn from_text(text: &str) -> Self {
        let mut usage = Usage::default();

        for line in text.lines() {
            let mut parts = line.split('|');
            let (Some(kind), Some(editor), Some(count)) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let (Some(kind), Ok(count)) = (ProjectKind::from_label(kind), count.parse::<u32>())
            else {
                continue;
            };
            usage.counts.insert((kind, editor.to_string()), count);
        }
        usage
    }

    pub fn load(path: &Path) -> std::io::Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => Ok(Usage::from_text(&text)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Usage::default()),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, self.to_text())
    }
}

pub fn default_path() -> Option<PathBuf> {
    let appdata = env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join("quick-launch")
            .join("usage.txt"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::editors_for;
    fn temp_file(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("quick-launch-usage-{name}"));
        let _ = std::fs::remove_dir_all(&folder);
        folder.join("usage.txt")
    }

    #[test]
    fn new_usage_has_zero_counts() {
        assert_eq!(Usage::default().count(ProjectKind::Rust, "VS Code"), 0);
    }

    #[test]
    fn record_increases_count() {
        let mut usage = Usage::default();
        usage.record(ProjectKind::Rust, "VS Code");
        usage.record(ProjectKind::Rust, "VS Code");

        assert_eq!(usage.count(ProjectKind::Rust, "VS Code"), 2);
    }

    #[test]
    fn counts_are_per_kind() {
        let mut usage = Usage::default();
        usage.record(ProjectKind::Rust, "VS Code");

        assert_eq!(usage.count(ProjectKind::Rust, "VS Code"), 1);
        assert_eq!(usage.count(ProjectKind::Flutter, "VS Code"), 0);
    }

    #[test]
    fn counts_are_per_editor() {
        let mut usage = Usage::default();
        usage.record(ProjectKind::Rust, "RustRover");

        assert_eq!(usage.count(ProjectKind::Rust, "RustRover"), 1);
        assert_eq!(usage.count(ProjectKind::Rust, "VS Code"), 0);
    }

    /// Collects just the names, so two editor lists are easy to compare.
    fn names(editors: &[Editor]) -> Vec<&str> {
        editors.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn most_used_sorts_first() {
        let mut usage = Usage::default();
        usage.record(ProjectKind::Rust, "RustRover");

        let result = usage.sorted(ProjectKind::Rust, &editors_for(ProjectKind::Rust));

        assert_eq!(result[0].name, "RustRover");
    }

    #[test]
    fn ties_keep_default_order() {
        let defaults = editors_for(ProjectKind::Rust);

        let result = Usage::default().sorted(ProjectKind::Rust, &defaults);

        assert_eq!(names(&result), names(&defaults));
    }

    #[test]
    fn sorted_is_per_kind() {
        let mut usage = Usage::default();
        // Android Studio is second for Flutter, so a leak between kinds
        // would be visible as a change of order.
        usage.record(ProjectKind::Rust, "Android Studio");
        let defaults = editors_for(ProjectKind::Flutter);

        let result = usage.sorted(ProjectKind::Flutter, &defaults);

        assert_eq!(names(&result), names(&defaults));
    }

    #[test]
    fn sorted_does_not_lose_editors() {
        let mut usage = Usage::default();
        usage.record(ProjectKind::Rust, "RustRover");
        let defaults = editors_for(ProjectKind::Rust);

        let result = usage.sorted(ProjectKind::Rust, &defaults);

        assert_eq!(result.len(), defaults.len());
    }

    #[test]
    fn empty_usage_makes_empty_text() {
        assert_eq!(Usage::default().to_text(), "");
    }

    #[test]
    fn to_text_writes_count() {
        let mut usage = Usage::default();
        usage.record(ProjectKind::Rust, "VS Code");
        usage.record(ProjectKind::Rust, "VS Code");

        assert_eq!(usage.to_text(), "Rust|VS Code|2\n");
    }

    #[test]
    fn text_round_trip() {
        let mut usage = Usage::default();
        usage.record(ProjectKind::Rust, "VS Code");
        usage.record(ProjectKind::Rust, "VS Code");
        usage.record(ProjectKind::Rust, "RustRover");
        usage.record(ProjectKind::Flutter, "Android Studio");

        let loaded = Usage::from_text(&usage.to_text());

        assert_eq!(loaded.count(ProjectKind::Rust, "VS Code"), 2);
        assert_eq!(loaded.count(ProjectKind::Rust, "RustRover"), 1);
        assert_eq!(loaded.count(ProjectKind::Flutter, "Android Studio"), 1);
        // Nothing extra appeared and nothing was lost.
        assert_eq!(loaded.to_text(), usage.to_text());
    }

    #[test]
    fn bad_lines_are_skipped() {
        let text = "garbage\n\
                    Rust|VS Code|abc\n\
                    Python|VS Code|1\n\
                    Rust|RustRover|4\n";

        let usage = Usage::from_text(text);

        assert_eq!(usage.count(ProjectKind::Rust, "RustRover"), 4);
        assert_eq!(usage.count(ProjectKind::Rust, "VS Code"), 0);
        // The one good line is the only thing that was kept.
        assert_eq!(usage.to_text(), "Rust|RustRover|4\n");
    }

    /// Removes the temporary folder that `temp_file` pointed into.
    fn clean_up(path: &Path) {
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn missing_file_loads_empty() {
        let path = temp_file("missing_file_loads_empty");

        let usage = Usage::load(&path).unwrap();

        assert_eq!(usage.to_text(), "");
    }

    #[test]
    fn save_creates_missing_folder() {
        let path = temp_file("save_creates_missing_folder");

        Usage::default().save(&path).unwrap();

        assert!(path.exists());
        clean_up(&path);
    }

    #[test]
    fn save_then_load_keeps_counts() {
        let path = temp_file("save_then_load_keeps_counts");
        let mut usage = Usage::default();
        usage.record(ProjectKind::Rust, "RustRover");
        usage.save(&path).unwrap();

        let loaded = Usage::load(&path).unwrap();

        assert_eq!(loaded.count(ProjectKind::Rust, "RustRover"), 1);
        clean_up(&path);
    }

    #[test]
    fn folder_instead_of_file_is_an_error() {
        let path = temp_file("folder_instead_of_file_is_an_error");
        // A folder where the file should be cannot be read as text.
        fs::create_dir_all(&path).unwrap();

        assert!(Usage::load(&path).is_err());
        clean_up(&path);
    }
}

use crate::editor::Editor;
use crate::project::ProjectKind;
use std::collections::HashMap;

#[derive(Default)]
pub struct Usage {
    counts: HashMap<(ProjectKind, &'static str), u32>,
}

impl Usage {
    pub fn record(&mut self, kind: ProjectKind, editor: &'static str) {
        *self.counts.entry((kind, editor)).or_insert(0) += 1;
    }

    pub fn count(&self, kind: ProjectKind, editor: &'static str) -> u32 {
        self.counts.get(&(kind, editor)).copied().unwrap_or(0)
    }

    pub fn sorted(&self, kind: ProjectKind, editors: &[Editor]) -> Vec<Editor> {
        let mut list = editors.to_vec();
        list.sort_by_key(|e| std::cmp::Reverse(self.count(kind, e.name)));
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::editors_for;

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
        editors.iter().map(|e| e.name).collect()
    }

    #[test]
    fn most_used_sorts_first() {
        let mut usage = Usage::default();
        usage.record(ProjectKind::Rust, "RustRover");

        let result = usage.sorted(ProjectKind::Rust, editors_for(ProjectKind::Rust));

        assert_eq!(result[0].name, "RustRover");
    }

    #[test]
    fn ties_keep_default_order() {
        let defaults = editors_for(ProjectKind::Rust);

        let result = Usage::default().sorted(ProjectKind::Rust, defaults);

        assert_eq!(names(&result), names(defaults));
    }

    #[test]
    fn sorted_is_per_kind() {
        let mut usage = Usage::default();
        // Android Studio is second for Flutter, so a leak between kinds
        // would be visible as a change of order.
        usage.record(ProjectKind::Rust, "Android Studio");
        let defaults = editors_for(ProjectKind::Flutter);

        let result = usage.sorted(ProjectKind::Flutter, defaults);

        assert_eq!(names(&result), names(defaults));
    }

    #[test]
    fn sorted_does_not_lose_editors() {
        let mut usage = Usage::default();
        usage.record(ProjectKind::Rust, "RustRover");
        let defaults = editors_for(ProjectKind::Rust);

        let result = usage.sorted(ProjectKind::Rust, defaults);

        assert_eq!(result.len(), defaults.len());
    }
}

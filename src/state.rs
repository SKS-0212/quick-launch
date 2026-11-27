//! What the window is showing and how the keys change it. Nothing here draws
//! anything, so all of it can be tested.

use crate::item::{Item, ItemKind};
use crate::matcher::search;
use crate::opener::Opener;

/// The most rows shown under the search box.
pub const MAX_RESULTS: usize = 8;

/// The "open with" list for one item.
#[derive(Debug)]
pub struct Menu {
    pub item: Item,
    pub openers: Vec<Opener>,
    pub selected: usize,
}

#[derive(Debug, Default)]
pub struct State {
    /// The typed text. Call `update_results` after changing it.
    pub query: String,
    items: Vec<Item>,
    results: Vec<Item>,
    selected: usize,
    menu: Option<Menu>,
}

impl State {
    pub fn set_items(&mut self, items: Vec<Item>) {
        self.items = items;
        // A new list arrives while the user may be choosing, so keep the place.
        let selected = self.selected;
        self.run_search();
        self.selected = selected.min(self.results.len().saturating_sub(1));
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    /// Searches again after the text changed.
    pub fn update_results(&mut self) {
        self.menu = None;
        self.selected = 0;
        self.run_search();
    }

    fn run_search(&mut self) {
        let query = self.query.trim();
        self.results = if query.is_empty() {
            Vec::new()
        } else {
            search(&self.items, query)
                .into_iter()
                .take(MAX_RESULTS)
                .map(|(_, item)| item.clone())
                .collect()
        };
    }

    pub fn results(&self) -> &[Item] {
        &self.results
    }

    pub fn menu(&self) -> Option<&Menu> {
        self.menu.as_ref()
    }

    /// The highlighted row, in the menu if it is open.
    pub fn selected(&self) -> usize {
        match &self.menu {
            Some(menu) => menu.selected,
            None => self.selected,
        }
    }

    /// The highlighted search result.
    pub fn selected_item(&self) -> Option<&Item> {
        self.results.get(self.selected)
    }

    pub fn select(&mut self, index: usize) {
        match &mut self.menu {
            Some(menu) if index < menu.openers.len() => menu.selected = index,
            None if index < self.results.len() => self.selected = index,
            _ => {}
        }
    }

    /// Moves the highlight up (-1) or down (+1), wrapping at both ends.
    pub fn move_selection(&mut self, step: isize) {
        let count = match &self.menu {
            Some(menu) => menu.openers.len(),
            None => self.results.len(),
        };
        if count == 0 {
            return;
        }
        let next = (self.selected() as isize + step).rem_euclid(count as isize);
        self.select(next as usize);
    }

    /// Enter was pressed. `openers` are the choices for the highlighted result.
    /// Returns what to open now, or `None` if there is nothing to open yet.
    ///
    /// A project with a real choice shows the menu first. Files and folders open
    /// at once, unless `show_menu` asks for the choices.
    pub fn activate(&mut self, openers: Vec<Opener>, show_menu: bool) -> Option<(Item, Opener)> {
        if let Some(menu) = &self.menu {
            let opener = menu.openers.get(menu.selected)?;
            return Some((menu.item.clone(), opener.clone()));
        }

        let item = self.selected_item()?.clone();
        let is_project = matches!(item.kind, ItemKind::Project(_));
        // A project's list always ends in File Explorer, so "one editor" is two.
        let has_choice = openers.len() > if is_project { 2 } else { 1 };

        if show_menu || (is_project && has_choice) {
            if !openers.is_empty() {
                self.menu = Some(Menu {
                    item,
                    openers,
                    selected: 0,
                });
            }
            return None;
        }

        let first = openers.into_iter().next()?;
        Some((item, first))
    }

    /// Escape was pressed. Returns false when there is nothing left to close,
    /// which means the window should hide.
    pub fn back(&mut self) -> bool {
        self.menu.take().is_some()
    }

    /// Empties the search box, ready for the next time the window opens.
    pub fn reset(&mut self) {
        self.query.clear();
        self.update_results();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use crate::project::ProjectKind;
    use std::path::PathBuf;

    fn project(name: &str) -> Item {
        Item::new(PathBuf::from(name), ItemKind::Project(ProjectKind::Rust))
    }

    fn file(name: &str) -> Item {
        Item::new(PathBuf::from(name), ItemKind::File)
    }

    fn editor(name: &str) -> Opener {
        Opener::Editor(Editor::new(name, "tool.exe"))
    }

    /// A state that has searched `items` for `query`.
    fn searched(items: Vec<Item>, query: &str) -> State {
        let mut state = State::default();
        state.set_items(items);
        state.query = query.to_string();
        state.update_results();
        state
    }

    #[test]
    fn empty_query_shows_nothing() {
        let state = searched(vec![project("app")], "   ");

        assert!(state.results().is_empty());
    }

    #[test]
    fn results_are_limited() {
        let items = (0..20).map(|n| project(&format!("app{n}"))).collect();

        let state = searched(items, "app");

        assert_eq!(state.results().len(), MAX_RESULTS);
    }

    #[test]
    fn selection_wraps_both_ways() {
        let mut state = searched(vec![project("app1"), project("app2")], "app");

        state.move_selection(-1);
        assert_eq!(state.selected(), 1);
        state.move_selection(1);
        assert_eq!(state.selected(), 0);
    }

    #[test]
    fn moving_with_no_results_does_nothing() {
        let mut state = State::default();

        state.move_selection(1);

        assert_eq!(state.selected(), 0);
    }

    #[test]
    fn typing_again_resets_the_selection() {
        let mut state = searched(vec![project("app1"), project("app2")], "app");
        state.move_selection(1);

        state.update_results();

        assert_eq!(state.selected(), 0);
    }

    #[test]
    fn new_items_keep_the_selection_in_range() {
        let mut state = searched(vec![project("app1"), project("app2")], "app");
        state.move_selection(1);

        state.set_items(vec![project("app1")]);

        assert_eq!(state.selected(), 0);
    }

    #[test]
    fn project_with_two_editors_shows_the_menu() {
        let mut state = searched(vec![project("app")], "app");

        let chosen = state.activate(vec![editor("A"), editor("B"), Opener::Default], false);

        assert_eq!(chosen, None);
        assert_eq!(state.menu().unwrap().openers.len(), 3);
    }

    #[test]
    fn enter_in_the_menu_opens_the_highlighted_choice() {
        let mut state = searched(vec![project("app")], "app");
        state.activate(vec![editor("A"), editor("B"), Opener::Default], false);
        state.move_selection(1);

        let chosen = state.activate(Vec::new(), false);

        assert_eq!(chosen, Some((project("app"), editor("B"))));
    }

    #[test]
    fn project_with_one_editor_opens_at_once() {
        let mut state = searched(vec![project("app")], "app");

        let chosen = state.activate(vec![editor("A"), Opener::Default], false);

        assert_eq!(chosen, Some((project("app"), editor("A"))));
    }

    #[test]
    fn file_opens_at_once() {
        let mut state = searched(vec![file("a.md")], "a");

        let chosen = state.activate(vec![Opener::Default, Opener::Reveal], false);

        assert_eq!(chosen, Some((file("a.md"), Opener::Default)));
    }

    #[test]
    fn asking_for_the_menu_shows_it_for_a_file() {
        let mut state = searched(vec![file("a.md")], "a");

        let chosen = state.activate(vec![Opener::Default, Opener::Reveal], true);

        assert_eq!(chosen, None);
        assert!(state.menu().is_some());
    }

    #[test]
    fn escape_closes_the_menu_first() {
        let mut state = searched(vec![file("a.md")], "a");
        state.activate(vec![Opener::Default, Opener::Reveal], true);

        assert!(state.back());
        assert!(!state.back());
    }

    #[test]
    fn reset_empties_the_window() {
        let mut state = searched(vec![project("app")], "app");

        state.reset();

        assert!(state.query.is_empty());
        assert!(state.results().is_empty());
    }
}

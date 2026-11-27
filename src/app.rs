//! The window. It draws `State`, turns keys into changes of it, and reacts to
//! the tray icon, the hotkey and finished scans.

use crate::apps;
use crate::cache;
use crate::config::{Config, ensure_config, load_config};
use crate::hotkey::Hotkey;
use crate::item::Item;
use crate::locate::find;
use crate::opener::{self, openers};
use crate::paths;
use crate::refresh::{Roots, Scan, scan_in_background};
use crate::state::State;
use crate::usage::Usage;
use crate::win::{self, SystemEvent, Tray};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Key, Modifiers, Pos2, Rect, Sense, Vec2,
    ViewportCommand,
};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub const TITLE: &str = "Quick Launch";
pub const WIDTH: f32 = 660.0;

const SEARCH_HEIGHT: f32 = 64.0;
const ROW_HEIGHT: f32 = 52.0;
const FOOTER_HEIGHT: f32 = 28.0;
const PADDING: f32 = 8.0;

/// The height of the window when only the search box shows.
pub const EMPTY_HEIGHT: f32 = SEARCH_HEIGHT + FOOTER_HEIGHT;

/// Opening the window rescans if the list is older than this. Searching whole
/// drives is real work, so it is not done on every opening.
const STALE_AFTER: Duration = Duration::from_secs(5 * 60);

const BACKGROUND: Color32 = Color32::from_rgb(32, 32, 32);
const HIGHLIGHT: Color32 = Color32::from_rgb(58, 58, 58);
const ACCENT: Color32 = Color32::from_rgb(76, 156, 255);
const TEXT: Color32 = Color32::from_rgb(240, 240, 240);
const DIM: Color32 = Color32::from_rgb(150, 150, 150);
const WARNING: Color32 = Color32::from_rgb(255, 184, 108);

/// Settings given on the command line.
#[derive(Debug, Default, PartialEq)]
pub struct Options {
    /// Start in the tray without showing the window.
    pub hidden: bool,
    /// Stay open when another window gets the focus.
    pub keep_open: bool,
    /// Text already typed into the search box.
    pub query: String,
    /// Search these folders instead of the ones in the settings.
    pub folders: Vec<PathBuf>,
}

pub struct App {
    state: State,
    config: Config,
    usage: Usage,
    /// `None` when counts must not be saved.
    usage_path: Option<PathBuf>,
    options: Options,
    roots: Roots,
    scan: Option<Receiver<Scan>>,
    last_scan: Option<Instant>,
    /// A problem to show under the results.
    message: Option<String>,
    events: Receiver<SystemEvent>,
    tray: Option<Tray>,
    hotkey: Hotkey,
    visible: bool,
    /// Whether the window has had the focus since it was last shown.
    had_focus: bool,
    quitting: bool,
    height: f32,
    first_frame: bool,
}

impl App {
    pub fn new(context: &egui::Context, options: Options) -> Self {
        let (event_sender, events) = mpsc::channel();

        let mut app = Self {
            state: State::default(),
            config: Config::default(),
            usage: Usage::default(),
            usage_path: paths::data_dir().map(|folder| folder.join("usage.txt")),
            options,
            roots: Roots::default(),
            scan: None,
            last_scan: None,
            message: None,
            events,
            tray: None,
            hotkey: Hotkey::default(),
            visible: true,
            had_focus: false,
            quitting: false,
            height: EMPTY_HEIGHT,
            first_frame: true,
        };

        app.load_usage();
        app.load_settings();
        app.hotkey = app.config.hotkey.unwrap_or_default();

        let waker = context.clone();
        match win::start_tray(app.hotkey, event_sender, move || waker.request_repaint()) {
            Ok(tray) => {
                if !tray.hotkey_works {
                    app.message = Some(format!(
                        "{} is used by another program. Set a different hotkey in Settings.",
                        app.hotkey
                    ));
                }
                app.tray = Some(tray);
            }
            Err(e) => app.message = Some(e),
        }

        app.load_cache();
        app.start_scan(context);
        app.state.query = app.options.query.clone();
        app.state.update_results();
        context.set_visuals(egui::Visuals::dark());
        win::round_corners(TITLE);
        app
    }

    fn load_usage(&mut self) {
        let Some(path) = &self.usage_path else {
            return;
        };
        match Usage::load(path) {
            Ok(usage) => self.usage = usage,
            Err(e) => {
                self.message = Some(format!("Could not read usage counts: {e}"));
                // Saving now would overwrite a file that could not be read.
                self.usage_path = None;
            }
        }
    }

    /// Reads `config.txt` again, writing the starter file the first time.
    fn load_settings(&mut self) {
        if let Some(folder) = paths::data_dir() {
            let path = folder.join("config.txt");
            if let Err(e) = ensure_config(&path) {
                self.message = Some(format!("Could not create the settings file: {e}"));
            }
            match load_config(&path) {
                Ok((config, errors)) => {
                    self.config = config;
                    if let Some(first) = errors.first() {
                        self.message = Some(format!("Settings {first}"));
                    }
                }
                Err(e) => self.message = Some(format!("Could not read the settings: {e}")),
            }
        }
        self.roots = choose_roots(&self.options, &self.config, Machine::this_pc());
    }

    fn cache_path() -> Option<PathBuf> {
        paths::data_dir().map(|folder| folder.join("cache.txt"))
    }

    fn load_cache(&mut self) {
        let Some(path) = Self::cache_path() else {
            return;
        };
        match cache::load(&path, &self.roots.key()) {
            Ok(Some(items)) => self.state.set_items(items),
            Ok(None) => {}
            Err(e) => self.message = Some(format!("Could not read the cache: {e}")),
        }
    }

    fn start_scan(&mut self, context: &egui::Context) {
        if self.scan.is_some() {
            return;
        }
        let waker = context.clone();
        self.scan = Some(scan_in_background(
            self.roots.clone(),
            Self::cache_path(),
            move || waker.request_repaint(),
        ));
    }

    fn receive_scan(&mut self) {
        let Some(receiver) = &self.scan else {
            return;
        };
        let Ok(scan) = receiver.try_recv() else {
            return;
        };
        self.scan = None;
        self.last_scan = Some(Instant::now());
        if let Some(first) = scan.warnings.first() {
            self.message = Some(first.clone());
        }
        self.state.set_items(scan.items);
    }

    fn show(&mut self, context: &egui::Context) {
        if !self.visible {
            self.message = None;
            self.state.reset();
            self.load_settings();
            let stale = self.last_scan.is_none_or(|t| t.elapsed() > STALE_AFTER);
            if stale {
                self.start_scan(context);
            }
        }
        self.visible = true;
        self.had_focus = false;
        context.send_viewport_cmd(ViewportCommand::Visible(true));
        context.send_viewport_cmd(ViewportCommand::Focus);
    }

    fn hide(&mut self, context: &egui::Context) {
        // Without the tray there would be no way to get the window back.
        if self.tray.is_none() {
            self.quit(context);
            return;
        }
        self.visible = false;
        context.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    fn quit(&mut self, context: &egui::Context) {
        self.quitting = true;
        context.send_viewport_cmd(ViewportCommand::Close);
    }

    fn handle_events(&mut self, context: &egui::Context) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                SystemEvent::Toggle if self.visible => self.hide(context),
                SystemEvent::Toggle | SystemEvent::Show => self.show(context),
                SystemEvent::Rescan => {
                    self.message = None;
                    self.load_settings();
                    self.start_scan(context);
                }
                SystemEvent::Settings => {
                    if let Some(folder) = paths::data_dir()
                        && let Err(e) = win::shell_open(&folder.join("config.txt"))
                    {
                        win::error_box(&format!("Could not open the settings: {e}"));
                    }
                }
                SystemEvent::Quit => self.quit(context),
            }
        }
    }

    /// Hides the window once the user moves on to another one.
    fn watch_focus(&mut self, context: &egui::Context) {
        if !self.visible || self.options.keep_open || self.tray.is_none() {
            return;
        }
        match context.input(|input| input.viewport().focused) {
            Some(true) => self.had_focus = true,
            Some(false) if self.had_focus => self.hide(context),
            _ => {}
        }
    }

    /// Enter or a click: open the highlighted row, or show its choices.
    fn activate(&mut self, context: &egui::Context, show_menu: bool) {
        let choices = match self.state.selected_item() {
            Some(item) => openers(item, &self.config, &self.usage, |command| {
                find(command).is_some()
            }),
            None => return,
        };
        if let Some((item, opener)) = self.state.activate(choices, show_menu) {
            self.open(context, &item, &opener);
        }
    }

    fn open(&mut self, context: &egui::Context, item: &Item, opener: &opener::Opener) {
        if let Err(e) = opener::open(&item.path, opener) {
            self.message = Some(format!(
                "Could not open {} with {}: {e}",
                item.name(),
                opener.label(item.kind)
            ));
            return;
        }

        // Only successful opens count towards the most used editor.
        if let (crate::item::ItemKind::Project(kind), opener::Opener::Editor(editor)) =
            (item.kind, opener)
        {
            self.usage.record(kind, &editor.name);
            if let Some(path) = &self.usage_path
                && let Err(e) = self.usage.save(path)
            {
                self.message = Some(format!("Could not save usage counts: {e}"));
                return;
            }
        }
        self.state.reset();
        self.hide(context);
    }

    /// The keys are taken before the text box sees them, because it would use
    /// the arrows and Enter for itself.
    fn handle_keys(&mut self, context: &egui::Context) {
        let pressed = |modifiers, key| context.input_mut(|i| i.consume_key(modifiers, key));

        if pressed(Modifiers::NONE, Key::ArrowDown) {
            self.state.move_selection(1);
        }
        if pressed(Modifiers::NONE, Key::ArrowUp) {
            self.state.move_selection(-1);
        }
        if pressed(Modifiers::CTRL, Key::Enter) {
            self.activate(context, true);
        }
        if pressed(Modifiers::NONE, Key::Enter) {
            self.activate(context, false);
        }
        if pressed(Modifiers::NONE, Key::Escape) && !self.state.back() {
            self.hide(context);
        }
    }

    fn footer_text(&self) -> (String, Color32) {
        if let Some(message) = &self.message {
            return (message.clone(), WARNING);
        }
        let text = if self.state.menu().is_some() {
            "Enter: open    Up/Down: choose    Esc: back".to_string()
        } else if !self.state.results().is_empty() {
            "Enter: open    Ctrl+Enter: open with    Esc: close".to_string()
        } else if !self.state.query.trim().is_empty() {
            "No matches".to_string()
        } else if self.scan.is_some() {
            "Searching your drives...".to_string()
        } else {
            format!(
                "{} items    {} opens this window",
                self.state.item_count(),
                self.hotkey
            )
        };
        (text, DIM)
    }

    /// Draws one row and returns true if it was clicked.
    fn row(ui: &mut egui::Ui, title: &str, subtitle: &str, tag: &str, selected: bool) -> bool {
        let size = Vec2::new(ui.available_width(), ROW_HEIGHT);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let painter = ui.painter().with_clip_rect(rect);

        if selected || response.hovered() {
            let inner = rect.shrink2(Vec2::new(PADDING, 2.0));
            painter.rect_filled(inner, CornerRadius::same(6), HIGHLIGHT);
            if selected {
                let bar = Rect::from_min_size(
                    Pos2::new(inner.left(), inner.top() + 12.0),
                    Vec2::new(3.0, inner.height() - 24.0),
                );
                painter.rect_filled(bar, CornerRadius::same(2), ACCENT);
            }
        }

        let left = rect.left() + PADDING * 3.0;
        let right = rect.right() - PADDING * 3.0;
        // Long text is cut off before it reaches the tag on the right.
        let text_painter = painter.with_clip_rect(Rect::from_min_max(
            rect.min,
            Pos2::new(right - 90.0, rect.bottom()),
        ));
        let (title_y, align) = if subtitle.is_empty() {
            (rect.center().y, Align2::LEFT_CENTER)
        } else {
            (rect.top() + 18.0, Align2::LEFT_CENTER)
        };
        text_painter.text(
            Pos2::new(left, title_y),
            align,
            title,
            FontId::proportional(17.0),
            TEXT,
        );
        if !subtitle.is_empty() {
            text_painter.text(
                Pos2::new(left, rect.top() + 37.0),
                Align2::LEFT_CENTER,
                subtitle,
                FontId::proportional(12.0),
                DIM,
            );
        }
        painter.text(
            Pos2::new(right, rect.center().y),
            Align2::RIGHT_CENTER,
            tag,
            FontId::proportional(12.0),
            DIM,
        );

        // The row is drawn by hand, so a screen reader is told what it says.
        response.widget_info(|| {
            let label = [title, tag, subtitle].join(", ");
            egui::WidgetInfo::selected(egui::Role::Button, true, selected, label)
        });

        response.clicked()
    }

    /// Draws the results or the "open with" list. Returns the clicked row.
    fn rows(&self, ui: &mut egui::Ui) -> Option<usize> {
        let selected = self.state.selected();
        let mut clicked = None;

        if let Some(menu) = self.state.menu() {
            for (index, opener) in menu.openers.iter().enumerate() {
                let title = opener.label(menu.item.kind);
                let subtitle = format!("Open {}", menu.item.name());
                if Self::row(ui, title, &subtitle, "", index == selected) {
                    clicked = Some(index);
                }
            }
        } else {
            for (index, item) in self.state.results().iter().enumerate() {
                let path = item.path.display().to_string();
                if Self::row(ui, item.name(), &path, item.kind.label(), index == selected) {
                    clicked = Some(index);
                }
            }
        }
        clicked
    }

    /// Makes the window just tall enough for what it shows.
    fn fit_height(&mut self, context: &egui::Context) {
        let rows = match self.state.menu() {
            Some(menu) => menu.openers.len(),
            None => self.state.results().len(),
        };
        let height = EMPTY_HEIGHT + rows as f32 * ROW_HEIGHT;
        if height != self.height {
            self.height = height;
            context.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(WIDTH, height)));
        }
    }
}

/// What this PC has to offer a search.
#[derive(Debug, Default, Clone)]
struct Machine {
    home: Option<PathBuf>,
    drives: Vec<PathBuf>,
    system_drive: Option<PathBuf>,
    menus: Vec<PathBuf>,
}

impl Machine {
    fn this_pc() -> Self {
        Self {
            home: paths::home_dir(),
            drives: win::fixed_drives(),
            system_drive: std::env::var("SystemDrive")
                .ok()
                .map(|drive| PathBuf::from(format!("{drive}\\"))),
            menus: apps::start_menu_folders(),
        }
    }
}

/// Folders named on the command line are searched alone. Otherwise every drive
/// is searched, plus the folders in the settings, unless that was turned off.
fn choose_roots(options: &Options, config: &Config, machine: Machine) -> Roots {
    if !options.folders.is_empty() {
        return Roots {
            projects: options.folders.clone(),
            ..Roots::default()
        };
    }
    let mut roots = Roots {
        projects: config.folders.clone(),
        files: config.file_folders.clone(),
        menus: machine.menus,
        ..Roots::default()
    };
    if !config.auto_off {
        roots.home = machine.home;
        roots.drives = machine.drives;
        roots.system_drive = machine.system_drive;
    }
    roots
}

impl eframe::App for App {
    /// Runs even while the window is hidden, whenever something asks for it.
    fn logic(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        if self.first_frame {
            self.first_frame = false;
            if self.options.hidden {
                self.hide(context);
            }
        }
        self.handle_events(context);
        self.receive_scan();
        self.watch_focus(context);

        // Alt+F4 hides the window. Quit in the tray menu really closes it.
        let close_requested = context.input(|input| input.viewport().close_requested());
        if close_requested && !self.quitting && self.tray.is_some() {
            context.send_viewport_cmd(ViewportCommand::CancelClose);
            self.hide(context);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        self.handle_keys(&context);

        let area = ui.max_rect();
        ui.painter()
            .rect_filled(area, CornerRadius::ZERO, BACKGROUND);
        ui.spacing_mut().item_spacing = Vec2::ZERO;

        let (search, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), SEARCH_HEIGHT),
            Sense::hover(),
        );
        let box_rect = search.shrink(PADDING);
        ui.painter()
            .rect_filled(box_rect, CornerRadius::same(8), HIGHLIGHT);
        let text_box = egui::TextEdit::singleline(&mut self.state.query)
            .hint_text("Search projects, code and editors")
            .font(FontId::proportional(22.0))
            .frame(egui::Frame::NONE)
            .align(Align2::LEFT_CENTER)
            .desired_width(f32::INFINITY);
        // A child area, so that placing the text box does not move the rows.
        let text_area = box_rect.shrink2(Vec2::new(14.0, 10.0));
        let response = ui
            .new_child(egui::UiBuilder::new().max_rect(text_area))
            .add_sized(text_area.size(), text_box);
        response.request_focus();
        if response.changed() {
            self.message = None;
            self.state.update_results();
        }

        if let Some(index) = self.rows(ui) {
            self.state.select(index);
            self.activate(&context, false);
        }

        let (footer, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), FOOTER_HEIGHT),
            Sense::hover(),
        );
        let (text, colour) = self.footer_text();
        ui.painter().with_clip_rect(footer).text(
            Pos2::new(footer.left() + PADDING * 2.0, footer.center().y),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(12.0),
            colour,
        );

        self.fit_height(&context);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine() -> Machine {
        Machine {
            home: Some(PathBuf::from("home")),
            drives: vec![PathBuf::from("drive")],
            system_drive: Some(PathBuf::from("drive")),
            menus: vec![PathBuf::from("menu")],
        }
    }

    #[test]
    fn with_no_settings_every_drive_is_searched() {
        let roots = choose_roots(&Options::default(), &Config::default(), machine());

        assert_eq!(roots.drives, [PathBuf::from("drive")]);
        assert_eq!(roots.home, Some(PathBuf::from("home")));
        assert_eq!(roots.menus, [PathBuf::from("menu")]);
    }

    #[test]
    fn settings_folders_are_added_to_the_drives() {
        let config = Config {
            folders: vec![PathBuf::from("code")],
            ..Config::default()
        };

        let roots = choose_roots(&Options::default(), &config, machine());

        assert_eq!(roots.projects, [PathBuf::from("code")]);
        assert_eq!(roots.drives, [PathBuf::from("drive")]);
    }

    #[test]
    fn automatic_search_off_leaves_only_the_settings() {
        let config = Config {
            folders: vec![PathBuf::from("code")],
            auto_off: true,
            ..Config::default()
        };

        let roots = choose_roots(&Options::default(), &config, machine());

        assert_eq!(roots.projects, [PathBuf::from("code")]);
        assert!(roots.drives.is_empty());
        assert_eq!(roots.home, None);
    }

    #[test]
    fn command_line_folders_replace_the_settings() {
        let options = Options {
            folders: vec![PathBuf::from("now")],
            ..Options::default()
        };
        let config = Config {
            folders: vec![PathBuf::from("code")],
            ..Config::default()
        };

        let roots = choose_roots(&options, &config, machine());

        assert_eq!(roots.projects, [PathBuf::from("now")]);
        assert!(roots.drives.is_empty());
    }
}

// A release build has no console window behind it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod apps;
mod cache;
mod code;
mod config;
mod editor;
mod hotkey;
mod icon;
mod item;
mod locate;
mod matcher;
mod opener;
mod paths;
mod project;
mod refresh;
mod scanner;
mod state;
mod usage;
mod win;

use crate::app::{App, EMPTY_HEIGHT, Options, TITLE, WIDTH};
use eframe::egui;
use std::path::PathBuf;

/// `quick-launch [--hidden] [--keep-open] [--query <text>] [folder ...]`
fn parse_arguments(arguments: impl IntoIterator<Item = String>) -> Options {
    let mut options = Options::default();
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--hidden" => options.hidden = true,
            "--keep-open" => options.keep_open = true,
            "--query" => options.query = arguments.next().unwrap_or_default(),
            _ => {
                // A relative folder such as `.` is made complete, so the cache
                // can tell folders apart.
                let path = PathBuf::from(argument);
                options
                    .folders
                    .push(std::path::absolute(&path).unwrap_or(path));
            }
        }
    }
    options
}

fn main() {
    let options = parse_arguments(std::env::args().skip(1));

    if !win::claim_single_instance() {
        return;
    }

    let viewport = egui::ViewportBuilder::default()
        .with_title(TITLE)
        .with_inner_size([WIDTH, EMPTY_HEIGHT])
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_visible(!options.hidden)
        .with_icon(egui::IconData {
            rgba: icon::rgba(),
            width: icon::SIZE as u32,
            height: icon::SIZE as u32,
        });
    let native = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };

    let result = eframe::run_native(
        TITLE,
        native,
        Box::new(|creation| Ok(Box::new(App::new(&creation.egui_ctx, options)))),
    );
    if let Err(e) = result {
        win::error_box(&format!("Quick Launch could not start: {e}"));
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(words: &[&str]) -> Options {
        parse_arguments(words.iter().map(|word| word.to_string()))
    }

    #[test]
    fn no_arguments_gives_the_defaults() {
        assert_eq!(parse(&[]), Options::default());
    }

    #[test]
    fn reads_the_flags() {
        let options = parse(&["--hidden", "--keep-open", "--query", "app"]);

        assert!(options.hidden);
        assert!(options.keep_open);
        assert_eq!(options.query, "app");
    }

    #[test]
    fn other_words_are_folders() {
        let options = parse(&[r"D:\Code"]);

        assert_eq!(options.folders, [PathBuf::from(r"D:\Code")]);
    }
}

mod cache;
mod command;
mod config;
mod editor;
mod locate;
mod matcher;
mod project;
mod scanner;
mod terminal;
mod usage;

use crate::command::{Command, parse};
use crate::config::{config_path, load_config};
use crate::editor::open;
use crate::matcher::search;
use crate::project::Project;
use crate::scanner::find_projects;
use crate::terminal::{choose_editor, read_input};
use crate::usage::{Usage, default_path};
use std::env;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn scan(root: &Path, cache_file: Option<&Path>) -> std::io::Result<Vec<Project>> {
    let mut found = Vec::new();
    find_projects(root, &mut found)?;
    if let Some(path) = cache_file
        && let Err(e) = cache::save(path, root, &found)
    {
        eprintln!("Warning: could not save {}: {e}", path.display());
    }
    Ok(found)
}

fn load_cached(root: &Path, cache_file: Option<&Path>) -> Option<Vec<Project>> {
    let path = cache_file?;
    match cache::load(path, root) {
        Ok(projects) => projects,
        Err(e) => {
            eprintln!("Warning: could not read {}: {e}", path.display());
            None
        }
    }
}

fn main() {
    let Some(argument) = env::args().nth(1) else {
        eprintln!("Usage: quick-launch <folder>");
        std::process::exit(1);
    };

    let root = std::path::absolute(&argument).unwrap_or_else(|_| PathBuf::from(&argument));
    let cache_file = cache::cache_path();
    let start = Instant::now();

    let found = match load_cached(&root, cache_file.as_deref()) {
        Some(projects) => {
            println!("Loaded from cache in {:?}", start.elapsed());
            projects
        }
        None => {
            println!("Scanning: {}", root.display());
            match scan(&root, cache_file.as_deref()) {
                Ok(projects) => {
                    println!("Scanning took {:?}", start.elapsed());
                    projects
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            }
        }
    };

    println!("Found {} projects: ", found.len());

    let mut last_results: Vec<(u32, &Project)> = Vec::new();

    let mut usage_path = default_path();
    let mut usage = Usage::default();
    if let Some(path) = &usage_path {
        match Usage::load(path) {
            Ok(loaded) => usage = loaded,
            Err(e) => {
                eprintln!(
                    "Warning: could not read {}: {e}. Counts will not be saved.",
                    path.display()
                );
                usage_path = None;
            }
        }
    }

    let mut custom = Vec::new();
    if let Some(path) = config_path() {
        match load_config(&path) {
            Ok((entries, errors)) => {
                for error in errors {
                    eprintln!("Warning: {}: {error}", path.display())
                }
                custom = entries;
            }
            Err(e) => eprintln!("Warning: could not read {}: {e}", path.display()),
        }
    }

    while let Some(query) = read_input("Search (:o [n] open result n, :q quit)") {
        match parse(&query) {
            Command::Quit => break,
            Command::Open(index) => match last_results.get(index) {
                Some((_, project)) => match choose_editor(project, &usage, &custom) {
                    Some(editor) => match open(project, &editor) {
                        Ok(()) => {
                            usage.record(project.kind, &editor.name);
                            if let Some(path) = &usage_path
                                && let Err(e) = usage.save(path)
                            {
                                eprintln!("Warning: could not save {}: {e}", path.display());
                            }
                        }
                        Err(e) => eprintln!(
                            "Could not open {} in {}: {e}",
                            project.path.display(),
                            editor.name
                        ),
                    },
                    None => println!("Nothing opened."),
                },
                None => println!("No such result. Search first."),
            },
            Command::BadOpen => println!("Usage: :o or :o <number>"),
            Command::Unknown => println!("Unknown command. Use :o [n] or :q"),
            Command::Search(text) => {
                last_results = search(&found, &text);
                for (i, (points, project)) in last_results.iter().take(10).enumerate() {
                    println!(
                        "{:>2}. {points:>3} {:?} {} {}",
                        i + 1,
                        project.kind,
                        project.name(),
                        project.path.display()
                    );
                }
            }
        }
    }
}

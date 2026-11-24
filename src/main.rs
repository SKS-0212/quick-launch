mod editor;
mod matcher;
mod project;
mod scanner;
mod terminal;

use std::env;
use std::path::PathBuf;
use std::time::Instant;

use crate::editor::open;
use crate::matcher::search;
use crate::project::Project;
use crate::scanner::find_projects;
use crate::terminal::{choose_editor, read_input};

fn main() {
    let mut found = Vec::new();
    let Some(argument) = env::args().nth(1) else {
        eprintln!("Usage: quick-launch <folder>");
        std::process::exit(1);
    };

    let root = PathBuf::from(argument);
    println!("Scanning: {}", root.display());
    let start = Instant::now();
    if let Err(e) = find_projects(&root, &mut found) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
    println!("Scanning took {:?}", start.elapsed());

    println!("Found {} projects: ", found.len());

    let mut last_results: Vec<(u32, &Project)> = Vec::new();

    while let Some(query) = read_input("Search (:o [n] open result n, :q quit)") {
        if query == ":q" {
            break;
        }

        if let Some(rest) = query.strip_prefix(":o") {
            let rest = rest.trim();
            let index = if rest.is_empty() {
                0
            } else {
                match rest.parse::<usize>() {
                    Ok(n) if n >= 1 => n - 1,
                    _ => {
                        println!("Usage: :o or :o <number>");
                        continue;
                    }
                }
            };

            match last_results.get(index) {
                Some((_, project)) => match choose_editor(project) {
                    Some(editor) => {
                        if let Err(e) = open(project, editor) {
                            eprintln!(
                                "Could not open {} in {}: {e}",
                                project.path.display(),
                                editor.name
                            );
                        }
                    }
                    None => println!("Cancelled"),
                },
                None => println!("No such result. Search first."),
            }
            continue;
        }

        if query.starts_with(':') {
            println!("Unknown command. Use :o [n] or :q");
            continue;
        }

        last_results = search(&found, &query);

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

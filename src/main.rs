mod editor;
mod matcher;
mod project;
mod scanner;

use std::env;
use std::io::stdin;
use std::path::PathBuf;
use std::time::Instant;

use crate::editor::{Editor, editors_for, open};
use crate::matcher::search;
use crate::project::Project;
use crate::scanner::find_projects;

const SKIP: &[&str] = &["target", "node_modules", ".git", "appdata"];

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

fn read_input(prompt: &str) -> Option<String> {
    println!("{prompt}");
    let mut line = String::new();
    let bytes = stdin().read_line(&mut line).ok()?;
    if bytes == 0 {
        return None;
    }
    Some(line.trim().to_string())
}

fn parse_choice(answer: &str, count: usize) -> Option<usize> {
    if answer.is_empty() {
        return Some(0);
    }
    match answer.parse::<usize>() {
        Ok(n) if n >= 1 && n <= count => Some(n - 1),
        _ => None,
    }
}

fn choose_editor(project: &Project) -> Option<&'static Editor> {
    let editors = editors_for(project.kind);

    println!("Open {} with:", project.name());
    for (i, editor) in editors.iter().enumerate() {
        println!("{:>2}. {}", i + 1, editor.name);
    }

    let answer = read_input("Choice (Enter = 1): ")?;
    let index = parse_choice(&answer, editors.len())?;
    editors.get(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_answer_means_first() {
        assert_eq!(parse_choice("", 3), Some(0));
    }

    #[test]
    fn number_pick_that_position() {
        assert_eq!(parse_choice("2", 3), Some(1));
    }

    #[test]
    fn zero_is_rejected() {
        assert_eq!(parse_choice("0", 3), None)
    }

    #[test]
    fn too_large_is_rejected() {
        assert_eq!(parse_choice("4", 3), None);
    }

    #[test]
    fn text_is_rejected() {
        assert_eq!(parse_choice("abc", 3), None)
    }

    #[test]
    fn last_option_is_accepted() {
        assert_eq!(parse_choice("3", 3), Some(2));
    }
}

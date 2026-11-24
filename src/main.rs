mod matcher;

use matcher::search;
use std::env;
use std::fs;
use std::io::stdin;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const MARKERS: &[(&str, ProjectKind)] = &[
    ("Cargo.toml", ProjectKind::Rust),
    ("pubspec.yaml", ProjectKind::Flutter),
    ("package.json", ProjectKind::Node),
];
const SKIP: &[&str] = &["target", "node_modules", ".git", "appdata"];

const VS_CODE: Editor = Editor {
    name: "VS Code",
    command: "code.cmd",
};
const RUSTROVER: Editor = Editor {
    name: "RustRover",
    command: "rustrover.exe",
};
const ANDROID_STUDIO: Editor = Editor {
    name: "Android Studio",
    command: r"C:\Program Files\Android\Android Studio\bin\studio64.exe",
};

#[derive(Debug, Clone, Copy)]
enum ProjectKind {
    Rust,
    Flutter,
    Node,
}

impl ProjectKind {
    fn editors(self) -> &'static [Editor] {
        match self {
            ProjectKind::Rust => &[VS_CODE, RUSTROVER],
            ProjectKind::Flutter => &[VS_CODE, ANDROID_STUDIO],
            ProjectKind::Node => &[VS_CODE],
        }
    }
}

#[derive(Debug)]
struct Project {
    path: PathBuf,
    kind: ProjectKind,
}

impl Project {
    fn new(path: PathBuf, kind: ProjectKind) -> Self {
        Self { path, kind }
    }

    fn name(&self) -> String {
        match self.path.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => String::from("?"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Editor {
    name: &'static str,
    command: &'static str,
}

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

fn find_projects(dir: &Path, found: &mut Vec<Project>) -> std::io::Result<()> {
    if let Some(kind) = detect_kind(dir) {
        found.push(Project::new(dir.to_path_buf(), kind));
        return Ok(());
    }

    for entry in fs::read_dir(dir)? {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();

        let Ok(file_type) = entry.file_type() else {
            continue;
        };

        if !file_type.is_dir() {
            continue;
        }

        let name = entry.file_name();
        let name = name.to_string_lossy();
        if SKIP.iter().any(|skip| name.eq_ignore_ascii_case(skip)) || name.starts_with('.') {
            continue;
        }

        if let Err(e) = find_projects(&path, found) {
            eprintln!("Warning: skipped {}: {e}", path.display());
        }
    }
    Ok(())
}

fn detect_kind(dir: &Path) -> Option<ProjectKind> {
    for (file, kind) in MARKERS {
        if dir.join(file).exists() {
            return Some(*kind);
        }
    }
    None
}

fn open(project: &Project, editor: &Editor) -> std::io::Result<()> {
    Command::new(editor.command).arg(&project.path).spawn()?;
    Ok(())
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
    let editors = project.kind.editors();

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
    fn every_kind_has_at_least_one_editor() {
        let kinds = [ProjectKind::Rust, ProjectKind::Flutter, ProjectKind::Node];
        for kind in kinds {
            assert!(!kind.editors().is_empty());
        }
    }

    #[test]
    fn editor_commands_are_not_empty() {
        for kind in [ProjectKind::Rust, ProjectKind::Flutter, ProjectKind::Node] {
            for editor in kind.editors() {
                assert!(!editor.command.is_empty());
                assert!(!editor.name.is_empty());
            }
        }
    }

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

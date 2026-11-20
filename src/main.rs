use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

const MARKERS: &[(&str, ProjectKind)] = &[
    ("Cargo.toml", ProjectKind::Rust),
    ("pubspec.yaml", ProjectKind::Flutter),
];
const SKIP: &[&str] = &["target", "node_modules", ".git", "appdata"];

#[derive(Debug, Clone, Copy)]
enum ProjectKind {
    Rust,
    Flutter,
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
            Some(name) => String::from(name.to_string_lossy().into_owned()),
            None => String::from("?"),
        }
    }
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
    for project in &found {
        println!(
            "{:?} {} {}",
            project.kind,
            project.name(),
            project.path.display()
        );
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

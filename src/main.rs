use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const MARKERS: &[&str] = &["Cargo.toml", "pubspec.yaml"];
const SKIP: &[&str] = &["target", "node_modules", ".git"];

fn main() {
    let mut found = Vec::new();
    let Some(argument) = env::args().nth(1) else {
        eprintln!("Usage: quick-launch <folder>");
        std::process::exit(1);
    };

    let root = PathBuf::from(argument);
    println!("Scanning: {}", root.display());

    if let Err(e) = find_projects(&root, &mut found) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }

    println!("Found {} projects: ", found.len());
    for project in found {
        println!("{}", project.display());
    }
}

fn find_projects(dir: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let Ok(entry) = entry else{
            continue;
        };
        let path = entry.path();

        let Ok(file_type)= entry.file_type() else{
            continue;
        };

        if !file_type.is_dir(){
            continue;
        }

        let name = entry.file_name();
        let name = name.to_string_lossy();
        if SKIP.contains(&name.as_ref()) {
            continue;
        }

        if is_project(&path) {
            found.push(path);
        } else {
            if let Err(e) = find_projects(&path, found) {
                eprintln!("Warning: skipped {}: {e}", path.display());
            }
        }
    }
    Ok(())
}

fn is_project(dir: &Path) -> bool {
    MARKERS.iter().any(|name| dir.join(name).exists())
}

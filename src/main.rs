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
const CONSECUTIVE_BONUS: u32 = 5;
const WORD_START_BONUS: u32 = 8;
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

    loop {
        let Some(query) = read_input("Search (:o [n] open result n, :q quite)") else {
            break;
        };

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

fn score(query: &str, text: &str) -> Option<u32> {
    let query = query.to_lowercase();
    let text = text.to_lowercase();
    let mut query_chars = query.chars();
    let mut wanted = query_chars.next();
    let mut points = 0;
    let mut previously_matched = false;
    let mut previous_char: Option<char> = None;
    for ch in text.chars() {
        if wanted == Some(ch) {
            wanted = query_chars.next();
            points += 1;
            if previously_matched {
                points += CONSECUTIVE_BONUS;
            }
            previously_matched = true;

            let at_word_start = match previous_char {
                None => true,
                Some(p) => !p.is_alphanumeric(),
            };

            if at_word_start {
                points += WORD_START_BONUS;
            }
        } else {
            previously_matched = false;
        }
        previous_char = Some(ch);
    }
    if wanted.is_none() { Some(points) } else { None }
}

fn search<'a>(projects: &'a [Project], query: &str) -> Vec<(u32, &'a Project)> {
    let mut results: Vec<(u32, &Project)> = Vec::new();
    for project in projects {
        if let Some(points) = score(query, &project.name()) {
            results.push((points, project));
        }
    }

    results.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.name().len().cmp(&b.1.name().len()))
    });

    results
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
    let editor = project.kind.editors();

    println!("Open {} with:", project.name());
    for (i, editor) in editor.iter().enumerate() {
        println!("{:>2}. {}", i + 1, editor.name);
    }

    let answer = read_input("Choice (Enter = 1): ")?;
    let index = parse_choice(&answer, editor.len())?;
    editor.get(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn matches(query: &str, text: &str) -> bool {
        score(query, text).is_some()
    }

    fn project(name: &str) -> Project {
        Project::new(PathBuf::from("projects").join(name), ProjectKind::Rust)
    }

    #[test]
    fn matches_substring() {
        assert!(matches("pon", "pong"));
    }

    #[test]
    fn ignore_case_in_query() {
        assert!(matches("PON", "pong"));
    }

    #[test]
    fn ignore_case_in_text() {
        assert!(matches("pon", "PONG"));
    }

    #[test]
    fn matches_in_the_middle() {
        assert!(matches("on", "pong"));
    }

    #[test]
    fn rejects_non_matching_query() {
        assert!(!matches("xyz", "pong"));
    }

    #[test]
    fn reject_query_longer_than_text() {
        assert!(!matches("pongs", "pong"));
    }

    #[test]
    fn empty_query_matches_everything() {
        assert!(matches("", "pong"));
    }

    #[test]
    fn subsequence_matches_scattered_letters() {
        assert!(matches("qlch", "quick-launch"));
    }

    #[test]
    fn subsequence_requires_order() {
        assert!(!matches("hclq", "quick-launch"));
    }

    #[test]
    fn subsequence_requires_every_letter() {
        assert!(!matches("qlz", "quick-launch"));
    }

    #[test]
    fn subsequence_ignores_case() {
        assert!(matches("QL", "quick-launch"));
    }

    #[test]
    fn each_text_letter_is_used_once() {
        assert!(matches("aa", "banana"));
        assert!(!matches("aaaa", "banana"));
    }

    #[test]
    fn score_of_empty_query_is_zero() {
        assert_eq!(score("", "pong"), Some(0));
    }

    #[test]
    fn score_is_none_when_no_match() {
        assert_eq!(score("xyz", "pong"), None);
    }

    #[test]
    fn consecutive_letters_score_higher() {
        assert!(score("ab", "ab") > score("ab", "axb"));
    }

    #[test]
    fn consecutive_bonus_works_in_the_middle() {
        assert!(score("on", "pong") > score("on", "pxoxn"));
    }

    #[test]
    fn long_run_beats_shorter_run() {
        assert!(score("abc", "abc") > score("abc", "abxc"));
    }

    #[test]
    fn word_start_beats_middle_of_word() {
        assert!(score("l", "launch") > score("l", "ball"));
    }

    #[test]
    fn letter_after_dash_is_a_word_start() {
        assert!(score("l", "quick-launch") > score("l", "quicklaunch"));
    }

    #[test]
    fn acronym_match_ranks_higher() {
        assert!(score("ql", "quick-launch") > score("ql", "quickly"));
    }

    #[test]
    fn search_puts_best_match_first() {
        let projects = vec![project("quickly"), project("quick-launch")];
        let results = search(&projects, "ql");
        assert_eq!(results[0].1.name(), "quick-launch");
    }

    #[test]
    fn search_excludes_non_matches() {
        let projects = vec![project("pong"), project("hello")];
        let results = search(&projects, "pon");
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn search_ties_prefer_shorter_name() {
        let projects = vec![project("w1-guessing-game"), project("game-template")];
        let results = search(&projects, "gm");
        assert_eq!(results[0].1.name(), "game-template");
    }

    #[test]
    fn search_empty_query_returns_everything() {
        let projects = vec![project("w1-guessing-game"), project("game-template")];
        let results = search(&projects, "");
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn every_kind_has_at_least_one_editor() {
        let kinds = [ProjectKind::Rust, ProjectKind::Flutter, ProjectKind::Node];
        for kind in kinds {
            assert!(!kind.editors().is_empty());
        }
    }

    #[test]
    fn editor_commands_are_not_empty() {
        let editors = vec![VS_CODE, RUSTROVER, ANDROID_STUDIO];
        for editor in editors {
            assert!(!editor.command.is_empty());
            assert!(!editor.name.is_empty());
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

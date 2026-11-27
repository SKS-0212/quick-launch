use crate::config::EditorEntry;
use crate::editor::{Editor, all_editors, installed};
use crate::locate::find;
use crate::project::Project;
use crate::usage::Usage;
use std::io::stdin;

pub fn read_input(prompt: &str) -> Option<String> {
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

pub fn choose_editor(project: &Project, usage: &Usage, custom: &[EditorEntry]) -> Option<Editor> {
    let available = installed(&all_editors(project.kind, custom), |command| {
        find(command).is_some()
    });

    if available.is_empty() {
        println!(
            "No supported editor found for {} projects. ",
            project.kind.label()
        );
        return None;
    }

    let editors = usage.sorted(project.kind, &available);

    println!("Open {} with:", project.name());
    for (i, editor) in editors.iter().enumerate() {
        println!("{:>2}. {}", i + 1, editor.name);
    }

    let answer = read_input("Choice (Enter = 1): ")?;
    let index = parse_choice(&answer, editors.len())?;
    editors.get(index).cloned()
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
        assert_eq!(parse_choice("0", 3), None);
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

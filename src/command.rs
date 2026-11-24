#[derive(Debug, PartialEq)]
pub enum Command {
    Quit,
    Open(usize),
    BadOpen,
    Unknown,
    Search(String),
}

pub fn parse(input: &str) -> Command {
    if input == ":q" || input == ":quit" {
        return Command::Quit;
    }

    if let Some(rest) = input.strip_prefix(":o") {
        let rest = rest.trim();

        if rest.is_empty() {
            return Command::Open(0);
        }

        return match rest.parse::<usize>() {
            Ok(n) if n >= 1 => Command::Open(n - 1),
            _ => Command::BadOpen,
        };
    }

    if input.starts_with(':') {
        return Command::Unknown;
    }

    Command::Search(input.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quit_command() {
        assert_eq!(parse(":q"), Command::Quit);
    }

    #[test]
    fn quit_long_form() {
        assert_eq!(parse(":quit"), Command::Quit);
    }

    #[test]
    fn open_without_number_means_first() {
        assert_eq!(parse(":o"), Command::Open(0));
    }

    #[test]
    fn open_with_number_is_zero_based() {
        assert_eq!(parse(":o 3"), Command::Open(2));
    }

    #[test]
    fn open_ignores_extra_spaces() {
        assert_eq!(parse(":o  2"), Command::Open(1));
    }

    #[test]
    fn open_zero_is_bad() {
        assert_eq!(parse(":o 0"), Command::BadOpen);
    }

    #[test]
    fn open_text_is_bad() {
        assert_eq!(parse(":o abc"), Command::BadOpen);
    }

    #[test]
    fn unknown_command() {
        assert_eq!(parse(":x"), Command::Unknown);
    }

    #[test]
    fn plain_text_is_a_search() {
        assert_eq!(parse("serde"), Command::Search("serde".to_string()));
    }

    #[test]
    fn empty_text_is_a_search() {
        assert_eq!(parse(""), Command::Search(String::new()));
    }
}

use crate::project::ProjectKind;
use std::fmt;
use std::fmt::Formatter;
use std::str::FromStr;

#[derive(Debug, PartialEq)]
pub struct EditorEntry {
    pub kind: ProjectKind,
    pub name: String,
    pub command: String,
}

#[derive(Debug, PartialEq)]
pub enum ConfigError {
    MissingPart,
    UnknownKind(String),
    EmptyName,
    EmptyCommand,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::MissingPart => write!(f, "expected kind|name|command"),
            ConfigError::UnknownKind(kind) => write!(f, "unknown project kind '{kind}'"),            ConfigError::EmptyName => write!(f, "editor name is empty"),
            ConfigError::EmptyCommand => write!(f, "editor command is empty"),
        }
    }
}

impl FromStr for EditorEntry {
    type Err = ConfigError;

    fn from_str(line: &str) -> Result<Self, Self::Err> {
        let mut parts = line.splitn(3, '|').map(str::trim);
        let (Some(kind), Some(name), Some(command)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(ConfigError::MissingPart);
        };

        let Some(kind) = ProjectKind::from_label(kind) else {
            return Err(ConfigError::UnknownKind(kind.to_string()));
        };
        if name.is_empty() {
            return Err(ConfigError::EmptyName);
        }
        if command.is_empty() {
            return Err(ConfigError::EmptyCommand);
        }

        Ok(EditorEntry {
            kind,
            name: name.to_string(),
            command: command.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The entry that most of the "valid line" tests expect.
    fn zed() -> EditorEntry {
        EditorEntry {
            kind: ProjectKind::Rust,
            name: "Zed".to_string(),
            command: "zed.exe".to_string(),
        }
    }

    #[test]
    fn parses_valid_line() {
        let result = "Rust|Zed|zed.exe".parse::<EditorEntry>();

        assert_eq!(result, Ok(zed()));
    }

    #[test]
    fn trims_spaces() {
        let result = " Rust | Zed | zed.exe ".parse::<EditorEntry>();

        assert_eq!(result, Ok(zed()));
    }

    #[test]
    fn keeps_spaces_inside_command() {
        let entry = r"Node|Editor|C:\Program Files\e.exe"
            .parse::<EditorEntry>()
            .unwrap();

        assert_eq!(entry.command, r"C:\Program Files\e.exe");
    }

    #[test]
    fn too_few_parts_is_error() {
        let result = "Rust|Zed".parse::<EditorEntry>();

        assert_eq!(result, Err(ConfigError::MissingPart));
    }

    #[test]
    fn unknown_kind_is_error() {
        let result = "Python|Zed|zed.exe".parse::<EditorEntry>();

        assert_eq!(result, Err(ConfigError::UnknownKind("Python".to_string())));
    }

    #[test]
    fn empty_name_is_error() {
        let result = "Rust||zed.exe".parse::<EditorEntry>();

        assert_eq!(result, Err(ConfigError::EmptyName));
    }

    #[test]
    fn empty_command_is_error() {
        let result = "Rust|Zed|".parse::<EditorEntry>();

        assert_eq!(result, Err(ConfigError::EmptyCommand));
    }

    #[test]
    fn error_message_names_the_kind() {
        let message = ConfigError::UnknownKind("Python".to_string()).to_string();

        assert_eq!(message, "unknown project kind 'Python'");
    }
}

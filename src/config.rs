use crate::project::ProjectKind;
use std::env;
use std::fmt;
use std::fmt::Formatter;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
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
            ConfigError::UnknownKind(kind) => write!(f, "unknown project kind '{kind}'"),
            ConfigError::EmptyName => write!(f, "editor name is empty"),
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

#[derive(Debug, PartialEq)]
pub struct LineError {
    pub line: usize,
    pub error: ConfigError,
}

impl fmt::Display for LineError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.error)
    }
}

pub fn parse_config(text: &str) -> (Vec<EditorEntry>, Vec<LineError>) {
    let mut entries = Vec::new();
    let mut errors = Vec::new();
    let text = text.trim_start_matches('\u{feff}');

    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        match line.parse::<EditorEntry>() {
            Ok(entry) => entries.push(entry),
            Err(error) => errors.push(LineError {
                line: index + 1,
                error,
            }),
        }
    }

    (entries, errors)
}

pub fn load_config(path: &Path) -> std::io::Result<(Vec<EditorEntry>, Vec<LineError>)> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(parse_config(&text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok((Vec::new(), Vec::new())),
        Err(e) => Err(e),
    }
}

pub fn config_path() -> Option<PathBuf> {
    let appdata = env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join("quick-launch")
            .join("config.txt"),
    )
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

    #[test]
    fn empty_text_gives_nothing() {
        let (entries, errors) = parse_config("");

        assert!(entries.is_empty());
        assert!(errors.is_empty());
    }

    #[test]
    fn reads_lines_in_order() {
        let (entries, errors) = parse_config("Rust|Zed|zed.exe\nNode|Other|o.exe\n");

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "Zed");
        assert_eq!(entries[1].name, "Other");
        assert!(errors.is_empty());
    }

    #[test]
    fn skips_blank_and_comment_lines() {
        let (entries, errors) = parse_config("# note\n\n   \n  # more\nRust|Zed|zed.exe\n");

        assert_eq!(entries, vec![zed()]);
        assert!(errors.is_empty());
    }

    #[test]
    fn error_reports_its_line_number() {
        let (entries, errors) = parse_config("# note\n\nbad\n");

        assert!(entries.is_empty());
        assert_eq!(
            errors,
            vec![LineError {
                line: 3,
                error: ConfigError::MissingPart,
            }]
        );
    }

    #[test]
    fn good_lines_survive_bad_ones() {
        let (entries, errors) = parse_config("bad\nRust|Zed|zed.exe\nbad\n");

        assert_eq!(entries, vec![zed()]);
        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].line, 1);
        assert_eq!(errors[1].line, 3);
    }

    #[test]
    fn ignores_byte_order_mark() {
        let (entries, errors) = parse_config("\u{feff}Rust|Zed|zed.exe");

        assert_eq!(entries, vec![zed()]);
        assert!(errors.is_empty());
    }

    /// A temporary file location that no other test uses.
    fn temp_file(name: &str) -> PathBuf {
        let path = env::temp_dir().join(format!("quick-launch-config-{name}.txt"));
        let _ = fs::remove_file(&path);
        path
    }

    #[test]
    fn missing_config_file_gives_nothing() {
        let path = temp_file("missing_config_file_gives_nothing");

        let (entries, errors) = load_config(&path).unwrap();

        assert!(entries.is_empty());
        assert!(errors.is_empty());
    }

    #[test]
    fn load_config_reads_the_file() {
        let path = temp_file("load_config_reads_the_file");
        fs::write(&path, "Rust|Zed|zed.exe").unwrap();

        let (entries, errors) = load_config(&path).unwrap();

        assert_eq!(entries, vec![zed()]);
        assert!(errors.is_empty());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn line_error_message() {
        let error = LineError {
            line: 3,
            error: ConfigError::EmptyName,
        };

        assert_eq!(error.to_string(), "line 3: editor name is empty");
    }
}

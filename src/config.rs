//! The settings file, `config.txt`. One setting per line:
//!
//! ```text
//! auto|off                         search only the folders listed here
//! folder|E:\Code                   an extra place to look for projects
//! files|D:\Documents               also search the files in here
//! open|.md|notepad.exe             the program for a file type
//! hotkey|Alt+Shift+Space            the keys that open the window
//! Rust|Zed|zed.exe                 an extra editor for a project kind
//! ```

use crate::hotkey::Hotkey;
use crate::project::ProjectKind;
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

/// The program to open one type of file with.
#[derive(Debug, PartialEq)]
pub struct FileTool {
    /// Lower case, without the dot: `md`.
    pub extension: String,
    pub command: String,
}

#[derive(Debug, Default, PartialEq)]
pub struct Config {
    pub editors: Vec<EditorEntry>,
    pub folders: Vec<PathBuf>,
    pub file_folders: Vec<PathBuf>,
    pub tools: Vec<FileTool>,
    pub hotkey: Option<Hotkey>,
    /// Set by `auto|off`: search only the folders in this file.
    pub auto_off: bool,
}

#[derive(Debug, PartialEq)]
pub enum ConfigError {
    MissingPart,
    UnknownKind(String),
    EmptyName,
    EmptyCommand,
    EmptyFolder,
    BadOpenLine,
    BadHotkey(String),
    BadAuto,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::MissingPart => write!(f, "expected kind|name|command"),
            ConfigError::UnknownKind(kind) => write!(f, "unknown project kind '{kind}'"),
            ConfigError::EmptyName => write!(f, "editor name is empty"),
            ConfigError::EmptyCommand => write!(f, "editor command is empty"),
            ConfigError::EmptyFolder => write!(f, "folder path is empty"),
            ConfigError::BadOpenLine => write!(f, "expected open|.extension|command"),
            ConfigError::BadHotkey(text) => write!(f, "unknown hotkey '{text}'"),
            ConfigError::BadAuto => write!(f, "expected auto|on or auto|off"),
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

/// What one meaningful line of the file says.
enum Line {
    Editor(EditorEntry),
    Folder(PathBuf),
    Files(PathBuf),
    Tool(FileTool),
    Hotkey(Hotkey),
    Auto(bool),
}

fn folder(text: &str) -> Result<PathBuf, ConfigError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ConfigError::EmptyFolder);
    }
    Ok(PathBuf::from(text))
}

fn file_tool(text: &str) -> Result<FileTool, ConfigError> {
    let (extension, command) = text.split_once('|').ok_or(ConfigError::BadOpenLine)?;
    let extension = extension.trim().strip_prefix('.').unwrap_or_default();
    let command = command.trim();
    if extension.is_empty() || command.is_empty() {
        return Err(ConfigError::BadOpenLine);
    }
    Ok(FileTool {
        extension: extension.to_lowercase(),
        command: command.to_string(),
    })
}

/// The first word picks the setting. Anything else is read as an editor line.
fn parse_line(line: &str) -> Result<Line, ConfigError> {
    let (word, rest) = line.split_once('|').unwrap_or((line, ""));
    match word.trim().to_ascii_lowercase().as_str() {
        "folder" => folder(rest).map(Line::Folder),
        "files" => folder(rest).map(Line::Files),
        "open" => file_tool(rest).map(Line::Tool),
        "auto" => match rest.trim().to_ascii_lowercase().as_str() {
            "on" => Ok(Line::Auto(true)),
            "off" => Ok(Line::Auto(false)),
            _ => Err(ConfigError::BadAuto),
        },
        "hotkey" => {
            let text = rest.trim();
            text.parse()
                .map(Line::Hotkey)
                .map_err(|_| ConfigError::BadHotkey(text.to_string()))
        }
        _ => line.parse().map(Line::Editor),
    }
}

pub fn parse_config(text: &str) -> (Config, Vec<LineError>) {
    let mut config = Config::default();
    let mut errors = Vec::new();
    let text = text.trim_start_matches('\u{feff}');

    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        match parse_line(line) {
            Ok(Line::Editor(entry)) => config.editors.push(entry),
            Ok(Line::Folder(path)) => config.folders.push(path),
            Ok(Line::Files(path)) => config.file_folders.push(path),
            Ok(Line::Tool(tool)) => config.tools.push(tool),
            Ok(Line::Hotkey(hotkey)) => config.hotkey = Some(hotkey),
            Ok(Line::Auto(on)) => config.auto_off = !on,
            Err(error) => errors.push(LineError {
                line: index + 1,
                error,
            }),
        }
    }

    (config, errors)
}

pub fn load_config(path: &Path) -> std::io::Result<(Config, Vec<LineError>)> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(parse_config(&text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok((Config::default(), Vec::new())),
        Err(e) => Err(e),
    }
}

/// The settings file written on the first run. Nothing in it needs changing:
/// every line is an optional extra.
pub const STARTER_CONFIG: &str = r"# Quick Launch works without any settings: it searches all your drives.
# Everything below is optional. Lines starting with # are ignored.
# After saving, choose Rescan from the tray icon menu.

# Search only the folders listed here, not all drives.
# auto|off

# An extra place to look for projects, such as a USB or network drive.
# folder|E:\Code

# Also list every file and folder inside these, not only code.
# files|D:\Documents

# Open a file type with a particular program.
# open|.md|notepad.exe

# The keys that open the window. Restart Quick Launch after changing them.
# hotkey|Alt+Shift+Space

# Add an editor: kind|name|command
# Kinds: Rust, Flutter, Node, Python, Java, Go
# Rust|Zed|zed.exe
";

/// Writes the starter file if there is no settings file yet.
pub fn ensure_config(path: &Path) -> std::io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, STARTER_CONFIG)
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
        let result = "Cobol|Zed|zed.exe".parse::<EditorEntry>();

        assert_eq!(result, Err(ConfigError::UnknownKind("Cobol".to_string())));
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
        let message = ConfigError::UnknownKind("Cobol".to_string()).to_string();

        assert_eq!(message, "unknown project kind 'Cobol'");
    }

    #[test]
    fn empty_text_gives_nothing() {
        let (config, errors) = parse_config("");

        assert_eq!(config, Config::default());
        assert!(errors.is_empty());
    }

    #[test]
    fn reads_lines_in_order() {
        let (config, errors) = parse_config("Rust|Zed|zed.exe\nNode|Other|o.exe\n");

        assert_eq!(config.editors.len(), 2);
        assert_eq!(config.editors[0].name, "Zed");
        assert_eq!(config.editors[1].name, "Other");
        assert!(errors.is_empty());
    }

    #[test]
    fn skips_blank_and_comment_lines() {
        let (config, errors) = parse_config("# note\n\n   \n  # more\nRust|Zed|zed.exe\n");

        assert_eq!(config.editors, vec![zed()]);
        assert!(errors.is_empty());
    }

    #[test]
    fn error_reports_its_line_number() {
        let (config, errors) = parse_config("# note\n\nbad\n");

        assert!(config.editors.is_empty());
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
        let (config, errors) = parse_config("bad\nRust|Zed|zed.exe\nbad\n");

        assert_eq!(config.editors, vec![zed()]);
        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].line, 1);
        assert_eq!(errors[1].line, 3);
    }

    #[test]
    fn ignores_byte_order_mark() {
        let (config, errors) = parse_config("\u{feff}Rust|Zed|zed.exe");

        assert_eq!(config.editors, vec![zed()]);
        assert!(errors.is_empty());
    }

    /// A temporary file location that no other test uses.
    fn temp_file(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("quick-launch-config-{name}.txt"));
        let _ = fs::remove_file(&path);
        path
    }

    #[test]
    fn missing_config_file_gives_nothing() {
        let path = temp_file("missing_config_file_gives_nothing");

        let (config, errors) = load_config(&path).unwrap();

        assert_eq!(config, Config::default());
        assert!(errors.is_empty());
    }

    #[test]
    fn load_config_reads_the_file() {
        let path = temp_file("load_config_reads_the_file");
        fs::write(&path, "Rust|Zed|zed.exe").unwrap();

        let (config, errors) = load_config(&path).unwrap();

        assert_eq!(config.editors, vec![zed()]);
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

    #[test]
    fn reads_folders_and_file_folders() {
        let (config, errors) = parse_config("folder|D:\\Code\nfiles| D:\\Docs \n");

        assert_eq!(config.folders, vec![PathBuf::from(r"D:\Code")]);
        assert_eq!(config.file_folders, vec![PathBuf::from(r"D:\Docs")]);
        assert!(errors.is_empty());
    }

    #[test]
    fn reads_a_file_tool() {
        let (config, _) = parse_config("open|.MD|notepad.exe");

        let expected = FileTool {
            extension: "md".to_string(),
            command: "notepad.exe".to_string(),
        };
        assert_eq!(config.tools, vec![expected]);
    }

    #[test]
    fn reads_the_hotkey() {
        let (config, _) = parse_config("hotkey|Alt+Shift+Space");

        assert_eq!(config.hotkey, Some(Hotkey::default()));
    }

    #[test]
    fn bad_settings_report_what_is_wrong() {
        let (_, errors) = parse_config("folder|\nopen|md|x.exe\nhotkey|Space\n");

        let errors: Vec<ConfigError> = errors.into_iter().map(|line| line.error).collect();
        assert_eq!(
            errors,
            [
                ConfigError::EmptyFolder,
                ConfigError::BadOpenLine,
                ConfigError::BadHotkey("Space".to_string()),
            ]
        );
    }

    #[test]
    fn starter_config_changes_nothing() {
        let (config, errors) = parse_config(STARTER_CONFIG);

        assert!(errors.is_empty());
        assert_eq!(config, Config::default());
    }

    #[test]
    fn automatic_search_can_be_turned_off() {
        assert!(parse_config("auto|off").0.auto_off);
        assert!(!parse_config("auto|ON").0.auto_off);
        assert_eq!(parse_config("auto|maybe").1[0].error, ConfigError::BadAuto);
    }

    #[test]
    fn ensure_config_keeps_an_existing_file() {
        let path = temp_file("ensure_config_keeps_an_existing_file");
        fs::write(&path, "# mine").unwrap();

        ensure_config(&path).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "# mine");
        let _ = fs::remove_file(&path);
    }
}

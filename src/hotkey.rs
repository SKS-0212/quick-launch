//! The key combination that opens the search window, such as `Alt+Shift+Space`.

use std::fmt;
use std::str::FromStr;

// These values are the ones Windows expects (MOD_ALT, MOD_CONTROL, ...).
pub const ALT: u32 = 0x1;
pub const CTRL: u32 = 0x2;
pub const SHIFT: u32 = 0x4;
pub const WIN: u32 = 0x8;

const VK_SPACE: u32 = 0x20;
const VK_F1: u32 = 0x70;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    pub modifiers: u32,
    /// A Windows virtual key code.
    pub key: u32,
}

impl Default for Hotkey {
    /// `Alt+Space` belongs to PowerToys Run and `Ctrl+Alt+Space` is often taken,
    /// so neither is the default.
    fn default() -> Self {
        Self {
            modifiers: ALT | SHIFT,
            key: VK_SPACE,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct HotkeyError;

fn modifier(word: &str) -> Option<u32> {
    match word {
        "ctrl" | "control" => Some(CTRL),
        "alt" => Some(ALT),
        "shift" => Some(SHIFT),
        "win" => Some(WIN),
        _ => None,
    }
}

fn key_code(word: &str) -> Option<u32> {
    if word == "space" {
        return Some(VK_SPACE);
    }
    // Letters and digits use their capital ASCII value as the key code.
    if let [byte] = word.as_bytes()
        && byte.is_ascii_alphanumeric()
    {
        return Some(u32::from(byte.to_ascii_uppercase()));
    }
    let number: u32 = word.strip_prefix('f')?.parse().ok()?;
    (1..=12).contains(&number).then(|| VK_F1 + number - 1)
}

impl FromStr for Hotkey {
    type Err = HotkeyError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut modifiers = 0;
        let mut key = None;

        for word in text.split('+') {
            let word = word.trim().to_ascii_lowercase();
            if let Some(bit) = modifier(&word) {
                modifiers |= bit;
            } else {
                let code = key_code(&word).ok_or(HotkeyError)?;
                // Only one ordinary key is allowed.
                if key.replace(code).is_some() {
                    return Err(HotkeyError);
                }
            }
        }

        // Without a modifier the hotkey would swallow normal typing.
        match key {
            Some(key) if modifiers != 0 => Ok(Self { modifiers, key }),
            _ => Err(HotkeyError),
        }
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (bit, name) in [(WIN, "Win"), (CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift")] {
            if self.modifiers & bit != 0 {
                write!(f, "{name}+")?;
            }
        }
        match self.key {
            VK_SPACE => write!(f, "Space"),
            key if key >= VK_F1 => write!(f, "F{}", key - VK_F1 + 1),
            key => write!(f, "{}", char::from_u32(key).unwrap_or('?')),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_default() {
        assert_eq!("Alt+Shift+Space".parse(), Ok(Hotkey::default()));
    }

    #[test]
    fn ignores_case_and_spaces() {
        assert_eq!(" alt + SHIFT + space ".parse(), Ok(Hotkey::default()));
    }

    #[test]
    fn parses_letters_digits_and_function_keys() {
        assert_eq!("Win+q".parse::<Hotkey>().unwrap().key, u32::from(b'Q'));
        assert_eq!("Alt+7".parse::<Hotkey>().unwrap().key, u32::from(b'7'));
        assert_eq!("Shift+F12".parse::<Hotkey>().unwrap().key, 0x7B);
    }

    #[test]
    fn needs_a_modifier() {
        assert_eq!("Space".parse::<Hotkey>(), Err(HotkeyError));
    }

    #[test]
    fn needs_exactly_one_key() {
        assert_eq!("Ctrl+Alt".parse::<Hotkey>(), Err(HotkeyError));
        assert_eq!("Ctrl+A+B".parse::<Hotkey>(), Err(HotkeyError));
    }

    #[test]
    fn rejects_unknown_words() {
        assert_eq!("Ctrl+Banana".parse::<Hotkey>(), Err(HotkeyError));
        assert_eq!("Ctrl+F13".parse::<Hotkey>(), Err(HotkeyError));
    }

    #[test]
    fn prints_the_way_it_is_written() {
        for text in ["Alt+Shift+Space", "Win+Shift+F2", "Ctrl+K"] {
            assert_eq!(text.parse::<Hotkey>().unwrap().to_string(), text);
        }
    }
}

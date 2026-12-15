//! Reading a key combination written as text ("Ctrl+Alt+T").

use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut as Keys};

use crate::error::ShellError;

/// Modifiers that keep a combination away from ordinary typing. Shift alone
/// does not: Shift+T types a capital.
const COMMAND_MODIFIERS: Modifiers = Modifiers::CONTROL
    .union(Modifiers::ALT)
    .union(Modifiers::SUPER);

/// Parses `text`. Refused: what is not a combination, and a key that is
/// typed with, unless Ctrl, Alt or Windows goes with it. Function keys may
/// stand alone.
pub fn parse(text: &str) -> Result<Keys, ShellError> {
    let keys: Keys = text.parse().map_err(|_| ShellError::ShortcutInvalid)?;
    if keys.mods.intersects(COMMAND_MODIFIERS) || is_function_key(keys.key) {
        Ok(keys)
    } else {
        Err(ShellError::ShortcutInvalid)
    }
}

fn is_function_key(key: Code) -> bool {
    matches!(
        key,
        Code::F1
            | Code::F2
            | Code::F3
            | Code::F4
            | Code::F5
            | Code::F6
            | Code::F7
            | Code::F8
            | Code::F9
            | Code::F10
            | Code::F11
            | Code::F12
            | Code::F13
            | Code::F14
            | Code::F15
            | Code::F16
            | Code::F17
            | Code::F18
            | Code::F19
            | Code::F20
            | Code::F21
            | Code::F22
            | Code::F23
            | Code::F24
    )
}

#[cfg(test)]
mod tests {
    use anyvox_core::config::shortcut::Shortcut;

    use super::*;

    #[test]
    fn the_default_shortcut_is_accepted() {
        let keys = parse(Shortcut::default().as_str()).unwrap();
        assert_eq!(keys.mods, Modifiers::CONTROL | Modifiers::ALT);
        assert_eq!(keys.key, Code::KeyT);
    }

    #[test]
    fn every_key_the_interface_captures_is_read() {
        for text in [
            "Ctrl+A",
            "Ctrl+Digit1",
            "Alt+Shift+Numpad0",
            "Super+Z",
            "Ctrl+Alt+Shift+Super+F24",
        ] {
            assert!(parse(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn a_typing_key_needs_ctrl_alt_or_windows() {
        for text in ["T", "Shift+T", "Digit1", "Space", "Shift+Numpad1"] {
            assert_eq!(parse(text), Err(ShellError::ShortcutInvalid), "{text}");
        }
        for text in ["F9", "Shift+F9"] {
            assert!(parse(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn what_is_not_a_combination_is_refused() {
        for text in ["", "Ctrl", "Ctrl+", "Ctrl+A+B", "Ctrl+é", "hello"] {
            assert_eq!(parse(text), Err(ShellError::ShortcutInvalid), "{text}");
        }
    }
}

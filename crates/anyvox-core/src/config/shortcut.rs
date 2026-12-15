//! Keyboard shortcut, as text ("Ctrl+Alt+T"). Only its shape is checked
//! here: the shell, which registers it with Windows, parses it.

use std::fmt;

/// Longest shortcut accepted, in characters.
pub const MAX_SHORTCUT_CHARS: usize = 64;

/// Shortcut that switches translation on or off unless the user chose another.
const DEFAULT_TOGGLE: &str = "Ctrl+Alt+T";

/// A keyboard shortcut: non-empty text of at most [`MAX_SHORTCUT_CHARS`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut(String);

impl Shortcut {
    /// Accepts `text`, trimmed; `None` if it is empty or too long.
    pub fn new(text: impl AsRef<str>) -> Option<Self> {
        let text = text.as_ref().trim();
        let valid = !text.is_empty() && text.chars().count() <= MAX_SHORTCUT_CHARS;
        valid.then(|| Self(text.to_owned()))
    }

    /// The shortcut as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for Shortcut {
    fn default() -> Self {
        Self(DEFAULT_TOGGLE.to_owned())
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_short_text_only() {
        assert_eq!(Shortcut::new(" Ctrl+Alt+T ").unwrap(), Shortcut::default());
        assert!(Shortcut::new("é".repeat(MAX_SHORTCUT_CHARS)).is_some());
        assert_eq!(Shortcut::new("a".repeat(MAX_SHORTCUT_CHARS + 1)), None);
        assert_eq!(Shortcut::new("  "), None);
    }
}

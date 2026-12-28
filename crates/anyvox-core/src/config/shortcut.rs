//! Keyboard shortcut, as text ("Ctrl+Alt+T"). Only its shape is checked
//! here: the shell, which registers it with Windows, parses it.

use std::fmt;

/// Longest shortcut accepted, in characters.
pub const MAX_SHORTCUT_CHARS: usize = 64;

/// Shortcut that switches translation on or off unless the user chose another.
const DEFAULT_TOGGLE: &str = "Ctrl+Alt+T";

/// Shortcut that pauses or resumes translation unless the user chose another.
const DEFAULT_PAUSE: &str = "Ctrl+Alt+P";

/// Shortcut that opens or closes the floating typed translation unless the
/// user chose another. Not "E": Ctrl+Alt is AltGr, and AltGr+E types "€".
const DEFAULT_TYPED: &str = "Ctrl+Alt+K";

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

    /// The default pause / resume shortcut ([`Default`] is the toggle one).
    pub fn default_pause() -> Self {
        Self(DEFAULT_PAUSE.to_owned())
    }

    /// The default shortcut of the floating typed translation.
    pub fn default_typed() -> Self {
        Self(DEFAULT_TYPED.to_owned())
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

//! One piece of text from the service. Its content is private: `Debug`
//! only tells its length, so it cannot reach a log.

use std::fmt;

/// Whose words a piece of text holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextKind {
    /// The words as they were spoken.
    Spoken,
    /// Their translation.
    Translated,
}

/// A few words, with the spaces the service put around them.
#[derive(Clone, PartialEq, Eq)]
pub struct TextFragment {
    /// Whose words these are.
    pub kind: TextKind,
    /// The words. Never log them.
    pub text: String,
}

impl TextFragment {
    /// A piece of text.
    pub fn new(kind: TextKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
        }
    }
}

impl fmt::Debug for TextFragment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}({} bytes)", self.kind, self.text.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_the_words() {
        let fragment = TextFragment::new(TextKind::Spoken, "secret");
        assert_eq!(format!("{fragment:?}"), "Spoken(6 bytes)");
    }
}

//! The subtitle band: a floating window showing the last sentences.

/// What the user chose for the band. Where it stands is kept with the
/// places of the other windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubtitleBand {
    /// Whether the user wants the band, when they receive text.
    pub shown: bool,
    /// Whether it stays above the other windows.
    pub pinned: bool,
    /// Whether it also shows the translation of the user's own words.
    pub own_words: bool,
}

impl Default for SubtitleBand {
    fn default() -> Self {
        Self {
            shown: false,
            pinned: true,
            own_words: false,
        }
    }
}

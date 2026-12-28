//! Whether a window rebuilt after its web view failed is opened again: the
//! main window and the bubble take turns (see [`crate::floating`]), so
//! neither comes back while the other is there (both failed during a
//! switch, or the user switched meanwhile). The subtitles
//! and the typed translation depend on neither.

use crate::bubble_window::BUBBLE;
use crate::subtitles_window::SUBTITLES;
use crate::typed_window::TYPED;
use crate::window::MAIN;

/// Whether the window labelled `label` is opened again, `is_open` telling
/// which windows are there.
pub fn may_reopen(label: &str, is_open: impl Fn(&str) -> bool) -> bool {
    match label {
        MAIN | BUBBLE => !is_open(MAIN) && !is_open(BUBBLE),
        SUBTITLES => !is_open(SUBTITLES),
        TYPED => !is_open(TYPED),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether `label` comes back while the windows `open` are there.
    fn back(label: &str, open: &[&str]) -> bool {
        may_reopen(label, |other| open.contains(&other))
    }

    #[test]
    fn reopened_when_no_window_is_there() {
        assert!(back(MAIN, &[]));
        assert!(back(BUBBLE, &[]));
        assert!(back(SUBTITLES, &[]));
    }

    #[test]
    fn not_reopened_while_the_other_window_is_there() {
        assert!(!back(MAIN, &[BUBBLE]));
        assert!(!back(BUBBLE, &[MAIN]));
    }

    #[test]
    fn the_subtitles_depend_on_no_other_window() {
        assert!(back(SUBTITLES, &[MAIN]));
        assert!(back(SUBTITLES, &[BUBBLE]));
        assert!(back(MAIN, &[SUBTITLES]));
        assert!(back(BUBBLE, &[SUBTITLES]));
    }

    #[test]
    fn the_typed_translation_depends_on_no_other_window() {
        assert!(back(TYPED, &[]));
        assert!(back(TYPED, &[MAIN, SUBTITLES]));
        assert!(back(BUBBLE, &[TYPED]));
        assert!(!back(TYPED, &[TYPED]));
    }

    #[test]
    fn not_reopened_twice_nor_unknown_windows() {
        assert!(!back(MAIN, &[MAIN]));
        assert!(!back(BUBBLE, &[BUBBLE]));
        assert!(!back(SUBTITLES, &[SUBTITLES]));
        assert!(!back("other", &[]));
    }
}

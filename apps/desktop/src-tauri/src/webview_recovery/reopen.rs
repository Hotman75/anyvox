//! Whether a window rebuilt after its web view failed is opened again: the
//! main window and the bubble take turns (see [`crate::floating`]), so
//! neither comes back while the other is there (both failed during a
//! switch, or the user switched meanwhile).

use crate::bubble_window::BUBBLE;
use crate::window::MAIN;

/// Whether the window labelled `label` is opened again, with the main
/// window `main_open` and the bubble `bubble_open`.
pub fn may_reopen(label: &str, main_open: bool, bubble_open: bool) -> bool {
    matches!(label, MAIN | BUBBLE) && !main_open && !bubble_open
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopened_when_no_window_is_there() {
        assert!(may_reopen(MAIN, false, false));
        assert!(may_reopen(BUBBLE, false, false));
    }

    #[test]
    fn not_reopened_while_the_other_window_is_there() {
        assert!(!may_reopen(MAIN, false, true));
        assert!(!may_reopen(BUBBLE, true, false));
    }

    #[test]
    fn not_reopened_twice_nor_unknown_windows() {
        assert!(!may_reopen(MAIN, true, false));
        assert!(!may_reopen(BUBBLE, false, true));
        assert!(!may_reopen("other", false, false));
    }
}

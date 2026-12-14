//! What closing the main window does.

/// Effect of closing the main window (its close button, Alt+F4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CloseAction {
    /// The window goes away, the application keeps running in the
    /// notification area.
    #[default]
    Tray,
    /// The application quits, as "Quit" from the notification area does.
    Quit,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_running_in_the_tray_by_default() {
        assert_eq!(CloseAction::default(), CloseAction::Tray);
    }
}

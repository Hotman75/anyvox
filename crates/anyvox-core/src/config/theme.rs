//! Window theme setting.

/// Colour theme of the windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Theme {
    /// Follows the Windows light or dark setting.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_windows_by_default() {
        assert_eq!(Theme::default(), Theme::System);
    }
}

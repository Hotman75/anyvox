//! How much the floating bubble shows.

/// Look of the floating bubble.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BubbleStyle {
    /// Every control, with words.
    #[default]
    Full,
    /// The smallest bubble: state, mode, languages and the main button.
    Compact,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_every_control_by_default() {
        assert_eq!(BubbleStyle::default(), BubbleStyle::Full);
    }
}

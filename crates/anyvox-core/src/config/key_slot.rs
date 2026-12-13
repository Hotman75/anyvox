//! Which of the two stored API keys a connection uses.

/// Slot of an API key: Anyvox keeps a free-tier key and a paid-tier key
/// side by side and uses one at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeySlot {
    /// Key of a project without billing (free tier).
    #[default]
    Free,
    /// Key of a project with billing (paid tier).
    Paid,
}

impl KeySlot {
    /// Both slots, free first.
    pub const ALL: [Self; 2] = [Self::Free, Self::Paid];

    /// The other slot.
    pub fn other(self) -> Self {
        match self {
            Self::Free => Self::Paid,
            Self::Paid => Self::Free,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_by_default_and_other_flips() {
        assert_eq!(KeySlot::default(), KeySlot::Free);
        assert_eq!(KeySlot::Free.other(), KeySlot::Paid);
        assert_eq!(KeySlot::Paid.other(), KeySlot::Free);
    }
}

//! Identifiers the state machine gives to the sessions it asks to open.

use std::fmt;

/// Identifies one translation session of a direction. Never reused, so a
/// late event from a closed session cannot be mistaken for a newer one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(u64);

impl SessionId {
    /// Raw value, for logs and tests.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Debug for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "S{}", self.0)
    }
}

/// Hands out increasing [`SessionId`]s, starting at 1.
#[derive(Clone, Debug, Default)]
pub struct SessionIds {
    last: u64,
}

impl SessionIds {
    /// Next unused identifier.
    pub fn next_id(&mut self) -> SessionId {
        self.last += 1;
        SessionId(self.last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_increase_and_never_repeat() {
        let mut ids = SessionIds::default();
        let a = ids.next_id();
        let b = ids.next_id();
        assert!(b > a);
        assert_eq!(a.get(), 1);
        assert_eq!(format!("{b:?}"), "S2");
    }
}

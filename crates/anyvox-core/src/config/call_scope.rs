//! Which way a call is translated: the user's voice, the other party's,
//! or both. Each part is a chain of its own; changing the scope during a
//! call starts or stops only the chain concerned.

/// Directions translated in the call mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CallScope {
    /// The user's voice goes to the call translated, and the other party
    /// is heard translated.
    Both,
    /// Only the user's voice is translated.
    Mine,
    /// Only the other party is translated: neither the microphone nor the
    /// virtual cable is used. The default: it needs nothing installed.
    #[default]
    Other,
}

impl CallScope {
    /// Whether the user's voice is translated.
    pub const fn translates_mine(self) -> bool {
        matches!(self, Self::Both | Self::Mine)
    }

    /// Whether the other party is translated.
    pub const fn translates_other(self) -> bool {
        matches!(self, Self::Both | Self::Other)
    }

    /// The scope of the former per-direction switches: one of them alone,
    /// otherwise both (both off translated nothing, which no scope keeps).
    pub const fn from_directions(outbound: bool, inbound: bool) -> Self {
        match (outbound, inbound) {
            (true, false) => Self::Mine,
            (false, true) => Self::Other,
            _ => Self::Both,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_scope_translates_its_parts() {
        let table = [
            (CallScope::Both, true, true),
            (CallScope::Mine, true, false),
            (CallScope::Other, false, true),
        ];
        for (scope, mine, other) in table {
            assert_eq!(scope.translates_mine(), mine, "{scope:?}");
            assert_eq!(scope.translates_other(), other, "{scope:?}");
        }
    }

    #[test]
    fn former_switches_map_to_a_scope() {
        assert_eq!(CallScope::from_directions(true, true), CallScope::Both);
        assert_eq!(CallScope::from_directions(false, false), CallScope::Both);
        assert_eq!(CallScope::from_directions(true, false), CallScope::Mine);
        assert_eq!(CallScope::from_directions(false, true), CallScope::Other);
    }
}

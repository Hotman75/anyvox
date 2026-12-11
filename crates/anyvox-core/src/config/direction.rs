//! Translation direction.

/// One of the two translation directions, each with its own session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// The user's voice, translated and sent to the call.
    Outbound,
    /// The call's audio, translated and played to the user.
    Inbound,
}

impl Direction {
    /// Both directions, outbound first.
    pub const ALL: [Direction; 2] = [Self::Outbound, Self::Inbound];
}

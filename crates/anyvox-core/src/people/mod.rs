//! Each person heard recognised by their voice, so that each can be
//! translated with a voice of their own.
//!
//! - [`grouping`]: voice prints in, who spoke out;
//! - [`voices`]: which of the four voices a new person gets;
//! - [`heard`]: one block of that sound;
//! - [`line`]: the sound held back until who speaks is known.

pub mod grouping;
pub mod heard;
pub mod line;
pub mod voices;

/// People told apart at most; a fifth goes with the closest of them.
pub const MAX_PEOPLE: usize = 4;

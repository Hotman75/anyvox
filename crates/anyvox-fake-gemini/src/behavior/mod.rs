//! Building blocks of a scenario: what the fake does at each stage of a
//! connection.

pub mod faults;
pub mod goaway;
pub mod idle;
pub mod pacing;
pub(crate) mod prng;
pub mod translate;

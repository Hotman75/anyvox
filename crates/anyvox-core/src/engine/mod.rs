//! Engine assembly: directions, workers, commands and snapshot.

pub mod device_watch;
pub mod direction;
#[allow(clippy::module_inception)] // file name set by the plan's tree
pub mod engine;
pub mod handle;
pub mod toggle;
pub mod worker;

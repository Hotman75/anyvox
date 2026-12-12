//! One translation session: a Tokio task that owns the socket, and the two
//! non-blocking halves the core holds.

mod closing;
mod rx;
mod send;
mod shared;
mod task;
mod tx;
mod watchdog;

pub(crate) use rx::GeminiSessionRx;
pub(crate) use shared::Shared;
pub(crate) use task::{TaskContext, run};
pub(crate) use tx::GeminiSessionTx;

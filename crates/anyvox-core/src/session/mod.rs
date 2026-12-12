//! Translation session lifecycle: states, close reasons, state machine and supervision.

pub mod action;
pub mod backoff;
pub mod close_reason;
mod closing;
mod debounce;
pub mod event;
pub mod gate;
pub mod id;
pub mod machine;
pub mod playback;
pub mod policy;
pub mod renewal;
pub mod speech;
pub mod state;
pub mod supervisor;

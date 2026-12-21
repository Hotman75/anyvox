//! Translation session lifecycle: states, close reasons, state machine and supervision.

pub mod action;
pub mod backoff;
pub mod close_reason;
mod closing;
mod debounce;
mod drain_feed;
pub mod event;
pub mod gate;
pub mod hold;
pub mod id;
pub mod machine;
mod open_session;
pub mod playback;
pub mod policy;
pub mod renewal;
pub mod speech;
pub mod state;
pub mod supervisor;
pub mod supervisor_output;
mod tail;

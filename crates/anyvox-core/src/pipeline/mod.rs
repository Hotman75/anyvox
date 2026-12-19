//! Per-block processing chains for both directions.
pub mod chain;
pub mod downlink;
pub mod inbound;
pub mod outbound;
pub mod recording;
pub mod router;
pub mod send_gating;
mod send_pace;
pub mod send_queue;
pub mod sent_levels;
pub mod silence_gate;
pub mod stage;
pub mod stages;
pub mod uplink;
pub mod whole_sentence;

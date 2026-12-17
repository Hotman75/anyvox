//! Internal audio format, fixed-size blocks and audio primitives.

pub mod block;
pub mod chunker;
pub mod convert;
pub mod drift;
pub mod fade;
pub mod format;
pub mod jitter;
pub mod jitter_margin;
pub mod level;
pub mod playback_stats;
pub mod resample;
pub mod ring;
pub mod voice_mix;

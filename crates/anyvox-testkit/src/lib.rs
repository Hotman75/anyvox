//! Test doubles: fake sources, sinks, sessions, devices, clock and calendar;
//! fake application volumes, voice separation and voice prints; in-memory
//! credential, settings, usage and volume journal stores; signals and WAV helpers.

pub mod assert_audio;
pub mod fake_app_volume;
pub mod fake_calendar;
pub mod fake_clock;
pub mod fake_devices;
pub mod fake_separation;
pub mod fake_session;
pub mod fake_sink;
pub mod fake_source;
pub mod fake_voice_prints;
pub mod memory_secrets;
pub mod memory_settings;
pub mod memory_usage;
pub mod memory_volume_restore;
pub mod onset;
pub mod segments;
pub mod signals;
pub mod wav;

mod shared;

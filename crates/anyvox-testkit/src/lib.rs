//! Test doubles: fake sources, sinks, sessions, devices, clock and calendar;
//! in-memory credential and settings stores; signals and WAV helpers.

pub mod assert_audio;
pub mod fake_calendar;
pub mod fake_clock;
pub mod fake_devices;
pub mod fake_session;
pub mod fake_sink;
pub mod fake_source;
pub mod memory_secrets;
pub mod memory_settings;
pub mod onset;
pub mod segments;
pub mod signals;
pub mod wav;

mod shared;

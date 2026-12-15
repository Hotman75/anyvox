//! Windows audio adapters: capture, playback, per-application capture, devices and virtual microphone (WASAPI).
//!
//! Every stream runs on its own system thread in the COM multithreaded
//! apartment and converts at the edge to the internal format (mono `f32`,
//! 48 kHz). Endpoints are always opened by their fixed identifier, never by
//! following the system default, and reopened by identifier when they come
//! back after a loss.

mod app_capture;
mod app_volume;
mod apps;
mod client;
mod com;
mod detached;
mod error;
mod format;
mod health;
mod priority;
mod retry;
mod stream_thread;
mod supervisor;

pub mod capture;
pub mod devices;
pub mod render;
pub mod virtual_mic;

pub use app_capture::{AppCapture, AppCaptureStatus};
pub use app_volume::WasapiAppVolume;
pub use apps::{WasapiAppCatalog, set_own_process_roots};
pub use capture::EndpointCapture;
pub use devices::WasapiDeviceCatalog;
pub use priority::{EngineThread, engine_thread, keep_process_responsive};
pub use render::EndpointRender;
pub use virtual_mic::VbCableVirtualMic;

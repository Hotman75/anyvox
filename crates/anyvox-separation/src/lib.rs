//! Each person recognised by their voice on this computer, without anything
//! leaving it.
//!
//! - [`files`]: the runtime and the model, found and checked;
//! - [`install`]: both put in their folder from where they are published;
//! - `runtime`: ONNX Runtime, loaded once per process;
//! - [`model`]: why a model gives nothing;
//! - `model_thread`: a model on a thread of its own;
//! - [`speakers`]: the engine's blocks in, voice prints out.

pub mod files;
pub mod install;
pub mod model;
mod model_thread;
mod runtime;
pub mod speakers;

pub use speakers::LocalVoicePrints;

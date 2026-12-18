//! Voices told apart on this computer, without anything leaving it: two
//! people speaking at once come out as two voices, and each person is
//! recognised by their voice ([`speakers`]).
//!
//! - [`files`]: the runtime and the model, found and checked;
//! - [`install`]: both put in their folder from where they are published;
//! - `runtime`: ONNX Runtime, loaded once per process;
//! - [`model`]: one window of sound through the model;
//! - [`level`]: its voices brought back to the level of what was heard;
//! - [`stitch`]: windows joined into two continuous voices;
//! - [`stream`]: the engine's blocks in, two voices' blocks out;
//! - `model_thread`: a model on a thread of its own;
//! - [`worker`]: the separator on such a thread;
//! - [`separation`]: the engine's port.

pub mod files;
pub mod install;
pub mod level;
pub mod model;
mod model_thread;
mod runtime;
pub mod separation;
pub mod speakers;
pub mod stitch;
pub mod stream;
pub mod worker;

pub use separation::LocalSeparation;
pub use speakers::LocalVoicePrints;

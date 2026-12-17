//! Voice separation on this computer: two people speaking at once come out
//! as two voices, without anything leaving the machine.
//!
//! - [`files`]: the runtime and the model, found and checked;
//! - [`install`]: both put in their folder from where they are published;
//! - `runtime`: ONNX Runtime, loaded once per process;
//! - [`model`]: one window of sound through the model;
//! - [`level`]: its voices brought back to the level of what was heard;
//! - [`stitch`]: windows joined into two continuous voices;
//! - [`stream`]: the engine's blocks in, two voices' blocks out;
//! - [`worker`]: all of it on a thread of its own;
//! - [`separation`]: the engine's port.

pub mod files;
pub mod install;
pub mod level;
pub mod model;
mod runtime;
pub mod separation;
pub mod stitch;
pub mod stream;
pub mod worker;

pub use separation::LocalSeparation;

//! Each person recognised by their voice: a print of what was heard in the
//! last second and a half, four times a second.
//!
//! - `fft`, [`fbank`]: the spectrum the model was taught;
//! - [`pitch`]: whether a voice is deep or high;
//! - [`print_model`]: the model, a window of spectrum in, a print out;
//! - [`stream`]: the engine's blocks in, prints out;
//! - [`prints`]: the engine's port, on a thread of its own.

pub mod fbank;
mod fft;
pub mod pitch;
pub mod print_model;
pub mod prints;
pub mod stream;

pub use prints::LocalVoicePrints;

//! Each person recognised by their voice: a print of what was heard in the
//! last second and a half, four times a second.
//!
//! - `fft`, [`fbank`]: the spectrum the model was taught;
//! - [`pitch`]: the pitch of a voice;
//! - [`register`]: whether a voice is high or deep, from its prints and its pitch;
//! - [`print_model`]: the model, a window of spectrum in, a print out;
//! - [`stream`]: the engine's blocks in, prints out;
//! - [`prints`]: the engine's port, on a thread of its own.

pub mod fbank;
mod fft;
pub mod pitch;
pub mod print_model;
pub mod prints;
pub mod register;
pub mod stream;

pub use prints::LocalVoicePrints;

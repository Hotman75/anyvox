//! The "listen" mode's handling of the original sound: the listened
//! application is lowered while the translation plays ([`ducker`]) and the
//! capture, assumed to follow that volume (hypothesis H31, not validated),
//! is brought back to its own level before translation ([`compensation`]). [`app_lowering`] applies the
//! lowering to the application and always sets it back, even after a
//! crash (through a journal).

pub mod app_lowering;
pub mod compensation;
pub mod ducker;

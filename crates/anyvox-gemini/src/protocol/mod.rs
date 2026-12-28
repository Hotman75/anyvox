//! Wire format of the Live API, of the voice list and of the speech
//! answers, and classification of closures. Field names come from the
//! official documentation and from recordings of the real service only.

pub(crate) mod client_msg;
pub(crate) mod close;
pub(crate) mod interaction;
pub(crate) mod server_msg;
pub(crate) mod setup;
pub(crate) mod speech_refusal;
pub(crate) mod text_generation;
pub(crate) mod voice_list;
pub(crate) mod wav;

//! Wire format of the Live API and of the voice list, and classification of
//! closures. Field names come from the official documentation and from
//! recordings of the real service only.

pub(crate) mod client_msg;
pub(crate) mod close;
pub(crate) mod server_msg;
pub(crate) mod setup;
pub(crate) mod voice_list;

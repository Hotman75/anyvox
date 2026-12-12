//! WebSocket client for the Gemini Live Translate API.
//!
//! [`GeminiConnector`] implements the core's
//! [`TranslationConnector`](anyvox_core::ports::translation::TranslationConnector):
//! each session runs as a task on a Tokio runtime the caller provides, while
//! the core sees only non-blocking halves. [`GeminiVoiceCatalog`] implements
//! [`VoiceCatalog`](anyvox_core::ports::voice_catalog::VoiceCatalog) over
//! HTTPS.
//!
//! The API key is read from the credential store on every use, sent only in
//! the `x-goog-api-key` header, and appears in no error and no log. Server
//! closures are classified into
//! [`CloseReason`](anyvox_core::session::close_reason::CloseReason); raw
//! server reasons never leave this crate.

mod config;
mod connector;
mod endpoint;
mod protocol;
mod session;
mod tls;
mod transport;
mod usage;
mod voices;

pub use config::ClientConfig;
pub use connector::GeminiConnector;
pub use endpoint::{Endpoint, EndpointError};
pub use voices::GeminiVoiceCatalog;

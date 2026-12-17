//! WebSocket client for the Gemini Live Translate API.
//!
//! [`GeminiConnector`] implements the core's
//! [`TranslationConnector`](anyvox_core::ports::translation::TranslationConnector):
//! each session runs as a task on a Tokio runtime the caller provides, while
//! the core sees only non-blocking halves. [`GeminiVoiceCatalog`] implements
//! [`VoiceCatalog`](anyvox_core::ports::voice_catalog::VoiceCatalog) over
//! HTTPS, and [`GeminiVoicePreview`] the
//! [`VoicePreview`](anyvox_core::ports::voice_preview::VoicePreview): a
//! short sentence said by one voice. [`CatalogDownload`] fetches the latest published language
//! catalog (the service publishes none) or model name, without any key;
//! [`open_file`] streams a larger published file, without any key either;
//! [`ModelCell`] hands a new model name to the next sessions.
//!
//! The API key is read from the credential store on every use, sent only in
//! the `x-goog-api-key` header, and appears in no error and no log. Server
//! closures are classified into
//! [`CloseReason`](anyvox_core::session::close_reason::CloseReason); raw
//! server reasons never leave this crate.

mod catalog_download;
mod config;
mod connector;
mod endpoint;
mod file_download;
mod http;
mod model_cell;
mod protocol;
mod session;
mod tls;
mod transport;
mod usage;
mod voice_preview;
mod voices;

pub use catalog_download::{
    CatalogDownload, MAX_CATALOG_BYTES, PUBLISHED_LANGUAGE_CATALOG_URL, PUBLISHED_MODEL_URL,
};
pub use config::ClientConfig;
pub use connector::GeminiConnector;
pub use endpoint::{Endpoint, EndpointError};
pub use file_download::open_file;
pub use model_cell::ModelCell;
pub use voice_preview::GeminiVoicePreview;
pub use voices::GeminiVoiceCatalog;

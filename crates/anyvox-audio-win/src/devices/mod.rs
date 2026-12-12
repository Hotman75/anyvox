//! Audio endpoints: catalog, classification and change notifications.

mod catalog;
mod classify;
pub(crate) mod endpoints;
mod notifications;
mod properties;

pub use catalog::WasapiDeviceCatalog;

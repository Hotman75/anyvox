//! Catalog of languages offered in the interface: shipped file, cache of
//! the last download, and the download of the latest published version at
//! start-up. Codes only; names come from the system in the interface.

pub mod embedded;
pub mod service;

pub use service::{CatalogOrigin, CurrentCatalog, LanguageCatalogService};

/// Name of the interface event carrying a
/// [`LanguageCatalogDto`](crate::dto::language_catalog::LanguageCatalogDto)
/// when a newer catalog is adopted.
pub const LANGUAGE_CATALOG_CHANNEL: &str = "languages:catalog";

//! The language catalog shipped with the application, last resort when
//! neither the download nor the cache gives one.

use anyvox_core::config::language_catalog::LanguageCatalog;
use anyvox_store::language_catalog_file;

/// `data/languages.json` at build time.
const EMBEDDED: &[u8] = include_bytes!("../../../../../data/languages.json");

/// The shipped catalog, or `None` if it does not pass the checks (a test
/// guards against that; the interface then falls back on its own copy).
pub fn embedded() -> Option<LanguageCatalog> {
    match language_catalog_file::parse(EMBEDDED) {
        Ok(catalog) => Some(catalog),
        Err(error) => {
            log::error!("languages: shipped catalog refused ({error:?})");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_catalog_is_valid() {
        assert!(embedded().is_some());
    }
}

//! Last language catalog downloaded, kept in the data folder for the next
//! start without network.
//!
//! Only a document [`parse`](crate::language_catalog_file::parse) accepts
//! is ever written, and it is checked again when read: a damaged or edited
//! cache is ignored, never trusted.

use std::fs;
use std::io::Read;
use std::path::PathBuf;

use anyvox_core::config::language_catalog::LanguageCatalog;
use anyvox_core::error::ErrorCode;

use crate::json_file;
use crate::language_catalog_file::{self, CatalogFileError, MAX_FILE_BYTES};
use crate::paths::DataDir;

/// Cache of the language catalog, in `languages.json` of the data folder.
#[derive(Debug)]
pub struct LanguageCatalogCache {
    path: PathBuf,
}

/// Why a document was not cached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CacheSaveError {
    /// The document is refused (nothing written).
    Invalid(CatalogFileError),
    /// The file could not be written.
    Io(ErrorCode),
}

impl LanguageCatalogCache {
    /// Cache in `dir`.
    pub fn new(dir: &DataDir) -> Self {
        Self {
            path: dir.language_catalog_path(),
        }
    }

    /// The cached catalog, or `None` if there is none or it is unreadable
    /// or refused.
    pub fn load(&self) -> Option<LanguageCatalog> {
        // Bounded read: one byte past the limit is enough to refuse a file
        // that is too large, even one growing while it is read.
        let limit = u64::try_from(MAX_FILE_BYTES).ok()?.saturating_add(1);
        let mut bytes = Vec::new();
        fs::File::open(&self.path)
            .ok()?
            .take(limit)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > MAX_FILE_BYTES {
            return None;
        }
        language_catalog_file::parse(&bytes).ok()
    }

    /// Checks `bytes` and, if accepted, replaces the cache with them.
    /// Returns the catalog they hold.
    pub fn save(&self, bytes: &[u8]) -> Result<LanguageCatalog, CacheSaveError> {
        let catalog = language_catalog_file::parse(bytes).map_err(CacheSaveError::Invalid)?;
        json_file::write_bytes_atomic(&self.path, bytes)
            .map_err(|_| CacheSaveError::Io(ErrorCode::SettingsUnavailable))?;
        Ok(catalog)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &[u8] =
        br#"{"schema":1,"retrieved":"2027-01-03","languages":["fr","en"],"regions":{"fr":"FR"}}"#;

    fn scratch(name: &str) -> DataDir {
        let dir = std::env::temp_dir().join(format!(
            "anyvox-store-languages-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        DataDir::at(dir)
    }

    #[test]
    fn missing_cache_is_none() {
        let dir = scratch("missing");
        assert_eq!(LanguageCatalogCache::new(&dir).load(), None);
    }

    #[test]
    fn saves_then_loads() {
        let dir = scratch("roundtrip");
        let cache = LanguageCatalogCache::new(&dir);
        let saved = cache.save(GOOD).unwrap();
        assert_eq!(cache.load(), Some(saved));
        fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn refused_documents_are_not_written() {
        let dir = scratch("refused");
        let cache = LanguageCatalogCache::new(&dir);
        cache.save(GOOD).unwrap();
        assert_eq!(
            cache.save(b"<html>"),
            Err(CacheSaveError::Invalid(CatalogFileError::Malformed))
        );
        assert_eq!(cache.load().unwrap().retrieved(), "2027-01-03");
        fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn a_document_at_the_size_limit_is_read() {
        let dir = scratch("limit");
        fs::create_dir_all(dir.root()).unwrap();
        let mut bytes = GOOD.to_vec();
        bytes.resize(MAX_FILE_BYTES, b' ');
        fs::write(dir.language_catalog_path(), bytes).unwrap();
        assert!(LanguageCatalogCache::new(&dir).load().is_some());
        fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn a_damaged_cache_is_ignored() {
        let dir = scratch("damaged");
        fs::create_dir_all(dir.root()).unwrap();
        fs::write(dir.language_catalog_path(), b"{ not json").unwrap();
        assert_eq!(LanguageCatalogCache::new(&dir).load(), None);
        fs::write(dir.language_catalog_path(), vec![b' '; MAX_FILE_BYTES + 1]).unwrap();
        assert_eq!(LanguageCatalogCache::new(&dir).load(), None);
        fs::write(dir.language_catalog_path(), vec![b' '; 4 * MAX_FILE_BYTES]).unwrap();
        assert_eq!(LanguageCatalogCache::new(&dir).load(), None);
        fs::remove_dir_all(dir.root()).unwrap();
    }
}

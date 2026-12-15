//! Last model file downloaded, kept in the data folder for the next start
//! without network. Checked when written and again when read, as
//! [`language_catalog_cache`](crate::language_catalog_cache) does.

use std::path::PathBuf;

use anyvox_core::error::ErrorCode;

use crate::json_file;
use crate::model_file::{self, MAX_FILE_BYTES, ModelFileError, PublishedModel};
use crate::paths::DataDir;

/// Cache of the model file, in `model.json` of the data folder.
#[derive(Debug)]
pub struct ModelCache {
    path: PathBuf,
}

/// Why a document was not cached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelSaveError {
    /// The document is refused (nothing written).
    Invalid(ModelFileError),
    /// The file could not be written.
    Io(ErrorCode),
}

impl ModelCache {
    /// Cache in `dir`.
    pub fn new(dir: &DataDir) -> Self {
        Self {
            path: dir.model_path(),
        }
    }

    /// The cached model, or `None` if there is none or it is unreadable or
    /// refused.
    pub fn load(&self) -> Option<PublishedModel> {
        let bytes = json_file::read_bounded(&self.path, MAX_FILE_BYTES)?;
        model_file::parse(&bytes).ok()
    }

    /// Checks `bytes` and, if accepted, replaces the cache with them.
    pub fn save(&self, bytes: &[u8]) -> Result<PublishedModel, ModelSaveError> {
        let model = model_file::parse(bytes).map_err(ModelSaveError::Invalid)?;
        json_file::write_bytes_atomic(&self.path, bytes)
            .map_err(|_| ModelSaveError::Io(ErrorCode::SettingsUnavailable))?;
        Ok(model)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const GOOD: &[u8] = br#"{"schema":1,"retrieved":"2027-01-03","model":"models/a"}"#;

    fn scratch(name: &str) -> DataDir {
        let dir =
            std::env::temp_dir().join(format!("anyvox-store-model-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        DataDir::at(dir)
    }

    #[test]
    fn saves_then_loads_only_valid_documents() {
        let dir = scratch("roundtrip");
        let cache = ModelCache::new(&dir);
        assert_eq!(cache.load(), None);
        let saved = cache.save(GOOD).unwrap();
        assert_eq!(
            cache.save(b"<html>"),
            Err(ModelSaveError::Invalid(ModelFileError::Malformed))
        );
        assert_eq!(cache.load(), Some(saved));
        fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn a_damaged_cache_is_ignored() {
        let dir = scratch("damaged");
        fs::create_dir_all(dir.root()).unwrap();
        for bytes in [b"{ not json".to_vec(), vec![b' '; MAX_FILE_BYTES + 1]] {
            fs::write(dir.model_path(), bytes).unwrap();
            assert_eq!(ModelCache::new(&dir).load(), None);
        }
        fs::remove_dir_all(dir.root()).unwrap();
    }
}

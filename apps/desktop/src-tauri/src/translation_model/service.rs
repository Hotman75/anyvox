//! Which model the sessions ask for, and its refresh.
//!
//! At start: the newer of the cache and the shipped file, read at once. Then
//! a background thread downloads the published file: at start, every
//! [`REFRESH_EVERY`], and when the service refuses the model (at most once
//! per [`REFUSAL_PAUSE`]). What is published replaces the cache whatever
//! their dates, so a mistake in a published file, its date included, is
//! undone by publishing again; only a file older than the shipped one is
//! left out. A change applies from the next session; a failed download
//! changes nothing.

use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use anyvox_core::error::ErrorCode;
use anyvox_gemini::{ClientConfig, ModelCell};
use anyvox_store::ModelCache;
use anyvox_store::model_file::{self, PublishedModel};

use crate::translation_model::embedded::embedded;

/// Time between two looks at the published file.
const REFRESH_EVERY: Duration = Duration::from_secs(12 * 60 * 60);

/// Least time between two downloads, however often the model is refused.
const REFUSAL_PAUSE: Duration = Duration::from_secs(60);

/// Holds the model in use.
#[derive(Debug)]
pub struct TranslationModelService {
    cache: ModelCache,
    shipped: Option<PublishedModel>,
    current: Mutex<Option<PublishedModel>>,
    cell: ModelCell,
}

impl TranslationModelService {
    /// The newer of `cache` and the shipped file (the cache on a tie).
    pub fn load(cache: ModelCache) -> Self {
        Self::with_embedded(cache, embedded())
    }

    fn with_embedded(cache: ModelCache, shipped: Option<PublishedModel>) -> Self {
        let current = match (cache.load(), &shipped) {
            (Some(cached), Some(shipped)) if shipped.is_newer_than(&cached) => {
                Some(shipped.clone())
            }
            (Some(cached), _) => Some(cached),
            (None, shipped) => shipped.clone(),
        };
        let cell = ModelCell::new(current.as_ref().map_or_else(
            || ClientConfig::default().model,
            |model| model.name().to_owned(),
        ));
        Self {
            cache,
            shipped,
            current: Mutex::new(current),
            cell,
        }
    }

    /// The name the sessions read when they open.
    pub fn cell(&self) -> ModelCell {
        self.cell.clone()
    }

    /// Checks downloaded `bytes` and uses them (then caches them) unless
    /// they are older than the shipped file. Returns whether they are used.
    fn apply_download(&self, bytes: &[u8]) -> bool {
        let downloaded = match model_file::parse(bytes) {
            Ok(model) => model,
            Err(error) => {
                log::warn!("model: downloaded file refused ({error:?})");
                return false;
            }
        };
        if let Some(shipped) = &self.shipped
            && shipped.is_newer_than(&downloaded)
        {
            log::info!("model: downloaded file older than the shipped one");
            return false;
        }
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        if current.as_ref() == Some(&downloaded) {
            return true;
        }
        if let Err(error) = self.cache.save(bytes) {
            // Used all the same: only the next start without network loses it.
            log::warn!("model: downloaded file not cached ({error:?})");
        }
        log::info!(
            "model: {} of {} in use",
            downloaded.name(),
            downloaded.retrieved()
        );
        self.cell.set(downloaded.name());
        *current = Some(downloaded);
        true
    }

    /// Keeps the model up to date with `fetch`, on a background thread that
    /// lives as long as the process.
    pub fn spawn_refresh(
        self: &Arc<Self>,
        fetch: impl Fn() -> Result<Vec<u8>, ErrorCode> + Send + 'static,
    ) -> io::Result<()> {
        let service = Arc::clone(self);
        thread::Builder::new()
            .name("anyvox-model".to_owned())
            .spawn(move || {
                loop {
                    let looked_at = Instant::now();
                    // The download logs its own failures.
                    if let Ok(bytes) = fetch() {
                        service.apply_download(&bytes);
                    }
                    if service.cell.wait_refused(REFRESH_EVERY) {
                        log::warn!("model: refused by the service, looking for a newer one");
                        thread::sleep(REFUSAL_PAUSE.saturating_sub(looked_at.elapsed()));
                    }
                }
            })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use anyvox_store::DataDir;

    use super::*;

    fn document(retrieved: &str, name: &str) -> Vec<u8> {
        format!(r#"{{"schema":1,"retrieved":"{retrieved}","model":"models/{name}"}}"#).into_bytes()
    }

    fn scratch(name: &str) -> DataDir {
        let dir = std::env::temp_dir().join(format!(
            "anyvox-desktop-model-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        DataDir::at(dir)
    }

    fn service(dir: &DataDir, shipped: &str) -> TranslationModelService {
        TranslationModelService::with_embedded(
            ModelCache::new(dir),
            model_file::parse(&document(shipped, "shipped")).ok(),
        )
    }

    #[test]
    fn starts_on_the_newer_of_cache_and_shipped() {
        let dir = scratch("newer");
        assert_eq!(service(&dir, "2026-12-15").cell().name(), "models/shipped");
        ModelCache::new(&dir)
            .save(&document("2027-01-03", "cached"))
            .unwrap();
        assert_eq!(service(&dir, "2026-12-15").cell().name(), "models/cached");
        assert_eq!(service(&dir, "2027-02-01").cell().name(), "models/shipped");
        fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn without_any_file_the_client_default_stays() {
        let dir = scratch("none");
        let service = TranslationModelService::with_embedded(ModelCache::new(&dir), None);
        assert_eq!(service.cell().name(), ClientConfig::default().model);
    }

    #[test]
    fn a_newer_download_is_used_and_cached() {
        let dir = scratch("adopt");
        let service = service(&dir, "2026-12-15");
        let cell = service.cell();
        assert!(service.apply_download(&document("2027-01-03", "new")));
        assert_eq!(cell.name(), "models/new");
        assert_eq!(ModelCache::new(&dir).load().unwrap().name(), "models/new");
        fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn a_wrong_date_is_undone_by_publishing_again() {
        let dir = scratch("wrong-date");
        ModelCache::new(&dir)
            .save(&document("2062-01-03", "mistake"))
            .unwrap();
        let service = service(&dir, "2026-12-15");
        assert_eq!(service.cell().name(), "models/mistake");
        assert!(service.apply_download(&document("2027-01-04", "fixed")));
        assert_eq!(service.cell().name(), "models/fixed");
        assert_eq!(ModelCache::new(&dir).load().unwrap().name(), "models/fixed");
        fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn a_download_refused_or_older_than_the_shipped_file_changes_nothing() {
        let dir = scratch("older");
        let service = service(&dir, "2026-12-15");
        assert!(!service.apply_download(&document("2026-12-14", "old")));
        assert!(!service.apply_download(b"<html>"));
        assert_eq!(service.cell().name(), "models/shipped");
        assert_eq!(ModelCache::new(&dir).load(), None);
    }
}

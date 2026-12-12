//! Which language catalog the interface sees, and its refresh at start-up.
//!
//! At start: the newer of the cache and the shipped file, read at once
//! (local files only). Then, on a background thread, the published catalog
//! is downloaded, checked, and adopted (then cached) unless older than the
//! one in use. A failed download changes nothing: the start never waits for it.

use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use anyvox_core::config::language_catalog::LanguageCatalog;
use anyvox_core::error::ErrorCode;
use anyvox_store::LanguageCatalogCache;
use anyvox_store::language_catalog_file;

use crate::language_catalog::embedded::embedded;

/// Where the catalog in use comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogOrigin {
    /// The file shipped with the application.
    Embedded,
    /// The cache of an earlier download.
    Cache,
    /// This start's download.
    Download,
}

/// The catalog in use and its origin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentCatalog {
    /// The catalog.
    pub catalog: Arc<LanguageCatalog>,
    /// Where it comes from.
    pub origin: CatalogOrigin,
}

/// Holds the catalog in use. Shared by the commands and the refresh thread.
#[derive(Debug)]
pub struct LanguageCatalogService {
    cache: LanguageCatalogCache,
    current: Mutex<Option<CurrentCatalog>>,
}

impl LanguageCatalogService {
    /// The newer of `cache` and the shipped catalog (the cache on a tie: it
    /// was downloaded, so it is at least as fresh).
    pub fn load(cache: LanguageCatalogCache) -> Self {
        Self::with_embedded(cache, embedded())
    }

    /// As [`load`](Self::load), with a given shipped catalog.
    fn with_embedded(cache: LanguageCatalogCache, shipped: Option<LanguageCatalog>) -> Self {
        let cached = cache.load();
        let current = match (cached, shipped) {
            (Some(cached), Some(shipped)) if shipped.is_newer_than(&cached) => {
                Some(current(shipped, CatalogOrigin::Embedded))
            }
            (Some(cached), _) => Some(current(cached, CatalogOrigin::Cache)),
            (None, Some(shipped)) => Some(current(shipped, CatalogOrigin::Embedded)),
            (None, None) => None,
        };
        Self {
            cache,
            current: Mutex::new(current),
        }
    }

    /// The catalog in use, if any.
    pub fn current(&self) -> Option<CurrentCatalog> {
        self.lock().clone()
    }

    /// Checks downloaded `bytes` and adopts them unless they are older than
    /// the catalog in use. Only an adopted download is cached: an older one
    /// must not replace a newer cache. Returns the catalog if adopted.
    pub fn apply_download(&self, bytes: &[u8]) -> Option<Arc<LanguageCatalog>> {
        let downloaded = match language_catalog_file::parse(bytes) {
            Ok(catalog) => catalog,
            Err(error) => {
                log::warn!("languages: downloaded catalog refused ({error:?})");
                return None;
            }
        };
        let mut current = self.lock();
        if let Some(in_use) = current.as_ref()
            && in_use.catalog.is_newer_than(&downloaded)
        {
            log::info!("languages: downloaded catalog older than the one in use");
            return None;
        }
        if let Err(error) = self.cache.save(bytes) {
            // Adopted all the same: only the next start without network loses it.
            log::warn!("languages: downloaded catalog not cached ({error:?})");
        }
        let adopted = current.insert(self::current(downloaded, CatalogOrigin::Download));
        log::info!(
            "languages: catalog of {} in use ({} languages)",
            adopted.catalog.retrieved(),
            adopted.catalog.languages().len()
        );
        Some(Arc::clone(&adopted.catalog))
    }

    /// Downloads with `fetch` on a background thread, then calls
    /// `on_change` with the catalog if it was adopted.
    pub fn spawn_refresh(
        self: &Arc<Self>,
        fetch: impl FnOnce() -> Result<Vec<u8>, ErrorCode> + Send + 'static,
        on_change: impl FnOnce(&LanguageCatalog) + Send + 'static,
    ) -> io::Result<JoinHandle<()>> {
        let service = Arc::clone(self);
        thread::Builder::new()
            .name("anyvox-languages".to_owned())
            .spawn(move || {
                let Ok(bytes) = fetch() else {
                    // The download logged why; the catalog in use stays.
                    return;
                };
                if let Some(catalog) = service.apply_download(&bytes) {
                    on_change(&catalog);
                }
            })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<CurrentCatalog>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn current(catalog: LanguageCatalog, origin: CatalogOrigin) -> CurrentCatalog {
    CurrentCatalog {
        catalog: Arc::new(catalog),
        origin,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc;

    use anyvox_store::DataDir;
    use anyvox_store::language_catalog_file::parse;

    use super::*;

    fn document(retrieved: &str, languages: &[&str]) -> Vec<u8> {
        let languages: Vec<String> = languages.iter().map(|l| format!("\"{l}\"")).collect();
        format!(
            r#"{{"schema":1,"retrieved":"{retrieved}","languages":[{}]}}"#,
            languages.join(",")
        )
        .into_bytes()
    }

    fn scratch(name: &str) -> DataDir {
        let dir = std::env::temp_dir().join(format!(
            "anyvox-desktop-languages-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        DataDir::at(dir)
    }

    fn shipped(retrieved: &str) -> Option<LanguageCatalog> {
        parse(&document(retrieved, &["fr", "en"])).ok()
    }

    #[test]
    fn starts_on_the_shipped_catalog_without_cache() {
        let dir = scratch("shipped");
        let service = LanguageCatalogService::load(LanguageCatalogCache::new(&dir));
        assert_eq!(service.current().unwrap().origin, CatalogOrigin::Embedded);
    }

    #[test]
    fn prefers_the_newer_of_cache_and_shipped() {
        let dir = scratch("newer");
        LanguageCatalogCache::new(&dir)
            .save(&document("2027-01-03", &["fr", "de"]))
            .unwrap();
        let service = LanguageCatalogService::with_embedded(
            LanguageCatalogCache::new(&dir),
            shipped("2026-12-12"),
        );
        assert_eq!(service.current().unwrap().origin, CatalogOrigin::Cache);
        let service = LanguageCatalogService::with_embedded(
            LanguageCatalogCache::new(&dir),
            shipped("2027-02-01"),
        );
        assert_eq!(service.current().unwrap().origin, CatalogOrigin::Embedded);
        fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn adopts_and_caches_a_valid_download() {
        let dir = scratch("adopt");
        let service = Arc::new(LanguageCatalogService::with_embedded(
            LanguageCatalogCache::new(&dir),
            shipped("2026-12-12"),
        ));
        let (tx, rx) = mpsc::channel();
        service
            .spawn_refresh(
                || Ok(document("2027-01-03", &["fr", "en", "eo"])),
                move |catalog| tx.send(catalog.languages().len()).unwrap(),
            )
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(rx.recv().unwrap(), 3);
        assert_eq!(service.current().unwrap().origin, CatalogOrigin::Download);
        let cached = LanguageCatalogCache::new(&dir).load().unwrap();
        assert_eq!(cached.retrieved(), "2027-01-03");
        fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn keeps_the_catalog_in_use_on_failure() {
        let dir = scratch("failure");
        let service = Arc::new(LanguageCatalogService::with_embedded(
            LanguageCatalogCache::new(&dir),
            shipped("2026-12-12"),
        ));
        let before = service.current();
        for fetch in [Err(ErrorCode::Network), Ok(b"<html>".to_vec())] {
            service
                .spawn_refresh(move || fetch, |_| panic!("nothing to adopt"))
                .unwrap()
                .join()
                .unwrap();
        }
        assert_eq!(service.current(), before);
        assert_eq!(LanguageCatalogCache::new(&dir).load(), None);
    }

    #[test]
    fn an_older_download_is_neither_cached_nor_adopted() {
        let dir = scratch("older");
        let service = LanguageCatalogService::with_embedded(
            LanguageCatalogCache::new(&dir),
            shipped("2027-02-01"),
        );
        assert!(
            service
                .apply_download(&document("2027-01-03", &["fr"]))
                .is_none()
        );
        assert_eq!(service.current().unwrap().origin, CatalogOrigin::Embedded);
        assert_eq!(LanguageCatalogCache::new(&dir).load(), None);
        let _ = fs::remove_dir_all(dir.root());
    }

    #[test]
    fn an_older_download_keeps_a_newer_cache() {
        let dir = scratch("older-cache");
        LanguageCatalogCache::new(&dir)
            .save(&document("2027-03-01", &["fr", "de"]))
            .unwrap();
        let service = LanguageCatalogService::with_embedded(
            LanguageCatalogCache::new(&dir),
            shipped("2026-12-12"),
        );
        assert!(
            service
                .apply_download(&document("2027-01-03", &["fr"]))
                .is_none()
        );
        let cached = LanguageCatalogCache::new(&dir).load().unwrap();
        assert_eq!(cached.retrieved(), "2027-03-01");
        fs::remove_dir_all(dir.root()).unwrap();
    }
}

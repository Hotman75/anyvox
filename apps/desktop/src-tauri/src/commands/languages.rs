//! Catalog of languages offered in the interface.

use crate::dto::language_catalog::LanguageCatalogDto;
use crate::language_catalog::LanguageCatalogService;

/// The catalog in use, or `None` if even the shipped one was refused (the
/// interface then uses its own copy). Never waits for the download.
pub fn language_catalog(service: &LanguageCatalogService) -> Option<LanguageCatalogDto> {
    service.current().as_ref().map(LanguageCatalogDto::from)
}

/// Tauri wrappers.
pub mod ipc {
    use std::sync::Arc;

    use tauri::State;

    use crate::dto::language_catalog::LanguageCatalogDto;
    use crate::language_catalog::LanguageCatalogService;

    #[tauri::command]
    pub fn language_catalog(
        service: State<'_, Arc<LanguageCatalogService>>,
    ) -> Option<LanguageCatalogDto> {
        super::language_catalog(&service)
    }
}

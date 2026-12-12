//! Language catalog sent to the interface: codes, aliases and the country
//! shown by default for each language. Names are left to the interface
//! (`Intl.DisplayNames`).

use std::collections::BTreeMap;

use anyvox_core::config::language_catalog::LanguageCatalog;
use serde::Serialize;

use crate::language_catalog::{CatalogOrigin, CurrentCatalog};

/// Where the catalog comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CatalogOriginDto {
    /// Shipped with the application.
    Embedded,
    /// Cache of an earlier download.
    Cache,
    /// Downloaded at this start.
    Download,
}

impl From<CatalogOrigin> for CatalogOriginDto {
    fn from(origin: CatalogOrigin) -> Self {
        match origin {
            CatalogOrigin::Embedded => Self::Embedded,
            CatalogOrigin::Cache => Self::Cache,
            CatalogOrigin::Download => Self::Download,
        }
    }
}

/// The catalog in use.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageCatalogDto {
    /// Day the list was read from its source, `YYYY-MM-DD`.
    pub retrieved: String,
    /// Where it comes from.
    pub origin: CatalogOriginDto,
    /// BCP-47 codes, in the file's order.
    pub languages: Vec<String>,
    /// Alias → listed language.
    pub aliases: BTreeMap<String, String>,
    /// Language → ISO 3166-1 alpha-2 country shown by default.
    pub regions: BTreeMap<String, String>,
}

impl LanguageCatalogDto {
    /// DTO of `catalog`, from `origin`.
    pub fn new(catalog: &LanguageCatalog, origin: CatalogOrigin) -> Self {
        Self {
            retrieved: catalog.retrieved().to_owned(),
            origin: origin.into(),
            languages: catalog
                .languages()
                .iter()
                .map(|code| code.as_str().to_owned())
                .collect(),
            aliases: catalog
                .aliases()
                .iter()
                .map(|(alias, target)| (alias.as_str().to_owned(), target.as_str().to_owned()))
                .collect(),
            regions: catalog
                .regions()
                .iter()
                .map(|(language, region)| (language.as_str().to_owned(), region.clone()))
                .collect(),
        }
    }
}

impl From<&CurrentCatalog> for LanguageCatalogDto {
    fn from(current: &CurrentCatalog) -> Self {
        Self::new(&current.catalog, current.origin)
    }
}

#[cfg(test)]
mod tests {
    use anyvox_store::language_catalog_file::parse;

    use super::*;

    #[test]
    fn serializes_codes_aliases_and_regions() {
        let catalog = parse(
            br#"{"schema":1,"retrieved":"2027-01-03","languages":["no","pt-BR"],"aliases":{"nb":"no"},"regions":{"pt-BR":"BR"}}"#,
        )
        .unwrap();
        let json =
            serde_json::to_value(LanguageCatalogDto::new(&catalog, CatalogOrigin::Cache)).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "retrieved": "2027-01-03",
                "origin": "cache",
                "languages": ["no", "pt-BR"],
                "aliases": { "nb": "no" },
                "regions": { "pt-BR": "BR" },
            })
        );
    }
}

//! Catalog of the languages the service translates: dated data, checked
//! once here so every reader (data file, cache, download) holds the same
//! guarantees.
//!
//! The catalog carries codes only. Names come from the system, so a
//! language added to the data shows without any change to the code.

use crate::config::bcp47;
use crate::config::languages::LanguageCode;

/// Most languages a catalog may list.
pub const MAX_LANGUAGES: usize = 500;
/// Most aliases a catalog may list.
pub const MAX_ALIASES: usize = 100;

/// Why a catalog was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogError {
    /// The date is not `YYYY-MM-DD`.
    MalformedDate,
    /// No language at all.
    Empty,
    /// More languages or aliases than allowed.
    TooLarge,
    /// A code is not a well-formed BCP-47 tag.
    MalformedCode,
    /// A code appears twice (case ignored), or an alias names a listed
    /// language.
    Duplicate,
    /// An alias or a region points to a language the catalog does not list.
    UnknownLanguage,
    /// A region is not two capital ASCII letters (ISO 3166-1 alpha-2).
    MalformedRegion,
}

/// Validated catalog of languages, with their aliases and the country shown
/// by default for each (a flag in the interface).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageCatalog {
    retrieved: String,
    languages: Vec<LanguageCode>,
    aliases: Vec<(LanguageCode, LanguageCode)>,
    regions: Vec<(LanguageCode, String)>,
}

impl LanguageCatalog {
    /// Checks and builds a catalog.
    ///
    /// - `retrieved`: day the list was read from the source, `YYYY-MM-DD`;
    /// - `languages`: well-formed, distinct BCP-47 codes, in display order;
    /// - `aliases`: `(alias, language)` pairs, the language being listed
    ///   and the alias not;
    /// - `regions`: `(language, country)` pairs, the language being listed
    ///   and the country an ISO 3166-1 alpha-2 code in capitals.
    ///
    /// Languages named by aliases and regions are compared without case and
    /// kept as `languages` spells them.
    pub fn new(
        retrieved: &str,
        languages: Vec<String>,
        aliases: Vec<(String, String)>,
        regions: Vec<(String, String)>,
    ) -> Result<Self, CatalogError> {
        if !is_date(retrieved) {
            return Err(CatalogError::MalformedDate);
        }
        if languages.is_empty() {
            return Err(CatalogError::Empty);
        }
        if languages.len() > MAX_LANGUAGES
            || aliases.len() > MAX_ALIASES
            || regions.len() > MAX_LANGUAGES
        {
            return Err(CatalogError::TooLarge);
        }
        let languages = languages
            .into_iter()
            .map(code)
            .collect::<Result<Vec<_>, _>>()?;
        if has_duplicates(languages.iter()) {
            return Err(CatalogError::Duplicate);
        }
        // The listed code as the catalog spells it: aliases and regions
        // point to it in that case, so readers can compare codes exactly.
        let canonical = |c: &LanguageCode| languages.iter().find(|l| same(l, c)).cloned();
        let listed = |c: &LanguageCode| canonical(c).is_some();

        let mut checked_aliases = Vec::with_capacity(aliases.len());
        for (alias, target) in aliases {
            let (alias, target) = (code(alias)?, code(target)?);
            if listed(&alias) {
                return Err(CatalogError::Duplicate);
            }
            let Some(target) = canonical(&target) else {
                return Err(CatalogError::UnknownLanguage);
            };
            checked_aliases.push((alias, target));
        }
        if has_duplicates(checked_aliases.iter().map(|(a, _)| a)) {
            return Err(CatalogError::Duplicate);
        }

        let mut checked_regions = Vec::with_capacity(regions.len());
        for (language, region) in regions {
            let Some(language) = canonical(&code(language)?) else {
                return Err(CatalogError::UnknownLanguage);
            };
            if !is_region(&region) {
                return Err(CatalogError::MalformedRegion);
            }
            checked_regions.push((language, region));
        }
        if has_duplicates(checked_regions.iter().map(|(l, _)| l)) {
            return Err(CatalogError::Duplicate);
        }

        Ok(Self {
            retrieved: retrieved.to_owned(),
            languages,
            aliases: checked_aliases,
            regions: checked_regions,
        })
    }

    /// Day the list was read from its source, `YYYY-MM-DD`.
    pub fn retrieved(&self) -> &str {
        &self.retrieved
    }

    /// Languages, in display order.
    pub fn languages(&self) -> &[LanguageCode] {
        &self.languages
    }

    /// `(alias, language)` pairs.
    pub fn aliases(&self) -> &[(LanguageCode, LanguageCode)] {
        &self.aliases
    }

    /// `(language, country)` pairs: the country shown by default.
    pub fn regions(&self) -> &[(LanguageCode, String)] {
        &self.regions
    }

    /// Whether `self` was read from its source later than `other`.
    pub fn is_newer_than(&self, other: &Self) -> bool {
        // `YYYY-MM-DD` sorts as text.
        self.retrieved > other.retrieved
    }
}

fn code(text: String) -> Result<LanguageCode, CatalogError> {
    if !bcp47::is_well_formed(&text) {
        return Err(CatalogError::MalformedCode);
    }
    LanguageCode::new(text).ok_or(CatalogError::MalformedCode)
}

/// BCP-47 codes compare without case.
fn same(a: &LanguageCode, b: &LanguageCode) -> bool {
    a.as_str().eq_ignore_ascii_case(b.as_str())
}

fn has_duplicates<'a>(codes: impl Iterator<Item = &'a LanguageCode>) -> bool {
    let mut seen: Vec<String> = Vec::new();
    for c in codes {
        let lower = c.as_str().to_ascii_lowercase();
        if seen.contains(&lower) {
            return true;
        }
        seen.push(lower);
    }
    false
}

fn is_region(region: &str) -> bool {
    region.len() == 2 && region.bytes().all(|b| b.is_ascii_uppercase())
}

/// `YYYY-MM-DD` with a month from 1 to 12 and a day from 1 to 31.
fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| -> Option<u32> {
        let part = &text[range];
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    matches!(
        (digits(0..4), digits(5..7), digits(8..10)),
        (Some(_), Some(1..=12), Some(1..=31))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(codes: &[&str]) -> Vec<String> {
        codes.iter().map(|c| (*c).to_owned()).collect()
    }

    fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect()
    }

    fn build(
        languages: &[&str],
        aliases: &[(&str, &str)],
        regions: &[(&str, &str)],
    ) -> Result<LanguageCatalog, CatalogError> {
        LanguageCatalog::new(
            "2026-12-12",
            strings(languages),
            pairs(aliases),
            pairs(regions),
        )
    }

    #[test]
    fn keeps_a_valid_catalog_in_order() {
        let catalog = build(
            &["fr", "pt-BR", "no"],
            &[("nb", "no")],
            &[("fr", "FR"), ("pt-BR", "BR")],
        )
        .unwrap();
        let codes: Vec<_> = catalog.languages().iter().map(|c| c.as_str()).collect();
        assert_eq!(codes, ["fr", "pt-BR", "no"]);
        assert_eq!(catalog.aliases()[0].0.as_str(), "nb");
        assert_eq!(catalog.regions()[1].1, "BR");
        assert_eq!(catalog.retrieved(), "2026-12-12");
    }

    #[test]
    fn refuses_bad_codes_and_duplicates() {
        assert_eq!(build(&[], &[], &[]), Err(CatalogError::Empty));
        assert_eq!(
            build(&["fr", "<b>"], &[], &[]),
            Err(CatalogError::MalformedCode)
        );
        assert_eq!(build(&["fr", "FR"], &[], &[]), Err(CatalogError::Duplicate));
        assert_eq!(
            build(&["fr", "no"], &[("no", "fr")], &[]),
            Err(CatalogError::Duplicate)
        );
        assert_eq!(
            build(&["fr"], &[("nb", "no")], &[]),
            Err(CatalogError::UnknownLanguage)
        );
        assert_eq!(
            build(&["fr"], &[], &[("de", "DE")]),
            Err(CatalogError::UnknownLanguage)
        );
        assert_eq!(
            build(&["fr"], &[], &[("fr", "fr")]),
            Err(CatalogError::MalformedRegion)
        );
        assert_eq!(
            build(&["fr"], &[], &[("fr", "FRA")]),
            Err(CatalogError::MalformedRegion)
        );
        assert_eq!(
            build(&["fr"], &[], &[("fr", "FR"), ("fr", "BE")]),
            Err(CatalogError::Duplicate)
        );
    }

    #[test]
    fn aliases_and_regions_take_the_case_of_the_listed_language() {
        let catalog = build(
            &["fr", "pt-BR"],
            &[("pt", "PT-br")],
            &[("pt-br", "BR"), ("FR", "FR")],
        )
        .unwrap();
        assert_eq!(catalog.aliases()[0].1.as_str(), "pt-BR");
        let regions: Vec<_> = catalog.regions().iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(regions, ["pt-BR", "fr"]);
    }

    #[test]
    fn refuses_oversized_catalogs() {
        let many: Vec<String> = (0..=MAX_LANGUAGES).map(|i| format!("x{i:03}")).collect();
        // Not well-formed either, but the size is checked first.
        assert_eq!(
            LanguageCatalog::new("2026-12-12", many, vec![], vec![]),
            Err(CatalogError::TooLarge)
        );
    }

    #[test]
    fn checks_and_compares_dates() {
        for date in [
            "2026-13-01",
            "2026-1-01",
            "26-12-12",
            "2026-12-00",
            "2026/12/12",
        ] {
            assert_eq!(
                LanguageCatalog::new(date, strings(&["fr"]), vec![], vec![]),
                Err(CatalogError::MalformedDate),
                "{date}"
            );
        }
        let older = LanguageCatalog::new("2026-12-12", strings(&["fr"]), vec![], vec![]).unwrap();
        let newer = LanguageCatalog::new("2027-01-03", strings(&["fr"]), vec![], vec![]).unwrap();
        assert!(newer.is_newer_than(&older));
        assert!(!older.is_newer_than(&newer));
        assert!(!older.is_newer_than(&older));
    }
}

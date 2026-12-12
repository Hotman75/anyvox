//! Well-formedness of BCP-47 language tags (RFC 5646, section 2.1).
//!
//! Syntax only: a well-formed tag may still name no registered language.
//! Grandfathered tags and tags made only of a private-use part are refused;
//! nothing in Anyvox needs them.

/// Longest tag accepted. RFC 5646 recommends supporting at least 35
/// characters; longer tags only add extensions Anyvox never uses.
const MAX_TAG_LEN: usize = 64;

/// Whether `tag` is a well-formed BCP-47 language tag, such as `fr`,
/// `pt-BR`, `zh-Hans` or `sr-Latn-RS`.
pub fn is_well_formed(tag: &str) -> bool {
    if tag.is_empty() || tag.len() > MAX_TAG_LEN {
        return false;
    }
    let subtags: Vec<&str> = tag.split('-').collect();
    let all_alphanumeric = subtags
        .iter()
        .all(|s| (1..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()));
    if !all_alphanumeric {
        return false;
    }
    let n = subtags.len();
    let language = subtags[0];
    if !is_alpha(language) || language.len() < 2 {
        return false;
    }
    let mut i = 1;
    // Up to three extended language subtags after a 2- or 3-letter language.
    if language.len() <= 3 {
        let mut extlangs = 0;
        while i < n && extlangs < 3 && subtags[i].len() == 3 && is_alpha(subtags[i]) {
            i += 1;
            extlangs += 1;
        }
    }
    if i < n && subtags[i].len() == 4 && is_alpha(subtags[i]) {
        i += 1;
    }
    if i < n && is_region(subtags[i]) {
        i += 1;
    }
    while i < n && is_variant(subtags[i]) {
        i += 1;
    }
    while i < n && subtags[i].len() == 1 && !subtags[i].eq_ignore_ascii_case("x") {
        i += 1;
        let start = i;
        while i < n && subtags[i].len() >= 2 {
            i += 1;
        }
        if i == start {
            return false;
        }
    }
    if i < n && subtags[i].eq_ignore_ascii_case("x") {
        // Every remaining subtag is 1 to 8 alphanumerics, checked above.
        return i + 1 < n;
    }
    i == n
}

fn is_alpha(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphabetic())
}

fn is_region(s: &str) -> bool {
    (s.len() == 2 && is_alpha(s)) || (s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit()))
}

fn is_variant(s: &str) -> bool {
    match s.len() {
        5..=8 => true,
        4 => s.as_bytes()[0].is_ascii_digit(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_well_formed_tags() {
        for tag in [
            "fr",
            "fil",
            "pt-BR",
            "zh-Hans",
            "zh-Hant",
            "sr-Latn-RS",
            "es-419",
            "de-CH-1996",
            "sl-rozaj",
            "en-US-u-ca-gregory",
            "en-x-private",
            "zh-yue-HK",
        ] {
            assert!(is_well_formed(tag), "{tag}");
        }
    }

    #[test]
    fn refuses_malformed_tags() {
        for tag in [
            "",
            "f",
            "fr-",
            "-fr",
            "fr--FR",
            "fr_FR",
            "fr FR",
            "123",
            "x-private",
            "en-x",
            "en-u",
            "en-US-u-ca-gregory-u",
            "toolongsubtag",
            "fr-FR-FR",
            "fr-<b>",
            "é",
        ] {
            assert!(!is_well_formed(tag), "{tag}");
        }
        assert!(!is_well_formed(&format!("en-{}", "x-abc".repeat(20))));
    }
}

//! Favourite languages: the user's own ordered short list, shown first in
//! the language menus.

use crate::config::languages::LanguageCode;

/// Most favourite languages kept; the rest of a longer list is dropped.
pub const MAX_FAVORITE_LANGUAGES: usize = 50;

/// `codes` in their order, without repeats (compared regardless of case,
/// the first one kept) and cut to [`MAX_FAVORITE_LANGUAGES`].
pub fn normalize_favorites(codes: impl IntoIterator<Item = LanguageCode>) -> Vec<LanguageCode> {
    let mut kept: Vec<LanguageCode> = Vec::new();
    for code in codes {
        if kept.len() == MAX_FAVORITE_LANGUAGES {
            break;
        }
        if !kept
            .iter()
            .any(|seen| seen.as_str().eq_ignore_ascii_case(code.as_str()))
        {
            kept.push(code);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(list: &[&str]) -> Vec<LanguageCode> {
        list.iter()
            .map(|c| LanguageCode::new(*c).unwrap())
            .collect()
    }

    #[test]
    fn keeps_the_order_and_drops_repeats() {
        assert_eq!(
            normalize_favorites(codes(&["pt-BR", "fr", "en", "fr", "PT-br"])),
            codes(&["pt-BR", "fr", "en"])
        );
        assert!(normalize_favorites(Vec::new()).is_empty());
    }

    #[test]
    fn is_bounded() {
        let many = (0..MAX_FAVORITE_LANGUAGES + 10).map(|i| {
            let first = char::from(b'a' + u8::try_from(i / 26).unwrap());
            let second = char::from(b'a' + u8::try_from(i % 26).unwrap());
            LanguageCode::new(format!("{first}{second}")).unwrap()
        });
        let kept = normalize_favorites(many);
        assert_eq!(kept.len(), MAX_FAVORITE_LANGUAGES);
        assert_eq!(kept[0].as_str(), "aa");
    }
}

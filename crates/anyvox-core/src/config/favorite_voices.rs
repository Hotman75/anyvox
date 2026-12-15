//! Favourite voices: the user's own ordered short list, shown first in the
//! voice lists. The same list serves both directions.

use crate::config::voices::VoiceName;

/// Most favourite voices kept; the rest of a longer list is dropped.
pub const MAX_FAVORITE_VOICES: usize = 50;

/// `names` in their order, without repeats (the first one kept) and cut to
/// [`MAX_FAVORITE_VOICES`].
pub fn normalize_favorite_voices(names: impl IntoIterator<Item = VoiceName>) -> Vec<VoiceName> {
    let mut kept: Vec<VoiceName> = Vec::new();
    for name in names {
        if kept.len() == MAX_FAVORITE_VOICES {
            break;
        }
        if !kept.contains(&name) {
            kept.push(name);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: impl Into<String>) -> VoiceName {
        VoiceName::new(text).unwrap()
    }

    #[test]
    fn keeps_the_order_and_drops_repeats() {
        assert_eq!(
            normalize_favorite_voices([name("b"), name("a"), name("b")]),
            [name("b"), name("a")]
        );
        assert!(normalize_favorite_voices([]).is_empty());
    }

    #[test]
    fn is_bounded() {
        let many = (0..MAX_FAVORITE_VOICES + 10).map(|i| name(format!("v{i}")));
        let kept = normalize_favorite_voices(many);
        assert_eq!(kept.len(), MAX_FAVORITE_VOICES);
        assert_eq!(kept[0], name("v0"));
    }
}

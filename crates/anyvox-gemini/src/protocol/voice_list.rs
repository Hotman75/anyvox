//! One page of `GET /v1beta/voices`.
//!
//! Documented: `voices[]` whose `id` is the speaker name for prebuilt
//! voices, the fields the official examples read on each voice
//! (`display_name`, `language_code`, `accent`, `gender`, `pitch`,
//! `description`), and `next_page_token`. The documentation shows no JSON
//! answer while protobuf JSON usually answers in lowerCamelCase: both
//! casings are accepted, as are details nested under `prompted`, until the
//! real shape is recorded. Only `id` is required; a missing or unexpected
//! detail never drops a voice.

use anyvox_core::config::voice_info::VoiceInfo;
use anyvox_core::config::voices::VoiceName;
use serde_json::Value;

/// Object that may hold the details of a voice.
const NESTED: &str = "prompted";
/// Longest detail kept, in characters.
const MAX_DETAIL_CHARS: usize = 400;

/// Voices of one page and the token of the next one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct VoicePage {
    pub(crate) voices: Vec<VoiceInfo>,
    pub(crate) next_page_token: Option<String>,
}

/// The body is not a voice page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Malformed;

/// Parses one page. A page without `voices` is empty.
pub(crate) fn parse_page(body: &str) -> Result<VoicePage, Malformed> {
    let value: Value = serde_json::from_str(body).map_err(|_| Malformed)?;
    let object = value.as_object().ok_or(Malformed)?;
    let voices = match object.get("voices") {
        None => Vec::new(),
        Some(Value::Array(voices)) => voices.iter().filter_map(voice).collect(),
        Some(_) => return Err(Malformed),
    };
    // `next_page_token` is the documented name. `nextPageToken` is a
    // HYPOTHESIS, absent from the documentation and from protocol-notes:
    // the usual protobuf JSON casing. Keep both until a real answer has
    // been recorded, then drop the one the service does not use.
    let next_page_token = ["next_page_token", "nextPageToken"]
        .iter()
        .find_map(|field| object.get(*field).and_then(Value::as_str))
        .filter(|token| !token.is_empty())
        .map(str::to_owned);
    Ok(VoicePage {
        voices,
        next_page_token,
    })
}

/// One entry of `voices[]`; `None` without a usable `id`.
fn voice(entry: &Value) -> Option<VoiceInfo> {
    let name = VoiceName::new(entry.get("id")?.as_str()?)?;
    Some(VoiceInfo {
        name,
        display_name: detail(entry, &["display_name", "displayName"]),
        language_code: detail(entry, &["language_code", "languageCode"]),
        accent: detail(entry, &["accent"]),
        gender: detail(entry, &["gender"]),
        pitch: detail(entry, &["pitch"]),
        description: detail(entry, &["description"]),
    })
}

/// First non-blank text among `fields`, on the entry then under
/// [`NESTED`].
fn detail(entry: &Value, fields: &[&str]) -> Option<String> {
    [Some(entry), entry.get(NESTED)]
        .into_iter()
        .flatten()
        .flat_map(|object| fields.iter().filter_map(|field| object.get(*field)))
        .filter_map(Value::as_str)
        .map(str::trim)
        .find(|text| !text.is_empty())
        .map(|text| text.chars().take(MAX_DETAIL_CHARS).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(page: &VoicePage) -> Vec<&str> {
        page.voices
            .iter()
            .map(|voice| voice.name.as_str())
            .collect()
    }

    #[test]
    fn reads_both_token_casings() {
        let page =
            parse_page(r#"{"voices":[{"id":"A"},{"id":"B"}],"next_page_token":"t"}"#).unwrap();
        assert_eq!(ids(&page), vec!["A", "B"]);
        assert_eq!(page.next_page_token.as_deref(), Some("t"));
        let page = parse_page(r#"{"voices":[],"nextPageToken":"u"}"#).unwrap();
        assert_eq!(page.next_page_token.as_deref(), Some("u"));
        assert_eq!(parse_page("{}").unwrap(), VoicePage::default());
        assert_eq!(
            parse_page(r#"{"voices":[],"nextPageToken":""}"#)
                .unwrap()
                .next_page_token,
            None
        );
    }

    #[test]
    fn rejects_other_bodies() {
        assert_eq!(parse_page("<html>"), Err(Malformed));
        assert_eq!(parse_page(r#"{"voices":"x"}"#), Err(Malformed));
    }

    #[test]
    fn reads_the_details_in_every_accepted_shape() {
        let expected = VoiceInfo {
            name: VoiceName::new("a").unwrap(),
            display_name: Some("Anna".to_owned()),
            language_code: Some("fr-FR".to_owned()),
            accent: Some("parisian".to_owned()),
            gender: Some("female".to_owned()),
            pitch: Some("low".to_owned()),
            description: Some("Calm".to_owned()),
        };
        for body in [
            r#"{"voices":[{"id":"a","display_name":"Anna","language_code":"fr-FR","accent":"parisian","gender":"female","pitch":"low","description":"Calm"}]}"#,
            r#"{"voices":[{"id":"a","displayName":"Anna","languageCode":"fr-FR","accent":"parisian","gender":"female","pitch":"low","description":"Calm"}]}"#,
            r#"{"voices":[{"id":"a","display_name":"Anna","prompted":{"languageCode":"fr-FR","accent":"parisian","gender":"female","pitch":"low","description":" Calm "}}]}"#,
        ] {
            assert_eq!(parse_page(body).unwrap().voices, vec![expected.clone()]);
        }
    }

    #[test]
    fn an_unexpected_detail_never_drops_the_voice_nor_the_list() {
        let page = parse_page(
            r#"{"voices":[
                {"id":"a","display_name":3,"gender":null,"pitch":["x"],"prompted":"y","description":"  "},
                {"display_name":"no id"}, {"id":7}, {"id":" "}, "text", null,
                {"id":"b"}]}"#,
        )
        .unwrap();
        assert_eq!(ids(&page), vec!["a", "b"]);
        assert_eq!(
            page.voices[0],
            VoiceInfo::named(VoiceName::new("a").unwrap())
        );
    }

    #[test]
    fn a_long_detail_is_cut() {
        let body = format!(
            r#"{{"voices":[{{"id":"a","description":"{}"}}]}}"#,
            "é".repeat(1000)
        );
        let page = parse_page(&body).unwrap();
        let description = page.voices[0].description.as_deref().unwrap();
        assert_eq!(description.chars().count(), MAX_DETAIL_CHARS);
    }
}

//! One page of `GET /v1beta/voices`.
//!
//! Documented: `voices[]` whose `id` is the speaker name for prebuilt
//! voices, and `next_page_token`. The documentation writes the token in
//! snake_case while protobuf JSON usually answers in lowerCamelCase; both
//! `next_page_token` and `nextPageToken` are accepted until the real casing
//! is recorded.

use serde_json::Value;

/// Voice ids of one page and the token of the next one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct VoicePage {
    pub(crate) ids: Vec<String>,
    pub(crate) next_page_token: Option<String>,
}

/// The body is not a voice page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Malformed;

/// Parses one page. A page without `voices` is empty.
pub(crate) fn parse_page(body: &str) -> Result<VoicePage, Malformed> {
    let value: Value = serde_json::from_str(body).map_err(|_| Malformed)?;
    let object = value.as_object().ok_or(Malformed)?;
    let ids = match object.get("voices") {
        None => Vec::new(),
        Some(Value::Array(voices)) => voices
            .iter()
            .filter_map(|voice| voice.get("id").and_then(Value::as_str))
            .map(str::to_owned)
            .collect(),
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
        ids,
        next_page_token,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_token_casings() {
        let page =
            parse_page(r#"{"voices":[{"id":"A"},{"id":"B"}],"next_page_token":"t"}"#).unwrap();
        assert_eq!(page.ids, vec!["A", "B"]);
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
}

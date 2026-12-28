//! Server messages, reduced to what the session needs.
//!
//! One message may carry several things (audio parts, transcriptions, usage),
//! so parsing yields a list. Resumption updates and unknown fields are
//! ignored; their content is never kept.

use std::time::Duration;

use anyvox_core::metrics::usage::TokenUsage;
use anyvox_core::text::fragment::{TextFragment, TextKind};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

/// Output sample rate the core expects (24 kHz).
const OUTPUT_RATE: &str = "24000";

/// Something the session acts on.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum ServerMessage {
    /// `setupComplete`.
    SetupComplete,
    /// PCM16 samples at 24 kHz from `serverContent.modelTurn.parts[].inlineData`.
    Audio(Vec<i16>),
    /// `serverContent.inputTranscription.text` (words spoken) or
    /// `serverContent.outputTranscription.text` (their translation).
    Text(TextFragment),
    /// `goAway.timeLeft`, or zero if it cannot be read.
    GoAway(Duration),
    /// `usageMetadata` of this message (a delta, see `usage.rs`).
    Usage(TokenUsage),
}

impl std::fmt::Debug for ServerMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SetupComplete => f.write_str("SetupComplete"),
            Self::Audio(samples) => write!(f, "Audio({} samples)", samples.len()),
            Self::Text(fragment) => f.debug_tuple("Text").field(fragment).finish(),
            Self::GoAway(left) => f.debug_tuple("GoAway").field(left).finish(),
            Self::Usage(usage) => f.debug_tuple("Usage").field(usage).finish(),
        }
    }
}

/// The payload is not a message this client can read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Malformed;

/// Parses one text or binary frame.
pub(crate) fn parse(payload: &[u8]) -> Result<Vec<ServerMessage>, Malformed> {
    let value: Value = serde_json::from_slice(payload).map_err(|_| Malformed)?;
    let object = value.as_object().ok_or(Malformed)?;
    let mut out = Vec::new();
    if object.contains_key("setupComplete") {
        out.push(ServerMessage::SetupComplete);
    }
    if let Some(parts) = object
        .get("serverContent")
        .and_then(|content| content.get("modelTurn"))
        .and_then(|turn| turn.get("parts"))
        .and_then(Value::as_array)
    {
        for part in parts {
            if let Some(samples) = audio_part(part)? {
                out.push(ServerMessage::Audio(samples));
            }
        }
    }
    for (field, kind) in [
        ("inputTranscription", TextKind::Spoken),
        ("outputTranscription", TextKind::Translated),
    ] {
        // Silences come as transcriptions without text.
        if let Some(text) = object
            .get("serverContent")
            .and_then(|content| content.get(field))
            .and_then(|transcription| transcription.get("text"))
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
        {
            out.push(ServerMessage::Text(TextFragment::new(kind, text)));
        }
    }
    if let Some(usage) = object.get("usageMetadata") {
        out.push(ServerMessage::Usage(TokenUsage {
            input_tokens: count(usage, "promptTokenCount"),
            output_tokens: count(usage, "responseTokenCount"),
        }));
    }
    if let Some(goaway) = object.get("goAway") {
        let left = goaway
            .get("timeLeft")
            .and_then(Value::as_str)
            .and_then(parse_duration)
            .unwrap_or(Duration::ZERO);
        out.push(ServerMessage::GoAway(left));
    }
    Ok(out)
}

/// Samples of an `inlineData` audio part; `None` for other parts.
fn audio_part(part: &Value) -> Result<Option<Vec<i16>>, Malformed> {
    let Some(inline) = part.get("inlineData") else {
        return Ok(None);
    };
    let mime = inline.get("mimeType").and_then(Value::as_str).unwrap_or("");
    if !is_output_audio(mime) {
        log::warn!("gemini: ignored an output part of an unexpected type");
        return Ok(None);
    }
    let data = inline
        .get("data")
        .and_then(Value::as_str)
        .ok_or(Malformed)?;
    let bytes = STANDARD.decode(data).map_err(|_| Malformed)?;
    Ok(Some(
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes(*pair))
            .collect(),
    ))
}

/// `audio/pcm` with a `rate` of 24 kHz (observed: `audio/pcm;rate=24000`).
/// Names are matched without case and spaces around `;` and `=` are
/// ignored; `rate` is required, and every `rate` given must be 24000.
fn is_output_audio(mime: &str) -> bool {
    let mut parts = mime.split(';').map(str::trim);
    if !parts
        .next()
        .is_some_and(|kind| kind.eq_ignore_ascii_case("audio/pcm"))
    {
        return false;
    }
    let mut has_rate = false;
    for param in parts {
        let Some((name, value)) = param.split_once('=') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case("rate") {
            if value.trim() != OUTPUT_RATE {
                return false;
            }
            has_rate = true;
        }
    }
    has_rate
}

fn count(usage: &Value, field: &str) -> u64 {
    usage.get(field).and_then(Value::as_u64).unwrap_or(0)
}

/// Protobuf JSON duration: seconds with an `s` suffix, such as `"50s"`
/// (observed) or `"1.5s"`.
fn parse_duration(text: &str) -> Option<Duration> {
    let seconds: f64 = text.strip_suffix('s')?.parse().ok()?;
    Duration::try_from_secs_f64(seconds).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_observed_shapes() {
        assert_eq!(
            parse(br#"{"setupComplete":{}}"#).unwrap(),
            vec![ServerMessage::SetupComplete]
        );
        let audio = br#"{"serverContent":{"modelTurn":{"parts":[{"inlineData":{"data":"AQACAA==","mimeType":"audio/pcm;rate=24000"}}]}}}"#;
        assert_eq!(
            parse(audio).unwrap(),
            vec![ServerMessage::Audio(vec![1, 2])]
        );
        let usage = br#"{"serverContent":{},"usageMetadata":{"promptTokenCount":25,"promptTokensDetails":[{"modality":"AUDIO","tokenCount":25}],"responseTokenCount":25,"responseTokensDetails":[{"modality":"AUDIO","tokenCount":25}],"totalTokenCount":50}}"#;
        assert_eq!(
            parse(usage).unwrap(),
            vec![ServerMessage::Usage(TokenUsage {
                input_tokens: 25,
                output_tokens: 25
            })]
        );
        assert_eq!(
            parse(br#"{"goAway":{"timeLeft":"50s"}}"#).unwrap(),
            vec![ServerMessage::GoAway(Duration::from_secs(50))]
        );
    }

    #[test]
    fn ignores_what_it_does_not_use() {
        for payload in [
            &br#"{"serverContent":{}}"#[..],
            br#"{"sessionResumptionUpdate":{"newHandle":"h","resumable":true}}"#,
            br#"{"serverContent":{"outputTranscription":{}}}"#,
            br#"{"serverContent":{"inputTranscription":{"text":"","languageCode":"fr"}}}"#,
            br#"{"serverContent":{"modelTurn":{"parts":[{"inlineData":{"data":"AQA=","mimeType":"audio/pcm;rate=16000"}}]}}}"#,
        ] {
            assert_eq!(parse(payload).unwrap(), vec![]);
        }
    }

    #[test]
    fn reads_both_transcriptions() {
        let payload = br#"{"serverContent":{"inputTranscription":{"text":" good day"},"outputTranscription":{"text":" bonjour","languageCode":"fr"}}}"#;
        assert_eq!(
            parse(payload).unwrap(),
            vec![
                ServerMessage::Text(TextFragment::new(TextKind::Spoken, " good day")),
                ServerMessage::Text(TextFragment::new(TextKind::Translated, " bonjour")),
            ]
        );
    }

    #[test]
    fn debug_never_shows_the_text() {
        let message = ServerMessage::Text(TextFragment::new(TextKind::Spoken, "secret"));
        assert!(!format!("{message:?}").contains("secret"));
    }

    #[test]
    fn output_mime_type_needs_a_24_khz_rate() {
        for mime in [
            "audio/pcm;rate=24000",
            "audio/pcm; rate = 24000",
            "Audio/PCM;RATE=24000",
            "audio/pcm;channels=1;rate=24000",
        ] {
            assert!(is_output_audio(mime), "{mime}");
        }
        for mime in [
            "",
            "audio/pcm",
            "audio/pcm;",
            "audio/pcm;channels=1",
            "audio/pcm;rate=16000",
            "audio/pcm;rate=24000;rate=16000",
            "audio/pcm;rate",
            "audio/wav;rate=24000",
        ] {
            assert!(!is_output_audio(mime), "{mime}");
        }
    }

    #[test]
    fn unreadable_time_left_is_zero() {
        assert_eq!(
            parse(br#"{"goAway":{"timeLeft":"soon"}}"#).unwrap(),
            vec![ServerMessage::GoAway(Duration::ZERO)]
        );
        assert_eq!(parse_duration("1.5s"), Some(Duration::from_millis(1500)));
    }

    #[test]
    fn rejects_malformed_payloads() {
        assert_eq!(parse(b"not json"), Err(Malformed));
        assert_eq!(parse(b"[1]"), Err(Malformed));
        let bad_audio = br#"{"serverContent":{"modelTurn":{"parts":[{"inlineData":{"data":"%%","mimeType":"audio/pcm;rate=24000"}}]}}}"#;
        assert_eq!(parse(bad_audio), Err(Malformed));
    }
}

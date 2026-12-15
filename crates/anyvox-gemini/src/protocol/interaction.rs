//! `POST /v1beta/interactions` with the speech model: request body and the
//! audio of the answer. Field names come from the official documentation.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::wav;

/// The answer holds no audio of the expected format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NoAudio;

/// Body asking `model` to say `text` with `voice`.
pub(crate) fn speech_request(model: &str, voice: &str, text: &str) -> String {
    json!({
        "model": model,
        "input": [{
            "type": "user_input",
            "content": [{ "type": "text", "text": text }],
        }],
        "response_format": { "type": "audio" },
        "generation_config": { "speech_config": [{ "voice": voice }] },
    })
    .to_string()
}

/// Samples of the first audio part the model said: `steps[]` of type
/// `model_output`, their `content[]` of type `audio`, `data` in base64.
pub(crate) fn speech_samples(body: &str) -> Result<Vec<i16>, NoAudio> {
    let value: Value = serde_json::from_str(body).map_err(|_| NoAudio)?;
    let data = typed(value.get("steps"), "model_output")
        .flat_map(|step| typed(step.get("content"), "audio"))
        .find_map(|part| part.get("data").and_then(Value::as_str))
        .ok_or(NoAudio)?;
    let bytes = STANDARD.decode(data).map_err(|_| NoAudio)?;
    let samples = wav::samples(&bytes).map_err(|_| NoAudio)?;
    if samples.is_empty() {
        return Err(NoAudio);
    }
    Ok(samples)
}

/// Entries of `list` whose `type` is `kind`; none if it is not a list.
fn typed<'a>(list: Option<&'a Value>, kind: &'static str) -> impl Iterator<Item = &'a Value> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(move |entry| entry.get("type").and_then(Value::as_str) == Some(kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::wav::tests::wav;

    #[test]
    fn the_request_is_the_documented_one() {
        let request = speech_request("gemini-3.8-flash-tts", "Kore", "Hi \"you\"");
        let body: Value = serde_json::from_str(&request).unwrap();
        assert_eq!(
            body,
            json!({
                "model": "gemini-3.8-flash-tts",
                "input": [{"type": "user_input",
                           "content": [{"type": "text", "text": "Hi \"you\""}]}],
                "response_format": {"type": "audio"},
                "generation_config": {"speech_config": [{"voice": "Kore"}]}
            })
        );
    }

    #[test]
    fn finds_the_audio_among_other_steps() {
        let data = STANDARD.encode(wav(24_000, 1, &[7, 8]));
        let body = json!({"steps": [
            {"type": "thought", "content": [{"type": "audio", "data": "ignored"}]},
            {"type": "model_output"},
            {"type": "model_output", "content": [
                {"type": "text", "text": "x"},
                {"type": "audio", "data": data}]},
        ]});
        assert_eq!(speech_samples(&body.to_string()), Ok(vec![7, 8]));
    }

    #[test]
    fn an_answer_without_usable_audio_is_refused() {
        let audio = |data: &str| {
            json!({"steps": [{"type": "model_output",
                              "content": [{"type": "audio", "data": data}]}]})
            .to_string()
        };
        for body in [
            "<html>".to_owned(),
            "{}".to_owned(),
            r#"{"steps":"x"}"#.to_owned(),
            audio("%%"),
            audio("AAAA"),
            audio(&STANDARD.encode(wav(24_000, 1, &[]))),
        ] {
            assert_eq!(speech_samples(&body), Err(NoAudio), "{body}");
        }
    }
}

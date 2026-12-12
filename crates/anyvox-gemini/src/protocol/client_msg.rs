//! Messages sent after `setup`: audio and end of stream.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;

/// MIME type of the input audio: PCM16 little-endian mono at 16 kHz.
const INPUT_MIME: &str = "audio/pcm;rate=16000";

/// `realtimeInput.audio` carrying `samples`.
pub(crate) fn audio(samples: &[i16]) -> String {
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    json!({ "realtimeInput": { "audio": { "data": STANDARD.encode(bytes), "mimeType": INPUT_MIME } } })
        .to_string()
}

/// `realtimeInput.audioStreamEnd`.
pub(crate) fn audio_stream_end() -> String {
    json!({ "realtimeInput": { "audioStreamEnd": true } }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_little_endian_pcm() {
        assert_eq!(
            audio(&[1, 2]),
            r#"{"realtimeInput":{"audio":{"data":"AQACAA==","mimeType":"audio/pcm;rate=16000"}}}"#
        );
        assert_eq!(
            audio_stream_end(),
            r#"{"realtimeInput":{"audioStreamEnd":true}}"#
        );
    }
}

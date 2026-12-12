//! Recordings of the real service (JSON Lines) turned into replayable frames.
//!
//! Each line holds `t_ms` (time since the connection opened) and `frame`:
//! `"binary"` or `"text"` with a `message`, or `"close"` with `code` and
//! `reason`. Recordings carry no audio and no text: audio data was replaced
//! by `"<N bytes>"` and every `text` by `"<N chars>"`. Loading puts back
//! synthetic content of the same size (a quiet sawtooth, and `x` letters).

use std::fmt;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

/// One recorded server frame.
#[derive(Clone, PartialEq, Eq)]
pub struct RecordedFrame {
    /// Time since the connection opened (scenario time).
    pub at: Duration,
    /// What was received.
    pub kind: RecordedKind,
}

impl fmt::Debug for RecordedFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecordedFrame")
            .field("at", &self.at)
            .field("kind", &self.kind)
            .finish()
    }
}

/// Content of a recorded frame.
#[derive(Clone, PartialEq, Eq)]
pub enum RecordedKind {
    /// A JSON message, with placeholders already expanded.
    Message {
        /// Sent in a binary frame (as the service does) rather than text.
        binary: bool,
        /// JSON text.
        payload: String,
    },
    /// A close frame.
    Close {
        /// Close code.
        code: u16,
        /// Close reason.
        reason: String,
    },
}

impl fmt::Debug for RecordedKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message { binary, payload } => f
                .debug_struct("Message")
                .field("binary", binary)
                .field("bytes", &payload.len())
                .finish(),
            Self::Close { code, reason } => f
                .debug_struct("Close")
                .field("code", code)
                .field("reason", reason)
                .finish(),
        }
    }
}

/// A whole recorded connection, in time order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recording {
    /// Frames in time order.
    pub frames: Vec<RecordedFrame>,
}

/// Why a recording could not be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadError {
    /// 1-based line number.
    pub line: usize,
    /// What is wrong with it.
    pub problem: &'static str,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "recording line {}: {}", self.line, self.problem)
    }
}

impl std::error::Error for LoadError {}

impl Recording {
    /// Parses JSON Lines; blank lines are skipped. Frames are sorted by time.
    pub fn from_jsonl(text: &str) -> Result<Self, LoadError> {
        let mut frames = Vec::new();
        for (index, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let error = |problem| LoadError {
                line: index + 1,
                problem,
            };
            let value: Value = serde_json::from_str(line).map_err(|_| error("not JSON"))?;
            let at = value
                .get("t_ms")
                .and_then(Value::as_u64)
                .map(Duration::from_millis)
                .ok_or_else(|| error("missing t_ms"))?;
            let kind = match value.get("frame").and_then(Value::as_str) {
                Some(frame @ ("binary" | "text")) => {
                    let mut message = value
                        .get("message")
                        .cloned()
                        .ok_or_else(|| error("missing message"))?;
                    expand(&mut message).map_err(error)?;
                    RecordedKind::Message {
                        binary: frame == "binary",
                        payload: message.to_string(),
                    }
                }
                Some("close") => RecordedKind::Close {
                    code: value
                        .get("code")
                        .and_then(Value::as_u64)
                        .and_then(|c| u16::try_from(c).ok())
                        .ok_or_else(|| error("missing close code"))?,
                    reason: value
                        .get("reason")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned(),
                },
                _ => return Err(error("unknown frame kind")),
            };
            frames.push(RecordedFrame { at, kind });
        }
        frames.sort_by_key(|frame| frame.at);
        Ok(Self { frames })
    }

    /// Time of the last frame.
    pub fn duration(&self) -> Duration {
        self.frames.last().map_or(Duration::ZERO, |f| f.at)
    }
}

/// Puts synthetic content back in place of `"<N bytes>"` audio and
/// `"<N chars>"` text.
fn expand(value: &mut Value) -> Result<(), &'static str> {
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                match (key.as_str(), &*child) {
                    ("data", Value::String(text)) => {
                        let size = placeholder(text, "bytes").ok_or("audio placeholder")?;
                        *child = Value::String(STANDARD.encode(synthetic_audio(size)));
                    }
                    ("text", Value::String(text)) => {
                        let size = placeholder(text, "chars").ok_or("text placeholder")?;
                        *child = Value::String("x".repeat(size));
                    }
                    _ => expand(child)?,
                }
            }
            Ok(())
        }
        Value::Array(items) => items.iter_mut().try_for_each(expand),
        _ => Ok(()),
    }
}

/// Reads `N` from `"<N unit>"`.
fn placeholder(text: &str, unit: &str) -> Option<usize> {
    let inner = text.strip_prefix('<')?.strip_suffix('>')?;
    let (number, found_unit) = inner.split_once(' ')?;
    (found_unit == unit).then(|| number.parse().ok())?
}

/// `size` bytes of quiet, non-zero PCM16 (a sawtooth).
fn synthetic_audio(size: usize) -> Vec<u8> {
    (0..size / 2)
        .flat_map(|i| (((i % 48) as i16 - 24) * 40).to_le_bytes())
        .chain((size % 2 == 1).then_some(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_placeholders() {
        let text = concat!(
            r#"{"frame":"binary","message":{"serverContent":{"modelTurn":{"parts":[{"inlineData":{"data":"<4 bytes>","mimeType":"audio/pcm;rate=24000"}}]}}},"t_ms":20}"#,
            "\n",
            r#"{"frame":"binary","message":{"serverContent":{"outputTranscription":{"text":"<3 chars>"}}},"t_ms":10}"#,
            "\n\n",
            r#"{"code":1000,"frame":"close","reason":"","t_ms":30}"#,
        );
        let recording = Recording::from_jsonl(text).unwrap();
        assert_eq!(recording.frames.len(), 3);
        assert_eq!(recording.duration(), Duration::from_millis(30));
        let RecordedKind::Message { payload, binary } = &recording.frames[0].kind else {
            panic!("expected a message");
        };
        assert!(binary);
        assert!(payload.contains("\"xxx\""));
        let RecordedKind::Message { payload, .. } = &recording.frames[1].kind else {
            panic!("expected a message");
        };
        let value: Value = serde_json::from_str(payload).unwrap();
        let data = value["serverContent"]["modelTurn"]["parts"][0]["inlineData"]["data"]
            .as_str()
            .unwrap();
        assert_eq!(STANDARD.decode(data).unwrap().len(), 4);
        assert_eq!(
            recording.frames[2].kind,
            RecordedKind::Close {
                code: 1000,
                reason: String::new()
            }
        );
    }

    #[test]
    fn reports_bad_lines() {
        let error = Recording::from_jsonl("{}\n").unwrap_err();
        assert_eq!(error.line, 1);
        assert!(
            Recording::from_jsonl(r#"{"t_ms":1,"frame":"binary","message":{"x":{"data":"raw"}}}"#)
                .is_err()
        );
    }
}

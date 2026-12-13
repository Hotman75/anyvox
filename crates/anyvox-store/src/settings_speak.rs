//! The "speak" mode's settings in the settings file, as plain strings so a
//! value this version does not know falls back to its default instead of
//! losing the whole file:
//!
//! - `speak_output`: `"device"` (with `speak_device`, absent for the Windows
//!   default) or `"file"`;
//! - `speak_playback`: `"continuous"` or `"by_sentence"`.

use anyvox_core::config::speak::{SpeakOutput, SpeakPlayback};
use anyvox_core::ports::devices::DeviceId;

/// Names of `output` in the file: the kind and the device.
pub(crate) fn speak_output_fields(output: &SpeakOutput) -> (&'static str, Option<String>) {
    match output {
        SpeakOutput::Device(id) => ("device", id.as_ref().map(|id| id.as_str().to_owned())),
        SpeakOutput::File => ("file", None),
    }
}

/// Output read from the file; an unknown kind is the default.
pub(crate) fn read_speak_output(kind: &str, device: Option<String>) -> SpeakOutput {
    match kind {
        "file" => SpeakOutput::File,
        "device" => {
            SpeakOutput::Device(device.filter(|id| !id.trim().is_empty()).map(DeviceId::new))
        }
        _ => SpeakOutput::default(),
    }
}

/// Name of `playback` in the file.
pub(crate) fn speak_playback_name(playback: SpeakPlayback) -> &'static str {
    match playback {
        SpeakPlayback::Continuous => "continuous",
        SpeakPlayback::BySentence => "by_sentence",
    }
}

/// Playback read from the file; an unknown name is the default.
pub(crate) fn read_speak_playback(name: &str) -> SpeakPlayback {
    match name {
        "continuous" => SpeakPlayback::Continuous,
        "by_sentence" => SpeakPlayback::BySentence,
        _ => SpeakPlayback::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_round_trips() {
        for output in [
            SpeakOutput::File,
            SpeakOutput::Device(None),
            SpeakOutput::Device(Some(DeviceId::new("usb"))),
        ] {
            let (kind, device) = speak_output_fields(&output);
            assert_eq!(read_speak_output(kind, device), output);
        }
    }

    #[test]
    fn unknown_values_are_the_defaults() {
        assert_eq!(read_speak_output("cloud", None), SpeakOutput::default());
        assert_eq!(
            read_speak_output("device", Some(" ".into())),
            SpeakOutput::Device(None)
        );
        assert_eq!(read_speak_playback("loud"), SpeakPlayback::default());
        for playback in [SpeakPlayback::Continuous, SpeakPlayback::BySentence] {
            assert_eq!(read_speak_playback(speak_playback_name(playback)), playback);
        }
    }
}

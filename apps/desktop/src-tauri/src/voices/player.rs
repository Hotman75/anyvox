//! Plays one sentence through a sink, until its end or until told to stop.

use std::thread;
use std::time::{Duration, Instant};

use anyvox_core::audio::convert::pcm16_to_f32;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::audio::resample::Interpolator;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::sink::AudioSink;
use anyvox_core::ports::stream_health::StreamState;

/// Time between two looks at the sink.
const POLL: Duration = Duration::from_millis(10);

/// Silence after the sentence (150 ms): the resampler's delay and what the
/// device still holds once the sink's own queue is empty.
const TAIL_SAMPLES: usize = INTERNAL_SAMPLE_RATE as usize * 150 / 1000;

/// Longest time playback may take beyond the sentence itself.
const GRACE: Duration = Duration::from_secs(5);

/// Plays `samples` (mono, downlink rate). Blocking; ends early, without
/// error, once `stopped` says so. A device that fails or no longer plays
/// yields [`ErrorCode::DeviceLost`].
pub fn play(
    sink: &mut dyn AudioSink,
    samples: &[i16],
    stopped: &dyn Fn() -> bool,
) -> Result<(), ErrorCode> {
    let audio = upsampled(samples);
    let deadline = Instant::now() + duration(audio.len()) + GRACE;
    let mut rest = audio.as_slice();
    loop {
        if stopped() {
            return Ok(());
        }
        let failed = matches!(sink.health().state, StreamState::Failed(_));
        if failed || Instant::now() >= deadline {
            return Err(ErrorCode::DeviceLost);
        }
        rest = &rest[sink.write(rest)..];
        if rest.is_empty() && sink.fill().queued == 0 {
            return Ok(());
        }
        thread::sleep(POLL);
    }
}

/// `samples` at the sinks' rate, followed by [`TAIL_SAMPLES`].
fn upsampled(samples: &[i16]) -> Vec<f32> {
    let mut resampler = Interpolator::downlink();
    let tail = TAIL_SAMPLES / resampler.output_len(1);
    let mut input = vec![0.0; samples.len() + tail];
    pcm16_to_f32(samples, &mut input);
    let mut output = vec![0.0; resampler.output_len(input.len())];
    resampler.process(&input, &mut output);
    output
}

fn duration(samples: usize) -> Duration {
    Duration::from_secs_f64(samples as f64 / f64::from(INTERNAL_SAMPLE_RATE))
}

#[cfg(test)]
mod tests {
    use anyvox_testkit::fake_sink::FakeSink;

    use super::*;

    #[test]
    fn doubles_the_rate_and_adds_the_tail() {
        let output = upsampled(&[8_192; 2_400]);
        assert_eq!(output.len(), 4_800 + TAIL_SAMPLES);
        assert!((output[2_400] - 0.25).abs() < 0.01);
        assert_eq!(output.last(), Some(&0.0));
    }

    #[test]
    fn a_failed_device_ends_the_playback() {
        let (mut sink, handle) = FakeSink::new(100);
        handle.set_state(StreamState::Failed(ErrorCode::DeviceLost));
        let played = play(&mut sink, &[1; 2_400], &|| false);
        assert_eq!(played, Err(ErrorCode::DeviceLost));
        assert_eq!(handle.written_count(), 0);
    }

    #[test]
    fn stops_when_told() {
        let (mut sink, handle) = FakeSink::new(100);
        assert_eq!(play(&mut sink, &[1; 2_400], &|| true), Ok(()));
        assert_eq!(handle.written_count(), 0);
    }
}

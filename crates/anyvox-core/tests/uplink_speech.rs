//! J1-5: local speech detection, 500 ms pre-roll sent in a burst, send tail
//! of 2 s, nothing sent outside speech.

use std::time::Duration;

use anyvox_core::audio::block::AudioBlock;
use anyvox_core::audio::convert::i16_to_f32;
use anyvox_core::audio::format::{
    BLOCK_DURATION, BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE, UPLINK_CHUNK_BYTES, UPLINK_CHUNK_SAMPLES,
    UPLINK_SAMPLE_RATE,
};
use anyvox_core::config::languages::LanguageCode;
use anyvox_core::config::voices::VoiceChoice;
use anyvox_core::pipeline::uplink::{Uplink, UplinkConfig, UplinkReport, UplinkRoute};
use anyvox_core::ports::translation::{SessionConfig, SessionPair, TranslationConnector};
use anyvox_core::vad::SpeechChange;
use anyvox_core::vad::energy::EnergyVad;
use anyvox_testkit::fake_clock::FakeClock;
use anyvox_testkit::fake_session::{FakeConnector, FakeSessionControl, OpenBehavior};
use anyvox_testkit::onset::first_onset;
use anyvox_testkit::signals;

const ONSET: f32 = 0.02;
const RATE: u32 = INTERNAL_SAMPLE_RATE;

fn secs(s: f32) -> Duration {
    Duration::from_secs_f32(s)
}

fn blocks(signal: &[f32]) -> impl Iterator<Item = AudioBlock> + '_ {
    signal.chunks(BLOCK_SAMPLES).map(|part| {
        let mut block = AudioBlock::silence();
        block.samples_mut()[..part.len()].copy_from_slice(part);
        block
    })
}

fn last_onset(samples: &[f32], threshold: f32) -> Option<usize> {
    samples.iter().rposition(|s| s.abs() >= threshold)
}

struct Run {
    reports: Vec<UplinkReport>,
    session: FakeSessionControl,
}

impl Run {
    fn started_block(&self) -> Option<usize> {
        self.reports
            .iter()
            .position(|r| r.speech == Some(SpeechChange::Started))
    }

    fn tail_end_block(&self) -> Option<usize> {
        self.reports.iter().position(|r| r.tail_ended)
    }

    fn sent(&self) -> Vec<f32> {
        self.session
            .sent_samples()
            .into_iter()
            .map(i16_to_f32)
            .collect()
    }
}

/// Feeds `signal` block by block; `route(block_index)` picks the route.
/// The fake clock moves 10 ms per block, before the block is processed.
fn run(signal: &[f32], route: impl Fn(usize) -> UplinkRoute) -> Run {
    let clock = FakeClock::new();
    let (connector, handle) = FakeConnector::with_clock(clock.clone());
    handle.set_open_behavior(OpenBehavior::Ready);
    let config = SessionConfig {
        target_language: LanguageCode::new("en").expect("valid code"),
        voice: VoiceChoice::Reproduced,
    };
    let SessionPair { mut tx, rx: _rx } = connector.open(&config);
    let session = handle.last().expect("session opened");

    let mut uplink = Uplink::new(Box::new(EnergyVad::default()), UplinkConfig::default());
    let reports = blocks(signal)
        .enumerate()
        .map(|(index, block)| {
            clock.advance(BLOCK_DURATION);
            uplink.process(&block, route(index), Some(tx.as_mut()))
        })
        .collect();
    Run { reports, session }
}

fn send_always(_: usize) -> UplinkRoute {
    UplinkRoute::Send
}

/// One second of quiet, then speech, then a long pause.
fn phrase(noise: f32, seed: u64) -> (Vec<f32>, usize) {
    let quiet = signals::silence(RATE, secs(1.0));
    let speech = signals::speech_like(RATE, secs(2.0), seed);
    let pause = signals::silence(RATE, secs(4.0));
    let mut signal = signals::concat(&[&quiet, &speech, &pause]);
    if noise > 0.0 {
        let hiss = signals::white_noise(RATE, noise, secs(7.0), seed + 1);
        for (s, n) in signal.iter_mut().zip(hiss) {
            *s += n;
        }
    }
    let onset = quiet.len() + first_onset(&speech, ONSET).expect("speech has an onset");
    (signal, onset)
}

#[test]
fn speech_onset_is_detected_within_100_ms() {
    for (noise, seed) in [(0.0, 1), (0.002, 2), (0.0, 3), (0.002, 4)] {
        let (signal, onset) = phrase(noise, seed);
        let run = run(&signal, send_always);
        let block = run.started_block().expect("speech detected");
        let detected_at = (block + 1) * BLOCK_SAMPLES;
        assert!(
            detected_at > onset,
            "detected before the onset (noise {noise})"
        );
        let latency = Duration::from_secs_f64((detected_at - onset) as f64 / RATE as f64);
        assert!(
            latency < Duration::from_millis(100),
            "onset detected after {latency:?} (noise {noise})"
        );
    }
}

#[test]
fn pre_roll_keeps_the_attack_of_the_first_word() {
    let (signal, _) = phrase(0.0, 5);
    let run = run(&signal, send_always);
    let sent = run.sent();
    let onset = first_onset(&sent, ONSET).expect("speech was sent");
    let lead = Duration::from_secs_f64(onset as f64 / UPLINK_SAMPLE_RATE as f64);
    // 800 ms of pre-roll, minus at most 100 ms of detection latency.
    assert!(
        lead >= Duration::from_millis(690) && lead <= Duration::from_millis(820),
        "the sent audio starts {lead:?} before the onset"
    );
}

#[test]
fn every_chunk_is_3200_bytes() {
    let (signal, _) = phrase(0.0, 6);
    let run = run(&signal, send_always);
    let chunks = run.session.sent_chunks();
    assert!(!chunks.is_empty());
    assert!(
        chunks
            .iter()
            .all(|c| c.len() * 2 == UPLINK_CHUNK_BYTES && c.len() == UPLINK_CHUNK_SAMPLES)
    );
}

#[test]
fn nothing_is_sent_without_speech() {
    let quiet = signals::silence(RATE, secs(5.0));
    assert!(run(&quiet, send_always).session.sent_chunks().is_empty());

    let hiss = signals::white_noise(RATE, 0.01, secs(5.0), 9);
    assert!(run(&hiss, send_always).session.sent_chunks().is_empty());

    let hum = signals::sine(RATE, 50.0, 0.01, secs(5.0));
    assert!(run(&hum, send_always).session.sent_chunks().is_empty());
}

#[test]
fn sending_stops_two_seconds_after_speech() {
    let (signal, _) = phrase(0.0, 7);
    let speech_end = last_onset(&signal, ONSET).expect("speech");
    let run = run(&signal, send_always);
    let block = run.tail_end_block().expect("the tail ended");
    let ended_at = (block + 1) * BLOCK_SAMPLES;
    let after = Duration::from_secs_f64((ended_at - speech_end) as f64 / RATE as f64);
    // 2 s of tail after the detector's 600 ms release.
    assert!(
        after >= Duration::from_secs(2) && after <= Duration::from_millis(2_700),
        "sending stopped {after:?} after speech"
    );
    assert!(
        run.reports[block + 1..].iter().all(|r| r.sent_chunks == 0),
        "audio sent after the tail"
    );
    // Speech, pre-roll, release, tail and the padded last chunk, no more.
    let sent = Duration::from_secs_f64(run.sent().len() as f64 / UPLINK_SAMPLE_RATE as f64);
    assert!(sent <= Duration::from_millis(2_000 + 800 + 600 + 2_000 + 100 + 100));
}

#[test]
fn held_audio_goes_out_in_a_burst_of_at_most_four_times_real_time() {
    let (signal, _) = phrase(0.0, 8);
    let ready_block = 250; // the session becomes ready 2.5 s in
    let run = run(&signal, |index| {
        if index < ready_block {
            UplinkRoute::Hold
        } else {
            UplinkRoute::Send
        }
    });
    let log = run.session.sent_log();
    assert!(!log.is_empty());
    let start = log[0].at;
    assert_eq!(
        start.since_origin(),
        BLOCK_DURATION * (ready_block as u32 + 1)
    );
    let mut total = 0;
    for chunk in &log {
        total += chunk.samples.len();
        let elapsed = chunk.at.saturating_duration_since(start).as_secs_f64();
        let pre_roll = UPLINK_SAMPLE_RATE as usize * 8 / 10 + UPLINK_CHUNK_SAMPLES;
        let allowed = pre_roll as f64 + 4.0 * UPLINK_SAMPLE_RATE as f64 * (elapsed + 0.01);
        assert!(
            total as f64 <= allowed,
            "{total} samples sent {elapsed} s after the session became ready"
        );
    }
    // About 2 s were held (pre-roll + 1.5 s of speech); within the next
    // second the backlog and that second are sent: ~30 chunks where real
    // time would allow 10.
    let first_second = log
        .iter()
        .filter(|c| c.at.saturating_duration_since(start) < Duration::from_secs(1))
        .count();
    assert!(
        first_second >= 28,
        "only {first_second} chunks in the first second"
    );
    assert_eq!(
        run.reports.iter().map(|r| r.sent_chunks).sum::<usize>(),
        log.len()
    );
}

#[test]
fn discarded_speech_is_never_sent() {
    let (signal, _) = phrase(0.0, 10);
    let run = run(&signal, |_| UplinkRoute::Discard);
    assert!(run.session.sent_chunks().is_empty());
    assert!(run.started_block().is_some());
}

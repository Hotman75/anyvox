//! The fake with 150 ms and 200 ms of jitter, played through the engine's
//! playback buffer (default settings), measures the dropouts a listener
//! would hear: there must be none.

mod common;

use std::time::Duration;

use anyvox_core::audio::jitter::{JitterConfig, PlaybackBuffer};
use anyvox_fake_gemini::{Scenario, TimeScale};
use common::{audio, next_untimed, ready, send, start};
use tokio::time::{Instant, interval, timeout};

/// Block of 0.25 s at 16 kHz.
const CHUNK: usize = 4_000;
const BLOCKS: usize = 16;
/// Playback cadence of the processing thread, in 48 kHz samples.
const TICK_SAMPLES: usize = 480;
const LEVEL: i16 = 8_000;

/// Sends 0.25 s of audio every 0.25 s and returns when each translated
/// block (24 kHz) reached the client.
async fn arrivals(scenario: Scenario) -> Vec<(Duration, Vec<i16>)> {
    let fake = start(scenario, TimeScale::REAL_TIME).await;
    let mut ws = ready(&fake).await;
    let start_at = Instant::now();
    let mut ticker = interval(Duration::from_millis(250));
    let mut sent = 0;
    let mut blocks = Vec::new();
    let all = timeout(Duration::from_secs(20), async {
        while blocks.len() < BLOCKS {
            tokio::select! {
                _ = ticker.tick(), if sent < BLOCKS => {
                    send(&mut ws, audio(&[LEVEL; CHUNK])).await;
                    sent += 1;
                }
                frame = next_untimed(&mut ws) => {
                    if let Some(samples) = frame.audio_samples() {
                        blocks.push((start_at.elapsed(), samples));
                    }
                }
            }
        }
    })
    .await;
    assert!(all.is_ok(), "only {} blocks came back", blocks.len());
    blocks
}

/// Plays the blocks on the 10 ms cadence; counts the silent samples between
/// the first and the last played sample (dropouts).
fn dropout_samples(blocks: &[(Duration, Vec<i16>)]) -> usize {
    let mut buffer = PlaybackBuffer::new(JitterConfig::default());
    let mut next = 0;
    let mut played = Vec::new();
    let end = blocks.last().map_or(Duration::ZERO, |(at, _)| *at) + Duration::from_secs(1);
    let mut now = Duration::ZERO;
    while now < end {
        while next < blocks.len() && blocks[next].0 <= now {
            let doubled: Vec<f32> = blocks[next]
                .1
                .iter()
                .flat_map(|s| [f32::from(*s) / 32_768.0; 2])
                .collect();
            buffer.push(&doubled);
            next += 1;
        }
        let mut out = [0.0_f32; TICK_SAMPLES];
        buffer.pull(&mut out);
        played.extend_from_slice(&out);
        now += Duration::from_millis(10);
    }
    let first = played.iter().position(|s| *s != 0.0);
    let last = played.iter().rposition(|s| *s != 0.0);
    match (first, last) {
        (Some(first), Some(last)) => played[first..=last].iter().filter(|s| **s == 0.0).count(),
        _ => 0,
    }
}

/// A 300 ms pre-fill absorbs 150 ms of jitter: no dropout.
#[tokio::test]
async fn jitter_of_150_ms_plays_without_dropout() {
    let blocks = arrivals(Scenario::jitter_seeded(Duration::from_millis(150), 1)).await;
    let dropouts = dropout_samples(&blocks);
    assert_eq!(
        dropouts, 0,
        "{dropouts} silent samples inside the translation"
    );
}

/// Up to 200 ms of delay per block still plays without dropout.
#[tokio::test]
async fn jitter_of_200_ms_plays_without_dropout() {
    let blocks = arrivals(Scenario::jitter_seeded(Duration::from_millis(200), 2)).await;
    let dropouts = dropout_samples(&blocks);
    assert_eq!(
        dropouts, 0,
        "{dropouts} silent samples inside the translation"
    );
}

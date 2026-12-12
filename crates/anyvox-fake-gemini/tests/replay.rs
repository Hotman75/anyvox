//! Replays of the recordings shipped in `fixtures/`, at accelerated time.

mod common;

use anyvox_fake_gemini::behavior::faults::{
    REASON_GOAWAY_IGNORED, REASON_INVALID_KEY, REASON_SECOND_SETUP,
};
use anyvox_fake_gemini::{Scenario, TimeScale, fixtures};
use common::*;

async fn replay(text: &str, factor: f64) -> (Vec<Frame>, Frame) {
    let fake = start(
        Scenario::replay(fixtures::load(text)),
        TimeScale::accelerated(factor),
    )
    .await;
    let mut ws = connect(&fake).await;
    send(&mut ws, setup()).await;
    until_end(&mut ws).await
}

#[tokio::test]
async fn normal_recording_replays_audio_then_closes_1000() {
    let (seen, end) = replay(fixtures::NORMAL_WAV, 50.0).await;
    assert_eq!(seen[0].json(), &serde_json::json!({ "setupComplete": {} }));
    let blocks: Vec<_> = seen.iter().filter_map(Frame::audio_samples).collect();
    assert_eq!(blocks.len(), 303);
    assert!(blocks.iter().all(|b| b.len() == 6_000));
    assert!(
        seen.iter()
            .all(|f| matches!(f, Frame::Json { binary: true, .. }))
    );
    let usage: u64 = seen
        .iter()
        .filter(|f| f.is_usage())
        .map(|f| {
            f.json()["usageMetadata"]["promptTokenCount"]
                .as_u64()
                .unwrap()
        })
        .sum();
    assert_eq!(usage, 71 * 25);
    assert_eq!(
        end,
        Frame::Close {
            code: 1000,
            reason: String::new()
        }
    );
}

#[tokio::test]
async fn invalid_key_recording_closes_1007() {
    let (seen, end) = replay(fixtures::INVALID_KEY, 1.0).await;
    assert!(seen.is_empty());
    assert_eq!(
        end,
        Frame::Close {
            code: 1007,
            reason: REASON_INVALID_KEY.to_owned()
        }
    );
}

#[tokio::test]
async fn second_setup_recording_closes_1007() {
    let (_, end) = replay(fixtures::SECOND_SETUP, 20.0).await;
    assert_eq!(
        end,
        Frame::Close {
            code: 1007,
            reason: REASON_SECOND_SETUP.to_owned()
        }
    );
}

#[tokio::test]
async fn goaway_recording_announces_then_cuts() {
    let (seen, end) = replay(fixtures::GOAWAY, 2_000.0).await;
    assert!(seen.iter().any(|f| f.json().get("goAway").is_some()));
    assert_eq!(
        end,
        Frame::Close {
            code: 1008,
            reason: REASON_GOAWAY_IGNORED.to_owned()
        }
    );
}

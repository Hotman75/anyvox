//! One test per built-in scenario, with a bare WebSocket client.

mod common;

use std::time::Duration;

use anyvox_fake_gemini::behavior::faults::{
    REASON_CONFIG_REFUSED, REASON_GOAWAY_IGNORED, REASON_INACTIVITY, REASON_INVALID_KEY,
    REASON_QUOTA, REASON_SECOND_SETUP,
};
use anyvox_fake_gemini::{Scenario, TimeScale};
use common::*;
use serde_json::json;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Error;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

#[tokio::test]
async fn normal_flow_translates_and_reports_usage() {
    let fake = start(Scenario::normal(), TimeScale::accelerated(20.0)).await;
    let mut ws = ready(&fake).await;
    send_speech(&mut ws, 10, 300).await;
    send(&mut ws, stream_end()).await;

    let mut samples = 0;
    let mut usage = 0;
    while samples < 24_000 {
        let frame = next_skipping_resumption(&mut ws).await;
        if frame.is_usage() {
            usage += 1;
            assert_eq!(frame.json()["usageMetadata"]["promptTokenCount"], 25);
            continue;
        }
        let block = frame.audio_samples().expect("audio block");
        assert_eq!(block.len(), 6_000);
        assert!(block.iter().all(|&s| s == 300));
        assert!(matches!(frame, Frame::Json { binary: true, .. }));
        samples += block.len();
    }
    assert_eq!(usage, 1);
    ws.close(Some(CloseFrame {
        code: CloseCode::Normal,
        reason: "".into(),
    }))
    .await
    .expect("close");
    // Messages already in flight may arrive before the end.
    let (_, end) = until_end(&mut ws).await;
    assert!(matches!(end, Frame::Gone | Frame::Close { code: 1000, .. }));

    let record = &fake.recorder().connections()[0];
    assert!(record.key_present && record.key_accepted && !record.key_in_url);
    assert_eq!(record.setups.len(), 1);
    assert_eq!(record.audio_messages, 10);
    assert_eq!(record.audio_samples, 16_000);
    assert_eq!(record.stream_ends, 1);
    assert_eq!(record.client_close, Some(1000));
}

#[tokio::test]
async fn text_frames_on_request() {
    let mut scenario = Scenario::normal();
    scenario.text_frames = true;
    let fake = start(scenario, TimeScale::REAL_TIME).await;
    let mut ws = connect(&fake).await;
    send(&mut ws, setup()).await;
    assert!(matches!(
        next(&mut ws).await,
        Frame::Json { binary: false, .. }
    ));
}

#[tokio::test]
async fn bursts_send_blocks_together() {
    let fake = start(Scenario::bursts(4), TimeScale::REAL_TIME).await;
    let mut ws = ready(&fake).await;
    send_speech(&mut ws, 10, 1).await;
    let started = Instant::now();
    let mut blocks = 0;
    while blocks < 4 {
        let frame = next_skipping_resumption(&mut ws).await;
        if frame.audio_samples().is_some() {
            blocks += 1;
        }
    }
    // Paced at real time, four blocks would take 750 ms.
    assert!(started.elapsed() < Duration::from_millis(500));
}

#[tokio::test]
async fn goaway_then_cut() {
    let fake = start(Scenario::goaway_then_cut(), TimeScale::accelerated(1_000.0)).await;
    let mut ws = ready(&fake).await;
    let (seen, end) = until_end(&mut ws).await;
    let goaway: Vec<_> = seen.iter().filter_map(|f| f.json().get("goAway")).collect();
    assert_eq!(goaway, vec![&json!({ "timeLeft": "50s" })]);
    assert_eq!(
        end,
        Frame::Close {
            code: 1008,
            reason: REASON_GOAWAY_IGNORED.to_owned()
        }
    );
}

#[tokio::test]
async fn config_refused_closes_1007() {
    let fake = start(Scenario::config_refused(), TimeScale::REAL_TIME).await;
    let mut ws = connect(&fake).await;
    send(&mut ws, setup()).await;
    assert_eq!(
        next(&mut ws).await,
        Frame::Close {
            code: 1007,
            reason: REASON_CONFIG_REFUSED.to_owned()
        }
    );
}

#[tokio::test]
async fn invalid_key_closes_1007_before_setup_complete() {
    let fake = start(Scenario::normal(), TimeScale::REAL_TIME).await;
    let mut ws = try_connect(&fake, "wrong-key").await.expect("upgrade");
    send(&mut ws, setup()).await;
    let invalid = Frame::Close {
        code: 1007,
        reason: REASON_INVALID_KEY.to_owned(),
    };
    assert_eq!(next(&mut ws).await, invalid);
    assert!(!fake.recorder().connections()[0].key_accepted);

    let refusing = start(Scenario::invalid_key(), TimeScale::REAL_TIME).await;
    let mut ws = connect(&refusing).await;
    send(&mut ws, setup()).await;
    assert_eq!(next(&mut ws).await, invalid);
}

#[tokio::test]
async fn quota_closes_1011() {
    let fake = start(Scenario::quota(), TimeScale::REAL_TIME).await;
    let mut ws = connect(&fake).await;
    send(&mut ws, setup()).await;
    assert_eq!(
        next(&mut ws).await,
        Frame::Close {
            code: 1011,
            reason: REASON_QUOTA.to_owned()
        }
    );
}

#[tokio::test]
async fn abrupt_drop_sends_no_close_frame() {
    let fake = start(
        Scenario::abrupt_drop(Duration::from_secs(2)),
        TimeScale::accelerated(10.0),
    )
    .await;
    let mut ws = ready(&fake).await;
    let (_, end) = until_end(&mut ws).await;
    assert_eq!(end, Frame::Gone);
}

#[tokio::test]
async fn stalled_server_goes_silent_without_closing() {
    let fake = start(
        Scenario::stalled(Duration::from_millis(200)),
        TimeScale::REAL_TIME,
    )
    .await;
    let mut ws = ready(&fake).await;
    // Whatever was due before the stall may still arrive; then silence.
    let silent = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if let end @ (Frame::Close { .. } | Frame::Gone) = next_untimed(&mut ws).await {
                return end;
            }
        }
    })
    .await;
    assert!(silent.is_err(), "the stalled server kept talking or closed");
    send_speech(&mut ws, 2, 1).await;
    assert_eq!(fake.recorder().connections()[0].audio_messages, 0);
}

#[tokio::test]
async fn latency_delays_setup_and_output() {
    let latency = Duration::from_millis(300);
    let fake = start(Scenario::latency(latency), TimeScale::REAL_TIME).await;
    let started = Instant::now();
    let mut ws = ready(&fake).await;
    assert!(started.elapsed() >= latency);
    let sent = Instant::now();
    send_speech(&mut ws, 3, 1).await;
    loop {
        if next_skipping_resumption(&mut ws)
            .await
            .audio_samples()
            .is_some()
        {
            break;
        }
    }
    assert!(sent.elapsed() >= latency);
}

#[tokio::test]
async fn no_response_never_answers_setup() {
    let fake = start(Scenario::no_response(), TimeScale::REAL_TIME).await;
    let mut ws = connect(&fake).await;
    send(&mut ws, setup()).await;
    let silent = tokio::time::timeout(Duration::from_millis(400), next_untimed(&mut ws)).await;
    assert!(silent.is_err(), "the fake answered");
    send_speech(&mut ws, 2, 1).await;
    ws.close(None).await.expect("close");
    let _ = next(&mut ws).await;
    let record = &fake.recorder().connections()[0];
    assert_eq!(record.setups.len(), 1);
    assert_eq!(record.audio_messages, 2);
}

#[tokio::test]
async fn zero_blocks_keep_coming_after_stream_end() {
    let fake = start(
        Scenario::zeros_after_stream_end(),
        TimeScale::accelerated(10.0),
    )
    .await;
    let mut ws = ready(&fake).await;
    send_speech(&mut ws, 10, 500).await;
    send(&mut ws, stream_end()).await;
    let mut zeros = 0;
    let mut speech = 0;
    while zeros < 20 {
        if let Some(block) = next_skipping_resumption(&mut ws).await.audio_samples() {
            if block.iter().all(|&s| s == 0) {
                assert_eq!(block.len(), 6_000);
                zeros += 1;
            } else {
                assert_eq!(zeros, 0, "speech after zeros");
                speech += block.len();
            }
        }
    }
    assert_eq!(speech, 24_000);
}

#[tokio::test]
async fn idle_session_closes_1008() {
    let fake = start(Scenario::idle_timeout(), TimeScale::accelerated(1_000.0)).await;
    let mut ws = ready(&fake).await;
    let (_, end) = until_end(&mut ws).await;
    assert_eq!(
        end,
        Frame::Close {
            code: 1008,
            reason: REASON_INACTIVITY.to_owned()
        }
    );
}

#[tokio::test]
async fn second_setup_closes_1007() {
    let fake = start(Scenario::normal(), TimeScale::REAL_TIME).await;
    let mut ws = ready(&fake).await;
    send(&mut ws, setup()).await;
    let (_, end) = until_end(&mut ws).await;
    assert_eq!(
        end,
        Frame::Close {
            code: 1007,
            reason: REASON_SECOND_SETUP.to_owned()
        }
    );
}

#[tokio::test]
async fn handshake_rejected_with_status() {
    let fake = start(Scenario::handshake_rejected(503), TimeScale::REAL_TIME).await;
    match try_connect(&fake, KEY).await {
        Err(Error::Http(response)) => assert_eq!(response.status().as_u16(), 503),
        other => panic!("expected an HTTP refusal, got {:?}", other.map(|_| ())),
    }
    assert_eq!(fake.recorder().connections().len(), 1);
}

//! Manual check against the real service. Ignored by default: it needs a
//! key and costs a little (about 3 s of audio, well under one cent).
//!
//! PowerShell:
//! ```text
//! $env:GEMINI_API_KEY = Read-Host -MaskInput "Gemini API key"
//! cargo test -p anyvox-gemini --test live -- --ignored --nocapture
//! Remove-Item Env:GEMINI_API_KEY
//! ```

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyvox_core::ports::translation::{SessionEvent, TranslationConnector};
use anyvox_core::ports::voice_catalog::VoiceCatalog;
use anyvox_core::session::close_reason::CloseReason;
use anyvox_gemini::{GeminiConnector, GeminiVoiceCatalog};
use common::*;

fn secrets() -> Arc<MemorySecrets> {
    let key = std::env::var("GEMINI_API_KEY").expect("set GEMINI_API_KEY to run this test");
    MemorySecrets::with_key(&key)
}

#[test]
#[ignore = "real service: needs GEMINI_API_KEY and costs a little"]
fn real_service_round_trip() {
    let voices = GeminiVoiceCatalog::new(secrets())
        .list_prebuilt()
        .expect("voice list");
    assert!(!voices.is_empty());

    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let connector = GeminiConnector::new(runtime.handle().clone(), secrets());
    let mut session = Session::new(connector.open(&session_config()));
    session.ready();

    // 3 s of a 440 Hz tone at 16 kHz, in 100 ms chunks, at real-time pace.
    let tone: Vec<i16> = (0..48_000)
        .map(|i| ((i as f32 * 440.0 * std::f32::consts::TAU / 16_000.0).sin() * 3_000.0) as i16)
        .collect();
    for chunk in tone.chunks(1_600) {
        session.pair.tx.send_audio(chunk).expect("send");
        std::thread::sleep(Duration::from_millis(100));
    }
    session.pair.tx.end_audio_stream().expect("end of stream");

    let until = Instant::now() + Duration::from_secs(3);
    let mut usage = None;
    while Instant::now() < until {
        if let Some(event) = session.pair.rx.try_recv() {
            match event {
                SessionEvent::Usage(total) => usage = Some(total),
                SessionEvent::Closed(reason) => panic!("closed early: {reason:?}"),
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    session.pair.tx.close();
    let events = session.until_closed();
    assert_eq!(
        events.last(),
        Some(&SessionEvent::Closed(CloseReason::Local))
    );
    assert!(usage.is_some(), "no usage reported");
}

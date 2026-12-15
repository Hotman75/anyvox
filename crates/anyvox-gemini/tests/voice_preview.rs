//! Voice preview: request sent, samples received, refusals, time limit.

mod common;

use std::io::Read;
use std::net::TcpListener;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyvox_core::config::voices::VoiceName;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::voice_preview::VoicePreview;
use anyvox_fake_gemini::{FakeConfig, Scenario, TimeScale};
use anyvox_gemini::{ClientConfig, Endpoint, GeminiVoicePreview};
use common::*;

fn preview(harness: &Harness, secrets: Arc<MemorySecrets>) -> GeminiVoicePreview {
    GeminiVoicePreview::with_settings(secrets, harness.endpoint(), &fast_config())
}

fn voice(name: &str) -> VoiceName {
    VoiceName::new(name).unwrap()
}

#[test]
fn speaks_with_the_requested_voice() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    let samples = preview(&harness, MemorySecrets::with_key(KEY))
        .speak(&voice("FakeVoiceB"), "Bonjour")
        .unwrap();
    assert_eq!(samples.len(), 2_400);
    assert!(samples.iter().any(|sample| *sample != 0));
    let requests = harness.fake.recorder().speech_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].voice, "FakeVoiceB");
    assert_eq!(requests[0].model, "gemini-3.8-flash-tts");
    assert_eq!(requests[0].text_chars, 7);
    assert!(requests[0].key_accepted);
}

#[test]
fn a_refused_voice_is_unknown() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    assert_eq!(
        preview(&harness, MemorySecrets::with_key(KEY)).speak(&voice("Nobody"), "Hi"),
        Err(ErrorCode::VoiceUnknown)
    );
}

#[test]
fn key_errors() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    for (secrets, code) in [
        (MemorySecrets::with_key("wrong"), ErrorCode::ApiKeyRejected),
        (MemorySecrets::empty(), ErrorCode::ApiKeyMissing),
        (MemorySecrets::broken(), ErrorCode::SecretStoreUnavailable),
    ] {
        assert_eq!(
            preview(&harness, secrets).speak(&voice("FakeVoiceA"), "Hi"),
            Err(code)
        );
    }
}

#[test]
fn service_errors_and_redirections() {
    for (status, code) in [
        (302, ErrorCode::Protocol),
        (429, ErrorCode::QuotaExceeded),
        (503, ErrorCode::Network),
    ] {
        let mut config = FakeConfig::new(KEY);
        config.interactions_status = Some(status);
        let harness = Harness::with_config(config);
        assert_eq!(
            preview(&harness, MemorySecrets::with_key(KEY)).speak(&voice("FakeVoiceA"), "Hi"),
            Err(code),
            "status {status}"
        );
        assert_eq!(harness.fake.recorder().speech_requests().len(), 1);
    }
}

#[test]
fn a_silent_service_ends_within_the_time_limit() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        // Reads until the client gives up, never answering.
        let mut sink = [0_u8; 1024];
        while matches!(stream.read(&mut sink), Ok(read) if read > 0) {}
    });
    let endpoint = Endpoint::new(format!("ws://{address}/"), format!("http://{address}/"))
        .and_then(|endpoint| endpoint.with_interactions_url(format!("http://{address}/i")))
        .unwrap();
    let config = ClientConfig {
        preview_timeout: Duration::from_millis(300),
        ..fast_config()
    };
    let started = Instant::now();
    let result = GeminiVoicePreview::with_settings(MemorySecrets::with_key(KEY), endpoint, &config)
        .speak(&voice("FakeVoiceA"), "Hi");
    assert_eq!(result, Err(ErrorCode::Network));
    assert!(started.elapsed() < Duration::from_secs(5));
    server.join().unwrap();
}

#[test]
fn without_a_speech_address_nothing_is_sent() {
    let endpoint = Endpoint::new("ws://127.0.0.1:1/", "http://127.0.0.1:1/").unwrap();
    let preview =
        GeminiVoicePreview::with_settings(MemorySecrets::with_key(KEY), endpoint, &fast_config());
    assert_eq!(
        preview.speak(&voice("FakeVoiceA"), "Hi"),
        Err(ErrorCode::Internal)
    );
}

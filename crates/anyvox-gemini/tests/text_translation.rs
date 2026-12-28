//! Typed text: request sent, translation received, refusals, time limit.

mod common;

use std::io::Read;
use std::net::TcpListener;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyvox_core::config::languages::LanguageCode;
use anyvox_core::error::ErrorCode;
use anyvox_core::metrics::usage::TokenUsage;
use anyvox_core::ports::text_translation::{TextRefusal, TextTranslation, TypedText};
use anyvox_fake_gemini::{FakeConfig, Scenario, TimeScale};
use anyvox_gemini::{ClientConfig, Endpoint, GeminiTextTranslation};
use common::*;

const TOKENS: TokenUsage = TokenUsage {
    input_tokens: 90,
    output_tokens: 7,
};

fn translation(harness: &Harness, secrets: Arc<MemorySecrets>) -> GeminiTextTranslation {
    GeminiTextTranslation::with_settings(secrets, harness.endpoint(), &fast_config())
}

fn typed(text: &str) -> TypedText {
    TypedText {
        text: text.into(),
        from: LanguageCode::new("fr").unwrap(),
        into: LanguageCode::new("en").unwrap(),
    }
}

#[test]
fn translates_and_counts_the_tokens() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    let translated = translation(&harness, MemorySecrets::with_key(KEY))
        .translate(&typed("échafaudage"))
        .unwrap();
    assert_eq!(translated.text, "[échafaudage]");
    assert_eq!(translated.tokens, TOKENS);
    let requests = harness.fake.recorder().text_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].model, "gemini-3.5-flash-lite");
    assert_eq!(requests[0].text_chars, 11);
    assert!(requests[0].key_accepted);
}

#[test]
fn a_declined_text_still_counts_its_tokens() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    assert_eq!(
        translation(&harness, MemorySecrets::with_key(KEY)).translate(&typed("blocked")),
        Err(TextRefusal {
            tokens: TOKENS,
            ..ErrorCode::TextRefused.into()
        })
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
            translation(&harness, secrets).translate(&typed("mot")),
            Err(code.into())
        );
    }
}

#[test]
fn service_errors_and_redirections() {
    for (status, code, retry_after) in [
        (302, ErrorCode::Protocol, None),
        (400, ErrorCode::TextUnavailable, None),
        (
            429,
            ErrorCode::QuotaExceeded,
            Some(Duration::from_millis(41_900)),
        ),
        (503, ErrorCode::Network, None),
    ] {
        let mut config = FakeConfig::new(KEY);
        config.text_status = Some(status);
        let harness = Harness::with_config(config);
        assert_eq!(
            translation(&harness, MemorySecrets::with_key(KEY)).translate(&typed("mot")),
            Err(TextRefusal {
                retry_after,
                ..code.into()
            }),
            "status {status}"
        );
        assert_eq!(harness.fake.recorder().text_requests().len(), 1);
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
        .and_then(|endpoint| endpoint.with_models_url(format!("http://{address}/m")))
        .unwrap();
    let config = ClientConfig {
        text_timeout: Duration::from_millis(300),
        ..fast_config()
    };
    let started = Instant::now();
    let result =
        GeminiTextTranslation::with_settings(MemorySecrets::with_key(KEY), endpoint, &config)
            .translate(&typed("mot"));
    assert_eq!(result, Err(ErrorCode::Network.into()));
    assert!(started.elapsed() < Duration::from_secs(5));
    server.join().unwrap();
}

#[test]
fn without_a_models_address_nothing_is_sent() {
    let endpoint = Endpoint::new("ws://127.0.0.1:1/", "http://127.0.0.1:1/").unwrap();
    let translation = GeminiTextTranslation::with_settings(
        MemorySecrets::with_key(KEY),
        endpoint,
        &fast_config(),
    );
    assert_eq!(
        translation.translate(&typed("mot")),
        Err(ErrorCode::Internal.into())
    );
}

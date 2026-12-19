//! Usage reported while the session closes from this side.

mod common;

use std::sync::mpsc;

use anyvox_core::metrics::usage::TokenUsage;
use anyvox_core::ports::translation::{SessionEvent, TranslationConnector};
use anyvox_core::session::close_reason::CloseReason;
use anyvox_fake_gemini::{Scenario, TimeScale};
use anyvox_gemini::{Endpoint, GeminiConnector};
use common::*;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

const SETUP_COMPLETE: &str = r#"{"setupComplete":{}}"#;
const AUDIO: &str = r#"{"serverContent":{"modelTurn":{"parts":[{"inlineData":{"mimeType":"audio/pcm;rate=24000","data":"AQABAA=="}}]}}}"#;
const USAGE: &str =
    r#"{"serverContent":{},"usageMetadata":{"promptTokenCount":25,"responseTokenCount":25}}"#;

/// Audio sent by the service after the close is not passed on; the usage it
/// reports then is, since it is billed.
#[test]
fn usage_reported_during_the_close_is_counted_and_audio_is_not_heard() {
    let harness = Harness::start(Scenario::normal(), TimeScale::REAL_TIME);
    let listener = harness
        .runtime
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let url = format!("ws://{}/", listener.local_addr().unwrap());
    let (closing, closed) = tokio::sync::oneshot::channel::<()>();
    let (done, finished) = mpsc::channel();
    harness.runtime.spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
        let _setup = socket.next().await;
        socket.send(Message::text(SETUP_COMPLETE)).await.unwrap();
        closed.await.unwrap();
        // The close frame is not read yet: the service still talks.
        for message in [AUDIO, USAGE, USAGE] {
            socket.send(Message::text(message)).await.unwrap();
        }
        while let Some(Ok(_)) = socket.next().await {}
        let _ = done.send(());
    });

    let endpoint = Endpoint::new(url, harness.fake.voices_url()).unwrap();
    let connector = GeminiConnector::new(
        harness.runtime.handle().clone(),
        MemorySecrets::with_key(KEY),
    )
    .with_endpoint(endpoint)
    .with_config(fast_config());
    let mut session = Session::new(connector.open(&session_config()));
    session.ready();
    session.pair.tx.close();
    // Time for the client to start closing; well within its close timeout.
    std::thread::sleep(std::time::Duration::from_millis(100));
    closing.send(()).unwrap();

    let events = session.until_closed();
    assert!(
        !events.iter().any(|e| matches!(e, SessionEvent::Audio(_))),
        "{events:?}"
    );
    let total = events.iter().rev().find_map(|event| match event {
        SessionEvent::Usage(total) => Some(*total),
        _ => None,
    });
    assert_eq!(
        total,
        Some(TokenUsage {
            input_tokens: 50,
            output_tokens: 50,
        })
    );
    assert_eq!(
        events.last(),
        Some(&SessionEvent::Closed(CloseReason::Local))
    );
    finished.recv_timeout(WAIT).unwrap();
}

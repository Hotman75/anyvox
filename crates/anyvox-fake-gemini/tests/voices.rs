//! The fake voice list over plain HTTP.

mod common;

use anyvox_fake_gemini::{Scenario, TimeScale};
use common::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

async fn get(addr: std::net::SocketAddr, target: &str, key: &str) -> String {
    let mut stream = TcpStream::connect(addr).await.expect("connect");
    let request = format!("GET {target} HTTP/1.1\r\nHost: x\r\nx-goog-api-key: {key}\r\n\r\n");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut response = String::new();
    stream.read_to_string(&mut response).await.expect("read");
    response
}

#[tokio::test]
async fn lists_prebuilt_voices_and_refuses_a_wrong_key() {
    let fake = start(Scenario::normal(), TimeScale::REAL_TIME).await;
    let ok = get(
        fake.addr(),
        "/v1beta/voices?type=prebuilt&page_size=10",
        KEY,
    )
    .await;
    assert!(ok.starts_with("HTTP/1.1 200"));
    for id in ["FakeVoiceA", "FakeVoiceB", "FakeVoiceC"] {
        assert!(ok.contains(&format!(r#""id":"{id}""#)), "{id}");
    }
    assert!(ok.contains(r#""gender":"female""#));
    assert!(!ok.contains("next_page_token"));
    let refused = get(fake.addr(), "/v1beta/voices?type=prebuilt", "wrong").await;
    assert!(refused.starts_with("HTTP/1.1 400"));
    assert!(refused.contains("API key not valid"));
    let requests = fake.recorder().voice_requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[0].key_accepted && !requests[1].key_accepted);
}

//! Language catalog download against a local one-shot HTTP server.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};

use anyvox_core::error::ErrorCode;
use anyvox_gemini::{CatalogDownload, MAX_CATALOG_BYTES};

/// Serves one request with `status` and `body`, and returns the request
/// head it received.
fn serve_once(status: &str, extra_header: &str, body: Vec<u8>) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/languages.json", listener.local_addr().unwrap());
    let status = status.to_owned();
    let extra_header = extra_header.to_owned();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut head = String::new();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                break;
            }
            head.push_str(&line);
        }
        let reply = format!(
            "HTTP/1.1 {status}\r\n{extra_header}Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(reply.as_bytes());
        let _ = stream.write_all(&body);
        head
    });
    (url, server)
}

#[test]
fn fetches_the_document_without_any_key() {
    let body = br#"{"schema":1,"retrieved":"2027-01-03","languages":["fr"]}"#.to_vec();
    let (url, server) = serve_once("200 OK", "", body.clone());
    let fetched = CatalogDownload::new(url).unwrap().fetch().unwrap();
    assert_eq!(fetched, body);
    let head = server.join().unwrap().to_ascii_lowercase();
    assert!(head.starts_with("get /languages.json"));
    assert!(!head.contains("x-goog-api-key"));
    assert!(!head.contains("authorization"));
}

#[test]
fn redirections_and_errors_are_refused() {
    let (url, server) = serve_once("302 Found", "Location: https://example.com/\r\n", vec![]);
    assert_eq!(
        CatalogDownload::new(url).unwrap().fetch(),
        Err(ErrorCode::Protocol)
    );
    server.join().unwrap();

    let (url, server) = serve_once("404 Not Found", "", b"missing".to_vec());
    assert_eq!(
        CatalogDownload::new(url).unwrap().fetch(),
        Err(ErrorCode::Protocol)
    );
    server.join().unwrap();

    let (url, server) = serve_once("503 Service Unavailable", "", vec![]);
    assert_eq!(
        CatalogDownload::new(url).unwrap().fetch(),
        Err(ErrorCode::Network)
    );
    server.join().unwrap();
}

#[test]
fn oversized_documents_are_refused() {
    let size = usize::try_from(MAX_CATALOG_BYTES).unwrap() + 1;
    let (url, server) = serve_once("200 OK", "", vec![b' '; size]);
    assert_eq!(
        CatalogDownload::new(url).unwrap().fetch(),
        Err(ErrorCode::Protocol)
    );
    server.join().unwrap();
}

#[test]
fn an_unreachable_server_is_a_network_error() {
    // Bound then dropped: nothing listens on this port any more.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let download = CatalogDownload::new(format!("http://127.0.0.1:{port}/x.json")).unwrap();
    assert_eq!(download.fetch(), Err(ErrorCode::Network));
}

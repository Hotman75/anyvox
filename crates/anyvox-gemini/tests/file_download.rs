//! Download of a file against a local HTTP server.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::{self, JoinHandle};

use anyvox_core::error::ErrorCode;
use anyvox_gemini::open_file;

/// Answers one request per item of `replies`, and returns the heads.
fn serve(listener: TcpListener, replies: Vec<String>) -> JoinHandle<Vec<String>> {
    thread::spawn(move || {
        replies
            .into_iter()
            .map(|reply| {
                let (mut stream, _) = listener.accept().unwrap();
                let head = head(&stream);
                stream.write_all(reply.as_bytes()).unwrap();
                head
            })
            .collect()
    })
}

fn head(stream: &TcpStream) -> String {
    BufReader::new(stream)
        .lines()
        .map(Result::unwrap)
        .take_while(|line| !line.is_empty())
        .map(|line| line.to_ascii_lowercase() + "\n")
        .collect()
}

fn local() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    (listener, address)
}

const FILE: &str = "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello";

#[test]
fn a_redirection_is_followed_without_any_key() {
    let (listener, address) = local();
    let moved = format!(
        "HTTP/1.1 302 Found\r\nLocation: {address}/there\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let server = serve(listener, vec![moved, FILE.to_owned()]);
    let mut content = String::new();
    open_file(&format!("{address}/here"), 5)
        .unwrap()
        .read_to_string(&mut content)
        .unwrap();
    assert_eq!(content, "hello");
    let heads = server.join().unwrap();
    assert!(heads[0].starts_with("get /here") && heads[1].starts_with("get /there"));
    for head in heads {
        assert!(!head.contains("x-goog-api-key") && !head.contains("authorization"));
    }
}

#[test]
fn no_more_than_asked_for_is_read() {
    let (listener, address) = local();
    let server = serve(listener, vec![FILE.to_owned()]);
    let mut content = Vec::new();
    let read = open_file(&address, 4).unwrap().read_to_end(&mut content);
    assert!(read.is_err() && content.len() <= 4);
    server.join().unwrap();
}

#[test]
fn a_missing_file_is_an_error() {
    let (listener, address) = local();
    let reply = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    let server = serve(listener, vec![reply.to_owned()]);
    assert_eq!(open_file(&address, 5).err(), Some(ErrorCode::Network));
    server.join().unwrap();
}

#[test]
fn nothing_travels_in_clear_outside_this_computer() {
    for url in ["http://example.com/file", "file:///c:/file", ""] {
        assert_eq!(open_file(url, 5).err(), Some(ErrorCode::Protocol), "{url}");
    }
}

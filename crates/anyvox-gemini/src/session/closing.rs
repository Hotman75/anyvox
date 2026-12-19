//! End of a connection: local close and close handshake, both bounded in
//! time as a whole.

use std::time::Duration;

use futures_util::{Sink, SinkExt, Stream, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

/// Sends a normal close, then waits for the server's answer; the whole
/// exchange takes at most `timeout`. Data still received meanwhile goes to
/// `late`.
pub(crate) async fn close_locally<S, E>(socket: &mut S, timeout: Duration, late: impl FnMut(&[u8]))
where
    S: Sink<Message> + Stream<Item = Result<Message, E>> + Unpin,
{
    let frame = CloseFrame {
        code: CloseCode::Normal,
        reason: "".into(),
    };
    let _ = tokio::time::timeout(timeout, async {
        if socket.send(Message::Close(Some(frame))).await.is_ok() {
            drain(socket, late).await;
        }
    })
    .await;
}

/// Reads until the socket ends, so the close handshake completes; at most
/// `timeout`.
pub(crate) async fn finish_handshake<S, E>(socket: &mut S, timeout: Duration)
where
    S: Stream<Item = Result<Message, E>> + Unpin,
{
    let _ = tokio::time::timeout(timeout, drain(socket, |_| {})).await;
}

async fn drain<S, E>(socket: &mut S, mut late: impl FnMut(&[u8]))
where
    S: Stream<Item = Result<Message, E>> + Unpin,
{
    while let Some(Ok(message)) = socket.next().await {
        match message {
            Message::Text(text) => late(text.as_bytes()),
            Message::Binary(bytes) => late(&bytes),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::Pin;
    use std::task::{Context, Poll};

    /// A socket whose peer neither reads nor answers.
    struct DeadPeer;

    impl Sink<Message> for DeadPeer {
        type Error = ();

        fn poll_ready(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), ()>> {
            Poll::Pending
        }

        fn start_send(self: Pin<&mut Self>, _: Message) -> Result<(), ()> {
            Ok(())
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), ()>> {
            Poll::Pending
        }

        fn poll_close(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), ()>> {
            Poll::Pending
        }
    }

    impl Stream for DeadPeer {
        type Item = Result<Message, ()>;

        fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            Poll::Pending
        }
    }

    #[tokio::test]
    async fn close_to_a_dead_peer_is_bounded() {
        let timeout = Duration::from_millis(100);
        let started = tokio::time::Instant::now();
        close_locally(&mut DeadPeer, timeout, |_| {}).await;
        let elapsed = started.elapsed();
        assert!(elapsed >= timeout && elapsed < Duration::from_secs(2));
    }
}

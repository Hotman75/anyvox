//! One outgoing frame, bounded in time and abandoned when a close is
//! requested, so a peer that stops reading cannot block the session task.

use std::time::Duration;

use futures_util::{Sink, SinkExt};
use tokio_tungstenite::tungstenite::Message;

use crate::session::shared::Shared;

/// How sending one frame ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sent {
    /// The frame was written.
    Done,
    /// The connection failed.
    Failed,
    /// The frame could not be written in time.
    TimedOut,
    /// A close was requested while waiting; the frame may be half written.
    CloseWanted,
}

/// Sends `message` on `sink` within `timeout`, unless a close is requested
/// first.
pub(crate) async fn send_frame<S>(
    sink: &mut S,
    message: Message,
    timeout: Duration,
    shared: &Shared,
) -> Sent
where
    S: Sink<Message> + Unpin,
{
    tokio::select! {
        biased;
        () = shared.close_wanted() => Sent::CloseWanted,
        result = tokio::time::timeout(timeout, sink.send(message)) => match result {
            Ok(Ok(())) => Sent::Done,
            Ok(Err(_)) => Sent::Failed,
            Err(_) => Sent::TimedOut,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::Pin;
    use std::task::{Context, Poll};

    /// A sink whose peer never reads: it is never ready.
    struct Stuck;

    impl Sink<Message> for Stuck {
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

    fn text() -> Message {
        Message::Text("{}".into())
    }

    #[tokio::test]
    async fn stuck_peer_times_out() {
        let shared = Shared::new(1);
        let sent = send_frame(&mut Stuck, text(), Duration::from_millis(50), &shared).await;
        assert_eq!(sent, Sent::TimedOut);
    }

    #[tokio::test]
    async fn close_request_preempts_a_stuck_send() {
        let shared = std::sync::Arc::new(Shared::new(1));
        let closer = std::sync::Arc::clone(&shared);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(10)).await;
            closer.request_close();
        });
        let sent = send_frame(&mut Stuck, text(), Duration::from_secs(3600), &shared).await;
        assert_eq!(sent, Sent::CloseWanted);
    }

    #[tokio::test]
    async fn ready_sink_sends() {
        let shared = Shared::new(1);
        let mut sink = futures_util::sink::drain();
        let sent = send_frame(&mut sink, text(), Duration::from_secs(1), &shared).await;
        assert_eq!(sent, Sent::Done);
    }
}

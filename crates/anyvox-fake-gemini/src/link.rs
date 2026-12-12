//! One accepted WebSocket connection: sends server messages, reads and
//! records client messages, ends the connection.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

use crate::behavior::faults::Fault;
use crate::recorder::Recorder;
use crate::wire::{self, ClientMessage};

/// Longest wait for the client's answer to a close frame.
const CLOSE_LINGER: Duration = Duration::from_secs(1);

/// What the client did.
#[derive(Debug)]
pub(crate) enum Incoming {
    /// A data message.
    Message(ClientMessage),
    /// The client closed, dropped or broke the connection.
    Gone,
}

/// An accepted WebSocket connection and its record.
#[derive(Debug)]
pub(crate) struct Link {
    ws: WebSocketStream<TcpStream>,
    recorder: Recorder,
    id: usize,
    text_frames: bool,
}

impl Link {
    pub(crate) fn new(
        ws: WebSocketStream<TcpStream>,
        recorder: Recorder,
        id: usize,
        text_frames: bool,
    ) -> Self {
        Self {
            ws,
            recorder,
            id,
            text_frames,
        }
    }

    /// Sends a JSON message in a binary frame (as the service does) or a
    /// text frame. `false` if the connection is gone.
    pub(crate) async fn send(&mut self, payload: String) -> bool {
        self.send_frame(payload, !self.text_frames).await
    }

    /// Sends a JSON message in the given frame type.
    pub(crate) async fn send_frame(&mut self, payload: String, binary: bool) -> bool {
        let message = if binary {
            Message::Binary(payload.into_bytes().into())
        } else {
            Message::Text(payload.into())
        };
        self.ws.send(message).await.is_ok()
    }

    /// Next data message, recorded. Cancel-safe.
    pub(crate) async fn recv(&mut self) -> Incoming {
        loop {
            let message = match self.ws.next().await {
                Some(Ok(message)) => message,
                Some(Err(_)) | None => return Incoming::Gone,
            };
            let payload: &[u8] = match &message {
                Message::Text(text) => text.as_bytes(),
                Message::Binary(bytes) => bytes,
                Message::Close(frame) => {
                    let code = frame.as_ref().map(|f| u16::from(f.code));
                    self.recorder
                        .update(self.id, |record| record.client_close = code);
                    return Incoming::Gone;
                }
                Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => continue,
            };
            let parsed = wire::parse_client(payload);
            self.recorder.update(self.id, |record| match &parsed {
                ClientMessage::Setup(setup) => record.setups.push(setup.clone()),
                ClientMessage::Audio(samples) => {
                    record.audio_messages += 1;
                    record.audio_samples += samples.len();
                }
                ClientMessage::AudioStreamEnd => record.stream_ends += 1,
                ClientMessage::Invalid => record.invalid_messages += 1,
            });
            return Incoming::Message(parsed);
        }
    }

    /// Ends the connection with `fault`.
    pub(crate) async fn end(self, fault: &Fault) {
        match fault {
            Fault::Close { code, reason } => self.close(*code, reason).await,
            Fault::Drop => drop(self),
            Fault::Stall => self.stall().await,
        }
    }

    /// Holds the connection without reading or writing, until the server
    /// stops.
    async fn stall(self) {
        let _held = self;
        std::future::pending::<()>().await;
    }

    /// Sends a close frame, then waits briefly for the client's answer.
    pub(crate) async fn close(mut self, code: u16, reason: &str) {
        let frame = CloseFrame {
            code: CloseCode::from(code),
            reason: reason.into(),
        };
        if self.ws.send(Message::Close(Some(frame))).await.is_err() {
            return;
        }
        let _ = tokio::time::timeout(CLOSE_LINGER, async {
            while let Some(Ok(_)) = self.ws.next().await {}
        })
        .await;
    }

    /// Reads and records client messages until the client leaves.
    pub(crate) async fn drain(mut self) {
        while let Incoming::Message(_) = self.recv().await {}
    }
}

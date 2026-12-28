//! The session task: loads the key, connects, sends `setup`, then relays
//! audio both ways until a closure, which it classifies.
//!
//! Nothing can block it for good: every send is bounded in time and
//! abandoned on a close request, a local close is bounded as a whole, and a
//! server silent while sent data is unanswered counts as a lost connection.

use std::sync::Arc;
use std::time::Duration;

use anyvox_core::ports::secrets::{ApiKey, SecretStore};
use anyvox_core::ports::translation::{SessionConfig, SessionEvent};
use anyvox_core::session::close_reason::CloseReason;
use futures_util::StreamExt;
use tokio::sync::mpsc::Receiver;
use tokio::time::{Instant, sleep_until};
use tokio_tungstenite::tungstenite::Message;

use crate::config::ClientConfig;
use crate::endpoint::Endpoint;
use crate::model_cell::ModelCell;
use crate::protocol::close::classify_close;
use crate::protocol::server_msg::{self, ServerMessage};
use crate::protocol::{client_msg, setup};
use crate::session::closing::{close_locally, finish_handshake};
use crate::session::send::{Sent, send_frame};
use crate::session::shared::{Phase, Shared};
use crate::session::tx::Outgoing;
use crate::session::watchdog::ResponseWatchdog;
use crate::transport::{self, Socket};
use crate::usage::UsageAccumulator;

/// Everything a session task needs.
pub(crate) struct TaskContext {
    pub(crate) secrets: Arc<dyn SecretStore>,
    pub(crate) endpoint: Endpoint,
    pub(crate) config: ClientConfig,
    /// Where `config.model` comes from, told when it is refused.
    pub(crate) model: Option<ModelCell>,
    pub(crate) session: SessionConfig,
    pub(crate) shared: Arc<Shared>,
    pub(crate) outgoing: Receiver<Outgoing>,
}

impl std::fmt::Debug for TaskContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaskContext")
            .field("endpoint", &self.endpoint)
            .field("session", &self.session)
            .finish_non_exhaustive()
    }
}

/// Runs one session to its end; `Closed` is always the last event.
pub(crate) async fn run(context: TaskContext) {
    let shared = Arc::clone(&context.shared);
    let model = context.model.clone();
    let asked = context.config.model.clone();
    let reason = session(context).await;
    log::info!("gemini: session closed ({reason:?})");
    if reason == CloseReason::ModelUnavailable
        && let Some(model) = model
    {
        model.report_refused(&asked);
    }
    let dropped = shared.dropped_audio();
    if dropped > 0 {
        log::warn!("gemini: {dropped} received audio blocks were dropped, queue full");
    }
    shared.finish(reason);
}

async fn session(mut context: TaskContext) -> CloseReason {
    let shared = Arc::clone(&context.shared);
    let key = tokio::select! {
        biased;
        () = shared.close_wanted() => return CloseReason::Local,
        key = load_key(Arc::clone(&context.secrets)) => key,
    };
    let Some(key) = key else {
        return CloseReason::KeyMissing;
    };
    let connecting = transport::connect(
        context.endpoint.live_url(),
        key,
        context.config.connect_timeout,
    );
    let socket = tokio::select! {
        biased;
        () = shared.close_wanted() => return CloseReason::Local,
        socket = connecting => socket,
    };
    let mut socket = match socket {
        Ok(socket) => socket,
        Err(reason) => return reason,
    };
    log::debug!("gemini: connected, sending setup");
    let mut usage = UsageAccumulator::default();
    let setup = setup::setup_message(&context.config.model, &context.session);
    let sent = send_frame(
        &mut socket,
        Message::Text(setup.into()),
        context.config.send_timeout,
        &shared,
    )
    .await;
    if let Some(reason) = unsent(sent, &mut socket, &context, &mut usage).await {
        return reason;
    }
    relay(&mut socket, &mut context, usage).await
}

/// Reads the key off the async threads. A store failure counts as a
/// missing key: `CloseReason` has no variant for it.
async fn load_key(secrets: Arc<dyn SecretStore>) -> Option<ApiKey> {
    match tokio::task::spawn_blocking(move || secrets.load_api_key()).await {
        Ok(Ok(Some(key))) => Some(key),
        Ok(Ok(None)) => {
            log::info!("gemini: no API key stored");
            None
        }
        Ok(Err(code)) => {
            log::warn!("gemini: credential store failed ({code:?})");
            None
        }
        Err(_) => {
            log::warn!("gemini: credential store task failed");
            None
        }
    }
}

/// Ends the session if a frame could not be sent: `None` if it was.
async fn unsent(
    sent: Sent,
    socket: &mut Socket,
    context: &TaskContext,
    usage: &mut UsageAccumulator,
) -> Option<CloseReason> {
    match sent {
        Sent::Done => None,
        Sent::CloseWanted => {
            close_counting(socket, context.config.close_timeout, &context.shared, usage).await;
            Some(CloseReason::Local)
        }
        Sent::Failed => {
            log::info!("gemini: connection lost while sending");
            Some(CloseReason::Network)
        }
        Sent::TimedOut => {
            log::warn!("gemini: send timed out, connection considered lost");
            Some(CloseReason::Network)
        }
    }
}

/// Closes from this side. What the service still says is not played, but the
/// usage it still reports is counted: it is billed.
async fn close_counting(
    socket: &mut Socket,
    timeout: Duration,
    shared: &Shared,
    usage: &mut UsageAccumulator,
) {
    close_locally(socket, timeout, |payload| {
        for message in server_msg::parse(payload).unwrap_or_default() {
            if let ServerMessage::Usage(delta) = message {
                shared.emit(SessionEvent::Usage(usage.add(delta)));
            }
        }
    })
    .await;
}

/// What to do after a frame.
enum Step {
    Continue,
    /// The server ended the connection.
    Finish(CloseReason),
    /// This client ends the connection.
    Abort(CloseReason),
}

/// Waits for `setupComplete`, then relays both ways.
async fn relay(
    socket: &mut Socket,
    context: &mut TaskContext,
    mut usage: UsageAccumulator,
) -> CloseReason {
    let shared = Arc::clone(&context.shared);
    let close_timeout = context.config.close_timeout;
    let setup_deadline = Instant::now() + context.config.setup_timeout;
    let mut watchdog = ResponseWatchdog::new(context.config.response_timeout);
    loop {
        let ready = shared.phase() != Phase::Connecting;
        let silence_deadline = watchdog.deadline();
        tokio::select! {
            biased;
            () = shared.close_wanted() => {
                close_counting(socket, close_timeout, &shared, &mut usage).await;
                return CloseReason::Local;
            }
            // Frames already received are read before any deadline fires, so a
            // late read never passes for a silent server.
            frame = socket.next() => {
                if matches!(frame, Some(Ok(_))) {
                    watchdog.on_received();
                }
                let step = match frame {
                    Some(Ok(Message::Text(text))) => on_payload(text.as_bytes(), &shared, &mut usage),
                    Some(Ok(Message::Binary(bytes))) => on_payload(&bytes, &shared, &mut usage),
                    Some(Ok(Message::Close(frame))) => {
                        let reason = frame.as_ref().map_or(CloseReason::Network, |frame| {
                            classify_close(u16::from(frame.code), &frame.reason, ready)
                        });
                        log::info!(
                            "gemini: server closed with code {}",
                            frame.as_ref().map_or(1005, |frame| u16::from(frame.code))
                        );
                        finish_handshake(socket, close_timeout).await;
                        Step::Finish(reason)
                    }
                    Some(Ok(_)) => Step::Continue,
                    Some(Err(_)) | None => {
                        log::info!("gemini: connection lost");
                        Step::Finish(CloseReason::Network)
                    }
                };
                match step {
                    Step::Continue => {}
                    Step::Finish(reason) => return reason,
                    Step::Abort(reason) => {
                        close_counting(socket, close_timeout, &shared, &mut usage).await;
                        return reason;
                    }
                }
            }
            () = sleep_until(setup_deadline), if !ready => {
                log::warn!("gemini: setup not acknowledged in time");
                close_counting(socket, close_timeout, &shared, &mut usage).await;
                return CloseReason::ServiceUnavailable;
            }
            () = sleep_until_some(silence_deadline), if ready && silence_deadline.is_some() => {
                log::warn!("gemini: no answer from the server in time, connection considered lost");
                close_counting(socket, close_timeout, &shared, &mut usage).await;
                return CloseReason::Network;
            }
            outgoing = context.outgoing.recv(), if ready => {
                let text = match outgoing {
                    Some(Outgoing::Audio(samples)) => client_msg::audio(&samples),
                    Some(Outgoing::StreamEnd) => client_msg::audio_stream_end(),
                    None => {
                        close_counting(socket, close_timeout, &shared, &mut usage).await;
                        return CloseReason::Local;
                    }
                };
                let sent = send_frame(
                    socket,
                    Message::Text(text.into()),
                    context.config.send_timeout,
                    &shared,
                )
                .await;
                if let Some(reason) = unsent(sent, socket, context, &mut usage).await {
                    return reason;
                }
                watchdog.on_sent(Instant::now());
            }
        }
    }
}

/// Handles one data frame.
fn on_payload(payload: &[u8], shared: &Shared, usage: &mut UsageAccumulator) -> Step {
    let Ok(messages) = server_msg::parse(payload) else {
        log::warn!("gemini: unreadable server message");
        return Step::Abort(CloseReason::Protocol);
    };
    for message in messages {
        match message {
            ServerMessage::SetupComplete => {
                log::info!("gemini: session ready");
                shared.set_ready();
            }
            ServerMessage::Audio(samples) => shared.emit(SessionEvent::Audio(samples)),
            ServerMessage::Text(fragment) => shared.emit(SessionEvent::Text(fragment)),
            ServerMessage::GoAway(time_left) => {
                log::info!("gemini: goAway received");
                shared.emit(SessionEvent::GoAway { time_left });
            }
            ServerMessage::Usage(delta) => shared.emit(SessionEvent::Usage(usage.add(delta))),
        }
    }
    Step::Continue
}

/// Sleeps until `deadline`, or forever without one.
async fn sleep_until_some(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => sleep_until(deadline).await,
        None => std::future::pending::<()>().await,
    }
}

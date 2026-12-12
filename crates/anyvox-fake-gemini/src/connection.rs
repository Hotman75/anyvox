//! One WebSocket connection following the scenario: handshake, key check,
//! setup, then translation with timed `goAway`, inactivity and faults.

use tokio::net::TcpStream;
use tokio::time::{Instant, sleep, sleep_until};
use tokio_tungstenite::accept_hdr_async;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;

use crate::behavior::faults::{
    HandshakeBehavior, REASON_GOAWAY_IGNORED, REASON_INACTIVITY, REASON_INVALID_KEY,
    REASON_INVALID_MESSAGE, REASON_SECOND_SETUP, SetupBehavior,
};
use crate::behavior::goaway::format_time_left;
use crate::behavior::translate::Translator;
use crate::link::{Incoming, Link};
use crate::recorder::ConnectionRecord;
use crate::replay;
use crate::scenario::Scenario;
use crate::server::{LIVE_PATH, ServerState};
use crate::timescale::TimeScale;
use crate::wire::{self, ClientMessage};

/// Serves one connection whose request head targets the WebSocket endpoint.
pub(crate) async fn serve(stream: TcpStream, state: &ServerState) {
    let opened = Instant::now();
    let config = &state.config;
    let scenario = &config.scenario;
    let mut record = ConnectionRecord::default();
    let accepted = accept_hdr_async(stream, |request: &Request, response: Response| {
        record.path = request.uri().path().to_owned();
        let key = request
            .headers()
            .get("x-goog-api-key")
            .and_then(|value| value.to_str().ok());
        record.key_present = key.is_some();
        record.key_accepted = key == Some(config.api_key.as_str());
        record.key_in_url =
            !config.api_key.is_empty() && request.uri().to_string().contains(&config.api_key);
        if record.path != LIVE_PATH {
            return Err(error_response(404));
        }
        match scenario.handshake {
            HandshakeBehavior::Accept => Ok(response),
            HandshakeBehavior::Reject { status } => Err(error_response(status)),
        }
    })
    .await;
    let key_accepted = record.key_accepted;
    let id = state.recorder.add_connection(record);
    let Ok(ws) = accepted else {
        return;
    };
    let mut link = Link::new(ws, state.recorder.clone(), id, scenario.text_frames);

    let first = match link.recv().await {
        Incoming::Message(message) => message,
        Incoming::Gone => return,
    };
    if !key_accepted {
        link.close(1007, REASON_INVALID_KEY).await;
        return;
    }
    if !matches!(first, ClientMessage::Setup(_)) {
        link.close(1007, REASON_INVALID_MESSAGE).await;
        return;
    }
    if let Some(recording) = &scenario.replay {
        replay::run(link, recording, config.time_scale, opened).await;
        return;
    }
    match &scenario.setup {
        SetupBehavior::Fail(fault) => link.end(fault).await,
        SetupBehavior::Ignore => link.drain().await,
        SetupBehavior::Complete { latency } => {
            sleep(config.time_scale.to_wall(*latency)).await;
            if link.send(wire::setup_complete()).await {
                session(link, scenario, config.time_scale).await;
            }
        }
    }
}

/// HTTP answer refusing the upgrade, with a Google-style error body.
fn error_response(status: u16) -> ErrorResponse {
    let message = match status {
        401 | 403 => REASON_INVALID_KEY,
        404 => "Not found (fake).",
        _ => "Rejected (fake).",
    };
    let body = serde_json::json!({ "error": { "code": status, "message": message } }).to_string();
    let mut response = ErrorResponse::new(Some(body));
    *response.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST);
    response
}

/// Why the session loop woke up.
enum Wake {
    Client(Incoming),
    Timer,
}

/// Translation after `setupComplete`, until the client leaves or a timed
/// event ends the connection.
async fn session(mut link: Link, scenario: &Scenario, scale: TimeScale) {
    let start = Instant::now();
    let mut translator = Translator::new(&scenario.translate, scale, start);
    let mut goaway_at = scenario
        .goaway
        .as_ref()
        .map(|goaway| start + scale.to_wall(goaway.after));
    let mut cut_at: Option<Instant> = None;
    let idle_timeout = scenario
        .idle
        .as_ref()
        .map(|idle| scale.to_wall(idle.timeout));
    let mut idle_at = idle_timeout.map(|timeout| start + timeout);
    let fault = scenario
        .fault
        .as_ref()
        .map(|timed| (start + scale.to_wall(timed.after), &timed.fault));

    loop {
        let next = [
            translator.next_due(),
            goaway_at,
            cut_at,
            idle_at,
            fault.map(|(at, _)| at),
        ]
        .into_iter()
        .flatten()
        .min();
        let wake = tokio::select! {
            incoming = link.recv() => Wake::Client(incoming),
            () = sleep_until_some(next) => Wake::Timer,
        };
        let now = Instant::now();
        let outgoing = match wake {
            Wake::Client(Incoming::Gone) => return,
            Wake::Client(Incoming::Message(message)) => {
                idle_at = idle_timeout.map(|timeout| now + timeout);
                match message {
                    ClientMessage::Audio(samples) => translator.on_audio(&samples, now),
                    ClientMessage::AudioStreamEnd => translator.on_stream_end(now),
                    ClientMessage::Setup(_) => {
                        return link.close(1007, REASON_SECOND_SETUP).await;
                    }
                    ClientMessage::Invalid => {
                        return link.close(1007, REASON_INVALID_MESSAGE).await;
                    }
                }
            }
            Wake::Timer => {
                if let Some((at, fault)) = fault
                    && at <= now
                {
                    return link.end(fault).await;
                }
                if idle_at.is_some_and(|at| at <= now) {
                    return link.close(1008, REASON_INACTIVITY).await;
                }
                if cut_at.is_some_and(|at| at <= now) {
                    return link.close(1008, REASON_GOAWAY_IGNORED).await;
                }
                let mut out = Vec::new();
                if let (Some(at), Some(goaway)) = (goaway_at, &scenario.goaway)
                    && at <= now
                {
                    goaway_at = None;
                    out.push(wire::go_away(&format_time_left(goaway.time_left)));
                    if goaway.close_if_ignored {
                        cut_at = Some(now + scale.to_wall(goaway.time_left));
                    }
                }
                out.extend(translator.poll(now));
                out
            }
        };
        for message in outgoing {
            if !link.send(message).await {
                return;
            }
        }
    }
}

/// Sleeps until `deadline`, or forever without one.
async fn sleep_until_some(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => sleep_until(deadline).await,
        None => std::future::pending::<()>().await,
    }
}

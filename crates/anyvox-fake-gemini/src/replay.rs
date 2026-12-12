//! Replays a recording on one connection, at the recorded times (scaled),
//! while still reading and recording what the client sends.

use tokio::time::{Instant, sleep_until};

use crate::link::{Incoming, Link};
use crate::scenario::{RecordedKind, Recording};
use crate::timescale::TimeScale;

/// Sends every recorded frame at `opened` plus its scaled time. A recorded
/// close ends the connection; without one, waits for the client to leave.
pub(crate) async fn run(mut link: Link, recording: &Recording, scale: TimeScale, opened: Instant) {
    for frame in &recording.frames {
        let due = opened + scale.to_wall(frame.at);
        loop {
            let wake = tokio::select! {
                incoming = link.recv() => Some(incoming),
                () = sleep_until(due) => None,
            };
            match wake {
                Some(Incoming::Gone) => return,
                Some(Incoming::Message(_)) => {}
                None => break,
            }
        }
        match &frame.kind {
            RecordedKind::Message { binary, payload } => {
                if !link.send_frame(payload.clone(), *binary).await {
                    return;
                }
            }
            RecordedKind::Close { code, reason } => return link.close(*code, reason).await,
        }
    }
    link.drain().await;
}

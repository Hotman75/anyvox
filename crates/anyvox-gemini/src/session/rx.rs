//! Receiving half: reads the shared event queue. Dropping it closes the
//! session, since nobody would read its events any more.

use std::sync::Arc;

use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::translation::{SessionEvent, SessionRx};

use crate::session::shared::Shared;

/// [`SessionRx`] of a Gemini session. Dropping it closes the session.
#[derive(Debug)]
pub(crate) struct GeminiSessionRx {
    shared: Arc<Shared>,
}

impl GeminiSessionRx {
    pub(crate) fn new(shared: Arc<Shared>) -> Self {
        Self { shared }
    }
}

impl SessionRx for GeminiSessionRx {
    fn try_recv(&mut self) -> Option<SessionEvent> {
        self.shared.pop()
    }

    fn set_notify(&mut self, notify: Notify) {
        self.shared.set_notify(notify);
    }

    fn dropped_audio(&self) -> u64 {
        self.shared.dropped_audio()
    }
}

impl Drop for GeminiSessionRx {
    fn drop(&mut self) {
        self.shared.request_close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_the_receiver_asks_to_close() {
        let shared = Arc::new(Shared::new(1));
        drop(GeminiSessionRx::new(Arc::clone(&shared)));
        assert!(shared.close_requested());
    }

    #[test]
    fn reports_dropped_audio_of_the_shared_queue() {
        let shared = Arc::new(Shared::new(1));
        let rx = GeminiSessionRx::new(Arc::clone(&shared));
        shared.set_ready();
        for _ in 0..3 {
            shared.emit(SessionEvent::Audio(vec![1]));
        }
        assert_eq!(rx.dropped_audio(), 2);
    }
}

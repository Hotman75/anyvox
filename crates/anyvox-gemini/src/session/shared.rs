//! State shared by the session task and the two halves: phase, event queue,
//! wake-up callback and close request.
//!
//! The queue is bounded: beyond a set number of pending audio blocks, newer
//! blocks are dropped and counted; the same goes for pending pieces of text,
//! uncounted; a newer usage total replaces a pending one. `Ready`, `GoAway` and `Closed` are never dropped, and arrive at most
//! once, a handful of times and once, so the queue stays bounded.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::session::close_reason::CloseReason;

/// Setup not acknowledged yet.
const CONNECTING: u8 = 0;
/// Audio may be sent.
const READY: u8 = 1;
/// `Closed` has been emitted.
const CLOSED: u8 = 2;

/// Phase of a session as the sending half sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Connecting,
    Ready,
    Closed,
}

/// A warning is logged on the first dropped audio block, then once per
/// this many.
const DROP_LOG_EVERY: u64 = 256;

/// Most pieces of text waiting to be read (about one a second arrives).
const TEXT_CAPACITY: usize = 64;

/// Pending events and how many of them are audio blocks or pieces of text.
#[derive(Debug, Default)]
struct Queue {
    events: VecDeque<SessionEvent>,
    audio: usize,
    text: usize,
}

/// Shared session state.
#[derive(Debug)]
pub(crate) struct Shared {
    phase: AtomicU8,
    close_requested: AtomicBool,
    events: Mutex<Queue>,
    audio_capacity: usize,
    dropped_audio: AtomicU64,
    notify: Mutex<Notify>,
    close_signal: tokio::sync::Notify,
}

impl Shared {
    /// State holding at most `audio_capacity` pending audio blocks (at
    /// least one).
    pub(crate) fn new(audio_capacity: usize) -> Self {
        Self {
            phase: AtomicU8::new(CONNECTING),
            close_requested: AtomicBool::new(false),
            events: Mutex::new(Queue::default()),
            audio_capacity: audio_capacity.max(1),
            dropped_audio: AtomicU64::new(0),
            notify: Mutex::new(Notify::noop()),
            close_signal: tokio::sync::Notify::new(),
        }
    }

    pub(crate) fn phase(&self) -> Phase {
        match self.phase.load(Ordering::Acquire) {
            CONNECTING => Phase::Connecting,
            READY => Phase::Ready,
            _ => Phase::Closed,
        }
    }

    /// The core asked to close.
    pub(crate) fn close_requested(&self) -> bool {
        self.close_requested.load(Ordering::Acquire)
    }

    /// Asks the task to close; idempotent.
    pub(crate) fn request_close(&self) {
        if !self.close_requested.swap(true, Ordering::AcqRel) {
            self.close_signal.notify_one();
        }
    }

    /// Resolves once a close was requested (a request made earlier counts).
    pub(crate) async fn close_wanted(&self) {
        if !self.close_requested() {
            self.close_signal.notified().await;
        }
    }

    /// Setup acknowledged: emits `Ready` once.
    pub(crate) fn set_ready(&self) {
        if self
            .phase
            .compare_exchange(CONNECTING, READY, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            self.push(SessionEvent::Ready);
        }
    }

    /// Emits an event, unless the session is closed.
    pub(crate) fn emit(&self, event: SessionEvent) {
        if self.phase() != Phase::Closed {
            self.push(event);
        }
    }

    /// Emits `Closed(reason)` once; nothing follows it.
    pub(crate) fn finish(&self, reason: CloseReason) {
        if self.phase.swap(CLOSED, Ordering::AcqRel) != CLOSED {
            self.push(SessionEvent::Closed(reason));
        }
    }

    /// Next pending event.
    pub(crate) fn pop(&self) -> Option<SessionEvent> {
        let mut queue = lock(&self.events);
        let event = queue.events.pop_front();
        match event {
            Some(SessionEvent::Audio(_)) => queue.audio -= 1,
            Some(SessionEvent::Text(_)) => queue.text -= 1,
            _ => {}
        }
        event
    }

    /// Audio blocks dropped so far because the queue was full.
    pub(crate) fn dropped_audio(&self) -> u64 {
        self.dropped_audio.load(Ordering::Relaxed)
    }

    /// Replaces the wake-up callback, and calls it if events are pending.
    pub(crate) fn set_notify(&self, notify: Notify) {
        *lock(&self.notify) = notify.clone();
        if !lock(&self.events).events.is_empty() {
            notify.notify();
        }
    }

    fn push(&self, event: SessionEvent) {
        if !self.enqueue(event) {
            return;
        }
        let notify = lock(&self.notify).clone();
        notify.notify();
    }

    /// Queues `event` within the bounds; `false` if nothing new is pending.
    fn enqueue(&self, event: SessionEvent) -> bool {
        let mut queue = lock(&self.events);
        match event {
            SessionEvent::Audio(_) if queue.audio >= self.audio_capacity => {
                drop(queue);
                let dropped = self.dropped_audio.fetch_add(1, Ordering::Relaxed) + 1;
                if dropped % DROP_LOG_EVERY == 1 {
                    log::warn!("gemini: event queue full, {dropped} audio blocks dropped so far");
                }
                false
            }
            SessionEvent::Audio(_) => {
                queue.audio += 1;
                queue.events.push_back(event);
                true
            }
            SessionEvent::Text(_) if queue.text >= TEXT_CAPACITY => false,
            SessionEvent::Text(_) => {
                queue.text += 1;
                queue.events.push_back(event);
                true
            }
            SessionEvent::Usage(total) => {
                // Totals only grow: the newest replaces any pending one.
                let pending = queue
                    .events
                    .iter_mut()
                    .find(|queued| matches!(queued, SessionEvent::Usage(_)));
                match pending {
                    Some(queued) => *queued = SessionEvent::Usage(total),
                    None => queue.events.push_back(event),
                }
                true
            }
            SessionEvent::Ready | SessionEvent::GoAway { .. } | SessionEvent::Closed(_) => {
                queue.events.push_back(event);
                true
            }
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn closed_is_last_and_once() {
        let shared = Shared::new(8);
        shared.set_ready();
        shared.finish(CloseReason::Network);
        shared.finish(CloseReason::Local);
        shared.emit(SessionEvent::Audio(vec![1]));
        shared.set_ready();
        assert_eq!(shared.pop(), Some(SessionEvent::Ready));
        assert_eq!(
            shared.pop(),
            Some(SessionEvent::Closed(CloseReason::Network))
        );
        assert_eq!(shared.pop(), None);
        assert_eq!(shared.phase(), Phase::Closed);
    }

    #[test]
    fn late_callback_is_called_for_pending_events() {
        let shared = Shared::new(8);
        shared.set_ready();
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&calls);
        shared.set_notify(Notify::new(move || {
            seen.fetch_add(1, Ordering::Relaxed);
        }));
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        shared.emit(SessionEvent::GoAway {
            time_left: std::time::Duration::ZERO,
        });
        assert_eq!(calls.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn audio_is_bounded_and_control_events_are_kept() {
        let shared = Shared::new(2);
        shared.set_ready();
        for value in 0..5 {
            shared.emit(SessionEvent::Audio(vec![value]));
        }
        let goaway = SessionEvent::GoAway {
            time_left: std::time::Duration::from_secs(1),
        };
        shared.emit(goaway.clone());
        shared.finish(CloseReason::Network);
        assert_eq!(shared.dropped_audio(), 3);
        assert_eq!(shared.pop(), Some(SessionEvent::Ready));
        assert_eq!(shared.pop(), Some(SessionEvent::Audio(vec![0])));
        assert_eq!(shared.pop(), Some(SessionEvent::Audio(vec![1])));
        assert_eq!(shared.pop(), Some(goaway));
        assert_eq!(
            shared.pop(),
            Some(SessionEvent::Closed(CloseReason::Network))
        );
        assert_eq!(shared.pop(), None);
    }

    #[test]
    fn room_frees_up_as_audio_is_read() {
        let shared = Shared::new(1);
        shared.set_ready();
        shared.emit(SessionEvent::Audio(vec![1]));
        assert_eq!(shared.pop(), Some(SessionEvent::Ready));
        assert_eq!(shared.pop(), Some(SessionEvent::Audio(vec![1])));
        shared.emit(SessionEvent::Audio(vec![2]));
        assert_eq!(shared.pop(), Some(SessionEvent::Audio(vec![2])));
        assert_eq!(shared.dropped_audio(), 0);
    }

    #[test]
    fn text_is_bounded_and_room_frees_up() {
        use anyvox_core::text::fragment::{TextFragment, TextKind};
        let shared = Shared::new(1);
        shared.set_ready();
        let text = || SessionEvent::Text(TextFragment::new(TextKind::Translated, "a"));
        for _ in 0..TEXT_CAPACITY + 3 {
            shared.emit(text());
        }
        assert_eq!(shared.pop(), Some(SessionEvent::Ready));
        for _ in 0..TEXT_CAPACITY {
            assert_eq!(shared.pop(), Some(text()));
        }
        assert_eq!(shared.pop(), None);
        shared.emit(text());
        assert_eq!(shared.pop(), Some(text()));
    }

    #[test]
    fn newer_usage_total_replaces_a_pending_one() {
        use anyvox_core::metrics::usage::TokenUsage;
        let shared = Shared::new(4);
        let total = |n| TokenUsage {
            input_tokens: n,
            output_tokens: n,
        };
        shared.set_ready();
        shared.emit(SessionEvent::Usage(total(25)));
        shared.emit(SessionEvent::Audio(vec![1]));
        shared.emit(SessionEvent::Usage(total(50)));
        assert_eq!(shared.pop(), Some(SessionEvent::Ready));
        assert_eq!(shared.pop(), Some(SessionEvent::Usage(total(50))));
        assert_eq!(shared.pop(), Some(SessionEvent::Audio(vec![1])));
        assert_eq!(shared.pop(), None);
    }
}

//! Connector wrapper whose sessions take time to close, as a real socket
//! does: after `close()`, the end is reported only `delay` later. Counts the
//! sessions open or closing, the real connections held at once.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyvox_core::ports::clock::{Clock, Timestamp};
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::translation::{
    SendError, SessionConfig, SessionEvent, SessionPair, SessionRx, SessionTx, TranslationConnector,
};
use anyvox_testkit::fake_clock::FakeClock;

/// Wraps `inner`, delaying every locally requested closure by `delay`.
pub struct SlowClose {
    inner: Arc<dyn TranslationConnector>,
    clock: FakeClock,
    delay: Duration,
    in_use: Arc<AtomicUsize>,
    peak: Arc<AtomicUsize>,
}

impl SlowClose {
    pub fn new(inner: Arc<dyn TranslationConnector>, clock: FakeClock, delay: Duration) -> Self {
        Self {
            inner,
            clock,
            delay,
            in_use: Arc::new(AtomicUsize::new(0)),
            peak: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Shared count of sessions open or closing.
    pub fn in_use(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.in_use)
    }

    /// Shared record of the most sessions open or closing at once.
    pub fn peak(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.peak)
    }
}

impl TranslationConnector for SlowClose {
    fn open(&self, config: &SessionConfig) -> SessionPair {
        let pair = self.inner.open(config);
        let now_in_use = self.in_use.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(now_in_use, Ordering::SeqCst);
        let closed_at = Arc::new(Mutex::new(None));
        SessionPair {
            tx: Box::new(SlowTx {
                inner: pair.tx,
                clock: self.clock.clone(),
                closed_at: Arc::clone(&closed_at),
            }),
            rx: Box::new(SlowRx {
                inner: pair.rx,
                clock: self.clock.clone(),
                delay: self.delay,
                closed_at,
                held: None,
                in_use: Some(Arc::clone(&self.in_use)),
            }),
        }
    }
}

struct SlowTx {
    inner: Box<dyn SessionTx>,
    clock: FakeClock,
    closed_at: Arc<Mutex<Option<Timestamp>>>,
}

impl SessionTx for SlowTx {
    fn send_audio(&mut self, pcm: &[i16]) -> Result<(), SendError> {
        self.inner.send_audio(pcm)
    }

    fn end_audio_stream(&mut self) -> Result<(), SendError> {
        self.inner.end_audio_stream()
    }

    fn close(&mut self) {
        let mut closed_at = self.closed_at.lock().expect("not poisoned");
        closed_at.get_or_insert(self.clock.now());
        self.inner.close();
    }
}

struct SlowRx {
    inner: Box<dyn SessionRx>,
    clock: FakeClock,
    delay: Duration,
    closed_at: Arc<Mutex<Option<Timestamp>>>,
    /// End event held back until the closing delay has passed.
    held: Option<SessionEvent>,
    /// Released once the end is reported or the half dropped.
    in_use: Option<Arc<AtomicUsize>>,
}

impl SlowRx {
    fn release(&mut self) {
        if let Some(in_use) = self.in_use.take() {
            in_use.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

impl SessionRx for SlowRx {
    fn try_recv(&mut self) -> Option<SessionEvent> {
        if self.held.is_none() {
            let event = self.inner.try_recv()?;
            if !matches!(event, SessionEvent::Closed(_)) {
                return Some(event);
            }
            self.held = Some(event);
        }
        let closed_at = *self.closed_at.lock().expect("not poisoned");
        if let Some(at) = closed_at
            && self.clock.now() < at + self.delay
        {
            return None;
        }
        self.release();
        self.held.take()
    }

    fn set_notify(&mut self, notify: Notify) {
        self.inner.set_notify(notify);
    }
}

impl Drop for SlowRx {
    fn drop(&mut self) {
        self.release();
    }
}

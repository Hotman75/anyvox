//! Wake-up callback shared by ports that produce data asynchronously.

use std::fmt;
use std::sync::Arc;

/// Callback invoked when new data is ready (audio, session event, device change).
///
/// It may run on an audio thread: it must be cheap, never block, never
/// allocate and never log (for example `Thread::unpark`).
#[derive(Clone)]
pub struct Notify(Arc<dyn Fn() + Send + Sync>);

impl Notify {
    /// Wraps a callback.
    pub fn new(callback: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(callback))
    }

    /// A callback that does nothing.
    pub fn noop() -> Self {
        Self::new(|| {})
    }

    /// Invokes the callback.
    pub fn notify(&self) {
        (self.0)();
    }
}

impl fmt::Debug for Notify {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Notify")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn invokes_callback() {
        let count = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&count);
        let notify = Notify::new(move || {
            seen.fetch_add(1, Ordering::Relaxed);
        });
        notify.notify();
        notify.clone().notify();
        assert_eq!(count.load(Ordering::Relaxed), 2);
    }
}

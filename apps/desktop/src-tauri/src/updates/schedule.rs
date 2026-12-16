//! When updates are looked for: at start, then once a day, only while the
//! setting is on.

use std::io;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::updates::{UpdateError, UpdateService};

/// Time between two looks.
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// Time before looking again when the server could not be reached (often the
/// network is not up yet when Windows starts).
const RETRY_AFTER: Duration = Duration::from_secs(60 * 60);

/// How often the setting and the clock are read. Short waits rather than one
/// of a day: a wait does not count the time the computer sleeps, the clock
/// does.
const TICK: Duration = Duration::from_secs(60);

/// The last look and how long it holds.
#[derive(Clone, Copy, Debug)]
struct LastCheck {
    at: Instant,
    valid_for: Duration,
}

impl LastCheck {
    fn new(at: Instant, outcome: Result<(), UpdateError>) -> Self {
        let valid_for = match outcome {
            Err(UpdateError::Unreachable) => RETRY_AFTER,
            _ => CHECK_EVERY,
        };
        Self { at, valid_for }
    }

    fn expired(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) >= self.valid_for
    }
}

/// Keeps looking on a background thread that lives as long as the process;
/// `enabled` reads the setting.
pub fn spawn(
    service: Arc<UpdateService>,
    enabled: impl Fn() -> bool + Send + 'static,
) -> io::Result<()> {
    thread::Builder::new()
        .name("anyvox-updates".to_owned())
        .spawn(move || {
            let mut last = None;
            loop {
                look(&service, &enabled, &mut last, Instant::now());
                thread::sleep(TICK);
            }
        })?;
    Ok(())
}

/// Looks for an update if it is time to.
fn look(
    service: &UpdateService,
    enabled: &impl Fn() -> bool,
    last: &mut Option<LastCheck>,
    now: Instant,
) {
    if !enabled() || last.is_some_and(|last| !last.expired(now)) {
        return;
    }
    match service.check() {
        // An update is being installed: at the next tick.
        Err(UpdateError::Busy) => {}
        outcome => *last = Some(LastCheck::new(now, outcome)),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;
    use crate::updates::source::{Offer, UpdateSource};

    /// Counts the requests; unreachable while `offline`.
    #[derive(Default)]
    struct Counter {
        requests: AtomicUsize,
        offline: AtomicBool,
    }

    impl UpdateSource for Arc<Counter> {
        fn check(&self) -> Result<Option<Arc<dyn Offer>>, UpdateError> {
            self.requests.fetch_add(1, Ordering::Relaxed);
            if self.offline.load(Ordering::Relaxed) {
                Err(UpdateError::Unreachable)
            } else {
                Ok(None)
            }
        }
    }

    fn setup() -> (Arc<Counter>, UpdateService) {
        let counter = Arc::new(Counter::default());
        let service = UpdateService::new(true, Arc::clone(&counter), || false, |_| ());
        (counter, service)
    }

    #[test]
    fn at_start_then_once_a_day() {
        let (counter, service) = setup();
        let (start, mut last) = (Instant::now(), None);
        for (after, requests) in [
            (Duration::ZERO, 1),
            (TICK, 1),
            (CHECK_EVERY - TICK, 1),
            (CHECK_EVERY, 2),
            (CHECK_EVERY + TICK, 2),
        ] {
            look(&service, &|| true, &mut last, start + after);
            assert_eq!(counter.requests.load(Ordering::Relaxed), requests);
        }
    }

    #[test]
    fn an_unreachable_server_is_tried_again_sooner() {
        let (counter, service) = setup();
        counter.offline.store(true, Ordering::Relaxed);
        let (start, mut last) = (Instant::now(), None);
        look(&service, &|| true, &mut last, start);
        look(&service, &|| true, &mut last, start + RETRY_AFTER - TICK);
        assert_eq!(counter.requests.load(Ordering::Relaxed), 1);
        look(&service, &|| true, &mut last, start + RETRY_AFTER);
        assert_eq!(counter.requests.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn turned_off_nothing_is_requested() {
        let (counter, service) = setup();
        let (start, mut last) = (Instant::now(), None);
        look(&service, &|| false, &mut last, start);
        look(&service, &|| false, &mut last, start + 2 * CHECK_EVERY);
        assert_eq!(counter.requests.load(Ordering::Relaxed), 0);
        look(&service, &|| true, &mut last, start + 2 * CHECK_EVERY);
        assert_eq!(counter.requests.load(Ordering::Relaxed), 1);
    }
}

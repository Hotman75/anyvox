//! Follows a start asked from outside the windows (shortcut, tray icon), so
//! that a refusal still reaches the user: the engine reports it as an event,
//! which nobody sees when no window is open. Knows no Tauri type.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyvox_core::error::ErrorCode;

use crate::dto::event::EventDto;

/// How long after the request a refusal is taken as its answer.
const ANSWER_TIME: Duration = Duration::from_secs(5);

/// A start that did not go through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Refused with this error code, told by the event alone.
    Code(&'static str),
    /// Translation is on but blocked: the snapshot says why.
    Blocked,
}

#[derive(Debug, Default)]
struct State {
    /// Until when an answer to a request is awaited.
    awaited_until: Option<Instant>,
    /// Code for the main window about to open.
    untold: Option<&'static str>,
}

/// The request in progress, and the refusal no window has shown yet.
#[derive(Debug, Default)]
pub struct StartRefusals(Mutex<State>);

impl StartRefusals {
    /// A start is about to be asked, at `now`.
    pub fn expect_answer(&self, now: Instant) {
        self.lock().awaited_until = Some(now + ANSWER_TIME);
    }

    /// Reads an engine event received at `now`; returns the refusal of the
    /// request in progress, once.
    pub fn observe(&self, event: &EventDto, now: Instant) -> Option<Refusal> {
        let mut pending = self.lock();
        if let EventDto::TranslationEnabledChanged(on) = event {
            pending.untold = None;
            if !on {
                pending.awaited_until = None;
            }
            return None;
        }
        if pending.awaited_until.is_none_or(|until| now > until) {
            return None;
        }
        let refusal = match event {
            EventDto::Error { code, .. } if is_start_refusal(code) => Refusal::Code(code),
            EventDto::StateChanged { state, .. } if state.block_cause.is_some() => Refusal::Blocked,
            _ => return None,
        };
        pending.awaited_until = None;
        Some(refusal)
    }

    /// Keeps `code` for the main window about to open: the event was sent
    /// before it could listen.
    pub fn keep(&self, code: &'static str) {
        self.lock().untold = Some(code);
    }

    /// The code kept for the main window, given once.
    pub fn take(&self) -> Option<&'static str> {
        self.lock().untold.take()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Codes the engine reports instead of switching translation on.
fn is_start_refusal(code: &str) -> bool {
    [ErrorCode::RecordingPending, ErrorCode::BudgetReached]
        .iter()
        .any(|refusal| refusal.as_str() == code)
}

#[cfg(test)]
mod tests {
    use anyvox_core::session::state::{BlockCause, SessionState};

    use super::*;
    use crate::dto::state::DirectionDto;

    fn error(code: ErrorCode) -> EventDto {
        EventDto::Error {
            direction: None,
            code: code.as_str(),
        }
    }

    #[test]
    fn a_refusal_is_told_once_and_only_when_asked_from_outside() {
        let refusals = StartRefusals::default();
        let now = Instant::now();
        let refused = error(ErrorCode::BudgetReached);
        assert_eq!(refusals.observe(&refused, now), None);

        refusals.expect_answer(now);
        assert_eq!(
            refusals.observe(&refused, now),
            Some(Refusal::Code(ErrorCode::BudgetReached.as_str()))
        );
        assert_eq!(refusals.observe(&refused, now), None);
    }

    #[test]
    fn other_errors_and_late_ones_are_not_refusals() {
        let refusals = StartRefusals::default();
        let now = Instant::now();
        refusals.expect_answer(now);
        assert_eq!(refusals.observe(&error(ErrorCode::Network), now), None);
        let late = now + ANSWER_TIME + Duration::from_millis(1);
        assert_eq!(
            refusals.observe(&error(ErrorCode::RecordingPending), late),
            None
        );
    }

    #[test]
    fn a_translation_blocked_right_after_the_start_is_a_refusal() {
        let refusals = StartRefusals::default();
        let now = Instant::now();
        refusals.expect_answer(now);
        refusals.observe(&EventDto::TranslationEnabledChanged(true), now);
        let blocked = EventDto::StateChanged {
            direction: DirectionDto::Outbound,
            state: SessionState::Blocked(BlockCause::KeyRejected).into(),
        };
        assert_eq!(refusals.observe(&blocked, now), Some(Refusal::Blocked));
    }

    #[test]
    fn the_kept_code_is_given_once_and_forgotten_after_a_start() {
        let refusals = StartRefusals::default();
        refusals.keep("budget_reached");
        assert_eq!(refusals.take(), Some("budget_reached"));
        assert_eq!(refusals.take(), None);

        refusals.keep("budget_reached");
        refusals.observe(&EventDto::TranslationEnabledChanged(true), Instant::now());
        assert_eq!(refusals.take(), None);
    }
}

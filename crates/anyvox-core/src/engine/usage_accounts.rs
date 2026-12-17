//! Usage of the session, the day and the month: accounted for and
//! published at most once a second, started afresh when the local date
//! changes (looked at once a second), saved every 30 seconds, when
//! translation stops and at shutdown.
//!
//! While the saved usage cannot be read (a file locked for a moment), usage
//! is counted from zero, nothing is saved over what could not be read, and
//! reading is tried again; what was counted is then added.

use std::time::Duration;

use crate::api::event::EngineEvent;
use crate::api::saved_usage::SavedUsage;
use crate::config::key_slot::KeySlot;
use crate::engine::direction::Events;
use crate::engine::engine::{Engine, EngineDeps};
use crate::error::ErrorCode;
use crate::metrics::usage_ledger::UsageLedger;
use crate::ports::clock::Timestamp;

/// Shortest time between two usage events caused by audio sent.
const USAGE_INTERVAL: Duration = Duration::from_secs(1);

/// Time between two looks at the local date.
const DATE_INTERVAL: Duration = Duration::from_secs(1);

/// Time between two saves while usage grows.
const SAVE_INTERVAL: Duration = Duration::from_secs(30);

/// Time between two tries to read the saved usage.
const READ_INTERVAL: Duration = Duration::from_secs(5);

/// The accounts, and when they were last checked and saved.
#[derive(Debug)]
pub(super) struct UsageAccounts {
    pub(super) ledger: UsageLedger,
    last_read: Timestamp,
    last_date_check: Option<Timestamp>,
    last_save: Option<Timestamp>,
    save_soon: bool,
    /// A failed save was reported; not again until one works.
    save_failed: bool,
}

impl UsageAccounts {
    /// Goes on from the saved accounts. Failing to read them is reported
    /// once; they count from zero meanwhile (for good if what was saved made
    /// no sense), and told by the state returned for the snapshot.
    pub(super) fn load(deps: &EngineDeps, events: &mut Events) -> (Self, SavedUsage) {
        let mut state = SavedUsage::Read;
        let saved = deps.usage.load().unwrap_or_else(|code| {
            state = if code == ErrorCode::UsageInvalid {
                SavedUsage::Reset
            } else {
                SavedUsage::Unread
            };
            events.push_back(EngineEvent::Error {
                direction: None,
                code,
            });
            None
        });
        let accounts = Self {
            ledger: UsageLedger::new(deps.pricing.clone(), deps.calendar.today(), saved),
            last_read: deps.clock.now(),
            last_date_check: None,
            last_save: None,
            save_soon: false,
            save_failed: false,
        };
        (accounts, state)
    }

    /// Saves at the next publication instead of waiting for the interval.
    pub(super) fn save_soon(&mut self) {
        self.save_soon = true;
    }
}

/// Whether `interval` has passed since `last`, or it never happened.
fn due(last: Option<Timestamp>, now: Timestamp, interval: Duration) -> bool {
    last.is_none_or(|at| now.saturating_duration_since(at) >= interval)
}

impl Engine {
    /// Whether the key in use is a paid one: only then does usage cost.
    pub(super) fn pays(&self) -> bool {
        self.snapshot.api_keys.active == KeySlot::Paid
    }

    /// Adds what both directions (and the second voice) used since the last call to the accounts.
    pub(super) fn account_usage(&mut self, now: Timestamp) {
        let second = self
            .inbound
            .second_direction()
            .map(|second| second.state().usage())
            .unwrap_or_default();
        let total = self
            .outbound
            .state()
            .usage()
            .saturating_add(self.inbound.state().usage())
            .saturating_add(second);
        let paid = self.pays();
        self.accounts.ledger.account(now, total, paid);
    }

    /// Starts the session's figures afresh: translation is switched on.
    pub(super) fn start_usage_session(&mut self, now: Timestamp) {
        self.account_usage(now);
        self.accounts.ledger.start_session();
        // Shown at once, not at the next second.
        self.usage_pending = true;
        self.last_usage = None;
    }

    /// Updates, publishes and saves the accounts when due.
    pub(super) fn publish_usage(&mut self, now: Timestamp) {
        for direction in [&mut self.outbound, &mut self.inbound] {
            self.usage_pending |= direction.state_mut().take_usage_changed();
        }
        if let Some(second) = self.inbound.second.as_deref_mut() {
            self.usage_pending |= second.direction.state_mut().take_usage_changed();
        }
        let mut show = self.usage_pending && due(self.last_usage, now, USAGE_INTERVAL);
        if due(self.accounts.last_date_check, now, DATE_INTERVAL) {
            self.accounts.last_date_check = Some(now);
            let today = self.deps.calendar.today();
            if today != self.accounts.ledger.record().date {
                // What is pending was used before midnight.
                self.account_usage(now);
                show |= self.accounts.ledger.roll_over(today);
            }
        }
        if self.usage_unread() && due(Some(self.accounts.last_read), now, READ_INTERVAL) {
            show |= self.read_saved_usage(now);
        }
        if show {
            self.usage_pending = false;
            self.last_usage = Some(now);
            self.account_usage(now);
            let usage = self.accounts.ledger.snapshot();
            if usage != self.snapshot.usage {
                self.snapshot.usage = usage;
                self.changed = true;
                self.events.push_back(EngineEvent::UsageChanged(usage));
            }
            self.alert_spending();
        }
        self.save_usage(now);
    }

    /// Whether the saved usage is still to be read: nothing may be saved.
    fn usage_unread(&self) -> bool {
        self.snapshot.saved_usage == SavedUsage::Unread
    }

    /// Tries again to read the saved usage; returns whether nothing is left
    /// to read.
    fn read_saved_usage(&mut self, now: Timestamp) -> bool {
        self.accounts.last_read = now;
        let state = match self.deps.usage.load() {
            Ok(Some(saved)) => {
                self.accounts.ledger.add_to_saved(saved);
                SavedUsage::Read
            }
            Ok(None) => SavedUsage::Read,
            // Put aside by the store: what was counted is all there is.
            Err(ErrorCode::UsageInvalid) => {
                self.report(ErrorCode::UsageInvalid);
                SavedUsage::Reset
            }
            // Already reported at start.
            Err(_) => return false,
        };
        self.set_saved_usage(state);
        true
    }

    fn save_usage(&mut self, now: Timestamp) {
        let at_once = std::mem::take(&mut self.accounts.save_soon) || self.shut_down;
        if at_once {
            self.account_usage(now);
        }
        // Closing is the last chance to read what was saved.
        if self.usage_unread() && !(self.shut_down && self.read_saved_usage(now)) {
            return;
        }
        // The first interval runs from the start.
        let since = *self.accounts.last_save.get_or_insert(now);
        let waited = now.saturating_duration_since(since) >= SAVE_INTERVAL;
        if !self.accounts.ledger.is_unsaved() || !(at_once || waited) {
            return;
        }
        self.accounts.last_save = Some(now);
        match self.deps.usage.save(self.accounts.ledger.record()) {
            Ok(()) => {
                self.accounts.ledger.mark_saved();
                self.accounts.save_failed = false;
            }
            Err(code) => {
                if !std::mem::replace(&mut self.accounts.save_failed, true) {
                    self.report(code);
                }
            }
        }
    }
}

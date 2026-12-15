//! Spending thresholds applied by the engine: reaching one is told once per
//! period, and reaching the month's stops translation when the user asked
//! so. Only a paid key spends.
//!
//! While the cap is spent both directions are blocked
//! ([`BlockCause::Budget`]), so "try my voice", which the switch does not
//! drive, stops too. The block goes as soon as its condition does: cap
//! raised or removed, stop switched off, free key, new month. A block of
//! another cause is never replaced: it holds translation back as well and
//! has its own way out.

use crate::api::event::EngineEvent;
use crate::engine::engine::Engine;
use crate::error::ErrorCode;
use crate::metrics::budget::{SpendingAlert, SpendingPeriod, is_reached, normalized};
use crate::metrics::cost::UsdMicros;
use crate::session::state::BlockCause;

impl Engine {
    /// Whether the month's cap is spent and stops translation.
    pub(super) fn budget_reached(&self) -> bool {
        let settings = &self.snapshot.settings;
        self.pays()
            && settings.stop_at_cap
            && is_reached(
                self.accounts.ledger.record().month.cost,
                settings.monthly_cap,
            )
    }

    /// Stops translation when the cap has just been spent, and keeps both
    /// directions' budget block in step with it. Cheap: run at every
    /// publication, so whatever changed the condition is covered.
    pub(super) fn apply_budget(&mut self) {
        if self.shut_down {
            return;
        }
        let reached = self.budget_reached();
        let newly = reached && !self.budget_spent;
        self.budget_spent = reached;
        if reached && (self.toggle.is_on() || (newly && self.assembly().always_on())) {
            // The reason first: it is known when the switch goes off.
            self.report(ErrorCode::BudgetReached);
            self.switch_translation(false);
        }
        for direction in [&mut self.outbound, &mut self.inbound] {
            let Some(supervisor) = direction.supervisor_mut() else {
                continue;
            };
            match supervisor.block_cause() {
                // Reported above, once for both.
                None if reached => supervisor.restore_block(BlockCause::Budget),
                Some(BlockCause::Budget) if !reached => supervisor.unblock(),
                _ => continue,
            }
            direction.refresh(&mut self.events);
        }
    }

    /// Tells each threshold reached and not told yet for its period.
    pub(super) fn alert_spending(&mut self) {
        if !self.pays() {
            return;
        }
        let record = self.accounts.ledger.record();
        let settings = &self.snapshot.settings;
        let before = record.told;
        let mut told = before;
        for (told, period, spent, cap) in [
            (
                &mut told.day,
                SpendingPeriod::Day,
                record.today.cost,
                settings.daily_cap,
            ),
            (
                &mut told.month,
                SpendingPeriod::Month,
                record.month.cost,
                settings.monthly_cap,
            ),
        ] {
            let Some(cap) = cap.filter(|cap| !*told && is_reached(spent, Some(*cap))) else {
                continue;
            };
            *told = true;
            self.events
                .push_back(EngineEvent::SpendingAlert(SpendingAlert {
                    period,
                    spent,
                    cap,
                }));
        }
        if told != before {
            self.accounts.ledger.set_told(told);
            // A crash must not repeat the alert.
            self.accounts.save_soon();
        }
    }

    /// A threshold moved above what is spent may be told again.
    pub(super) fn set_daily_cap(&mut self, cap: Option<UsdMicros>) {
        let cap = normalized(cap);
        if self.edit_settings(|s| s.daily_cap = cap) {
            let mut told = self.accounts.ledger.told();
            told.day &= is_reached(self.accounts.ledger.record().today.cost, cap);
            self.accounts.ledger.set_told(told);
            self.alert_spending();
        }
    }

    /// As [`Engine::set_daily_cap`], for the month.
    pub(super) fn set_monthly_cap(&mut self, cap: Option<UsdMicros>) {
        let cap = normalized(cap);
        if self.edit_settings(|s| s.monthly_cap = cap) {
            let mut told = self.accounts.ledger.told();
            told.month &= is_reached(self.accounts.ledger.record().month.cost, cap);
            self.accounts.ledger.set_told(told);
            self.alert_spending();
        }
    }
}

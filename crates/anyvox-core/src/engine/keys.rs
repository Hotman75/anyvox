//! How the engine stores, deletes and selects API keys.
//!
//! Two slots, free and paid; connections use the active one (through
//! [`ActiveKeyCell`](crate::ports::active_key::ActiveKeyCell)). The active
//! slot never stays empty while the other holds a key: storing a key while
//! the active slot is empty makes its slot active, and deleting the active
//! key falls back to the other one.
//!
//! Whenever the key in use changes (another slot, or a new key in the same
//! slot), every session opened with the previous key is closed, the warm
//! one kept after a stop included: no audio goes out on the old key. Blocks
//! tied to the key (missing, rejected, project to verify or stopped over its
//! billing, quota: limits are per project) are lifted; the others (budget, configuration) stay. Both directions use the
//! same key: everything here applies to both.

use crate::api::api_keys::ApiKeysSnapshot;
use crate::api::event::EngineEvent;
use crate::config::key_slot::KeySlot;
use crate::engine::engine::Engine;
use crate::error::ErrorCode;
use crate::ports::secrets::ApiKey;
use crate::session::state::{BlockCause, SessionState};

/// Blocks that another key may resolve.
const fn is_key_block(cause: BlockCause) -> bool {
    matches!(
        cause,
        BlockCause::KeyMissing
            | BlockCause::KeyRejected
            | BlockCause::VerificationRequired
            | BlockCause::BillingStopped
            | BlockCause::Quota
    )
}

/// Errors that another key may resolve.
const fn is_key_error(code: ErrorCode) -> bool {
    matches!(
        code,
        ErrorCode::ApiKeyMissing
            | ErrorCode::ApiKeyRejected
            | ErrorCode::KeyVerificationRequired
            | ErrorCode::BillingStopped
            | ErrorCode::QuotaExceeded
    )
}

impl Engine {
    /// Saves `key` in `slot`; on failure nothing changes and the code is
    /// returned. The slot becomes the one in use if the active slot is
    /// empty. When the key in use changes, its sessions are renewed.
    /// Replacing the key in use is refused with [`ErrorCode::KeySwitchBusy`]
    /// while a translation or a "try my voice" trial runs.
    pub(super) fn store_key(&mut self, slot: KeySlot, key: &ApiKey) -> Result<(), ErrorCode> {
        let had_key_in_use = self.snapshot.api_keys.active_present();
        if had_key_in_use && slot == self.snapshot.api_keys.active && self.key_switch_busy() {
            return Err(ErrorCode::KeySwitchBusy);
        }
        self.deps.keys.save_key(slot, key)?;
        self.update_keys(|keys| keys.set(slot, true));
        if !had_key_in_use {
            if slot != self.snapshot.api_keys.active {
                self.set_active_slot(slot, true);
            }
            self.renew_key_session();
        } else if slot == self.snapshot.api_keys.active {
            // The key in use was replaced.
            self.renew_key_session();
        }
        Ok(())
    }

    /// Deletes the key of `slot`. When it was the key in use, the other
    /// slot takes over if it holds a key (refused with
    /// [`ErrorCode::KeySwitchBusy`] while a translation or a "try my voice"
    /// trial runs); otherwise the direction waits for a new key.
    pub(super) fn clear_key(&mut self, slot: KeySlot) {
        let keys = self.snapshot.api_keys;
        if slot == keys.active && keys.has(slot.other()) && self.key_switch_busy() {
            self.report(ErrorCode::KeySwitchBusy);
            return;
        }
        let other = slot.other();
        let falls_back = slot == keys.active && keys.has(other);
        if falls_back {
            // Connections opening meanwhile read the other key, never an
            // emptied slot.
            self.deps.active_key.set(other);
        }
        if let Err(code) = self.deps.keys.delete_key(slot) {
            if falls_back {
                self.deps.active_key.set(slot);
            }
            self.report(code);
            return;
        }
        if slot != keys.active {
            self.update_keys(|keys| keys.set(slot, false));
            return;
        }
        if falls_back {
            // One change: the key in use stays present throughout.
            self.point_to(other, true);
            self.update_keys(|keys| {
                keys.set(slot, false);
                keys.active = other;
            });
            self.renew_key_session();
        } else {
            self.update_keys(|keys| keys.set(slot, false));
            // No session goes on with a deleted key.
            for direction in [&mut self.outbound, &mut self.inbound] {
                if let Some(supervisor) = direction.supervisor_mut() {
                    supervisor.block(BlockCause::KeyMissing);
                }
                direction.refresh(&mut self.events);
            }
            if let Some(second) = self.inbound.second.as_deref_mut() {
                second.follow_block(Some(BlockCause::KeyMissing));
            }
        }
    }

    /// Uses the key of `slot` from now on; sessions opened with the previous
    /// key are closed. Refused with [`ErrorCode::ApiKeyMissing`] when the
    /// slot is empty, with [`ErrorCode::KeySwitchBusy`] while a translation
    /// or a "try my voice" trial runs, and with the settings store's code
    /// when the choice cannot be saved (the key in use stays: a restart
    /// would bring it back).
    pub(super) fn select_key(&mut self, slot: KeySlot) -> Result<(), ErrorCode> {
        if !self.snapshot.api_keys.has(slot) {
            return Err(ErrorCode::ApiKeyMissing);
        }
        if slot == self.snapshot.api_keys.active {
            return Ok(());
        }
        if self.key_switch_busy() {
            return Err(ErrorCode::KeySwitchBusy);
        }
        let mut settings = self.snapshot.settings.clone();
        settings.active_key = slot;
        self.deps.settings.save(&settings)?;
        // Saved above: only the cell and the snapshot follow.
        self.set_active_slot(slot, false);
        self.renew_key_session();
        Ok(())
    }

    /// Whether audio is being translated now: translation (or a "try my
    /// voice" trial) is on and a direction taking part is not blocked. Off,
    /// warm or blocked, the key may change.
    fn key_switch_busy(&self) -> bool {
        let running = self.toggle.is_on() || self.assembly().always_on();
        let translating = [&self.outbound, &self.inbound]
            .into_iter()
            .any(|direction| {
                direction.is_active()
                    && !matches!(direction.state().snapshot().state, SessionState::Blocked(_))
            });
        running && translating
    }

    /// Reports `code` as an error concerning both directions.
    pub(super) fn report(&mut self, code: ErrorCode) {
        self.events.push_back(EngineEvent::Error {
            direction: None,
            code,
        });
    }

    /// Makes `slot` the one in use: in the connector's cell, the snapshot
    /// and the settings (saved only when `persist`).
    pub(super) fn set_active_slot(&mut self, slot: KeySlot, persist: bool) {
        self.point_to(slot, persist);
        self.update_keys(|keys| keys.active = slot);
    }

    /// Points the connector's cell and the settings at `slot` (saved only
    /// when `persist`); the snapshot's key presence is left to the caller.
    fn point_to(&mut self, slot: KeySlot, persist: bool) {
        // What was used so far is priced by the key that used it.
        self.account_usage(self.deps.clock.now());
        self.deps.active_key.set(slot);
        if persist {
            self.edit_settings(|s| s.active_key = slot);
        } else if self.snapshot.settings.active_key != slot {
            self.snapshot.settings.active_key = slot;
            self.mark_changed();
            self.events
                .push_back(EngineEvent::SettingsChanged(self.snapshot.settings.clone()));
        }
    }

    /// Applies `edit` to the key presence and announces what changed: the
    /// slots, and whether the key in use is stored.
    fn update_keys(&mut self, edit: impl FnOnce(&mut ApiKeysSnapshot)) {
        let before = self.snapshot.api_keys;
        let mut keys = before;
        edit(&mut keys);
        if keys == before {
            return;
        }
        self.snapshot.api_keys = keys;
        self.snapshot.api_key_present = keys.active_present();
        self.mark_changed();
        self.events.push_back(EngineEvent::ApiKeysChanged(keys));
        if keys.active_present() != before.active_present() {
            self.events
                .push_back(EngineEvent::ApiKeyPresenceChanged(keys.active_present()));
        }
    }

    /// Closes the sessions opened with the previous key (the warm one too)
    /// and lifts the blocks another key may resolve; budget and
    /// configuration blocks stay.
    fn renew_key_session(&mut self) {
        // The kept block is restored before the new supervisor may connect:
        // speech in progress must not open a session past a budget block.
        self.renew_supervisor_keeping(|cause| !is_key_block(cause));
        for direction in [&mut self.outbound, &mut self.inbound] {
            direction.refresh(&mut self.events);
            direction.state_mut().clear_error_if(is_key_error);
        }
        self.events.push_back(EngineEvent::KeyInUseChanged);
    }
}

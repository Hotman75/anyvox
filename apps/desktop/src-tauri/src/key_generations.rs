//! Per-slot generation of the stored API keys.
//!
//! Checking a key with the service takes a while; meanwhile the slot may be
//! emptied or given another key. Each change to a slot's content (store,
//! delete) bumps its generation as it is sent to the engine, under one lock:
//! a checked key is stored only if its slot's generation is still the one
//! seen before the check, so it never overwrites a later change.
//!
//! The engine writes the key a little after it is sent: until then, what is
//! asked of the service still uses the previous one. A key confirmed as
//! written is therefore counted too, for whoever keeps something obtained
//! with a key (see [`KeyGenerations::content`]); counted apart, so a check
//! begun in between stays valid.

use std::sync::{Mutex, PoisonError};

use anyvox_core::config::key_slot::KeySlot;

use crate::error::ShellError;

/// What is known of a slot's content: something obtained with its key is
/// still worth keeping as long as this stays equal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotContent {
    /// Generation: changes sent to the engine.
    sent: u64,
    /// Changes the engine confirmed as written.
    written: u64,
}

/// Generation of each slot, free then paid.
#[derive(Debug, Default)]
pub struct KeyGenerations(Mutex<[SlotContent; 2]>);

const fn index(slot: KeySlot) -> usize {
    match slot {
        KeySlot::Free => 0,
        KeySlot::Paid => 1,
    }
}

impl KeyGenerations {
    /// Current generation of `slot`, to pass to
    /// [`KeyGenerations::change_if_unchanged`] later.
    pub fn current(&self, slot: KeySlot) -> u64 {
        self.content(slot).sent
    }

    /// Content of `slot`, to compare with itself later.
    pub fn content(&self, slot: KeySlot) -> SlotContent {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)[index(slot)]
    }

    /// Records that the key last sent to `slot` is written.
    pub fn confirm(&self, slot: KeySlot) {
        let mut slots = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let written = &mut slots[index(slot)].written;
        *written = written.wrapping_add(1);
    }

    /// Bumps the generation of `slot` and runs `send` (the command changing
    /// its content) under the same lock, so changes reach the engine in the
    /// order of their generations.
    pub fn change<T>(&self, slot: KeySlot, send: impl FnOnce() -> T) -> T {
        let mut generations = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let generation = &mut generations[index(slot)].sent;
        *generation = generation.wrapping_add(1);
        send()
    }

    /// Like [`KeyGenerations::change`], only if `slot` is still at `seen`;
    /// fails with [`ShellError::KeyChanged`] otherwise, without running
    /// `send`.
    pub fn change_if_unchanged<T>(
        &self,
        slot: KeySlot,
        seen: u64,
        send: impl FnOnce() -> T,
    ) -> Result<T, ShellError> {
        let mut generations = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let generation = &mut generations[index(slot)].sent;
        if *generation != seen {
            return Err(ShellError::KeyChanged);
        }
        *generation = generation.wrapping_add(1);
        Ok(send())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_in_between_refuses_the_later_one() {
        let generations = KeyGenerations::default();
        let seen = generations.current(KeySlot::Free);
        generations.change(KeySlot::Free, || ());
        assert_eq!(
            generations.change_if_unchanged(KeySlot::Free, seen, || ()),
            Err(ShellError::KeyChanged)
        );
    }

    #[test]
    fn a_confirmed_key_is_a_new_content_but_refuses_no_check() {
        let generations = KeyGenerations::default();
        generations.change(KeySlot::Free, || ());
        let sent = generations.content(KeySlot::Free);
        let seen = generations.current(KeySlot::Free);
        generations.confirm(KeySlot::Free);
        assert_ne!(generations.content(KeySlot::Free), sent);
        assert_eq!(
            generations.change_if_unchanged(KeySlot::Free, seen, || 7),
            Ok(7)
        );
    }

    #[test]
    fn slots_are_counted_apart() {
        let generations = KeyGenerations::default();
        let seen = generations.current(KeySlot::Free);
        generations.change(KeySlot::Paid, || ());
        assert_eq!(
            generations.change_if_unchanged(KeySlot::Free, seen, || 7),
            Ok(7)
        );
        assert_eq!(
            generations.change_if_unchanged(KeySlot::Free, seen, || 7),
            Err(ShellError::KeyChanged),
            "a store counts as a change too"
        );
    }
}

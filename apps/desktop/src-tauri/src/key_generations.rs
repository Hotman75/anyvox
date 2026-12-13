//! Per-slot generation of the stored API keys.
//!
//! Checking a key with the service takes a while; meanwhile the slot may be
//! emptied or given another key. Each change to a slot's content (store,
//! delete) bumps its generation as it is sent to the engine, under one lock:
//! a checked key is stored only if its slot's generation is still the one
//! seen before the check, so it never overwrites a later change.

use std::sync::{Mutex, PoisonError};

use anyvox_core::config::key_slot::KeySlot;

use crate::error::ShellError;

/// Generation of each slot, free then paid.
#[derive(Debug, Default)]
pub struct KeyGenerations(Mutex<[u64; 2]>);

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
        self.0.lock().unwrap_or_else(PoisonError::into_inner)[index(slot)]
    }

    /// Bumps the generation of `slot` and runs `send` (the command changing
    /// its content) under the same lock, so changes reach the engine in the
    /// order of their generations.
    pub fn change<T>(&self, slot: KeySlot, send: impl FnOnce() -> T) -> T {
        let mut generations = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let generation = &mut generations[index(slot)];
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
        let generation = &mut generations[index(slot)];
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

//! The voice list, loaded once per key and kept in memory.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::config::voice_info::VoiceInfo;
use anyvox_core::config::voices::VoiceName;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::voice_catalog::VoiceCatalog;

use crate::key_generations::SlotContent;
use crate::shell::Shell;

/// The key a list was loaded with: its slot and that slot's content.
type KeyTag = (KeySlot, SlotContent);

/// A list and the key it was loaded with.
type Loaded = (KeyTag, Arc<[VoiceInfo]>);

/// Loads the list with the key in use and keeps it until that key changes.
pub struct VoiceList {
    catalog: Arc<dyn VoiceCatalog>,
    cached: Mutex<Option<Loaded>>,
}

impl VoiceList {
    /// A list not loaded yet.
    pub fn new(catalog: Arc<dyn VoiceCatalog>) -> Self {
        Self {
            catalog,
            cached: Mutex::new(None),
        }
    }

    /// The voices, from memory when the key is still the same. Blocking:
    /// two callers at once make one request. A failure is not kept.
    pub fn load(&self, shell: &Shell) -> Result<Arc<[VoiceInfo]>, ErrorCode> {
        if !shell.engine().snapshot().api_keys.active_present() {
            return Err(ErrorCode::ApiKeyMissing);
        }
        let mut cached = self.cached.lock().unwrap_or_else(PoisonError::into_inner);
        let tag = key_tag(shell);
        if let Some((loaded_with, voices)) = &*cached
            && *loaded_with == tag
        {
            return Ok(Arc::clone(voices));
        }
        let voices: Arc<[VoiceInfo]> = self.catalog.list_voices()?.into();
        // A key changed meanwhile: which one was used is unknown.
        *cached = (key_tag(shell) == tag).then(|| (tag, Arc::clone(&voices)));
        Ok(voices)
    }

    /// Checks that the service lists `voice`: a translation session accepts
    /// an unknown one without a word. Blocking, as [`VoiceList::load`].
    pub fn require(&self, shell: &Shell, voice: &VoiceName) -> Result<(), ErrorCode> {
        let known = self.load(shell)?.iter().any(|info| &info.name == voice);
        known.then_some(()).ok_or(ErrorCode::VoiceUnknown)
    }
}

impl fmt::Debug for VoiceList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoiceList").finish_non_exhaustive()
    }
}

fn key_tag(shell: &Shell) -> KeyTag {
    let slot = shell.engine().snapshot().api_keys.active;
    (slot, shell.key_generations().content(slot))
}

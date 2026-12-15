//! The service's prebuilt voices: their list, kept in memory while the key
//! in use stays the same, and their previews, played to the headphones.
//! Knows no Tauri type.

pub mod list;
pub mod output;
pub mod player;
pub mod preview;
pub mod sound_cache;

use std::fmt;
use std::sync::Arc;

use anyvox_core::config::direction::Direction;
use anyvox_core::config::voices::VoiceName;
use anyvox_core::ports::voice_catalog::VoiceCatalog;
use anyvox_core::ports::voice_preview::VoicePreview;
use anyvox_store::voice_sentences_file::VoiceSentences;

use crate::error::ShellError;
use crate::shell::Shell;
use list::VoiceList;
use output::PreviewOutput;
use preview::{Ticket, VoicePreviews};

/// What the voice commands need. Clones share the same list and player.
#[derive(Clone)]
pub struct Voices {
    list: Arc<VoiceList>,
    previews: Arc<VoicePreviews>,
}

impl Voices {
    /// Voices read from `catalog`, spoken by `speaker` and played through
    /// `output`.
    pub fn new(
        catalog: Arc<dyn VoiceCatalog>,
        speaker: Arc<dyn VoicePreview>,
        output: Arc<dyn PreviewOutput>,
        sentences: VoiceSentences,
    ) -> Self {
        Self {
            list: Arc::new(VoiceList::new(catalog)),
            previews: Arc::new(VoicePreviews::new(speaker, output, sentences)),
        }
    }

    /// The voice list.
    pub fn list(&self) -> &VoiceList {
        &self.list
    }

    /// Starts a preview's turn, which stops the one before. Quick: to be
    /// called in the order the user asked.
    pub fn begin_preview(&self) -> Ticket {
        self.previews.begin()
    }

    /// Plays `voice` to the headphones, as `direction` would use it.
    /// Blocking: returns once the sentence is over or another turn started.
    pub fn play_preview(
        &self,
        shell: &Shell,
        ticket: Ticket,
        direction: Direction,
        voice: &VoiceName,
    ) -> Result<(), ShellError> {
        self.list.require(shell, voice)?;
        Ok(self.previews.play(shell, ticket, direction, voice)?)
    }

    /// Stops the preview being prepared or played, if any.
    pub fn stop_preview(&self) {
        let _ = self.previews.begin();
    }
}

impl fmt::Debug for Voices {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Voices").finish_non_exhaustive()
    }
}

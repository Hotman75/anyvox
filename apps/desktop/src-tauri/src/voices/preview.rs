//! Previews: a short sentence said by a voice, played to the headphones and
//! never to the virtual microphone. One at a time.
//!
//! The engine's usage accounts do not include them: they run outside its
//! translation sessions.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use anyvox_core::api::snapshot::EngineSnapshot;
use anyvox_core::config::direction::Direction;
use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::config::voices::VoiceName;
use anyvox_core::engine::device_watch::{resolve_cable, resolve_headphones};
use anyvox_core::error::ErrorCode;
use anyvox_core::metrics::budget::is_reached;
use anyvox_core::ports::devices::DeviceId;
use anyvox_core::ports::voice_preview::VoicePreview;
use anyvox_store::voice_sentences_file::VoiceSentences;

use super::output::PreviewOutput;
use super::player;
use super::sounds::Sounds;
use super::turns::{Ticket, Turns};
use crate::shell::Shell;

/// Speaks and plays the previews.
pub struct VoicePreviews {
    sounds: Sounds,
    output: Arc<dyn PreviewOutput>,
    sentences: VoiceSentences,
    turns: Turns,
    /// Held while playing: never two voices at once.
    playing: Mutex<()>,
}

impl VoicePreviews {
    /// Previews spoken by `speaker` and played through `output`.
    pub fn new(
        speaker: Arc<dyn VoicePreview>,
        output: Arc<dyn PreviewOutput>,
        sentences: VoiceSentences,
    ) -> Self {
        Self {
            sounds: Sounds::new(speaker),
            output,
            sentences,
            turns: Turns::default(),
            playing: Mutex::default(),
        }
    }

    /// The turns: starting one ends the preview before.
    pub fn turns(&self) -> &Turns {
        &self.turns
    }

    /// Plays `voice`, in the language `direction` translates into. Blocking;
    /// `Ok` too when the turn ended before the sentence did. Nothing is
    /// asked of the service without headphones, nor once the month's cap is
    /// spent and stops spending. `on_start` is called once the sentence is
    /// ready, as it starts playing.
    pub fn play(
        &self,
        shell: &Shell,
        ticket: Ticket,
        direction: Direction,
        voice: &VoiceName,
        on_start: &dyn Fn(),
    ) -> Result<(), ErrorCode> {
        let over = || self.turns.is_over(ticket);
        let snapshot = shell.engine().snapshot();
        if cap_spent(&snapshot) {
            return Err(ErrorCode::BudgetReached);
        }
        let device = headphones(&snapshot).ok_or(ErrorCode::DeviceNotFound)?;
        let language = spoken_language(&snapshot, direction);
        let (language, sentence) = self.sentences.pick(language);
        let Some(sound) = self.sounds.get(voice, language, sentence, &over)? else {
            return Ok(());
        };
        let _playing = self.playing.lock().unwrap_or_else(PoisonError::into_inner);
        if over() {
            return Ok(());
        }
        let mut sink = self.output.open(&device)?;
        on_start();
        player::play(sink.as_mut(), &sound, &over)
    }
}

impl fmt::Debug for VoicePreviews {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoicePreviews").finish_non_exhaustive()
    }
}

/// Whether the month's cap is spent and stops spending, on the engine's own
/// condition: a paid key, and a user who asked to stop at the cap.
fn cap_spent(snapshot: &EngineSnapshot) -> bool {
    snapshot.api_keys.active == KeySlot::Paid
        && snapshot.settings.stop_at_cap
        && is_reached(snapshot.usage.month.cost, snapshot.settings.monthly_cap)
}

/// The endpoint the user hears translations on.
fn headphones(snapshot: &EngineSnapshot) -> Option<DeviceId> {
    let cable = resolve_cable(&snapshot.devices.virtual_mic);
    resolve_headphones(
        &snapshot.devices.render,
        snapshot.settings.headphones.as_ref(),
        cable.as_ref(),
    )
}

/// The language `direction` translates into, once chosen: the other
/// person's for the user's voice, the user's for what they hear.
fn spoken_language(snapshot: &EngineSnapshot, direction: Direction) -> Option<&str> {
    let languages = snapshot.settings.languages.as_ref()?;
    Some(match direction {
        Direction::Outbound => languages.theirs.as_str(),
        Direction::Inbound => languages.mine.as_str(),
    })
}

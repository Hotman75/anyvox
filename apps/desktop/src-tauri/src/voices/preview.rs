//! Previews: a short sentence said by a voice, played to the headphones and
//! never to the virtual microphone. One at a time.
//!
//! The engine's usage accounts do not include them: they run outside its
//! translation sessions.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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
use super::sound_cache::SoundCache;
use crate::shell::Shell;

/// A preview's turn: over as soon as another one starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

/// Speaks and plays the previews.
pub struct VoicePreviews {
    speaker: Arc<dyn VoicePreview>,
    output: Arc<dyn PreviewOutput>,
    sentences: VoiceSentences,
    turn: AtomicU64,
    /// Also held during a request: quick presses never pile requests up.
    sounds: Mutex<SoundCache>,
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
            speaker,
            output,
            sentences,
            turn: AtomicU64::new(0),
            sounds: Mutex::default(),
            playing: Mutex::default(),
        }
    }

    /// Starts a new turn, which ends the previous one.
    pub fn begin(&self) -> Ticket {
        Ticket(self.turn.fetch_add(1, Ordering::AcqRel) + 1)
    }

    /// Plays `voice`, in the language `direction` translates into. Blocking;
    /// `Ok` too when the turn ended before the sentence did. Nothing is
    /// asked of the service without headphones, nor once the month's cap is
    /// spent and stops spending.
    pub fn play(
        &self,
        shell: &Shell,
        ticket: Ticket,
        direction: Direction,
        voice: &VoiceName,
    ) -> Result<(), ErrorCode> {
        let snapshot = shell.engine().snapshot();
        if cap_spent(&snapshot) {
            return Err(ErrorCode::BudgetReached);
        }
        let device = headphones(&snapshot).ok_or(ErrorCode::DeviceNotFound)?;
        let language = spoken_language(&snapshot, direction);
        let Some(sound) = self.sound(ticket, voice, language)? else {
            return Ok(());
        };
        let _playing = lock(&self.playing);
        if self.is_over(ticket) {
            return Ok(());
        }
        let mut sink = self.output.open(&device)?;
        player::play(sink.as_mut(), &sound, &|| self.is_over(ticket))
    }

    /// The sentence said by `voice`, from memory when already heard; `None`
    /// when the turn is over before asking for it.
    fn sound(
        &self,
        ticket: Ticket,
        voice: &VoiceName,
        language: Option<&str>,
    ) -> Result<Option<Arc<[i16]>>, ErrorCode> {
        let (language, sentence) = self.sentences.pick(language);
        let mut sounds = lock(&self.sounds);
        if self.is_over(ticket) {
            return Ok(None);
        }
        if let Some(sound) = sounds.get(voice, language) {
            return Ok(Some(sound));
        }
        let sound: Arc<[i16]> = self.speaker.speak(voice, sentence)?.into();
        sounds.insert(voice.clone(), language.to_owned(), Arc::clone(&sound));
        Ok(Some(sound))
    }

    fn is_over(&self, ticket: Ticket) -> bool {
        self.turn.load(Ordering::Acquire) != ticket.0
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

/// The language `direction` translates into, once chosen.
fn spoken_language(snapshot: &EngineSnapshot, direction: Direction) -> Option<&str> {
    let languages = snapshot.settings.languages.as_ref()?;
    Some(match direction {
        Direction::Outbound => languages.theirs.as_str(),
        Direction::Inbound => languages.mine.as_str(),
    })
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

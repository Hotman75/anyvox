//! The service's prebuilt voices: their list, kept in memory while the key
//! in use stays the same, and their previews, played to the headphones.
//! Knows no Tauri type.

pub mod list;
pub mod output;
pub mod player;
pub mod preview;
pub mod sound_cache;
pub mod sounds;
pub mod turns;

use std::fmt;
use std::sync::Arc;

use anyvox_core::config::direction::Direction;
use anyvox_core::config::voices::VoiceName;
use anyvox_core::people::MAX_PEOPLE;
use anyvox_core::ports::voice_catalog::VoiceCatalog;
use anyvox_core::ports::voice_preview::VoicePreview;
use anyvox_store::voice_sentences_file::VoiceSentences;

use crate::dto::request::RequestDto;
use crate::error::ShellError;
use crate::request_order::RequestOrder;
use crate::shell::Shell;
use list::VoiceList;
use output::PreviewOutput;
use preview::VoicePreviews;
use turns::Ticket;

/// What the voice commands need. Clones share the same list and player.
#[derive(Clone)]
pub struct Voices {
    list: Arc<VoiceList>,
    previews: Arc<VoicePreviews>,
    choices: Arc<ChoiceOrders>,
}

/// Order of the choices made for each direction, for the second person, and
/// for each person when they all have a voice of their own.
#[derive(Debug, Default)]
struct ChoiceOrders {
    outbound: RequestOrder,
    inbound: RequestOrder,
    second: RequestOrder,
    people: [RequestOrder; MAX_PEOPLE],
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
            choices: Arc::default(),
        }
    }

    /// The voice list.
    pub fn list(&self) -> &VoiceList {
        &self.list
    }

    /// Order of the choices of `direction`'s voice.
    pub fn choices(&self, direction: Direction) -> &RequestOrder {
        match direction {
            Direction::Outbound => &self.choices.outbound,
            Direction::Inbound => &self.choices.inbound,
        }
    }

    /// Order of the choices of the second person's voice.
    pub fn second_choices(&self) -> &RequestOrder {
        &self.choices.second
    }

    /// Order of the choices of `person`'s voice; `None` past the last one.
    pub fn person_choices(&self, person: usize) -> Option<&RequestOrder> {
        self.choices.people.get(person)
    }

    /// Starts the turn of the preview `request` asks for, which stops the
    /// one before; already over if the user asked for something else since.
    pub fn begin_preview(&self, request: RequestDto) -> Ticket {
        self.previews.turns().begin(request)
    }

    /// Plays `voice` to the headphones, as `direction` would use it;
    /// `on_start` is called as the sound starts. Blocking: returns once the
    /// sentence is over or another turn started.
    pub fn play_preview(
        &self,
        shell: &Shell,
        ticket: Ticket,
        direction: Direction,
        voice: &VoiceName,
        on_start: &dyn Fn(),
    ) -> Result<(), ShellError> {
        if self.previews.turns().is_over(ticket) {
            return Ok(());
        }
        self.list.require(shell, voice)?;
        let previews = &self.previews;
        Ok(previews.play(shell, ticket, direction, voice, on_start)?)
    }

    /// Stops the preview being prepared or played, if any, unless the user
    /// asked for another one after `request`.
    pub fn stop_preview_asked(&self, request: RequestDto) {
        let _ = self.previews.turns().begin(request);
    }

    /// Stops the preview being prepared or played, if any.
    pub fn stop_preview(&self) {
        self.previews.turns().end();
    }
}

impl fmt::Debug for Voices {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Voices").finish_non_exhaustive()
    }
}

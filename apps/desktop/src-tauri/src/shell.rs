//! State shared by the commands, the tray and the window: the engine handle,
//! the level subscriptions, the window running "try my voice" and the
//! recording files. Knows no Tauri type, so tests build it around an engine
//! running on fakes.

use std::sync::Arc;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::engine::handle::EngineHandle;

use crate::bridge::levels::LevelSubscriptions;
use crate::error::ShellError;
use crate::key_generations::KeyGenerations;
use crate::recording::files::RecordingFiles;
use crate::try_voice_owner::TryVoiceOwner;

/// What every entry point (window, tray) needs to drive the engine.
#[derive(Clone, Debug)]
pub struct Shell {
    engine: EngineHandle,
    levels: Arc<LevelSubscriptions>,
    try_voice: Arc<TryVoiceOwner>,
    key_generations: Arc<KeyGenerations>,
    recordings: Arc<RecordingFiles>,
}

impl Shell {
    /// Shell around a running engine.
    pub fn new(engine: EngineHandle) -> Self {
        let levels = Arc::new(LevelSubscriptions::new(engine.clone()));
        Self {
            engine,
            levels,
            try_voice: Arc::new(TryVoiceOwner::new()),
            key_generations: Arc::new(KeyGenerations::default()),
            recordings: Arc::new(RecordingFiles::new()),
        }
    }

    /// The engine handle.
    pub fn engine(&self) -> &EngineHandle {
        &self.engine
    }

    /// Windows subscribed to the level meters.
    pub fn levels(&self) -> &Arc<LevelSubscriptions> {
        &self.levels
    }

    /// The window whose "try my voice" is running.
    pub fn try_voice(&self) -> &TryVoiceOwner {
        &self.try_voice
    }

    /// Generation of each key slot, so a key checked meanwhile never
    /// overwrites a later change.
    pub fn key_generations(&self) -> &KeyGenerations {
        &self.key_generations
    }

    /// Whether a recording is being saved, and the file saved last.
    pub fn recordings(&self) -> &RecordingFiles {
        &self.recordings
    }

    /// Queues `command`; fails once the engine has stopped.
    pub fn send(&self, command: EngineCommand) -> Result<(), ShellError> {
        if self.engine.send(command) {
            Ok(())
        } else {
            Err(ShellError::EngineStopped)
        }
    }
}

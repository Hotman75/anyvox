//! State shared by the commands, the tray and the window: the engine handle
//! and the level subscriptions. Knows no Tauri type, so tests build it
//! around an engine running on fakes.

use std::sync::Arc;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::engine::handle::EngineHandle;

use crate::bridge::levels::LevelSubscriptions;
use crate::error::ShellError;

/// What every entry point (window, tray) needs to drive the engine.
#[derive(Clone, Debug)]
pub struct Shell {
    engine: EngineHandle,
    levels: Arc<LevelSubscriptions>,
}

impl Shell {
    /// Shell around a running engine.
    pub fn new(engine: EngineHandle) -> Self {
        let levels = Arc::new(LevelSubscriptions::new(engine.clone()));
        Self { engine, levels }
    }

    /// The engine handle.
    pub fn engine(&self) -> &EngineHandle {
        &self.engine
    }

    /// Windows subscribed to the level meters.
    pub fn levels(&self) -> &Arc<LevelSubscriptions> {
        &self.levels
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

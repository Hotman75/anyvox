//! Handle used by the shell to send commands and read events.
//!
//! Cheap to clone: the window, the tray and the global shortcut each hold
//! one and send the same commands. The snapshot is the copy last published
//! by the worker.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};

use crate::api::command::EngineCommand;
use crate::api::snapshot::EngineSnapshot;

/// Sends commands to a running engine and reads its latest snapshot.
#[derive(Clone, Debug)]
pub struct EngineHandle {
    commands: Sender<EngineCommand>,
    snapshot: Arc<Mutex<EngineSnapshot>>,
}

impl EngineHandle {
    pub(super) fn new(
        commands: Sender<EngineCommand>,
        snapshot: Arc<Mutex<EngineSnapshot>>,
    ) -> Self {
        Self { commands, snapshot }
    }

    /// Queues `command`; returns false once the engine has stopped.
    pub fn send(&self, command: EngineCommand) -> bool {
        self.commands.send(command).is_ok()
    }

    /// Flips the global translation switch (window, tray and shortcut).
    pub fn toggle(&self) -> bool {
        self.send(EngineCommand::ToggleTranslation)
    }

    /// Latest published snapshot.
    pub fn snapshot(&self) -> EngineSnapshot {
        self.snapshot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

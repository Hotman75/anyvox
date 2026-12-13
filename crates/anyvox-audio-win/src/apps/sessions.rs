//! Reading the audio sessions of every active playback endpoint. Runs on an
//! MTA thread.

use anyvox_core::error::ErrorCode;
use wasapi::{AudioSessionControl, Direction, SessionState};

use super::grouping::SessionEntry;
use super::identity::path_from_session_identifier;
use super::process::ProcessHandle;
use crate::devices::endpoints::enumerator;
use crate::error::device_error;

/// Sessions of every active playback endpoint, expired ones left out. An
/// endpoint or a session that goes away while it is read is skipped.
pub(crate) fn render_sessions() -> Result<Vec<SessionEntry>, ErrorCode> {
    let collection = enumerator()?
        .get_device_collection(Direction::Render)
        .map_err(|err| device_error(&err))?;
    let mut entries = Vec::new();
    for device in &collection {
        let Ok(device) = device else { continue };
        let Ok(manager) = device.get_iaudiosessionmanager() else {
            continue;
        };
        let Ok(sessions) = manager.get_audiosessionenumerator() else {
            continue;
        };
        for session in &sessions {
            if let Some(entry) = session.ok().as_ref().and_then(describe) {
                entries.push(entry);
            }
        }
    }
    Ok(entries)
}

fn describe(session: &AudioSessionControl) -> Option<SessionEntry> {
    let state = session.get_state().ok()?;
    if state == SessionState::Expired {
        return None;
    }
    let pid = session.get_process_id().ok()?;
    let image_path = if pid == 0 {
        None
    } else {
        Some(live_image(pid, session)?)
    };
    Some(SessionEntry {
        pid,
        image_path,
        session_name: session.get_display_name().unwrap_or_default(),
        active: state == SessionState::Active,
    })
}

/// Executable of the process behind a session. `None` when the process has
/// ended (a session outlives its process) or its id now belongs to another
/// executable.
fn live_image(pid: u32, session: &AudioSessionControl) -> Option<String> {
    let process = ProcessHandle::open(pid)?;
    if process.has_exited() {
        return None;
    }
    let identifier = session.get_session_identifier().ok();
    let recorded = identifier.as_deref().and_then(path_from_session_identifier);
    match process.image_path() {
        Some(path) => match recorded {
            Some(recorded) if !same_file_name(recorded, &path) => None,
            _ => Some(path),
        },
        None => recorded.map(str::to_owned),
    }
}

fn same_file_name(a: &str, b: &str) -> bool {
    let name = |path: &str| {
        path.rsplit(['\\', '/'])
            .next()
            .unwrap_or(path)
            .to_lowercase()
    };
    name(a) == name(b)
}

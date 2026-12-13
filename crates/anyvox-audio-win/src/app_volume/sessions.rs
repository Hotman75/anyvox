//! The volume controls of every audio session of one application, on every
//! active playback endpoint, and reading or setting their levels, each
//! session keeping its own. Runs on an MTA thread.
#![allow(unsafe_code)]

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::app_levels::{AppLevels, SessionLevel};
use wasapi::Direction;
use windows::Win32::Media::Audio::{
    AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2, ISimpleAudioVolume,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoTaskMemFree};
use windows::core::Interface;

use crate::apps::{ProcessHandle, app_id_from_path};
use crate::devices::endpoints::enumerator;

/// Volume control of one live session of an application.
pub(crate) struct SessionVolume {
    /// Opaque instance identifier from the system, if it gave one.
    id: Option<String>,
    volume: ISimpleAudioVolume,
}

/// Volume controls of the live sessions of `app` (none if it plays
/// nowhere). An endpoint or a session that goes away while it is read is
/// skipped.
pub(crate) fn app_volumes(app: &AppId) -> Result<Vec<SessionVolume>, ErrorCode> {
    let collection = enumerator()?
        .get_device_collection(Direction::Render)
        .map_err(|_| ErrorCode::AppVolumeUnavailable)?;
    let mut volumes = Vec::new();
    for device in &collection {
        let Ok(device) = device else { continue };
        // SAFETY: plain COM call on a live endpoint, from an MTA thread.
        let manager: Option<IAudioSessionManager2> =
            unsafe { device.as_immdevice().Activate(CLSCTX_ALL, None) }.ok();
        let Some(manager) = manager else { continue };
        // SAFETY: plain COM call on a live session manager.
        let Ok(sessions) = (unsafe { manager.GetSessionEnumerator() }) else {
            continue;
        };
        // SAFETY: plain COM call on a live session enumerator.
        let count = unsafe { sessions.GetCount() }.unwrap_or(0);
        for index in 0..count {
            // SAFETY: `index` is below the count just read.
            let Ok(session) = (unsafe { sessions.GetSession(index) }) else {
                continue;
            };
            if let Some(volume) = volume_of(&session.cast().ok(), app) {
                volumes.push(volume);
            }
        }
    }
    Ok(volumes)
}

/// The volume control of `session` if it is a live session of `app`.
fn volume_of(session: &Option<IAudioSessionControl2>, app: &AppId) -> Option<SessionVolume> {
    let session = session.as_ref()?;
    // SAFETY: plain COM calls on a live session.
    let state = unsafe { session.GetState() }.ok()?;
    if state == AudioSessionStateExpired {
        return None;
    }
    // SAFETY: as above.
    let pid = unsafe { session.GetProcessId() }.ok()?;
    let process = ProcessHandle::open(pid)?;
    if process.has_exited() {
        return None;
    }
    let path = process.image_path()?;
    if &app_id_from_path(&path) != app {
        return None;
    }
    Some(SessionVolume {
        id: instance_id(session),
        volume: session.cast().ok()?,
    })
}

/// The session's instance identifier, `None` if the system gives none.
fn instance_id(session: &IAudioSessionControl2) -> Option<String> {
    // SAFETY: plain COM call on a live session; the string it returns is
    // ours to free with `CoTaskMemFree`, done below once copied.
    let raw = unsafe { session.GetSessionInstanceIdentifier() }.ok()?;
    if raw.is_null() {
        return None;
    }
    // SAFETY: `raw` is a non-null, NUL-terminated wide string from the
    // system, still allocated.
    let id = unsafe { raw.to_string() }.ok();
    // SAFETY: `raw` was allocated by the system for us and is not used
    // after this.
    unsafe { CoTaskMemFree(Some(raw.0 as *const _)) };
    id.filter(|id| !id.is_empty())
}

/// Levels of the sessions, `None` without session. A session without
/// identifier only counts in the fallback (the loudest level); an
/// identifier seen twice keeps its loudest level.
pub(crate) fn read_levels(volumes: &[SessionVolume]) -> Result<Option<AppLevels>, ErrorCode> {
    let mut loudest: Option<f32> = None;
    let mut sessions: Vec<SessionLevel> = Vec::new();
    for session in volumes {
        // SAFETY: plain COM call on a live volume control, from the MTA.
        let level = unsafe { session.volume.GetMasterVolume() }
            .map_err(|_| ErrorCode::AppVolumeUnavailable)?;
        loudest = Some(loudest.map_or(level, |l| l.max(level)));
        let Some(id) = &session.id else { continue };
        match sessions.iter_mut().find(|s| &s.session == id) {
            Some(known) => known.level = known.level.max(level),
            None => sessions.push(SessionLevel {
                session: id.clone(),
                level,
            }),
        }
    }
    Ok(loudest.map(|fallback| AppLevels {
        fallback: fallback.clamp(0.0, 1.0),
        sessions,
    }))
}

/// Sets every session to its own level in `levels` (the fallback for a
/// session not listed); `false` without session.
pub(crate) fn write_levels(
    volumes: &[SessionVolume],
    levels: &AppLevels,
) -> Result<bool, ErrorCode> {
    for session in volumes {
        let level = session
            .id
            .as_deref()
            .map_or(levels.fallback, |id| levels.level_of(id))
            .clamp(0.0, 1.0);
        // SAFETY: plain COM call on a live volume control, from the MTA; no
        // event context.
        unsafe { session.volume.SetMasterVolume(level, std::ptr::null()) }
            .map_err(|_| ErrorCode::AppVolumeUnavailable)?;
    }
    Ok(!volumes.is_empty())
}

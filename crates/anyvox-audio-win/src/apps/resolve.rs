//! Listing applications and finding the process to capture for one of them.
//! Runs on an MTA thread.

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::AppId;

use super::browsers::registered_browsers;
use super::grouping::{AppGroup, group_sessions};
use super::identity::{app_id_from_path, own_app_id};
use super::process::{image_path, parent_map};
use super::process_tree::capture_target;
use super::sessions::render_sessions;

/// Applications with an audio session, grouped and sorted, browsers
/// marked.
pub(crate) fn list_groups() -> Result<Vec<AppGroup>, ErrorCode> {
    let sessions = render_sessions()?;
    Ok(group_sessions(
        &sessions,
        own_app_id().as_ref(),
        &registered_browsers(),
    ))
}

/// Process to capture for `app` now: the topmost process of the same
/// executable above one of its processes with a session, a playing one if
/// any. [`ErrorCode::AppNotFound`] when the application has no session.
pub(crate) fn find_target(app: &AppId) -> Result<u32, ErrorCode> {
    let groups = list_groups()?;
    let group = groups
        .iter()
        .find(|group| &group.info.id == app)
        .ok_or(ErrorCode::AppNotFound)?;
    let mut candidates = group.active_pids.clone();
    candidates.extend(
        group
            .pids
            .iter()
            .filter(|pid| !group.active_pids.contains(pid)),
    );
    let parents = parent_map().unwrap_or_default();
    let same_app = |pid: u32| image_path(pid).is_some_and(|path| &app_id_from_path(&path) == app);
    capture_target(&candidates, &parents, same_app).ok_or(ErrorCode::AppNotFound)
}

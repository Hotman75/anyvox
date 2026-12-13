//! Audio sessions of every playback endpoint, grouped by application.

use std::cmp::Ordering;

use anyvox_core::ports::app_audio::{AppAudioInfo, AppId};

use super::identity::{app_id_from_path, display_name_from_path, usable_session_name};

/// One audio session as read from the system, endpoint left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SessionEntry {
    /// Process that owns the session (0 for the system sounds).
    pub(crate) pid: u32,
    /// Path of the process executable, when known.
    pub(crate) image_path: Option<String>,
    /// Name the application gave the session, often empty.
    pub(crate) session_name: String,
    /// At least one stream of the session is running.
    pub(crate) active: bool,
}

/// One application with every process that has a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppGroup {
    pub(crate) info: AppAudioInfo,
    /// Processes with a session, without repeats, in order of appearance.
    pub(crate) pids: Vec<u32>,
    /// Processes with an active session, a subset of `pids`.
    pub(crate) active_pids: Vec<u32>,
    /// The name shown comes from a session rather than the executable (the
    /// first session name found wins).
    named_by_session: bool,
}

impl AppGroup {
    /// At least one of its sessions is playing.
    pub(crate) fn is_active(&self) -> bool {
        !self.active_pids.is_empty()
    }
}

/// Groups `sessions` by application.
///
/// Left out: the system sounds (process 0), sessions whose executable is
/// unknown, and the application `own` (Anyvox itself, which plays the
/// translation). Applications playing now come first, then by name. Those
/// in `browsers` are marked as web browsers.
pub(crate) fn group_sessions(
    sessions: &[SessionEntry],
    own: Option<&AppId>,
    browsers: &[AppId],
) -> Vec<AppGroup> {
    let mut groups: Vec<AppGroup> = Vec::new();
    for session in sessions {
        if session.pid == 0 {
            continue;
        }
        let Some(path) = session.image_path.as_deref() else {
            continue;
        };
        let id = app_id_from_path(path);
        if own == Some(&id) {
            continue;
        }
        let group = match groups.iter_mut().position(|g| g.info.id == id) {
            Some(index) => &mut groups[index],
            None => {
                groups.push(AppGroup {
                    info: AppAudioInfo {
                        is_browser: browsers.contains(&id),
                        id,
                        display_name: display_name_from_path(path),
                    },
                    pids: Vec::new(),
                    active_pids: Vec::new(),
                    named_by_session: false,
                });
                let last = groups.len() - 1;
                &mut groups[last]
            }
        };
        if let Some(name) = usable_session_name(&session.session_name)
            && !group.named_by_session
        {
            group.info.display_name = name.to_owned();
            group.named_by_session = true;
        }
        push_unique(&mut group.pids, session.pid);
        if session.active {
            push_unique(&mut group.active_pids, session.pid);
        }
    }
    groups.sort_by(order);
    groups
}

fn push_unique(pids: &mut Vec<u32>, pid: u32) {
    if !pids.contains(&pid) {
        pids.push(pid);
    }
}

fn order(a: &AppGroup, b: &AppGroup) -> Ordering {
    b.is_active()
        .cmp(&a.is_active())
        .then_with(|| {
            a.info
                .display_name
                .to_lowercase()
                .cmp(&b.info.display_name.to_lowercase())
        })
        .then_with(|| a.info.id.as_str().cmp(b.info.id.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(pid: u32, path: Option<&str>, name: &str, active: bool) -> SessionEntry {
        SessionEntry {
            pid,
            image_path: path.map(str::to_owned),
            session_name: name.to_owned(),
            active,
        }
    }

    #[test]
    fn sessions_of_one_executable_make_one_application() {
        let sessions = [
            // The same process on two endpoints, and a second process.
            session(10, Some(r"C:\Apps\Chat\chat.exe"), "", false),
            session(10, Some(r"C:\Apps\Chat\chat.exe"), "", true),
            session(11, Some(r"c:\apps\chat\CHAT.exe"), "", true),
            session(20, Some(r"C:\Apps\Player\player.exe"), "", false),
        ];
        let groups = group_sessions(&sessions, None, &[]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].info.display_name, "chat");
        assert_eq!(groups[0].pids, [10, 11]);
        assert_eq!(groups[0].active_pids, [10, 11]);
        assert_eq!(groups[1].info.display_name, "player");
        assert_eq!(groups[1].pids, [20]);
        assert!(!groups[1].is_active());
    }

    #[test]
    fn system_sounds_unknown_images_and_anyvox_are_left_out() {
        let own = app_id_from_path(r"C:\Anyvox\anyvox.exe");
        let sessions = [
            session(0, None, r"@%SystemRoot%\System32\AudioSrv.Dll,-202", true),
            session(5, None, "", true),
            session(6, Some(r"C:\Anyvox\Anyvox.exe"), "", true),
            session(7, Some(r"C:\Apps\a.exe"), "", false),
        ];
        let groups = group_sessions(&sessions, Some(&own), &[]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].info.id, app_id_from_path(r"C:\Apps\a.exe"));
    }

    #[test]
    fn playing_applications_come_first_then_by_name() {
        let sessions = [
            session(1, Some(r"C:\b.exe"), "", false),
            session(2, Some(r"C:\a.exe"), "", false),
            session(3, Some(r"C:\c.exe"), "", true),
        ];
        let names: Vec<_> = group_sessions(&sessions, None, &[])
            .into_iter()
            .map(|g| g.info.display_name)
            .collect();
        assert_eq!(names, ["c", "a", "b"]);
    }

    #[test]
    fn a_session_name_replaces_the_executable_name() {
        let sessions = [
            session(1, Some(r"C:\Apps\x.exe"), "", true),
            session(2, Some(r"C:\Apps\x.exe"), "Nice Name", true),
            session(3, Some(r"C:\Apps\x.exe"), "Other Name", true),
        ];
        let groups = group_sessions(&sessions, None, &[]);
        assert_eq!(groups[0].info.display_name, "Nice Name");
    }

    #[test]
    fn the_id_is_stable_across_restarts() {
        let before = group_sessions(&[session(100, Some(r"C:\Apps\x.exe"), "", true)], None, &[]);
        let after = group_sessions(
            &[session(4321, Some(r"C:\Apps\x.exe"), "", true)],
            None,
            &[],
        );
        assert_eq!(before[0].info.id, after[0].info.id);
        assert_ne!(before[0].pids, after[0].pids);
    }

    #[test]
    fn registered_browsers_are_marked() {
        let browser = app_id_from_path(r"C:\Apps\Web\web.exe");
        let sessions = [
            session(1, Some(r"C:\Apps\Web\WEB.exe"), "", true),
            session(2, Some(r"C:\Apps\Player\player.exe"), "", true),
        ];
        let groups = group_sessions(&sessions, None, &[browser]);
        assert!(
            groups
                .iter()
                .find(|g| g.info.display_name == "WEB")
                .unwrap()
                .info
                .is_browser
        );
        assert!(
            !groups
                .iter()
                .find(|g| g.info.display_name == "player")
                .unwrap()
                .info
                .is_browser
        );
    }
}

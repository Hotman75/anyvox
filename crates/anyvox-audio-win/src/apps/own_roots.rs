//! Processes the application declares as its own besides the running one
//! (the browser process of its web view), whose whole tree is left out of
//! the list. Declared by process id, never by executable name.

use std::sync::{Mutex, PoisonError};

use super::process::start_time;

/// A declared process: its id and when it started, so a later process that
/// reuses the id once it ends is not taken for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OwnRoot {
    pub(crate) pid: u32,
    pub(crate) started: u64,
}

static OWN_ROOTS: Mutex<Vec<OwnRoot>> = Mutex::new(Vec::new());

/// Declares `pids` as Anyvox's own processes, with every process they start
/// (typically the browser process of the window's web view): their audio
/// sessions are left out of the application list, and never captured.
/// Replaces the previous declaration. A process whose start time cannot be
/// read is ignored (only the running process is left out then).
pub fn set_own_process_roots(pids: &[u32]) {
    let roots = pids
        .iter()
        .filter_map(|&pid| start_time(pid).map(|started| OwnRoot { pid, started }))
        .collect();
    *OWN_ROOTS.lock().unwrap_or_else(PoisonError::into_inner) = roots;
}

/// The processes declared by [`set_own_process_roots`].
pub(crate) fn own_roots() -> Vec<OwnRoot> {
    OWN_ROOTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_declared_process_is_kept_with_its_start_time_and_replaced() {
        let own = std::process::id();
        set_own_process_roots(&[own, 0]);
        let roots = own_roots();
        assert_eq!(roots.len(), 1, "an unreadable process is ignored");
        assert_eq!(roots[0].pid, own);
        assert_eq!(Some(roots[0].started), start_time(own));
        set_own_process_roots(&[]);
        assert!(own_roots().is_empty());
    }
}

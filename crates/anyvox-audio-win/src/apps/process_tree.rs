//! Which process to capture for an application.
//!
//! Many applications play from a child process that comes and goes (a
//! browser's audio service, a voice process). Capturing with the process
//! tree included, from the topmost ancestor of the same executable, keeps
//! the capture going across those restarts (J0-8).

use std::collections::HashMap;

/// Deepest chain of parents followed (guards against a recycled id that
/// would make a loop).
const MAX_DEPTH: usize = 64;

/// Parent of each running process, by process id.
pub(crate) type ParentMap = HashMap<u32, u32>;

/// Climbs from `pid` while the parent runs the same executable (`same_app`
/// tells), and returns the topmost such process.
pub(crate) fn app_root(pid: u32, parents: &ParentMap, same_app: impl Fn(u32) -> bool) -> u32 {
    let mut root = pid;
    let mut seen = vec![pid];
    while seen.len() <= MAX_DEPTH {
        let Some(&parent) = parents.get(&root) else {
            break;
        };
        if parent == 0 || seen.contains(&parent) || !same_app(parent) {
            break;
        }
        seen.push(parent);
        root = parent;
    }
    root
}

/// The process to capture among `candidates` (the application's processes
/// with a session, those playing first): the root of the first one.
pub(crate) fn capture_target(
    candidates: &[u32],
    parents: &ParentMap,
    same_app: impl Fn(u32) -> bool,
) -> Option<u32> {
    candidates
        .first()
        .map(|&pid| app_root(pid, parents, same_app))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parents(links: &[(u32, u32)]) -> ParentMap {
        links.iter().copied().collect()
    }

    #[test]
    fn climbs_to_the_topmost_process_of_the_same_executable() {
        // shell(1) -> app(2) -> app(3) -> app(4)
        let map = parents(&[(2, 1), (3, 2), (4, 3)]);
        let app = [2, 3, 4];
        assert_eq!(app_root(4, &map, |pid| app.contains(&pid)), 2);
    }

    #[test]
    fn stops_at_another_executable() {
        let map = parents(&[(2, 1), (3, 2)]);
        assert_eq!(app_root(3, &map, |pid| pid == 3), 3);
    }

    #[test]
    fn survives_a_loop_of_recycled_ids() {
        let map = parents(&[(2, 3), (3, 2)]);
        let root = app_root(2, &map, |_| true);
        assert!(root == 2 || root == 3);
    }

    #[test]
    fn a_process_without_parent_is_its_own_root() {
        assert_eq!(app_root(9, &ParentMap::new(), |_| true), 9);
        assert_eq!(app_root(9, &parents(&[(9, 0)]), |_| true), 9);
    }

    #[test]
    fn the_target_is_the_root_of_the_first_candidate() {
        let map = parents(&[(5, 4), (6, 4)]);
        assert_eq!(
            capture_target(&[6, 5], &map, |pid| [4, 5, 6].contains(&pid)),
            Some(4)
        );
        assert_eq!(capture_target(&[], &map, |_| true), None);
    }
}

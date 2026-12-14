//! The processes that belong to Anyvox itself: the running process, and the
//! tree of each process the application declared as its own (the browser
//! process of its web view, see [`super::own_roots`]). Their audio sessions
//! are left out of the list, so Anyvox never offers, nor captures, its own
//! sound. Found by process links, never by executable name.
//!
//! Other processes the running one starts (the default browser opened on a
//! page, the file explorer) are not its own: they outlive it and play the
//! user's audio, so they stay listed.

use std::collections::{HashMap, HashSet};

use super::own_roots::{OwnRoot, own_roots};
use super::process::{parent_map, start_time};
use super::process_tree::ParentMap;

/// The running process, and each declared process still running with its
/// descendants, from a system snapshot. Without a snapshot, the declared
/// processes are left out without their descendants.
pub(crate) fn own_processes() -> HashSet<u32> {
    let parents = parent_map().unwrap_or_default();
    own_processes_from(std::process::id(), &own_roots(), &parents, start_time)
}

/// `current`, and every process below each of `roots` in `parents`. A root
/// whose start time (`started` tells) differs from the declared one ended
/// and its id was reused: it and its tree are not own.
pub(crate) fn own_processes_from(
    current: u32,
    roots: &[OwnRoot],
    parents: &ParentMap,
    started: impl Fn(u32) -> Option<u64>,
) -> HashSet<u32> {
    let mut own = HashSet::from([current]);
    for root in roots {
        if started(root.pid) == Some(root.started) {
            own.extend(descendants_of(root.pid, parents, &started));
        }
    }
    own
}

/// `root` and every process below it in `parents`.
///
/// A link from a parent to a child is kept only when both start times are
/// known (`started` tells) and the parent started no later than the child:
/// a process id is reused once its process ends, so an older process whose
/// recorded parent id now names a newer one is not its child. Each process
/// is visited once, so a loop of links ends.
pub(crate) fn descendants_of(
    root: u32,
    parents: &ParentMap,
    started: impl Fn(u32) -> Option<u64>,
) -> HashSet<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&child, &parent) in parents {
        if child != parent {
            children.entry(parent).or_default().push(child);
        }
    }
    let mut times: HashMap<u32, Option<u64>> = HashMap::new();
    let mut time_of = |pid: u32| *times.entry(pid).or_insert_with(|| started(pid));

    let mut found = HashSet::from([root]);
    let mut pending = vec![root];
    while let Some(parent) = pending.pop() {
        let Some(kids) = children.get(&parent) else {
            continue;
        };
        let Some(parent_start) = time_of(parent) else {
            continue;
        };
        for &child in kids {
            if child == 0 || found.contains(&child) {
                continue;
            }
            if time_of(child).is_some_and(|child_start| parent_start <= child_start) {
                found.insert(child);
                pending.push(child);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parents(links: &[(u32, u32)]) -> ParentMap {
        links.iter().copied().collect()
    }

    /// Start time of each process: its id, unless listed in `overrides`.
    fn started(overrides: &[(u32, u64)]) -> impl Fn(u32) -> Option<u64> + '_ {
        move |pid| {
            overrides
                .iter()
                .find(|(p, _)| *p == pid)
                .map(|(_, t)| *t)
                .or(Some(u64::from(pid)))
        }
    }

    #[test]
    fn direct_and_indirect_descendants_are_own() {
        // shell(1) -> anyvox(10) -> view(20) -> renderer(30)
        let map = parents(&[(10, 1), (20, 10), (30, 20)]);
        let own = descendants_of(10, &map, started(&[]));
        assert_eq!(own, HashSet::from([10, 20, 30]));
    }

    #[test]
    fn siblings_and_the_parent_are_not_own() {
        // shell(1) -> anyvox(10), shell(1) -> player(11)
        let map = parents(&[(10, 1), (11, 1)]);
        let own = descendants_of(10, &map, started(&[]));
        assert_eq!(own, HashSet::from([10]));
    }

    #[test]
    fn a_process_older_than_its_recorded_parent_is_not_own() {
        // 40 started before anyvox(10) under a process whose id 10 reused.
        let map = parents(&[(10, 1), (40, 10), (50, 40)]);
        let own = descendants_of(10, &map, started(&[(10, 100), (40, 50), (50, 60)]));
        assert_eq!(own, HashSet::from([10]));
    }

    #[test]
    fn an_unknown_start_time_breaks_the_link() {
        let map = parents(&[(20, 10)]);
        let own = descendants_of(10, &map, |pid| (pid != 20).then_some(1));
        assert_eq!(own, HashSet::from([10]));
    }

    #[test]
    fn a_loop_of_links_ends() {
        let map = parents(&[(10, 30), (20, 10), (30, 20), (40, 40)]);
        let own = descendants_of(10, &map, |_| Some(1));
        assert_eq!(own, HashSet::from([10, 20, 30]));
    }

    fn root(pid: u32, started: u64) -> OwnRoot {
        OwnRoot { pid, started }
    }

    #[test]
    fn the_web_view_tree_is_own_but_not_a_browser_anyvox_opened() {
        // anyvox(10) -> web view(30) -> audio(31) -> helper(32)
        // anyvox(10) -> default browser(20) -> its audio(21)
        let map = parents(&[(10, 1), (20, 10), (21, 20), (30, 10), (31, 30), (32, 31)]);
        let own = own_processes_from(10, &[root(30, 30)], &map, started(&[]));
        assert_eq!(own, HashSet::from([10, 30, 31, 32]));
    }

    #[test]
    fn without_a_declared_root_only_the_running_process_is_own() {
        let map = parents(&[(10, 1), (20, 10), (30, 10)]);
        let own = own_processes_from(10, &[], &map, started(&[]));
        assert_eq!(own, HashSet::from([10]));
    }

    #[test]
    fn a_declared_root_whose_id_was_reused_is_not_own() {
        // The web view (30, started at 30) ended; a browser now has id 30.
        let map = parents(&[(30, 1), (31, 30)]);
        let own = own_processes_from(10, &[root(30, 30)], &map, started(&[(30, 900)]));
        assert_eq!(own, HashSet::from([10]));
        let gone = own_processes_from(10, &[root(30, 30)], &map, |pid| (pid != 30).then_some(1));
        assert_eq!(gone, HashSet::from([10]));
    }

    #[test]
    fn a_declared_root_without_snapshot_is_own_alone() {
        let own = own_processes_from(10, &[root(30, 30)], &ParentMap::new(), started(&[]));
        assert_eq!(own, HashSet::from([10, 30]));
    }

    #[test]
    fn the_running_process_is_own() {
        assert!(own_processes().contains(&std::process::id()));
    }
}

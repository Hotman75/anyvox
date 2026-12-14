//! Process queries: executable path, start time, parent links, and whether
//! a process is still running. Only the limited query right is asked for, which
//! works on other users' and elevated processes too.
#![allow(unsafe_code)]

use std::fmt;

use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::core::PWSTR;

use super::process_tree::ParentMap;

/// Longest executable path read, in UTF-16 units (long paths included).
const MAX_PATH_UNITS: usize = 32_768;

/// An open process, closed when dropped. Stays on the thread that opened it.
pub(crate) struct ProcessHandle {
    handle: HANDLE,
}

impl ProcessHandle {
    /// Opens `pid` to read its path and wait for its end; `None` when it
    /// does not exist (any more) or cannot be opened.
    pub(crate) fn open(pid: u32) -> Option<Self> {
        if pid == 0 {
            return None;
        }
        // SAFETY: plain system call; the handle it returns is owned here and
        // closed once, in Drop.
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                false,
                pid,
            )
        }
        .ok()?;
        Some(Self { handle })
    }

    /// Path of the process executable.
    pub(crate) fn image_path(&self) -> Option<String> {
        let mut buffer = vec![0_u16; MAX_PATH_UNITS];
        let mut len = buffer.len() as u32;
        // SAFETY: `self.handle` is a live process handle; `buffer` is
        // writable for `len` units, and the call writes back the length used.
        unsafe {
            QueryFullProcessImageNameW(
                self.handle,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut len,
            )
        }
        .ok()?;
        let len = (len as usize).min(buffer.len());
        String::from_utf16(&buffer[..len]).ok()
    }

    /// When the process started, in 100 ns units since 1601 (only compared,
    /// never shown).
    pub(crate) fn start_time(&self) -> Option<u64> {
        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        // SAFETY: `self.handle` is a live process handle opened with the
        // limited query right; the four times are writable locals.
        unsafe {
            GetProcessTimes(
                self.handle,
                &mut created,
                &mut exited,
                &mut kernel,
                &mut user,
            )
        }
        .ok()?;
        Some((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
    }

    /// Whether the process has ended (a handle keeps its id from being
    /// reused, so this never sees another process).
    pub(crate) fn has_exited(&self) -> bool {
        // SAFETY: `self.handle` is a live process handle opened with the
        // synchronize right; a zero timeout never blocks.
        unsafe { WaitForSingleObject(self.handle, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        // SAFETY: the handle was opened in `open` and is closed only here.
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

impl fmt::Debug for ProcessHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ProcessHandle")
    }
}

/// Path of the executable of `pid`, if it can be queried.
pub(crate) fn image_path(pid: u32) -> Option<String> {
    ProcessHandle::open(pid)?.image_path()
}

/// When `pid` started, if it can be queried (see
/// [`ProcessHandle::start_time`]).
pub(crate) fn start_time(pid: u32) -> Option<u64> {
    ProcessHandle::open(pid)?.start_time()
}

/// Parent of every running process, from a system snapshot.
pub(crate) fn parent_map() -> Option<ParentMap> {
    // SAFETY: plain system call; the snapshot handle is closed below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.ok()?;
    let mut parents = ParentMap::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: `snapshot` is a live snapshot handle and `entry` a writable
    // entry whose size field is set, as both calls require.
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
    while more {
        parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
    }
    // SAFETY: the snapshot handle is closed once, here.
    let _ = unsafe { CloseHandle(snapshot) };
    Some(parents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_current_process() {
        let own = std::process::id();
        let path = image_path(own).expect("own path");
        let exe = std::env::current_exe().expect("current exe");
        // Windows gives the resolved path; `current_exe` may go through a
        // junction (a build folder moved to another drive).
        let resolved = |p: &std::path::Path| std::fs::canonicalize(p).expect("resolves");
        assert_eq!(
            resolved(std::path::Path::new(&path)),
            resolved(&exe),
            "{path} vs {}",
            exe.display()
        );
        let handle = ProcessHandle::open(own).expect("opens itself");
        assert!(!handle.has_exited());
        assert!(handle.start_time().is_some_and(|t| t > 0));
        let parents = parent_map().expect("snapshot");
        assert!(parents.contains_key(&own));
    }

    #[test]
    fn an_unknown_process_is_none() {
        assert!(ProcessHandle::open(0).is_none());
        // Process ids are multiples of 4: this one never exists.
        assert!(ProcessHandle::open(u32::MAX - 2).is_none());
    }

    #[test]
    fn sees_a_child_exit() {
        let mut child = std::process::Command::new("cmd")
            .args(["/c", "exit"])
            .spawn()
            .expect("spawn");
        let handle = ProcessHandle::open(child.id()).expect("opens the child");
        let _ = child.wait();
        assert!(handle.has_exited());
    }
}

//! Runs a test without administrator rights, even where the tests have them
//! (GitHub's machines): the rights under test leave administrators alone.

#![allow(unsafe_code)]

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    CreateRestrictedToken, ImpersonateLoggedOnUser, LUA_TOKEN, RevertToSelf, TOKEN_ASSIGN_PRIMARY,
    TOKEN_DUPLICATE, TOKEN_IMPERSONATE, TOKEN_QUERY,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// The current thread has no administrator rights until this is dropped.
pub struct WithoutAdmin(());

impl WithoutAdmin {
    pub fn new() -> Self {
        let mut full = HANDLE::default();
        let mut limited = HANDLE::default();
        // SAFETY: both handles are written by the calls before being used, and
        // closed once; Windows keeps its own reference for the thread.
        unsafe {
            OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_IMPERSONATE | TOKEN_ASSIGN_PRIMARY,
                &raw mut full,
            )
            .unwrap();
            let restricted =
                CreateRestrictedToken(full, LUA_TOKEN, None, None, None, &raw mut limited);
            CloseHandle(full).unwrap();
            restricted.unwrap();
            let applied = ImpersonateLoggedOnUser(limited);
            CloseHandle(limited).unwrap();
            applied.unwrap();
        }
        Self(())
    }
}

impl Drop for WithoutAdmin {
    fn drop(&mut self) {
        // SAFETY: no argument; only ends what `new` started on this thread.
        // Going on with the wrong rights would make other tests lie.
        if unsafe { RevertToSelf() }.is_err() {
            std::process::abort();
        }
    }
}

//! Runs a program as administrator, with Windows' permission request.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::path::Path;

use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HWND, WAIT_OBJECT_0};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Threading::{INFINITE, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

use super::{CableError, Owner};

/// Runs `program` in `folder` as administrator and waits for its end.
/// Blocks: never call it from a window's thread.
pub fn run(program: &Path, folder: &Path, owner: Owner) -> Result<(), CableError> {
    // The shell asks for an apartment; a thread of its own leaves the
    // caller's as it was.
    std::thread::scope(|scope| {
        scope
            .spawn(|| in_apartment(|| run_and_wait(program, folder, owner)))
            .join()
            .unwrap_or(Err(CableError::Failed))
    })
}

fn in_apartment(work: impl FnOnce() -> Result<(), CableError>) -> Result<(), CableError> {
    // SAFETY: first COM call of this thread, balanced below.
    let started =
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    if started.is_err() {
        log::warn!("vb-cable: no COM apartment: {started:?}");
        return Err(CableError::Failed);
    }
    let result = work();
    // SAFETY: balances the successful call above, on the same thread.
    unsafe { CoUninitialize() };
    result
}

fn run_and_wait(program: &Path, folder: &Path, owner: Owner) -> Result<(), CableError> {
    let program = HSTRING::from(program);
    let folder = HSTRING::from(folder);
    let mut request = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        hwnd: HWND(owner.unwrap_or_default() as *mut c_void),
        lpVerb: w!("runas"),
        lpFile: PCWSTR(program.as_ptr()),
        lpDirectory: PCWSTR(folder.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: the structure is complete and its strings outlive the call; the
    // owner is only a number, which Windows checks.
    if let Err(error) = unsafe { ShellExecuteExW(&raw mut request) } {
        if error.code() == ERROR_CANCELLED.to_hresult() {
            return Err(CableError::Declined);
        }
        log::warn!("vb-cable: setup program not started: {:?}", error.code());
        return Err(CableError::Failed);
    }
    if request.hProcess.is_invalid() {
        log::warn!("vb-cable: setup program started but not followed");
        return Err(CableError::Failed);
    }
    // SAFETY: the process handle was just given to us and is closed once.
    let ended = unsafe {
        let ended = WaitForSingleObject(request.hProcess, INFINITE);
        let _ = CloseHandle(request.hProcess);
        ended
    };
    if ended == WAIT_OBJECT_0 {
        Ok(())
    } else {
        Err(CableError::Failed)
    }
}

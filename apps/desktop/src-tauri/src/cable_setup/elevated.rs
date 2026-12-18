//! Runs a program as administrator, with Windows' permission request,
//! and tells how it ended.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;

use windows::Win32::Foundation::{ERROR_CANCELLED, HANDLE, HWND, WAIT_OBJECT_0};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

use super::{CableError, Owner};

/// What is known of a program that was started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Followed {
    /// It ended with this exit code; `None` when Windows does not tell it.
    ToItsEnd(Option<u32>),
    /// Windows does not tell when it ends: it may still run.
    Lost,
}

/// Runs `program` with `arguments` in `folder` as administrator and waits for
/// its end. An error means that it was not started.
/// Blocks: never call it from a window's thread.
pub fn run(
    program: &Path,
    arguments: &str,
    folder: &Path,
    owner: Owner,
) -> Result<Followed, CableError> {
    // The shell asks for an apartment; a thread of its own leaves the
    // caller's as it was.
    std::thread::scope(|scope| {
        scope
            .spawn(|| in_apartment(|| start(program, arguments, folder, owner)))
            .join()
            .unwrap_or(Err(CableError::Failed))
    })
    // Out of the apartment, whose thread would have to answer messages.
    .map(|started| started.map_or(Followed::Lost, |program| wait(&program)))
}

fn in_apartment<T>(work: impl FnOnce() -> Result<T, CableError>) -> Result<T, CableError> {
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

/// Returns the started program, unless Windows gives no hold on it.
fn start(
    program: &Path,
    arguments: &str,
    folder: &Path,
    owner: Owner,
) -> Result<Option<OwnedHandle>, CableError> {
    let program = HSTRING::from(program);
    let arguments = HSTRING::from(arguments);
    let folder = HSTRING::from(folder);
    let mut request = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        hwnd: HWND(owner.unwrap_or_default() as *mut c_void),
        lpVerb: w!("runas"),
        lpFile: PCWSTR(program.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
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
        return Ok(None);
    }
    // SAFETY: the process handle was just given to us, its only owner.
    Ok(Some(unsafe {
        OwnedHandle::from_raw_handle(request.hProcess.0)
    }))
}

fn wait(program: &OwnedHandle) -> Followed {
    // SAFETY: the handle is open for the whole call.
    let ended = unsafe { WaitForSingleObject(HANDLE(program.as_raw_handle()), INFINITE) };
    if ended != WAIT_OBJECT_0 {
        log::warn!("vb-cable: setup program no longer followed");
        return Followed::Lost;
    }
    let mut code = 0;
    // SAFETY: same handle, still open; `code` outlives the call.
    let told = unsafe { GetExitCodeProcess(HANDLE(program.as_raw_handle()), &raw mut code) };
    Followed::ToItsEnd(told.is_ok().then_some(code))
}

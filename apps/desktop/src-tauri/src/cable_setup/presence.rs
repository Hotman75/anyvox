//! Whether VB-Cable is on this computer.

#![allow(unsafe_code)]

use anyvox_audio_win::VbCableVirtualMic;
use anyvox_core::ports::virtual_mic::{VirtualMic, VirtualMicStatus};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_WOW64_64KEY, RegCloseKey, RegOpenKeyExW,
};
use windows::core::{PCWSTR, w};

use super::{CableError, Presence};

/// What VB-Cable's setup program adds to the installed applications.
const UNINSTALL_ENTRY: PCWSTR =
    w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\VB:VBCABLE {87459874-1236-4469}");

/// Looks for the cable's devices, then for its entry among the installed
/// applications: run on an installed cable, the setup program offers to
/// remove it, so a cable Windows does not show yet must be told apart.
pub fn presence() -> Result<Presence, CableError> {
    match VbCableVirtualMic::new().status() {
        Ok(VirtualMicStatus::Ready { .. }) => return Ok(Presence::Ready),
        Ok(VirtualMicStatus::Missing) => {}
        Err(code) => {
            log::warn!("vb-cable: devices not read: {code:?}");
            return Err(CableError::Failed);
        }
    }
    Ok(if is_registered()? {
        Presence::Hidden
    } else {
        Presence::Absent
    })
}

fn is_registered() -> Result<bool, CableError> {
    let mut key = HKEY::default();
    // SAFETY: the name is a constant null-terminated string and `key` outlives
    // the call.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            UNINSTALL_ENTRY,
            None,
            KEY_QUERY_VALUE | KEY_WOW64_64KEY,
            &raw mut key,
        )
    };
    if opened == ERROR_SUCCESS {
        // SAFETY: `key` was just opened and is closed once.
        let _ = unsafe { RegCloseKey(key) };
        Ok(true)
    } else if opened == ERROR_FILE_NOT_FOUND {
        Ok(false)
    } else {
        log::warn!("vb-cable: installed applications not read: {}", opened.0);
        Err(CableError::Failed)
    }
}

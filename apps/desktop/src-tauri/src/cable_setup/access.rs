//! Who may touch the unpacked package while its setup program runs.

#![allow(unsafe_code)]

use std::fs::File;
use std::io;
use std::os::windows::io::AsRawHandle;

use windows::Win32::Foundation::{HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
    SetKernelObjectSecurity,
};
use windows::core::{PCWSTR, w};

/// What a file must be opened with for its access to be changed later.
pub const CHANGE_ACCESS: u32 = windows::Win32::Storage::FileSystem::WRITE_DAC.0;

/// Windows (`SY`) and administrators (`BA`) may do anything; the owner
/// (`OW`), so all the user's programs, may only read and run. Without `OW`,
/// an owner could always give the rights back to itself.
const READ_ONLY: PCWSTR = w!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;;0x1200a9;;;OW)");

/// Same for a folder still being filled: files can also be added to it, and
/// only the ones added belong to the owner.
const FILLING: PCWSTR = w!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;;0x1200ab;;;OW)(A;OIIO;FA;;;OW)");

/// The owner may do anything again, deleting included.
const OWNER_ONLY: PCWSTR = w!("D:P(A;OICI;FA;;;OW)");

/// Lets files be added to `folder`, opened with [`CHANGE_ACCESS`], but nobody
/// else prepare a way to change its access later.
pub fn make_fillable(folder: &File) -> io::Result<()> {
    apply(folder, FILLING)
}

/// Leaves the user's programs, this one included, the right to read and run
/// only. `file`, a file or a folder, was opened with [`CHANGE_ACCESS`].
pub fn make_read_only(file: &File) -> io::Result<()> {
    apply(file, READ_ONLY)
}

/// Undoes [`make_read_only`], through the same handle.
pub fn give_back(file: &File) -> io::Result<()> {
    apply(file, OWNER_ONLY)
}

fn apply(file: &File, rights: PCWSTR) -> io::Result<()> {
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: `rights` is a constant null-terminated string; the descriptor
    // allocated by Windows is freed once below. `file` is open for the call.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            rights,
            SDDL_REVISION_1,
            &raw mut descriptor,
            None,
        )?;
        let applied = SetKernelObjectSecurity(
            HANDLE(file.as_raw_handle()),
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            descriptor,
        );
        LocalFree(Some(HLOCAL(descriptor.0)));
        applied?;
    }
    Ok(())
}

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

/// What a folder must be opened with for its access to be changed later.
pub const CHANGE_ACCESS: u32 = windows::Win32::Storage::FileSystem::WRITE_DAC.0;

/// Windows (`SY`) and administrators (`BA`) may do anything; the owner
/// (`OW`), so all the user's programs, may only read and run. Without `OW`,
/// an owner could always give the rights back to itself.
const READ_ONLY: PCWSTR = w!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;;0x1200a9;;;OW)");

/// A folder at its creation: same, except that its access can be changed.
/// Windows grants that right to the handle that creates the folder only if
/// the owner has it (seen on Windows 11: it is dropped without an error).
const NEW: PCWSTR = w!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;;0x1600a9;;;OW)");

/// Same for a folder still being filled: files can also be added to it. Each
/// is read only from birth, except through the handle that created it.
const FILLING: PCWSTR =
    w!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;;0x1200ab;;;OW)(A;OIIO;0x1200a9;;;OW)");

/// The owner may do anything again, deleting included.
const OWNER_ONLY: PCWSTR = w!("D:P(A;OICI;FA;;;OW)");

/// A security descriptor allocated by Windows.
pub struct Descriptor(PSECURITY_DESCRIPTOR);

impl Descriptor {
    /// For a new folder, to be followed at once by [`make_fillable`].
    pub fn new_folder() -> io::Result<Self> {
        Self::parse(NEW)
    }

    fn parse(rights: PCWSTR) -> io::Result<Self> {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `rights` is one of the constant null-terminated strings
        // above; what Windows allocates is freed once, on drop.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                rights,
                SDDL_REVISION_1,
                &raw mut descriptor,
                None,
            )?;
        }
        Ok(Self(descriptor))
    }

    /// Valid as long as `self`.
    pub fn as_raw(&self) -> PSECURITY_DESCRIPTOR {
        self.0
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: allocated by Windows for `parse`, freed only here.
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

/// Lets files be added to `folder`, opened with [`CHANGE_ACCESS`], but nobody
/// else prepare a way to change its access later.
pub fn make_fillable(folder: &File) -> io::Result<()> {
    apply(folder, FILLING)
}

/// Leaves the user's programs, this one included, the right to read and run
/// only. `folder` was opened with [`CHANGE_ACCESS`].
pub fn make_read_only(folder: &File) -> io::Result<()> {
    apply(folder, READ_ONLY)
}

/// Undoes [`make_read_only`], through the same handle.
pub fn give_back(folder: &File) -> io::Result<()> {
    apply(folder, OWNER_ONLY)
}

fn apply(folder: &File, rights: PCWSTR) -> io::Result<()> {
    let descriptor = Descriptor::parse(rights)?;
    // SAFETY: the folder is open and the descriptor alive for the call.
    unsafe {
        SetKernelObjectSecurity(
            HANDLE(folder.as_raw_handle()),
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            descriptor.as_raw(),
        )?;
    }
    Ok(())
}

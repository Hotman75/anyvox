//! Microsoft's Visual C++ libraries, which ONNX Runtime needs. Most
//! computers have them; Anyvox does not ship them.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use windows::Win32::System::SystemInformation::GetSystemDirectoryW;

/// Those ONNX Runtime asks for.
const LIBRARIES: [&str; 4] = [
    "msvcp140.dll",
    "msvcp140_1.dll",
    "vcruntime140.dll",
    "vcruntime140_1.dll",
];

/// Whether all of them are there. When Windows does not say where to look,
/// they are supposed to be: loading the runtime has the last word.
pub fn is_installed() -> bool {
    system_folder().is_none_or(|folder| are_in(&folder))
}

fn are_in(folder: &Path) -> bool {
    LIBRARIES.iter().all(|name| folder.join(name).is_file())
}

#[allow(unsafe_code)]
fn system_folder() -> Option<PathBuf> {
    let mut buffer = [0; 260];
    // SAFETY: the buffer is valid for the whole call, which is given its size.
    let length = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    let path = buffer.get(..length).filter(|path| !path.is_empty())?;
    Some(OsString::from_wide(path).into())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn windows_tells_its_folder() {
        assert!(system_folder().unwrap().join("kernel32.dll").is_file());
    }

    #[test]
    fn every_library_is_needed() {
        let folder = tempfile::tempdir().unwrap();
        for name in LIBRARIES {
            assert!(!are_in(folder.path()));
            fs::write(folder.path().join(name), "").unwrap();
        }
        assert!(are_in(folder.path()));
    }
}

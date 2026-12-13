//! Web browsers, found from the system's browser registrations (the
//! programs offered as the default browser), never from a list of names.
//! All the tabs of a browser share its audio sessions: lowering it lowers
//! every tab.
#![allow(unsafe_code)]

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey,
    RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

use anyvox_core::ports::app_audio::AppId;

use super::identity::app_id_from_path;

/// Where browsers register, per machine and per user (32-bit view too).
const REGISTRATIONS: [(HKEY, &str); 3] = [
    (HKEY_LOCAL_MACHINE, r"SOFTWARE\Clients\StartMenuInternet"),
    (
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\WOW6432Node\Clients\StartMenuInternet",
    ),
    (HKEY_CURRENT_USER, r"SOFTWARE\Clients\StartMenuInternet"),
];

/// Command that opens each registered browser, under its key.
const OPEN_COMMAND: &str = r"shell\open\command";

/// Longest registry key name, in UTF-16 units.
const MAX_KEY_UNITS: usize = 256;

/// Longest command read, in UTF-16 units.
const MAX_COMMAND_UNITS: usize = 4_096;

/// Applications registered as web browsers on this system.
pub(crate) fn registered_browsers() -> Vec<AppId> {
    let mut browsers = Vec::new();
    for (root, path) in REGISTRATIONS {
        for name in subkeys(root, path) {
            let key = format!(r"{path}\{name}\{OPEN_COMMAND}");
            let Some(command) = default_value(root, &key) else {
                continue;
            };
            if let Some(exe) = executable_from_command(&command) {
                let id = app_id_from_path(exe);
                if !browsers.contains(&id) {
                    browsers.push(id);
                }
            }
        }
    }
    browsers
}

/// Executable of a shell command line: the quoted first part, or up to the
/// first `.exe`.
pub(crate) fn executable_from_command(command: &str) -> Option<&str> {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix('"') {
        let end = rest.find('"')?;
        let exe = rest[..end].trim();
        return (!exe.is_empty()).then_some(exe);
    }
    let lower = command.to_ascii_lowercase();
    let end = lower.find(".exe")? + ".exe".len();
    Some(&command[..end])
}

/// Names of the subkeys of `root\path` (none if it does not exist).
fn subkeys(root: HKEY, path: &str) -> Vec<String> {
    let mut key = HKEY::default();
    let path = HSTRING::from(path);
    // SAFETY: `path` outlives the call; `key` receives an open handle on
    // success, closed below.
    let opened = unsafe { RegOpenKeyExW(root, PCWSTR(path.as_ptr()), None, KEY_READ, &mut key) };
    if opened != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut names = Vec::new();
    let mut buffer = [0_u16; MAX_KEY_UNITS];
    for index in 0.. {
        let mut len = buffer.len() as u32;
        // SAFETY: `key` is open; `buffer` is writable for `len` units and
        // the call writes back the length used (without the terminator).
        let status = unsafe {
            RegEnumKeyExW(
                key,
                index,
                Some(PWSTR(buffer.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };
        if status != ERROR_SUCCESS {
            break;
        }
        let len = (len as usize).min(buffer.len());
        if let Ok(name) = String::from_utf16(&buffer[..len]) {
            names.push(name);
        }
    }
    // SAFETY: `key` was opened above and is closed once.
    let _ = unsafe { RegCloseKey(key) };
    names
}

/// Default text value of `root\path` (environment variables expanded).
fn default_value(root: HKEY, path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    let mut buffer = vec![0_u16; MAX_COMMAND_UNITS];
    let mut bytes = (buffer.len() * 2) as u32;
    // SAFETY: `path` outlives the call; `buffer` is writable for `bytes`
    // bytes and the call writes back the size used, terminator included.
    let status = unsafe {
        RegGetValueW(
            root,
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let units = (bytes as usize / 2).min(buffer.len());
    let text = &buffer[..units];
    let end = text.iter().position(|&u| u == 0).unwrap_or(text.len());
    String::from_utf16(&text[..end]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_executable_of_a_command() {
        assert_eq!(
            executable_from_command(r#""C:\Apps\Web Thing\web.exe" --single-argument %1"#),
            Some(r"C:\Apps\Web Thing\web.exe")
        );
        assert_eq!(
            executable_from_command(r"C:\Apps\web.EXE -url %1"),
            Some(r"C:\Apps\web.EXE")
        );
        assert_eq!(executable_from_command(r#""""#), None);
        assert_eq!(executable_from_command("no program here"), None);
    }

    #[test]
    fn listing_browsers_never_fails() {
        // Whatever is installed, the list is read without error, without
        // repeats.
        let browsers = registered_browsers();
        let unique: std::collections::HashSet<_> = browsers.iter().collect();
        assert_eq!(unique.len(), browsers.len());
    }
}

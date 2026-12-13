//! Stable identity of an application: derived from the path of its
//! executable, so it survives restarts (new process ids) and is the same on
//! every playback endpoint. No application is ever named in code.

use anyvox_core::ports::app_audio::AppId;

/// Separator between the endpoint part and the process part of a session
/// identifier, as observed (J0-8): `{endpoint}|{process image}%b{…}`.
const SESSION_PROCESS_SEPARATOR: char = '|';

/// Marker that ends the process image part of a session identifier.
const SESSION_IMAGE_END: &str = "%b";

/// Identifier of the application whose executable is `path`.
///
/// Windows paths are case-insensitive and accept both slashes: the
/// identifier is lowercased and uses backslashes only, so two spellings of
/// one executable give one application.
pub(crate) fn app_id_from_path(path: &str) -> AppId {
    let normalized: String = path
        .trim()
        .chars()
        .map(|c| if c == '/' { '\\' } else { c })
        .flat_map(char::to_lowercase)
        .collect();
    AppId::new(normalized)
}

/// Identifier of the running program itself (left out of the list: Anyvox
/// plays the translation and must never capture itself).
pub(crate) fn own_app_id() -> Option<AppId> {
    let exe = std::env::current_exe().ok()?;
    Some(app_id_from_path(&exe.to_string_lossy()))
}

/// Name to show for the executable at `path`: its file name without the
/// extension, in its own case. Falls back to the whole path when it has no
/// file name.
pub(crate) fn display_name_from_path(path: &str) -> String {
    let trimmed = path.trim().trim_end_matches(['\\', '/']);
    let file = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    let stem = match file.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => file,
    };
    if stem.is_empty() {
        trimmed.to_owned()
    } else {
        stem.to_owned()
    }
}

/// The executable path held in a session identifier, when the process
/// itself cannot be queried. The format is not documented: `None` when it
/// does not look as observed.
pub(crate) fn path_from_session_identifier(identifier: &str) -> Option<&str> {
    let (_, process) = identifier.split_once(SESSION_PROCESS_SEPARATOR)?;
    let image = match process.find(SESSION_IMAGE_END) {
        Some(end) => &process[..end],
        None => process,
    };
    let image = image.trim();
    // A real image path names a file inside a folder.
    (image.contains('\\') && !image.ends_with('\\')).then_some(image)
}

/// Whether two paths name files of the same name (a session identifier
/// holds a device path, the process a drive path).
pub(crate) fn same_file_name(a: &str, b: &str) -> bool {
    let name = |path: &str| {
        path.rsplit(['\\', '/'])
            .next()
            .unwrap_or(path)
            .to_lowercase()
    };
    name(a) == name(b)
}

/// A session display name worth showing: set by the application and not an
/// indirect resource string (`@dll,-id`), which would need resolving.
pub(crate) fn usable_session_name(name: &str) -> Option<&str> {
    let name = name.trim();
    (!name.is_empty() && !name.starts_with('@')).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_executable_gives_the_same_id_whatever_the_spelling() {
        let a = app_id_from_path(r"C:\Program Files\Some App\App.exe");
        let b = app_id_from_path("c:/program files/some app/APP.EXE");
        assert_eq!(a, b);
        assert_eq!(a.as_str(), r"c:\program files\some app\app.exe");
    }

    #[test]
    fn two_executables_give_two_ids() {
        assert_ne!(
            app_id_from_path(r"C:\Apps\One\player.exe"),
            app_id_from_path(r"C:\Apps\Two\player.exe")
        );
    }

    #[test]
    fn the_display_name_is_the_file_stem() {
        assert_eq!(
            display_name_from_path(r"C:\Apps\My Player.exe"),
            "My Player"
        );
        assert_eq!(display_name_from_path(r"C:\Apps\tool"), "tool");
        assert_eq!(
            display_name_from_path(r"C:\Apps\archive.tar.exe"),
            "archive.tar"
        );
        assert_eq!(display_name_from_path(r"C:\Apps\.hidden"), ".hidden");
        assert_eq!(display_name_from_path("player.exe"), "player");
    }

    #[test]
    fn reads_the_image_out_of_a_session_identifier() {
        let identifier = r"{0.0.0.00000000}.{73204ca4-0000}|\Device\HarddiskVolume3\Apps\player.exe%b{00000000-0000-0000-0000-000000000000}";
        assert_eq!(
            path_from_session_identifier(identifier),
            Some(r"\Device\HarddiskVolume3\Apps\player.exe")
        );
        assert_eq!(path_from_session_identifier("no separator"), None);
        assert_eq!(path_from_session_identifier("{x}|#%b{y}"), None);
    }

    #[test]
    fn indirect_and_empty_session_names_are_not_shown() {
        assert_eq!(usable_session_name("  Music  "), Some("Music"));
        assert_eq!(usable_session_name(""), None);
        assert_eq!(
            usable_session_name(r"@%SystemRoot%\System32\AudioSrv.Dll,-202"),
            None
        );
    }
}

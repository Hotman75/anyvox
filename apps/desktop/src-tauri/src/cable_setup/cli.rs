//! What Anyvox's installer asks of the program it just installed (see
//! `installer/vb-cable.nsh`), instead of doing it a second way itself. No
//! window, engine nor log file: only an exit code.

use super::{CableSetup, Owner, Presence};

/// Exits with [`DONE`] when the cable is missing and can be installed.
const NEEDED: &str = "--vb-cable-needed";

/// Installs the cable; followed by the handle of the installer's window.
const INSTALL: &str = "--vb-cable-install";

/// Yes, or installed.
const DONE: i32 = 0;
/// No, refused or failed: the installer goes on either way.
const NOT_DONE: i32 = 1;

/// Answers the installer: the exit code, or `None` for a normal start.
pub fn answer(
    mut args: impl Iterator<Item = String>,
    setup: impl FnOnce() -> CableSetup,
) -> Option<i32> {
    let done = match args.next()?.as_str() {
        NEEDED => {
            let setup = setup();
            setup.is_shipped() && setup.presence() == Ok(Presence::Absent)
        }
        INSTALL => {
            let owner: Owner = args.next().and_then(|handle| handle.parse().ok());
            setup().install(owner, || false).is_ok()
        }
        _ => return None,
    };
    Some(if done { DONE } else { NOT_DONE })
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::cable_setup::{CableError, System};

    struct Fake {
        presence: Presence,
        owners: Arc<Mutex<Vec<Owner>>>,
    }

    impl System for Fake {
        fn presence(&self) -> Result<Presence, CableError> {
            Ok(self.presence)
        }

        fn run_setup(&self, _: &Path, owner: Owner) -> Result<(), CableError> {
            self.owners.lock().unwrap().push(owner);
            Err(CableError::Declined)
        }
    }

    fn ask(args: &[&str], presence: Presence, package: PathBuf) -> (Option<i32>, Vec<Owner>) {
        let owners = Arc::new(Mutex::new(Vec::new()));
        let system = Fake {
            presence,
            owners: Arc::clone(&owners),
        };
        let code = answer(args.iter().map(|arg| (*arg).to_owned()), || {
            CableSetup::new(Some(package), Box::new(system))
        });
        let owners = owners.lock().unwrap().clone();
        (code, owners)
    }

    #[test]
    fn a_normal_start_is_left_alone() {
        for args in [&[][..], &["--other"][..]] {
            assert_eq!(ask(args, Presence::Absent, PathBuf::new()).0, None);
        }
    }

    #[test]
    fn needed_only_when_missing_and_shipped() {
        let folder = tempfile::tempdir().unwrap();
        let package = folder.path().join("package.zip");
        let needed = |presence| ask(&[NEEDED], presence, package.clone()).0;
        assert_eq!(needed(Presence::Absent), Some(NOT_DONE));
        std::fs::write(&package, "zip").unwrap();
        assert_eq!(needed(Presence::Absent), Some(DONE));
        assert_eq!(needed(Presence::Hidden), Some(NOT_DONE));
        assert_eq!(needed(Presence::Ready), Some(NOT_DONE));
    }

    #[test]
    fn installs_over_the_installer_window() {
        let asked = ask(&[INSTALL, "1234"], Presence::Absent, PathBuf::new());
        assert_eq!(asked, (Some(NOT_DONE), vec![Some(1234)]));
        let present = ask(&[INSTALL], Presence::Ready, PathBuf::new());
        assert_eq!(present, (Some(DONE), vec![]));
    }
}

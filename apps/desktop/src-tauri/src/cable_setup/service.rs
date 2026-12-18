//! The set-up itself: when it may run, one at a time, and what came of it.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use super::elevated::Followed;
use super::package::read_verified;
use super::unpacked::Unpacked;
use super::{CableError, Owner, elevated, presence};

/// Whether the cable is on this computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// Its devices are there.
    Ready,
    /// Installed, but Windows does not show its devices: it waits for a
    /// restart, or the user turned them off.
    Hidden,
    /// Not installed.
    Absent,
}

/// Options of VB-Audio's setup program, given by its author: install without
/// showing its window. Windows' permission request stays.
const INSTALL_SILENTLY: &str = "-h -i -H";

/// What the set-up asks of Windows; replaced in tests.
pub trait System: Send + Sync {
    /// Whether the cable is there.
    fn presence(&self) -> Result<Presence, CableError>;
    /// Installs the cable with VB-Audio's setup program, from `package`, and
    /// waits for its end.
    fn run_setup(&self, package: &Path, owner: Owner) -> Result<(), CableError>;
}

/// The real Windows.
#[derive(Debug)]
pub struct Windows;

impl System for Windows {
    fn presence(&self) -> Result<Presence, CableError> {
        presence::presence()
    }

    fn run_setup(&self, package: &Path, owner: Owner) -> Result<(), CableError> {
        let unpacked = Unpacked::new(&read_verified(package)?)?;
        match elevated::run(
            &unpacked.program(),
            INSTALL_SILENTLY,
            unpacked.folder(),
            owner,
        )? {
            Followed::ToItsEnd(code) => outcome(code),
            Followed::Lost => {
                // It may still load files from there, as administrator: the
                // folder stays locked, at the cost of being left behind.
                std::mem::forget(unpacked);
                Err(CableError::Failed)
            }
        }
    }
}

/// What the exit code of the setup program means: anything but 0 is a failure.
fn outcome(code: Option<u32>) -> Result<(), CableError> {
    match code {
        Some(0) => Ok(()),
        Some(code) => {
            log::warn!("vb-cable: setup program failed ({code:#x})");
            Err(CableError::Failed)
        }
        // Whether the cable is there will tell.
        None => {
            log::warn!("vb-cable: exit code of the setup program unknown");
            Ok(())
        }
    }
}

/// Installs the cable when asked.
pub struct CableSetup {
    package: Option<PathBuf>,
    system: Box<dyn System>,
    running: AtomicBool,
}

impl CableSetup {
    /// A set-up from `package`, which may not exist.
    pub fn new(package: Option<PathBuf>, system: Box<dyn System>) -> Self {
        Self {
            package,
            system,
            running: AtomicBool::new(false),
        }
    }

    /// Whether this copy of Anyvox was shipped with the package.
    pub fn is_shipped(&self) -> bool {
        self.package.as_deref().is_some_and(Path::is_file)
    }

    /// Whether the setup program runs, or is about to.
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Whether the cable is there.
    pub fn presence(&self) -> Result<Presence, CableError> {
        self.system.presence()
    }

    /// Runs VB-Audio's setup program and tells where the cable stands. Does
    /// nothing when it is installed already, whatever its version: that
    /// cable is the user's. Blocks until the program ends.
    ///
    /// `closing` tells whether Anyvox is about to close by itself, for an
    /// update; asked once [`Self::is_running`] is true, so that of the two
    /// at least one sees the other.
    pub fn install(
        &self,
        owner: Owner,
        closing: impl FnOnce() -> bool,
    ) -> Result<Presence, CableError> {
        let _turn = Turn::take(&self.running)?;
        if closing() {
            return Err(CableError::Closing);
        }
        let before = self.system.presence()?;
        if before != Presence::Absent {
            return Ok(before);
        }
        let package = self.package.as_deref().ok_or(CableError::NotShipped)?;
        log::info!("vb-cable: setup program asked for");
        self.system.run_setup(package, owner)?;
        match self.system.presence()? {
            Presence::Absent => Err(CableError::NotInstalled),
            after => {
                log::info!("vb-cable: installed ({after:?})");
                Ok(after)
            }
        }
    }
}

impl fmt::Debug for CableSetup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CableSetup")
            .field("running", &self.running)
            .finish_non_exhaustive()
    }
}

/// The right to run the setup program, given back when dropped.
struct Turn<'a>(&'a AtomicBool);

impl<'a> Turn<'a> {
    fn take(running: &'a AtomicBool) -> Result<Self, CableError> {
        if running.swap(true, Ordering::SeqCst) {
            Err(CableError::Busy)
        } else {
            Ok(Self(running))
        }
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A Windows where the setup program leaves the cable as told.
    struct Fake {
        presence: Mutex<Presence>,
        outcome: Result<Presence, CableError>,
        runs: Arc<Mutex<u32>>,
    }

    impl System for Fake {
        fn presence(&self) -> Result<Presence, CableError> {
            Ok(*self.presence.lock().unwrap())
        }

        fn run_setup(&self, _: &Path, _: Owner) -> Result<(), CableError> {
            *self.runs.lock().unwrap() += 1;
            *self.presence.lock().unwrap() = self.outcome?;
            Ok(())
        }
    }

    fn setup(
        before: Presence,
        outcome: Result<Presence, CableError>,
    ) -> (CableSetup, Arc<Mutex<u32>>) {
        let runs = Arc::new(Mutex::new(0));
        let system = Fake {
            presence: Mutex::new(before),
            outcome,
            runs: Arc::clone(&runs),
        };
        let setup = CableSetup::new(Some("package.zip".into()), Box::new(system));
        (setup, runs)
    }

    #[test]
    fn never_runs_on_an_installed_cable() {
        for before in [Presence::Ready, Presence::Hidden] {
            let (setup, runs) = setup(before, Ok(Presence::Absent));
            assert_eq!(setup.install(None, || false), Ok(before));
            assert_eq!(*runs.lock().unwrap(), 0);
        }
    }

    #[test]
    fn tells_what_came_of_it() {
        let (installed, _) = setup(Presence::Absent, Ok(Presence::Hidden));
        assert_eq!(installed.install(None, || false), Ok(Presence::Hidden));
        let (closed, _) = setup(Presence::Absent, Ok(Presence::Absent));
        assert_eq!(
            closed.install(None, || false),
            Err(CableError::NotInstalled)
        );
    }

    #[test]
    fn any_exit_code_but_zero_is_a_failure() {
        assert_eq!(outcome(Some(0)), Ok(()));
        assert_eq!(outcome(None), Ok(()));
        for code in [1, u32::MAX] {
            assert_eq!(outcome(Some(code)), Err(CableError::Failed));
        }
    }

    #[test]
    fn can_be_asked_again_after_a_refusal() {
        let (setup, runs) = setup(Presence::Absent, Err(CableError::Declined));
        for _ in 0..2 {
            assert_eq!(setup.install(None, || false), Err(CableError::Declined));
        }
        assert_eq!(*runs.lock().unwrap(), 2);
    }

    #[test]
    fn a_copy_without_the_package_says_so() {
        let folder = tempfile::tempdir().unwrap();
        let package = folder.path().join("package.zip");
        let system = || {
            Box::new(Fake {
                presence: Mutex::new(Presence::Absent),
                outcome: Ok(Presence::Hidden),
                runs: Arc::default(),
            })
        };
        assert!(!CableSetup::new(Some(package.clone()), system()).is_shipped());
        std::fs::write(&package, "zip").unwrap();
        assert!(CableSetup::new(Some(package), system()).is_shipped());
        let without = CableSetup::new(None, system());
        assert!(!without.is_shipped());
        assert_eq!(without.install(None, || false), Err(CableError::NotShipped));
    }

    /// A setup program that runs until told to end.
    struct Waiting {
        started: Sender<()>,
        end: Mutex<Receiver<()>>,
    }

    impl System for Waiting {
        fn presence(&self) -> Result<Presence, CableError> {
            Ok(Presence::Absent)
        }

        fn run_setup(&self, _: &Path, _: Owner) -> Result<(), CableError> {
            self.started.send(()).unwrap();
            self.end.lock().unwrap().recv().unwrap();
            Ok(())
        }
    }

    #[test]
    fn never_starts_while_an_update_closes_anyvox() {
        let (setup, runs) = setup(Presence::Absent, Ok(Presence::Ready));
        let closing = || setup.is_running();
        assert_eq!(setup.install(None, closing), Err(CableError::Closing));
        assert_eq!(*runs.lock().unwrap(), 0);
        assert_eq!(setup.install(None, || false), Ok(Presence::Ready));
    }

    #[test]
    fn runs_one_at_a_time() {
        let (started, has_started) = channel();
        let (end, ended) = channel();
        let setup = CableSetup::new(
            Some("package.zip".into()),
            Box::new(Waiting {
                started,
                end: Mutex::new(ended),
            }),
        );
        std::thread::scope(|scope| {
            let first = scope.spawn(|| setup.install(None, || false));
            has_started.recv().unwrap();
            assert_eq!(setup.install(None, || false), Err(CableError::Busy));
            assert!(setup.is_running());
            end.send(()).unwrap();
            assert_eq!(first.join().unwrap(), Err(CableError::NotInstalled));
            assert!(!setup.is_running());
        });
    }
}

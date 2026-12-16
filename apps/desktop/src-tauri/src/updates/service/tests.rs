use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use super::*;

#[derive(Clone)]
struct FakeOffer {
    version: &'static str,
    download: Result<(), UpdateError>,
    /// Run halfway through the download.
    halfway: Arc<dyn Fn() + Send + Sync>,
    installed: Arc<AtomicBool>,
}

impl FakeOffer {
    fn new(version: &'static str) -> Self {
        Self {
            version,
            download: Ok(()),
            halfway: Arc::new(|| ()),
            installed: Arc::default(),
        }
    }
}

impl Offer for FakeOffer {
    fn version(&self) -> &str {
        self.version
    }

    fn download(&self, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<Vec<u8>, UpdateError> {
        progress(100, Some(200));
        progress(101, Some(200));
        (self.halfway)();
        progress(200, Some(200));
        self.download.map(|()| b"installer".to_vec())
    }

    fn install(&self, installer: Vec<u8>) -> Result<(), UpdateError> {
        assert_eq!(installer, b"installer");
        self.installed.store(true, Ordering::Release);
        Ok(())
    }
}

type Answer = Result<Option<FakeOffer>, UpdateError>;

struct FakeSource(Arc<Mutex<Answer>>);

impl UpdateSource for FakeSource {
    fn check(&self) -> Result<Option<Arc<dyn Offer>>, UpdateError> {
        let answer = self.0.lock().unwrap().clone()?;
        Ok(answer.map(|offer| Arc::new(offer) as Arc<dyn Offer>))
    }
}

struct Rig {
    service: Arc<UpdateService>,
    answer: Arc<Mutex<Answer>>,
    blocked: Arc<AtomicBool>,
    changes: Receiver<UpdateStatus>,
}

impl Rig {
    fn new(answer: Answer) -> Self {
        Self::blocked_by(Arc::default(), answer)
    }

    fn blocked_by(blocked: Arc<AtomicBool>, answer: Answer) -> Self {
        let answer = Arc::new(Mutex::new(answer));
        let (sender, changes) = mpsc::channel();
        let guard = Arc::clone(&blocked);
        let service = UpdateService::new(
            true,
            FakeSource(Arc::clone(&answer)),
            move || guard.load(Ordering::Acquire),
            move |status: &UpdateStatus| {
                let _ = sender.send(status.clone());
            },
        );
        Self {
            service: Arc::new(service),
            answer,
            blocked,
            changes,
        }
    }

    /// Looks `offer` up.
    fn offering(offer: FakeOffer) -> Self {
        Self::new(Ok(Some(offer))).looked_up()
    }

    fn looked_up(self) -> Self {
        self.service.check().unwrap();
        assert_eq!(self.next().stage, UpdateStage::Available);
        self
    }

    fn next(&self) -> UpdateStatus {
        self.changes
            .recv_timeout(Duration::from_secs(5))
            .expect("a change")
    }

    /// Follows the changes until the offer is back, and its error.
    fn failure(&self) -> Option<UpdateError> {
        loop {
            let status = self.next();
            if status.stage == UpdateStage::Available {
                return status.error;
            }
        }
    }
}

#[test]
fn nothing_newer_changes_nothing() {
    let rig = Rig::new(Ok(None));
    rig.service.check().unwrap();
    assert_eq!(rig.service.status().stage, UpdateStage::None);
    assert!(rig.changes.try_recv().is_err());
    assert_eq!(rig.service.install(), Err(UpdateError::NoOffer));
}

#[test]
fn looking_never_installs() {
    let offer = FakeOffer::new("0.2.0");
    let installed = Arc::clone(&offer.installed);
    let rig = Rig::offering(offer);
    rig.service.check().unwrap();
    assert_eq!(rig.service.status().version.as_deref(), Some("0.2.0"));
    assert!(!installed.load(Ordering::Acquire));
}

#[test]
fn a_click_downloads_then_installs() {
    let offer = FakeOffer::new("0.2.0");
    let installed = Arc::clone(&offer.installed);
    let rig = Rig::offering(offer);
    rig.service.install().unwrap();
    let steps: Vec<_> = (0..4)
        .map(|_| rig.next())
        .map(|status| (status.stage, status.progress))
        .collect();
    assert_eq!(
        steps,
        [
            (UpdateStage::Downloading, None),
            (UpdateStage::Downloading, Some(50)),
            (UpdateStage::Downloading, Some(100)),
            (UpdateStage::Installing, None),
        ]
    );
    for _ in 0..500 {
        if installed.load(Ordering::Acquire) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(installed.load(Ordering::Acquire));
    assert_eq!(rig.service.install(), Err(UpdateError::Busy));
    assert_eq!(rig.service.check(), Err(UpdateError::Busy));
}

#[test]
fn blocked_nothing_is_downloaded() {
    let rig = Rig::offering(FakeOffer::new("0.2.0"));
    rig.blocked.store(true, Ordering::Release);
    assert_eq!(rig.service.install(), Err(UpdateError::Blocked));
    assert_eq!(rig.service.status().stage, UpdateStage::Available);
    assert!(rig.changes.try_recv().is_err());
}

#[test]
fn a_translation_started_during_the_download_stops_the_installation() {
    let blocked = Arc::new(AtomicBool::new(false));
    let start = Arc::clone(&blocked);
    let mut offer = FakeOffer::new("0.2.0");
    offer.halfway = Arc::new(move || start.store(true, Ordering::Release));
    let installed = Arc::clone(&offer.installed);
    let rig = Rig::blocked_by(blocked, Ok(Some(offer))).looked_up();
    rig.service.install().unwrap();
    assert_eq!(rig.failure(), Some(UpdateError::Blocked));
    assert!(!installed.load(Ordering::Acquire));
}

#[test]
fn a_failure_keeps_the_offer_and_can_be_tried_again() {
    let mut offer = FakeOffer::new("0.2.0");
    offer.download = Err(UpdateError::Untrusted);
    let installed = Arc::clone(&offer.installed);
    let rig = Rig::offering(offer);
    rig.service.install().unwrap();
    assert_eq!(rig.failure(), Some(UpdateError::Untrusted));
    rig.service.install().unwrap();
    assert_eq!(rig.next().error, None);
    assert_eq!(rig.failure(), Some(UpdateError::Untrusted));
    assert!(!installed.load(Ordering::Acquire));
}

#[test]
fn put_off_until_a_newer_version() {
    let rig = Rig::offering(FakeOffer::new("0.2.0"));
    rig.service.postpone();
    assert!(rig.next().postponed);
    rig.service.check().unwrap();
    assert!(rig.service.status().postponed, "same version");
    *rig.answer.lock().unwrap() = Ok(Some(FakeOffer::new("0.3.0")));
    rig.service.check().unwrap();
    let status = rig.next();
    assert_eq!(status.version.as_deref(), Some("0.3.0"));
    assert!(!status.postponed);
}

#[test]
fn an_unreachable_server_keeps_the_offer_and_a_withdrawn_one_goes() {
    let rig = Rig::offering(FakeOffer::new("0.2.0"));
    *rig.answer.lock().unwrap() = Err(UpdateError::Unreachable);
    assert_eq!(rig.service.check(), Err(UpdateError::Unreachable));
    assert_eq!(rig.service.status().stage, UpdateStage::Available);
    *rig.answer.lock().unwrap() = Ok(None);
    rig.service.check().unwrap();
    assert_eq!(rig.next().stage, UpdateStage::None);
    assert_eq!(rig.service.install(), Err(UpdateError::NoOffer));
}

#[test]
fn percentages_stay_within_bounds() {
    assert_eq!(percent(0, 10), Some(0));
    assert_eq!(percent(15, 10), Some(100));
    assert_eq!(percent(1, 0), None);
}

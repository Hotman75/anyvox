use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use super::*;

const SIZE: Option<u64> = Some(200);

struct Rig {
    service: Arc<SeparationSetup>,
    told: Receiver<SetupStatus>,
    ready: Arc<AtomicBool>,
}

impl Rig {
    fn new(
        size: Option<u64>,
        has_visual_cpp: fn() -> bool,
        fetch: impl Fn(&mut dyn Watch) -> Result<(), InstallError> + Send + Sync + 'static,
    ) -> Self {
        let (tell, told) = mpsc::channel();
        let ready = Arc::new(AtomicBool::new(false));
        let on_ready = Arc::clone(&ready);
        let service = SeparationSetup::new(
            move || size,
            has_visual_cpp,
            fetch,
            move || on_ready.store(true, Ordering::Release),
            move |status| tell.send(*status).unwrap(),
        );
        Self {
            service: Arc::new(service),
            told,
            ready,
        }
    }

    /// Every status until the download ends.
    fn until_the_end(&self) -> Vec<SetupStatus> {
        let mut told = Vec::new();
        loop {
            let status = self.told.recv_timeout(Duration::from_secs(5)).unwrap();
            told.push(status);
            if status.progress.is_none() {
                return told;
            }
        }
    }

    fn is_ready(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }
}

#[test]
fn each_percent_is_told_once_then_the_option_is_ready() {
    let rig = Rig::new(
        SIZE,
        || true,
        |watch| {
            for done in [0, 100, 101, 200] {
                watch.progress(done, 200);
            }
            Ok(())
        },
    );
    rig.service.install().unwrap();
    let told = rig.until_the_end();
    let percents: Vec<_> = told.iter().map(|status| status.progress).collect();
    assert_eq!(percents, [Some(0), Some(50), Some(100), None]);
    assert_eq!(told.last().unwrap().error, None);
    assert!(rig.is_ready());
}

#[test]
fn a_failure_is_told_and_can_be_tried_again() {
    let rig = Rig::new(SIZE, || true, |_| Err(InstallError::Untrusted));
    for _ in 0..2 {
        rig.service.install().unwrap();
        let end = *rig.until_the_end().last().unwrap();
        assert_eq!(end.error, Some(SeparationSetupError::Untrusted));
    }
    assert!(!rig.is_ready());
}

#[test]
fn one_download_at_a_time_and_giving_up_is_no_error() {
    let rig = Rig::new(
        SIZE,
        || true,
        |watch| {
            while !watch.is_cancelled() {
                thread::yield_now();
            }
            Err(InstallError::Cancelled)
        },
    );
    rig.service.install().unwrap();
    assert_eq!(rig.service.install(), Err(SeparationSetupError::Busy));
    rig.service.cancel();
    assert_eq!(rig.until_the_end().last().unwrap().error, None);
    assert!(!rig.is_ready());
}

#[test]
fn nothing_is_downloaded_without_the_libraries_it_needs() {
    let rig = Rig::new(SIZE, || false, |_| unreachable!());
    rig.service.install().unwrap();
    let error = rig.service.status().error;
    assert_eq!(error, Some(SeparationSetupError::NeedsVisualCpp));
}

#[test]
fn files_not_published_are_not_offered() {
    let rig = Rig::new(None, || true, |_| unreachable!());
    assert_eq!(rig.service.install(), Err(SeparationSetupError::NotOffered));
}

#[test]
fn the_option_stays_off_once_the_other_is_chosen_until_asked_again() {
    let rig = Rig::new(SIZE, || true, |_| Ok(()));
    assert!(!rig.service.is_wanted());
    rig.service.install().unwrap();
    rig.until_the_end();
    assert!(rig.service.is_wanted());
    rig.service.leave_off();
    assert!(!rig.service.is_wanted());
    rig.service.install().unwrap();
    rig.until_the_end();
    assert!(rig.service.is_wanted());
}

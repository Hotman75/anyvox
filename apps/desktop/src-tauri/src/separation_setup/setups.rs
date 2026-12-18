//! The downloads of both options, never at the same time: they share a file.

use std::sync::{Arc, Mutex, PoisonError};

use super::{SeparationSetup, SeparationSetupError, VoiceOption};

/// One download per option.
#[derive(Debug)]
pub struct VoiceSetups {
    separate_voices: Arc<SeparationSetup>,
    voice_per_person: Arc<SeparationSetup>,
    /// Held while a download starts, so that two never do together.
    starting: Mutex<()>,
}

impl VoiceSetups {
    /// The downloads of each option.
    pub fn new(separate_voices: SeparationSetup, voice_per_person: SeparationSetup) -> Self {
        Self {
            separate_voices: Arc::new(separate_voices),
            voice_per_person: Arc::new(voice_per_person),
            starting: Mutex::default(),
        }
    }

    /// The download of `option`.
    pub fn of(&self, option: VoiceOption) -> &Arc<SeparationSetup> {
        match option {
            VoiceOption::SeparateVoices => &self.separate_voices,
            VoiceOption::VoicePerPerson => &self.voice_per_person,
        }
    }

    /// Starts the download of `option`, unless the other one is under way.
    pub fn install(&self, option: VoiceOption) -> Result<(), SeparationSetupError> {
        let _starting = self.starting.lock().unwrap_or_else(PoisonError::into_inner);
        if self.of(option.other()).status().progress.is_some() {
            return Err(SeparationSetupError::Busy);
        }
        self.of(option).install()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use anyvox_separation::install::InstallError;

    use super::*;

    #[test]
    fn the_two_downloads_never_run_together() {
        let (tell, told) = mpsc::channel();
        let (tell_ready, ready) = mpsc::channel();
        let setups = VoiceSetups::new(
            SeparationSetup::new(
                || Some(1),
                || true,
                |watch| {
                    while !watch.is_cancelled() {
                        thread::yield_now();
                    }
                    Err(InstallError::Cancelled)
                },
                || {},
                move |status| tell.send(status.progress).unwrap(),
            ),
            SeparationSetup::new(
                || Some(1),
                || true,
                |_| Ok(()),
                move || tell_ready.send(()).unwrap(),
                |_| {},
            ),
        );
        let wait = Duration::from_secs(5);
        setups.install(VoiceOption::SeparateVoices).unwrap();
        assert_eq!(told.recv_timeout(wait), Ok(Some(0)));
        assert_eq!(
            setups.install(VoiceOption::VoicePerPerson),
            Err(SeparationSetupError::Busy)
        );
        setups.of(VoiceOption::SeparateVoices).cancel();
        assert_eq!(told.recv_timeout(wait), Ok(None));
        setups.install(VoiceOption::VoicePerPerson).unwrap();
        assert_eq!(ready.recv_timeout(wait), Ok(()));
    }
}

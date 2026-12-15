//! The sentences the previews say, asked of the service once each.

use std::fmt;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyvox_core::config::voices::VoiceName;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::voice_preview::VoicePreview;

use super::sound_cache::SoundCache;

/// Requests under way at most: one no longer wanted does not hold up the
/// next, but quick presses never pile requests up.
const MAX_ASKED: usize = 3;

/// Time between two looks at whether a wait is still wanted.
const POLL: Duration = Duration::from_millis(20);

/// A voice and the language of its sentence.
type Key = (VoiceName, String);

#[derive(Default)]
struct State {
    kept: SoundCache,
    /// Being asked of the service.
    asked: Vec<Key>,
}

/// Speaks the sentences and keeps the latest ones.
pub struct Sounds {
    speaker: Arc<dyn VoicePreview>,
    state: Mutex<State>,
    answered: Condvar,
}

impl Sounds {
    /// Sentences spoken by `speaker`.
    pub fn new(speaker: Arc<dyn VoicePreview>) -> Self {
        Self {
            speaker,
            state: Mutex::default(),
            answered: Condvar::new(),
        }
    }

    /// `sentence`, in `language`, said by `voice`; from memory when already
    /// heard. Blocking. `None` once `over` says nobody waits for it: nothing
    /// is asked then. The answer to a request already sent is kept anyway.
    pub fn get(
        &self,
        voice: &VoiceName,
        language: &str,
        sentence: &str,
        over: &dyn Fn() -> bool,
    ) -> Result<Option<Arc<[i16]>>, ErrorCode> {
        let key = (voice.clone(), language.to_owned());
        let mut state = self.lock();
        loop {
            if over() {
                return Ok(None);
            }
            if let Some(sound) = state.kept.get(voice, language) {
                return Ok(Some(sound));
            }
            if !state.asked.contains(&key) && state.asked.len() < MAX_ASKED {
                break;
            }
            state = self
                .answered
                .wait_timeout(state, POLL)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        state.asked.push(key.clone());
        drop(state);
        let _asked = Asked {
            sounds: self,
            key: &key,
        };
        match self.speaker.speak(voice, sentence) {
            Ok(samples) => {
                let sound: Arc<[i16]> = samples.into();
                self.lock()
                    .kept
                    .insert(voice.clone(), language.to_owned(), Arc::clone(&sound));
                Ok(Some(sound))
            }
            Err(_) if over() => Ok(None),
            Err(code) => Err(code),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for Sounds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sounds").finish_non_exhaustive()
    }
}

/// A request under way; forgotten when dropped, whatever its end.
struct Asked<'a> {
    sounds: &'a Sounds,
    key: &'a Key,
}

impl Drop for Asked<'_> {
    fn drop(&mut self) {
        self.sounds.lock().asked.retain(|key| key != self.key);
        self.sounds.answered.notify_all();
    }
}

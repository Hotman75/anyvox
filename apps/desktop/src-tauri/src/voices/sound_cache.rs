//! Sentences already spoken, kept in memory only: hearing a voice again
//! costs nothing.

use std::collections::VecDeque;
use std::sync::Arc;

use anyvox_core::config::voices::VoiceName;

/// Sentences kept; a few seconds each, about 200 kB.
const CAPACITY: usize = 32;

/// One entry: the voice, the language of its sentence and the sound.
type Entry = (VoiceName, String, Arc<[i16]>);

/// The last sentences spoken, oldest first.
#[derive(Default)]
pub struct SoundCache(VecDeque<Entry>);

impl SoundCache {
    /// The sentence `voice` said in `language`, if kept.
    pub fn get(&self, voice: &VoiceName, language: &str) -> Option<Arc<[i16]>> {
        self.0
            .iter()
            .find(|(v, l, _)| v == voice && l == language)
            .map(|(_, _, sound)| Arc::clone(sound))
    }

    /// Keeps `sound`, forgetting the oldest one when full.
    pub fn insert(&mut self, voice: VoiceName, language: String, sound: Arc<[i16]>) {
        if self.0.len() >= CAPACITY {
            self.0.pop_front();
        }
        self.0.push_back((voice, language, sound));
    }
}

impl std::fmt::Debug for SoundCache {
    /// How many are kept, never the sound.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SoundCache")
            .field("len", &self.0.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_latest_by_voice_and_language() {
        let voice = |i: usize| VoiceName::new(format!("v{i}")).unwrap();
        let sound: Arc<[i16]> = Arc::from([7_i16]);
        let mut cache = SoundCache::default();
        for i in 0..=CAPACITY {
            cache.insert(voice(i), "en".to_owned(), Arc::clone(&sound));
        }
        assert_eq!(cache.get(&voice(0), "en"), None);
        assert_eq!(cache.get(&voice(1), "en"), Some(sound));
        assert_eq!(cache.get(&voice(1), "fr"), None);
    }
}

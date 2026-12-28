//! Speech sent to the service that comes back without any translated sound.
//!
//! Told to leave speech already in the target language out of its output,
//! the service answers such speech with silent audio (measured on
//! 17/12/2026: nothing above -55 dBFS, a translation peaking above
//! -27 dBFS): nothing fails, yet nothing is heard, typically because the
//! two languages were chosen the wrong way round. Music or noise taken for
//! speech is answered the same way: what is told must allow for it. Only
//! durations and a level are looked at: no audio is kept, and the language
//! itself is not known.

use std::time::Duration;

/// Speech sent without any translated sound before it is told. Longer than
/// the first translated sound takes (up to 2.7 s measured), with room for a
/// translation that waits for the end of a long sentence.
pub const UNTRANSLATED_AFTER: Duration = Duration::from_secs(12);

/// Most speech one silent answer accounts for: if the connection froze, what
/// was sent meanwhile says nothing about the language.
const ANSWERED_AT_MOST: Duration = Duration::from_secs(3);

/// Silence heard after which what was said before no longer counts.
const FORGOTTEN_AFTER: Duration = Duration::from_secs(10);

/// Peak (PCM16) from which translated audio is a voice: about -40 dBFS,
/// above the faint noise of a silent answer.
const VOICE_PEAK: u16 = 328;

/// Adds up the speech sent since the last translated sound.
#[derive(Clone, Debug, Default)]
pub struct UntranslatedWatch {
    /// Speech the service answered with silence.
    answered: Duration,
    /// Speech sent since its last answer: without any answer the connection
    /// is at fault, not the language.
    pending: Duration,
    /// Silence heard since the last speech.
    quiet: Duration,
}

impl UntranslatedWatch {
    /// `duration` of speech was sent to the service.
    pub fn speech_sent(&mut self, duration: Duration) {
        self.pending = self.pending.saturating_add(duration).min(ANSWERED_AT_MOST);
        self.quiet = Duration::ZERO;
    }

    /// `duration` went by without speech.
    pub fn silence_heard(&mut self, duration: Duration) {
        self.quiet = self.quiet.saturating_add(duration);
        if self.quiet >= FORGOTTEN_AFTER {
            self.reset();
        }
    }

    /// The service sent translated audio; returns whether it holds a voice.
    pub fn received(&mut self, pcm: &[i16]) -> bool {
        let voice = pcm.iter().any(|s| s.unsigned_abs() >= VOICE_PEAK);
        if voice {
            self.reset();
        } else if !pcm.is_empty() {
            self.answered = self.answered.saturating_add(self.pending);
            self.pending = Duration::ZERO;
        }
        voice
    }

    /// Starts over (stopped, or other languages).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether speech has gone untranslated for long enough to be told.
    pub fn is_untranslated(&self) -> bool {
        self.answered >= UNTRANSLATED_AFTER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SILENT: [i16; 3] = [0, 56, -56];
    const VOICE: [i16; 3] = [0, 1_500, -900];

    const SECOND: Duration = Duration::from_secs(1);

    /// `secs` of speech, each second answered with silence.
    fn unanswered(watch: &mut UntranslatedWatch, secs: u64) {
        for _ in 0..secs {
            watch.speech_sent(SECOND);
            watch.received(&SILENT);
        }
    }

    #[test]
    fn long_speech_answered_with_silence_is_told() {
        let mut watch = UntranslatedWatch::default();
        unanswered(&mut watch, UNTRANSLATED_AFTER.as_secs() - 1);
        assert!(!watch.is_untranslated());
        unanswered(&mut watch, 1);
        assert!(watch.is_untranslated());
    }

    #[test]
    fn a_translated_sound_starts_over() {
        let mut watch = UntranslatedWatch::default();
        unanswered(&mut watch, UNTRANSLATED_AFTER.as_secs());
        watch.received(&VOICE);
        assert!(!watch.is_untranslated());
        unanswered(&mut watch, UNTRANSLATED_AFTER.as_secs() / 2);
        assert!(!watch.is_untranslated());
    }

    #[test]
    fn a_service_that_stops_answering_is_another_problem() {
        let mut watch = UntranslatedWatch::default();
        watch.received(&SILENT);
        for _ in 0..60 {
            watch.speech_sent(SECOND);
            watch.received(&[]);
        }
        assert!(!watch.is_untranslated());
        // Back after the freeze: one answer does not account for it all.
        watch.received(&SILENT);
        assert!(!watch.is_untranslated());
    }

    #[test]
    fn a_long_silence_starts_over_but_not_a_pause() {
        let mut watch = UntranslatedWatch::default();
        unanswered(&mut watch, UNTRANSLATED_AFTER.as_secs());
        watch.silence_heard(FORGOTTEN_AFTER - SECOND);
        assert!(watch.is_untranslated());
        unanswered(&mut watch, 1);
        watch.silence_heard(FORGOTTEN_AFTER - SECOND);
        assert!(watch.is_untranslated());
        watch.silence_heard(SECOND);
        assert!(!watch.is_untranslated());
    }

    #[test]
    fn the_loudest_sample_does_not_overflow() {
        let mut watch = UntranslatedWatch::default();
        unanswered(&mut watch, UNTRANSLATED_AFTER.as_secs());
        watch.received(&[i16::MIN]);
        assert!(!watch.is_untranslated());
    }
}

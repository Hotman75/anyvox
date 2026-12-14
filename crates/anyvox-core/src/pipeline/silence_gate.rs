//! Which silent packets of translated audio are kept.
//!
//! The service keeps sending blocks of zeros after the end of a stream and
//! while nothing is sent. Those are dropped, but the pauses inside a
//! translated response are part of it and are kept: silence is admitted
//! once a packet with sound has arrived, until a run of silence reaching
//! the longest pause ends the response (that last packet is still kept).

/// Tracks whether translated audio is inside a response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SilenceGate {
    in_response: bool,
    /// Silent samples admitted since the last packet with sound.
    silent_run: usize,
    /// Longest pause kept inside a response, in samples.
    pause_max: usize,
}

impl SilenceGate {
    /// A gate outside any response, keeping pauses up to `pause_max` samples.
    pub fn new(pause_max: usize) -> Self {
        Self {
            in_response: false,
            silent_run: 0,
            pause_max,
        }
    }

    /// Whether a packet of `samples` samples, `audible` or not, is kept.
    /// A packet with sound is always kept; a silent one only inside a
    /// response, while the silence has lasted less than the longest pause.
    pub fn admit(&mut self, audible: bool, samples: usize) -> bool {
        if audible {
            self.in_response = true;
            self.silent_run = 0;
            return true;
        }
        if self.in_response && self.silent_run < self.pause_max {
            self.silent_run = self.silent_run.saturating_add(samples);
            if self.silent_run >= self.pause_max {
                // This pause reaches the longest one: the response is over,
                // what comes next starts another.
                self.in_response = false;
            }
            return true;
        }
        self.in_response = false;
        false
    }

    /// Whether a response is in progress.
    pub fn in_response(&self) -> bool {
        self.in_response
    }

    /// Forgets the current response.
    pub fn reset(&mut self) {
        self.in_response = false;
        self.silent_run = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_before_a_response_is_dropped() {
        let mut gate = SilenceGate::new(1_000);
        assert!(!gate.admit(false, 400));
        assert!(!gate.in_response());
    }

    #[test]
    fn pauses_inside_a_response_are_kept_until_the_longest_pause() {
        let mut gate = SilenceGate::new(1_000);
        assert!(gate.admit(true, 400));
        assert!(gate.admit(false, 400));
        assert!(gate.admit(false, 400));
        assert!(gate.admit(true, 400), "speech resumes");
        assert!(gate.admit(false, 600));
        assert!(gate.admit(false, 600), "admitted while under the limit");
        assert!(
            !gate.in_response(),
            "over once the longest pause is reached"
        );
        assert!(!gate.admit(false, 600), "response over");
        assert!(!gate.in_response());
        assert!(!gate.admit(false, 600), "endless zeros dropped");
        assert!(gate.admit(true, 10));
        gate.reset();
        assert!(!gate.admit(false, 10));
    }
}

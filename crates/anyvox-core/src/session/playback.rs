//! Ordering of translated audio during a renewal: the replaced session's
//! output is played to the end, the replacement's is kept until then.

use std::collections::VecDeque;

use crate::session::action::PlayRoute;
use crate::session::id::SessionId;

/// Whether translated PCM16 samples carry sound: any sample louder than
/// `floor`. Blocks of zeros sent by the service never count.
pub fn is_audible(samples: &[i16], floor: i16) -> bool {
    samples
        .iter()
        .any(|&s| s.unsigned_abs() > floor.unsigned_abs())
}

/// Routes translated audio blocks according to the current [`PlayRoute`].
#[derive(Debug)]
pub struct Playback {
    route: PlayRoute,
    pending: VecDeque<Vec<i16>>,
    pending_samples: usize,
    max_samples: usize,
    floor: i16,
    dropped: u64,
}

impl Playback {
    /// Keeps at most `max_samples` of the next session's audio; samples not
    /// louder than `floor` are silence.
    pub fn new(max_samples: usize, floor: i16) -> Self {
        Self {
            route: PlayRoute::default(),
            pending: VecDeque::new(),
            pending_samples: 0,
            max_samples,
            floor,
            dropped: 0,
        }
    }

    /// Applies a new route. If the session that was kept for later becomes
    /// the current one, its kept audio is returned, to be played first.
    pub fn set_route(&mut self, route: PlayRoute) -> Vec<Vec<i16>> {
        let promoted = route.current.is_some() && route.current == self.route.next;
        self.route = route;
        let kept: Vec<Vec<i16>> = self.pending.drain(..).collect();
        self.pending_samples = 0;
        if promoted { kept } else { Vec::new() }
    }

    /// The session whose audio is played now, if any.
    pub fn current(&self) -> Option<SessionId> {
        self.route.current
    }

    /// Audio received from `session`: returned if it is to be played now,
    /// kept if it comes from the next session, dropped otherwise. Leading
    /// silence of the next session is not kept, so it adds no delay.
    pub fn accept(&mut self, session: SessionId, samples: Vec<i16>) -> Option<Vec<i16>> {
        if self.route.current == Some(session) {
            return Some(samples);
        }
        if self.route.next == Some(session) {
            if self.pending.is_empty() && !is_audible(&samples, self.floor) {
                return None;
            }
            self.pending_samples += samples.len();
            self.pending.push_back(samples);
            while self.pending_samples > self.max_samples {
                match self.pending.pop_front() {
                    Some(old) => {
                        self.pending_samples -= old.len();
                        self.dropped += 1;
                    }
                    None => break,
                }
            }
        }
        None
    }

    /// Blocks of the next session dropped because too much was kept.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::id::SessionIds;

    #[test]
    fn zeros_are_not_audible() {
        assert!(!is_audible(&[0, 0, 5, -5], 32));
        assert!(is_audible(&[0, -400], 32));
        assert!(is_audible(&[i16::MIN], 32));
    }

    #[test]
    fn plays_current_keeps_next_then_releases_it_in_order() {
        let mut ids = SessionIds::default();
        let (a, b, other) = (ids.next_id(), ids.next_id(), ids.next_id());
        let mut playback = Playback::new(1_000, 32);
        playback.set_route(PlayRoute {
            current: Some(a),
            next: Some(b),
        });
        assert_eq!(playback.accept(a, vec![100]), Some(vec![100]));
        assert_eq!(playback.accept(b, vec![0, 0]), None, "leading silence");
        assert_eq!(playback.accept(b, vec![200]), None);
        assert_eq!(playback.accept(b, vec![0]), None);
        assert_eq!(playback.accept(other, vec![300]), None);
        let released = playback.set_route(PlayRoute {
            current: Some(b),
            next: None,
        });
        assert_eq!(released, vec![vec![200], vec![0]]);
        assert_eq!(playback.accept(b, vec![5]), Some(vec![5]));
        assert_eq!(playback.accept(a, vec![100]), None);
    }

    #[test]
    fn kept_audio_is_bounded_and_dropped_when_not_promoted() {
        let mut ids = SessionIds::default();
        let (a, b) = (ids.next_id(), ids.next_id());
        let mut playback = Playback::new(4, 32);
        playback.set_route(PlayRoute {
            current: Some(a),
            next: Some(b),
        });
        for value in [100, 200, 300] {
            playback.accept(b, vec![value; 2]);
        }
        assert_eq!(playback.dropped(), 1);
        assert!(playback.set_route(PlayRoute::default()).is_empty());
    }
}

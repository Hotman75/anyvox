//! Ordering of the text during a renewal, by the same rule as the audio
//! ([`Playback`](crate::session::playback::Playback)): the replaced
//! session's text goes on, the replacement's is kept until its turn.

use std::collections::VecDeque;

use crate::session::action::PlayRoute;
use crate::session::id::SessionId;
use crate::text::fragment::TextFragment;

/// Most pieces of the next session's text kept (about one a second comes).
const MAX_KEPT: usize = 64;

/// Routes pieces of text according to the current [`PlayRoute`].
#[derive(Debug, Default)]
pub(crate) struct TextGate {
    route: PlayRoute,
    kept: VecDeque<TextFragment>,
}

impl TextGate {
    /// Applies a new route; returns the text kept for the session that
    /// becomes the current one, to be shown first.
    pub(crate) fn set_route(&mut self, route: PlayRoute) -> Vec<TextFragment> {
        let promoted = route.current.is_some() && route.current == self.route.next;
        let unchanged = route.next.is_some() && route.next == self.route.next;
        self.route = route;
        if unchanged {
            return Vec::new();
        }
        let kept: Vec<_> = self.kept.drain(..).collect();
        if promoted { kept } else { Vec::new() }
    }

    /// Text received from `session`: returned if it is to be shown now,
    /// kept if it comes from the next session, dropped otherwise.
    pub(crate) fn accept(
        &mut self,
        session: SessionId,
        fragment: TextFragment,
    ) -> Option<TextFragment> {
        if self.route.current == Some(session) {
            return Some(fragment);
        }
        if self.route.next == Some(session) {
            if self.kept.len() == MAX_KEPT {
                self.kept.pop_front();
            }
            self.kept.push_back(fragment);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::id::SessionIds;
    use crate::text::fragment::TextKind;

    fn piece(text: &str) -> TextFragment {
        TextFragment::new(TextKind::Translated, text)
    }

    #[test]
    fn next_text_waits_for_its_turn() {
        let mut ids = SessionIds::default();
        let (a, b, other) = (ids.next_id(), ids.next_id(), ids.next_id());
        let mut gate = TextGate::default();
        gate.set_route(PlayRoute {
            current: Some(a),
            next: Some(b),
        });
        assert_eq!(gate.accept(a, piece("1")), Some(piece("1")));
        assert_eq!(gate.accept(b, piece("3")), None);
        assert_eq!(gate.accept(other, piece("x")), None);
        assert_eq!(gate.accept(a, piece("2")), Some(piece("2")));
        let released = gate.set_route(PlayRoute {
            current: Some(b),
            next: None,
        });
        assert_eq!(released, vec![piece("3")]);
        assert_eq!(gate.accept(a, piece("late")), None);
    }

    #[test]
    fn kept_text_is_bounded_and_dropped_when_not_promoted() {
        let mut ids = SessionIds::default();
        let (a, b) = (ids.next_id(), ids.next_id());
        let mut gate = TextGate::default();
        gate.set_route(PlayRoute {
            current: Some(a),
            next: Some(b),
        });
        for _ in 0..MAX_KEPT + 5 {
            gate.accept(b, piece("x"));
        }
        assert_eq!(gate.kept.len(), MAX_KEPT);
        assert!(gate.set_route(PlayRoute::default()).is_empty());
        assert!(gate.kept.is_empty());
    }
}

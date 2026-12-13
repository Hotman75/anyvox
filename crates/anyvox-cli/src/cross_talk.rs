//! Cross-talk between the two directions of a call, measured on the
//! signal. The microphone and the call speak at different times: what one
//! side hears after a sentence of the other direction (and before its own
//! next sentence) leaked from the other direction, and a sound captured
//! from the call application while our own translation of the microphone
//! plays is echo of it in the capture. Only times come out.

use crate::sentences::{Pairing, SentenceMeasure, Span, pair};

/// Silence kept after a translation before a captured sound is no longer
/// taken for its echo.
const ECHO_MARGIN: f64 = 0.5;

/// One direction's sentences paired with what its output heard, and the
/// sentences of the other direction heard there too.
#[derive(Clone, Debug, PartialEq)]
pub struct DirectionPairing {
    /// This direction's sentences and what was heard for each.
    pub own: Pairing,
    /// Sentences of the other direction followed by sound on this output.
    pub crossed: usize,
}

/// Pairs `heard` (in time order) with this direction's `own` sentences,
/// counting what follows a sentence of the `other` direction apart.
pub fn pair_direction(own: &[Span], other: &[Span], heard: &[Span]) -> DirectionPairing {
    let mut merged: Vec<(Span, bool)> = own
        .iter()
        .map(|span| (*span, true))
        .chain(other.iter().map(|span| (*span, false)))
        .collect();
    merged.sort_by(|a, b| a.0.start.total_cmp(&b.0.start));
    let spans: Vec<Span> = merged.iter().map(|(span, _)| *span).collect();
    let paired = pair(&spans, heard);
    let mut sentences: Vec<SentenceMeasure> = Vec::with_capacity(own.len());
    let mut crossed = 0;
    for (measure, (_, is_own)) in paired.sentences.into_iter().zip(&merged) {
        if *is_own {
            sentences.push(measure);
        } else if measure.heard.is_some() {
            crossed += 1;
        }
    }
    DirectionPairing {
        own: Pairing {
            sentences,
            stray: paired.stray,
        },
        crossed,
    }
}

/// Sounds captured from the call application (`captured`) that start while
/// a sentence of the microphone is spoken or translated (`outbound`), up to
/// [`ECHO_MARGIN`] after: our own voice or translation in the capture.
pub fn echo_in_capture(captured: &[Span], outbound: &[SentenceMeasure]) -> usize {
    captured
        .iter()
        .filter(|sound| {
            outbound.iter().any(|sentence| {
                let end = sentence.heard.map_or(sentence.spoken.end, |heard| {
                    heard.end.max(sentence.spoken.end)
                });
                sound.start >= sentence.spoken.start && sound.start <= end + ECHO_MARGIN
            })
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(start: f64, end: f64) -> Span {
        Span { start, end }
    }

    #[test]
    fn counts_what_follows_the_other_direction() {
        let own = [span(1.0, 2.0)];
        let other = [span(5.0, 6.0)];
        let clean = pair_direction(&own, &other, &[span(1.4, 2.4)]);
        assert_eq!(clean.crossed, 0);
        assert_eq!(clean.own.sentences.len(), 1);
        assert_eq!(clean.own.sentences[0].heard, Some(span(1.4, 2.4)));

        let leaked = pair_direction(&own, &other, &[span(1.4, 2.4), span(5.3, 6.3)]);
        assert_eq!(leaked.crossed, 1);
        assert_eq!(leaked.own.sentences[0].heard, Some(span(1.4, 2.4)));
        assert_eq!(leaked.own.stray, 0);
    }

    #[test]
    fn finds_our_translation_in_the_capture() {
        let outbound = [SentenceMeasure {
            spoken: span(1.0, 2.0),
            heard: Some(span(1.4, 2.4)),
        }];
        assert_eq!(echo_in_capture(&[span(10.0, 11.0)], &outbound), 0);
        assert_eq!(echo_in_capture(&[span(2.2, 2.4)], &outbound), 1);
        assert_eq!(echo_in_capture(&[span(2.8, 3.0)], &outbound), 1);
        assert_eq!(echo_in_capture(&[span(3.0, 3.1)], &outbound), 0);
    }
}

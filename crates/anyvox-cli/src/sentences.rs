//! Pairs each sentence of the input file with what the call heard after it.
//!
//! Times are seconds from the capture of the file's first sample. A heard
//! segment answers the last sentence that started before it; sound heard
//! before the first sentence answers nothing and is counted apart. Only
//! times come out: no audio, no text.

/// A stretch of sound, in seconds from the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// Start of the sound.
    pub start: f64,
    /// End of the sound.
    pub end: f64,
}

impl Span {
    /// Length in seconds.
    pub fn seconds(&self) -> f64 {
        self.end - self.start
    }
}

/// One spoken sentence and the translated sound heard for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SentenceMeasure {
    /// When the sentence was spoken.
    pub spoken: Span,
    /// From the first to the last translated sound heard for it, if any.
    pub heard: Option<Span>,
}

impl SentenceMeasure {
    /// Speech start to first translated sound.
    pub fn start_to_first(&self) -> Option<f64> {
        self.heard.map(|heard| heard.start - self.spoken.start)
    }

    /// Speech end to first translated sound (negative when the
    /// translation starts while the sentence is still spoken).
    pub fn end_to_first(&self) -> Option<f64> {
        self.heard.map(|heard| heard.start - self.spoken.end)
    }

    /// Speech end to end of the translated sound.
    pub fn end_to_last(&self) -> Option<f64> {
        self.heard.map(|heard| heard.end - self.spoken.end)
    }

    /// Heard length over spoken length (0 when nothing was heard).
    pub fn completeness(&self) -> f64 {
        match self.heard {
            Some(heard) if self.spoken.seconds() > 0.0 => heard.seconds() / self.spoken.seconds(),
            _ => 0.0,
        }
    }
}

/// Sentences paired with what was heard, and the heard segments that came
/// before any sentence.
#[derive(Clone, Debug, PartialEq)]
pub struct Pairing {
    /// One entry per spoken sentence, in order.
    pub sentences: Vec<SentenceMeasure>,
    /// Heard segments before the first sentence started.
    pub stray: usize,
}

/// Pairs `spoken` sentences with `heard` segments (both in time order).
pub fn pair(spoken: &[Span], heard: &[Span]) -> Pairing {
    let mut sentences: Vec<SentenceMeasure> = spoken
        .iter()
        .map(|&spoken| SentenceMeasure {
            spoken,
            heard: None,
        })
        .collect();
    let mut stray = 0;
    for segment in heard {
        let owner = spoken
            .iter()
            .rposition(|sentence| sentence.start <= segment.start);
        let Some(owner) = owner else {
            stray += 1;
            continue;
        };
        let slot = &mut sentences[owner].heard;
        *slot = Some(match *slot {
            None => *segment,
            Some(found) => Span {
                start: found.start,
                end: found.end.max(segment.end),
            },
        });
    }
    Pairing { sentences, stray }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(start: f64, end: f64) -> Span {
        Span { start, end }
    }

    fn close(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-9)
    }

    #[test]
    fn pairs_answers_with_their_sentence() {
        let spoken = [span(1.0, 2.0), span(5.0, 8.0)];
        let heard = [
            span(0.2, 0.3),
            span(1.5, 2.2),
            span(2.4, 2.5),
            span(5.4, 8.6),
        ];
        let pairing = pair(&spoken, &heard);
        assert_eq!(pairing.stray, 1);
        let first = pairing.sentences[0];
        assert_eq!(first.heard, Some(span(1.5, 2.5)));
        assert!(close(first.start_to_first(), 0.5));
        assert!(close(first.end_to_first(), -0.5));
        assert!(close(first.end_to_last(), 0.5));
        assert!((first.completeness() - 1.0).abs() < 1e-9);
        let second = pairing.sentences[1];
        assert!(close(second.start_to_first(), 0.4));
        assert!((second.completeness() - 3.2 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn unanswered_sentence_has_no_measure() {
        let pairing = pair(&[span(1.0, 1.6)], &[]);
        let sentence = pairing.sentences[0];
        assert_eq!(sentence.heard, None);
        assert_eq!(sentence.start_to_first(), None);
        assert_eq!(sentence.end_to_last(), None);
        assert!(sentence.completeness().abs() < 1e-9);
    }
}

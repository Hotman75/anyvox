//! The conversation as text: pieces assembled into lines, one speaker's
//! turn or sentence each. Kept in memory only, and bounded.

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use crate::config::direction::Direction;
use crate::ports::clock::Timestamp;
use crate::text::fragment::{TextFragment, TextKind};

/// Lines kept; the oldest go first.
const MAX_LINES: usize = 200;
/// A line is over after this long without anything new.
const PAUSE: Duration = Duration::from_millis(2_500);
/// The user's words wait this long for their translation, which may come
/// well after them: both belong to the same line.
const TRANSLATION_WAIT: Duration = Duration::from_secs(8);
/// The other person's line ends with the first sentence at least this long.
const INBOUND_SENTENCE: usize = 60;
/// The user's own line also carries their words, which come at another
/// pace: it is cut less often, so both stay side by side.
const OUTBOUND_SENTENCE: usize = 160;
/// A line never grows beyond this, even without punctuation.
const MAX_CHARS: usize = 320;

/// One line of the conversation.
#[derive(Clone, PartialEq, Eq)]
pub struct TranscriptLine {
    /// Grows with each new line, never reused.
    pub id: u64,
    /// Who speaks: inbound is the other person, outbound the user.
    pub direction: Direction,
    /// The translation.
    pub translated: String,
    /// The user's own words (outbound only, empty otherwise).
    pub spoken: String,
}

impl fmt::Debug for TranscriptLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TranscriptLine")
            .field("id", &self.id)
            .field("direction", &self.direction)
            .field("translated_bytes", &self.translated.len())
            .field("spoken_bytes", &self.spoken.len())
            .finish()
    }
}

/// The line a direction is writing.
#[derive(Clone, Copy, Debug)]
struct Open {
    id: u64,
    last: Timestamp,
}

/// Lines of both directions, in the order they started.
#[derive(Debug, Default)]
pub struct Transcript {
    lines: VecDeque<TranscriptLine>,
    next_id: u64,
    inbound: Option<Open>,
    outbound: Option<Open>,
}

impl Transcript {
    /// Adds a piece received at `now`; returns the line it changed. The
    /// other person's original words are not kept.
    pub fn push(
        &mut self,
        direction: Direction,
        fragment: &TextFragment,
        now: Timestamp,
    ) -> Option<&TranscriptLine> {
        if direction == Direction::Inbound && fragment.kind == TextKind::Spoken {
            return None;
        }
        let open = match direction {
            Direction::Inbound => self.inbound,
            Direction::Outbound => self.outbound,
        }
        .filter(|open| {
            self.lines.iter().any(|line| {
                line.id == open.id && now.saturating_duration_since(open.last) < pause_of(line)
            })
        })
        .map(|open| open.id);
        if open.is_none() && fragment.text.trim().is_empty() {
            return None;
        }
        let id = open.unwrap_or_else(|| self.start(direction));
        let line = self.lines.iter_mut().rev().find(|line| line.id == id)?;
        let text = match fragment.kind {
            TextKind::Spoken => &mut line.spoken,
            TextKind::Translated => &mut line.translated,
        };
        append(text, &fragment.text);
        let over = is_over(line);
        let writing = (!over).then_some(Open { id, last: now });
        match direction {
            Direction::Inbound => self.inbound = writing,
            Direction::Outbound => self.outbound = writing,
        }
        self.lines.iter().rev().find(|line| line.id == id)
    }

    /// Lines so far, oldest first.
    pub fn lines(&self) -> impl Iterator<Item = &TranscriptLine> {
        self.lines.iter()
    }

    /// Forgets every line. Identifiers go on, so a late reader cannot
    /// mistake a new line for an old one.
    pub fn clear(&mut self) {
        self.lines.clear();
        self.inbound = None;
        self.outbound = None;
    }

    fn start(&mut self, direction: Direction) -> u64 {
        if self.lines.len() == MAX_LINES {
            self.lines.pop_front();
        }
        let id = self.next_id;
        self.next_id += 1;
        self.lines.push_back(TranscriptLine {
            id,
            direction,
            translated: String::new(),
            spoken: String::new(),
        });
        id
    }
}

/// Appends a piece; pieces carry their own spaces, except the first one's,
/// which is dropped.
fn append(text: &mut String, piece: &str) {
    if text.is_empty() {
        text.push_str(piece.trim_start());
    } else {
        text.push_str(piece);
    }
}

/// How long `line` waits for its next piece.
fn pause_of(line: &TranscriptLine) -> Duration {
    if line.translated.is_empty() {
        TRANSLATION_WAIT
    } else {
        PAUSE
    }
}

/// Whether the next piece starts another line.
fn is_over(line: &TranscriptLine) -> bool {
    let translated = line.translated.chars().count();
    if translated >= MAX_CHARS || line.spoken.chars().count() >= MAX_CHARS {
        return true;
    }
    let enough = match line.direction {
        Direction::Inbound => INBOUND_SENTENCE,
        Direction::Outbound => OUTBOUND_SENTENCE,
    };
    translated >= enough && ends_a_sentence(&line.translated)
}

fn ends_a_sentence(text: &str) -> bool {
    text.trim_end()
        .trim_end_matches(['"', '\'', '»', '”', '’', ')', '」', '』'])
        .trim_end()
        .ends_with(['.', '!', '?', '…', '。', '！', '？', '؟', '।', '۔'])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    fn translated(text: &str) -> TextFragment {
        TextFragment::new(TextKind::Translated, text)
    }

    fn texts(transcript: &Transcript) -> Vec<&str> {
        transcript.lines().map(|l| l.translated.as_str()).collect()
    }

    #[test]
    fn pieces_join_until_a_pause() {
        let mut t = Transcript::default();
        t.push(Direction::Inbound, &translated(" Bonjour"), at(0));
        t.push(Direction::Inbound, &translated(" à tous."), at(1_000));
        t.push(Direction::Inbound, &translated(" On"), at(4_000));
        assert_eq!(texts(&t), ["Bonjour à tous.", "On"]);
    }

    #[test]
    fn a_long_sentence_ends_its_line() {
        let mut t = Transcript::default();
        let long = format!("{}. »", "a".repeat(INBOUND_SENTENCE));
        t.push(Direction::Inbound, &translated(&long), at(0));
        t.push(Direction::Inbound, &translated(" b"), at(100));
        assert_eq!(texts(&t), [long.as_str(), "b"]);
    }

    #[test]
    fn a_line_without_punctuation_is_bounded() {
        let mut t = Transcript::default();
        t.push(
            Direction::Inbound,
            &translated(&"あ".repeat(MAX_CHARS)),
            at(0),
        );
        t.push(Direction::Inbound, &translated("い"), at(100));
        assert_eq!(t.lines().count(), 2);
    }

    #[test]
    fn the_users_words_stay_beside_their_translation() {
        let mut t = Transcript::default();
        let spoken = TextFragment::new(TextKind::Spoken, " Bonjour");
        t.push(Direction::Outbound, &spoken, at(0));
        t.push(Direction::Inbound, &translated("Yes"), at(200));
        t.push(Direction::Inbound, &spoken, at(300));
        t.push(Direction::Outbound, &translated(" Hello"), at(500));
        let lines: Vec<_> = t.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].spoken, "Bonjour");
        assert_eq!(lines[0].translated, "Hello");
        assert_eq!(lines[1].spoken, "", "the other's words are not kept");
    }

    #[test]
    fn a_late_translation_joins_the_words_it_translates() {
        let mut t = Transcript::default();
        let spoken = TextFragment::new(TextKind::Spoken, "Bonjour");
        t.push(Direction::Outbound, &spoken, at(0));
        t.push(Direction::Outbound, &translated("Hello"), at(4_000));
        t.push(Direction::Outbound, &spoken, at(7_000));
        assert_eq!(texts(&t), ["Hello", ""]);
    }

    #[test]
    fn blank_pieces_start_nothing() {
        let mut t = Transcript::default();
        assert!(
            t.push(Direction::Inbound, &translated(" "), at(0))
                .is_none()
        );
        assert_eq!(t.lines().count(), 0);
    }

    #[test]
    fn lines_are_bounded_and_ids_go_on_after_clearing() {
        let mut t = Transcript::default();
        for i in 0..MAX_LINES as u64 + 2 {
            t.push(Direction::Inbound, &translated("a"), at(i * 5_000));
        }
        assert_eq!(t.lines().count(), MAX_LINES);
        t.clear();
        assert_eq!(t.lines().count(), 0);
        let id = t
            .push(Direction::Inbound, &translated("a"), at(0))
            .map(|l| l.id);
        assert_eq!(id, Some(MAX_LINES as u64 + 2));
    }

    #[test]
    fn debug_hides_the_words() {
        let mut t = Transcript::default();
        t.push(Direction::Inbound, &translated("secret"), at(0));
        assert!(!format!("{t:?}").contains("secret"));
    }
}

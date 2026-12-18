//! Who speaks, print after print. A person is the sum of the prints heard
//! of them; someone resembling nobody for long enough is a new one.
//!
//! What is heard is attributed two prints late, and up to six when it
//! becomes unclear whether the same person goes on: a person is recognised
//! only some time after they began, and their first words would otherwise
//! go to the one before. The figures were measured on recorded
//! conversations.

use crate::people::MAX_PEOPLE;
use crate::ports::voice_print::VoicePrint;

/// Prints always waited for before attributing one.
const HELD: usize = 2;
/// Prints waited for at most, while in doubt.
const HELD_IN_DOUBT: usize = 6;
/// Prints before the first doubt that already go to the new person.
const BEFORE_DOUBT: usize = 2;
/// Level (linear RMS) under which nobody speaks.
const QUIET: f32 = 0.004;
/// Prints a new person takes to be one, the first person and the others.
const FIRST_PRINTS: usize = 2;
const NEW_PRINTS: usize = 5;
/// Likeness (cosine) from which two prints are of one person.
const SAME: f32 = 0.45;
/// Likeness under which a print is of nobody known.
const UNKNOWN: f32 = 0.4;
/// How much more like someone else a print must be to change person.
const MARGIN: f32 = 0.15;
/// Longest sum kept for a person, so that it still follows their voice.
const MEMORY: f32 = 60.0;

/// Prints attributed to a person: those up to `until`, not included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attributed {
    /// The person, numbered in order of appearance.
    pub person: usize,
    /// Index of the first print not attributed yet.
    pub until: usize,
}

/// The people heard so far, and who speaks now.
#[derive(Debug, Default)]
pub struct Grouping {
    people: Vec<Vec<f32>>,
    /// Pitch of each person when they appeared.
    pitches: Vec<Option<f32>>,
    /// Prints like nobody known, perhaps of a new person.
    unknown: Vec<VoicePrint>,
    now: usize,
    /// Print from which it is unclear whether `now` still speaks.
    doubt: Option<usize>,
    heard: usize,
    attributed: usize,
}

impl Grouping {
    /// Nobody heard yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The person last attributed something.
    pub fn now(&self) -> usize {
        self.now
    }

    /// Whether `person` was heard.
    pub fn knows(&self, person: usize) -> bool {
        person < self.people.len()
    }

    /// Pitch of `person` when they appeared; `None` as well before that.
    pub fn pitch(&self, person: usize) -> Option<f32> {
        self.pitches.get(person).copied().flatten()
    }

    /// Takes the next print; gives what can be attributed since: to the
    /// person who spoke before, then to the one who speaks now.
    pub fn push(&mut self, print: VoicePrint) -> [Option<Attributed>; 2] {
        let index = self.heard;
        self.heard += 1;
        let before = self.now;
        if print.level >= QUIET {
            self.recognise(index, print);
        }
        let mut until = self.heard.saturating_sub(HELD);
        let mut ended = None;
        if self.now != before {
            let began = self.doubt.take().unwrap_or(index);
            ended = self.attribute(before, began.saturating_sub(BEFORE_DOUBT));
        } else if let Some(doubt) = self.doubt {
            let longest = self.heard.saturating_sub(HELD_IN_DOUBT);
            until = until.min(longest.max(doubt.saturating_sub(BEFORE_DOUBT)));
        }
        [ended, self.attribute(self.now, until)]
    }

    fn attribute(&mut self, person: usize, until: usize) -> Option<Attributed> {
        if until <= self.attributed {
            return None;
        }
        self.attributed = until;
        Some(Attributed { person, until })
    }

    /// Updates who speaks from the print number `index`.
    fn recognise(&mut self, index: usize, print: VoicePrint) {
        if self.people.is_empty() {
            self.unknown.push(print);
            if self.unknown.len() >= FIRST_PRINTS {
                self.add_person();
            }
            return;
        }
        let likeness: Vec<f32> = self
            .people
            .iter()
            .map(|person| alike(person, &print.values))
            .collect();
        let (best, highest) = likeness
            .iter()
            .copied()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or_default();
        if best != self.now || likeness[self.now] < SAME {
            self.doubt.get_or_insert(index);
        } else {
            self.doubt = None;
        }
        if highest < UNKNOWN && self.people.len() < MAX_PEOPLE {
            if !self.unknown.is_empty() && alike(&sum(&self.unknown), &print.values) < SAME {
                self.unknown.clear();
            }
            self.unknown.push(print);
            if self.unknown.len() >= NEW_PRINTS {
                self.add_person();
            }
            return;
        }
        self.unknown.clear();
        if best != self.now && highest > likeness[self.now] + MARGIN {
            self.now = best;
        }
        if best == self.now && highest > SAME {
            let person = &mut self.people[best];
            let shrink = (MEMORY / norm(person).max(f32::EPSILON)).min(1.0);
            for (total, value) in person.iter_mut().zip(&print.values) {
                *total = *total * shrink + value;
            }
        }
    }

    /// Makes a person of the unknown prints, who speaks now.
    fn add_person(&mut self) {
        let mut pitches: Vec<f32> = self.unknown.iter().filter_map(|p| p.pitch).collect();
        pitches.sort_by(f32::total_cmp);
        self.pitches.push(pitches.get(pitches.len() / 2).copied());
        self.people.push(sum(&self.unknown));
        self.unknown.clear();
        self.now = self.people.len() - 1;
    }
}

fn sum(prints: &[VoicePrint]) -> Vec<f32> {
    let mut total = vec![0.0; prints.first().map_or(0, |print| print.values.len())];
    for print in prints {
        for (total, value) in total.iter_mut().zip(&print.values) {
            *total += value;
        }
    }
    total
}

fn norm(values: &[f32]) -> f32 {
    values.iter().map(|value| value * value).sum::<f32>().sqrt()
}

/// Cosine between a sum of prints and a print (of norm 1).
fn alike(person: &[f32], print: &[f32]) -> f32 {
    let dot: f32 = person.iter().zip(print).map(|(a, b)| a * b).sum();
    dot / norm(person).max(f32::EPSILON)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A print of voice `voice`, unlike any other's.
    fn voice(voice: usize) -> VoicePrint {
        let mut values = vec![0.0; 8];
        values[voice] = 1.0;
        VoicePrint {
            values,
            level: 0.1,
            pitch: Some(100.0 + 50.0 * voice as f32),
        }
    }

    /// Person each print is attributed to, for one voice per print.
    fn attributed(prints: impl IntoIterator<Item = VoicePrint>) -> (Vec<usize>, Grouping) {
        let mut grouping = Grouping::new();
        let mut people = Vec::new();
        for print in prints {
            for step in grouping.push(print).into_iter().flatten() {
                assert!(step.until > people.len());
                people.resize(step.until, step.person);
            }
        }
        (people, grouping)
    }

    fn turns(turns: &[(usize, usize)]) -> Vec<VoicePrint> {
        turns
            .iter()
            .flat_map(|(who, prints)| vec![voice(*who); *prints])
            .collect()
    }

    #[test]
    fn a_new_person_gets_their_first_words() {
        let (people, grouping) = attributed(turns(&[(0, 10), (1, 10)]));
        assert_eq!(people.len(), 18);
        // Two prints early: they still hold the previous voice mostly.
        assert_eq!(people[..8], [0; 8]);
        assert_eq!(people[8..], [1; 10]);
        assert_eq!(grouping.pitch(1), Some(150.0));
        assert_eq!(grouping.now(), 1);
    }

    #[test]
    fn someone_already_heard_is_recognised_at_once() {
        let (people, _) = attributed(turns(&[(0, 10), (1, 10), (0, 10)]));
        assert_eq!(people[8..18], [1; 10]);
        assert_eq!(people[18..], [0; 10]);
    }

    #[test]
    fn a_sound_like_nobody_is_not_a_person() {
        let (people, _) = attributed(turns(&[(0, 10), (1, 3), (0, 10)]));
        assert_eq!(people, [0; 21]);
    }

    #[test]
    fn a_fifth_person_goes_with_another() {
        let (people, _) = attributed(turns(&[(0, 9), (1, 9), (2, 9), (3, 9), (4, 9)]));
        assert!(people.iter().all(|person| *person < MAX_PEOPLE));
    }

    #[test]
    fn nothing_waits_longer_than_six_prints() {
        let mut grouping = Grouping::new();
        let mut sent = 0;
        for (index, print) in turns(&[(0, 9), (1, 4), (2, 4), (3, 4), (1, 4)])
            .into_iter()
            .enumerate()
        {
            for step in grouping.push(print).into_iter().flatten() {
                sent = step.until;
            }
            assert!(index + 1 - sent <= HELD_IN_DOUBT);
        }
    }

    #[test]
    fn silence_is_nobodys() {
        let quiet = VoicePrint {
            level: 0.0,
            ..voice(3)
        };
        let (people, grouping) = attributed(vec![quiet; 10]);
        assert_eq!(people, [0; 8]);
        assert_eq!(grouping.pitch(0), None);
    }
}

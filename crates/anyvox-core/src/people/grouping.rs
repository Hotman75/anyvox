//! Who speaks, print after print. A person is the sum of the prints heard
//! of them; someone resembling nobody for long enough is a new one.
//!
//! What is heard is attributed two prints late, and up to six when it
//! becomes unclear whether the same person goes on, or while the first words
//! do not make a person yet: a person is recognised
//! only some time after they began, and their first words would otherwise
//! go to the one before. The figures were measured on recorded
//! conversations, and on people speaking alone: one person must never be
//! taken for two.

use crate::people::MAX_PEOPLE;
use crate::people::register::Register;
use crate::ports::voice_print::{HowHigh, VoicePrint};

/// Prints always waited for before attributing one.
const HELD: usize = 2;
/// Prints waited for at most, while in doubt.
const HELD_IN_DOUBT: usize = 6;
/// Prints before the first doubt that already go to the new person.
const BEFORE_DOUBT: usize = 2;
/// Level (linear RMS) under which nobody speaks.
pub(super) const QUIET: f32 = 0.004;
/// Prints a new person takes to be one, the first person and the others.
const FIRST_PRINTS: usize = 2;
const NEW_PRINTS: usize = 5;
/// Prints (2 s of speech) during which the first person is the only one,
/// for their voice to be known well enough to tell others from it.
const LEARNT: usize = 8;
/// Likeness under which a print is not learnt from meanwhile: someone else
/// may already have answered.
const STRANGE: f32 = 0.2;
/// Likeness (cosine) from which two prints are of one person.
const SAME: f32 = 0.35;
/// Likeness under which a print is of nobody known.
const UNKNOWN: f32 = 0.3;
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
#[derive(Debug)]
pub struct Grouping {
    how_high: HowHigh,
    people: Vec<Vec<f32>>,
    /// Whether each person's voice is deep or high.
    registers: Vec<Register>,
    /// First print of each person.
    began: Vec<usize>,
    /// The last sound let go before anyone was known.
    lone: Option<Register>,
    /// Prints like nobody known, perhaps of a new person.
    unknown: Vec<VoicePrint>,
    /// Prints where someone spoke.
    voiced: usize,
    now: usize,
    /// Print from which it is unclear whether `now` still speaks.
    doubt: Option<usize>,
    heard: usize,
    attributed: usize,
}

impl Grouping {
    /// Nobody heard yet.
    pub fn new(how_high: HowHigh) -> Self {
        Self {
            how_high,
            people: Vec::new(),
            registers: Vec::new(),
            began: Vec::new(),
            lone: None,
            unknown: Vec::new(),
            voiced: 0,
            now: 0,
            doubt: None,
            heard: 0,
            attributed: 0,
        }
    }

    /// The person last attributed something.
    pub fn now(&self) -> usize {
        self.now
    }

    /// Whether `person` was heard.
    #[cfg(test)]
    fn knows(&self, person: usize) -> bool {
        person < self.people.len()
    }

    /// Whether the voice of `person` is deep or high; `None` until they are
    /// heard.
    pub fn register(&self, person: usize) -> Option<&Register> {
        self.registers.get(person)
    }

    /// Voice of a sound too short to make a person, heard before anyone.
    pub fn lone(&self) -> Option<&Register> {
        self.lone.as_ref()
    }

    /// The lone sound was handed out.
    pub fn forget_lone(&mut self) {
        self.lone = None;
    }

    /// Whether what goes up to the print `until` holds words of `person`.
    pub fn holds_words_of(&self, person: usize, until: usize) -> bool {
        self.began.get(person).is_some_and(|began| until > *began)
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
            if self.people.is_empty() && doubt < longest {
                // A lone sound: not the beginning of someone's words.
                self.lone = Some(Register::of(&self.unknown, false, self.how_high));
                self.unknown.clear();
                self.doubt = None;
            }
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
        self.voiced += 1;
        if self.people.is_empty() {
            self.doubt.get_or_insert(index);
            self.unknown.push(print);
            if self.unknown.len() >= FIRST_PRINTS {
                self.add_person();
                self.voiced = FIRST_PRINTS;
                self.doubt = None;
            }
            return;
        }
        if self.people.len() == 1 && self.voiced <= LEARNT {
            if alike(&self.people[0], &print.values) < STRANGE {
                // What they say may prove not to be the first person's.
                self.doubt.get_or_insert(index);
                self.unknown.push(print);
            } else {
                self.doubt = None;
                self.add_to(0, &print);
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
            self.add_to(best, &print);
        }
    }

    /// Learns the voice of `person` from one more print of theirs.
    fn add_to(&mut self, person: usize, print: &VoicePrint) {
        let sum = &mut self.people[person];
        let shrink = (MEMORY / norm(sum).max(f32::EPSILON)).min(1.0);
        for (total, value) in sum.iter_mut().zip(&print.values) {
            *total = *total * shrink + value;
        }
        let register = &mut self.registers[person];
        if !register.is_settled() {
            register.add(print);
        }
    }

    /// Makes a person of the unknown prints, who speaks now.
    fn add_person(&mut self) {
        let follows = !self.people.is_empty();
        self.began
            .push(self.doubt.unwrap_or(self.heard.saturating_sub(1)));
        self.registers
            .push(Register::of(&self.unknown, follows, self.how_high));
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
        let mut grouping = Grouping::new(|_, octaves| octaves);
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
        assert!(!grouping.register(1).unwrap().is_high());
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
        let mut grouping = Grouping::new(|_, octaves| octaves);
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
        assert!(grouping.register(0).is_none());
    }

    #[test]
    fn the_first_person_is_learnt_before_anyone_else_is_heard() {
        // Prints still changing while the first words fill them.
        let (people, grouping) = attributed(turns(&[(0, 4), (1, 4), (0, 10)]));
        assert_eq!(people, [0; 16]);
        assert!(!grouping.knows(1));
    }

    #[test]
    fn an_answer_to_the_first_words_is_not_theirs() {
        let (people, _) = attributed(turns(&[(0, 5), (1, 10)]));
        assert_eq!(people[..3], [0; 3]);
        assert_eq!(people[3..], [1; 10]);
    }

    #[test]
    fn two_people_answering_each_other_at_once_are_two() {
        let (_, grouping) = attributed(turns(&[(0, 4), (1, 4), (0, 4), (1, 10)]));
        assert!(grouping.knows(1));
        assert_eq!(grouping.now(), 1);
    }

    #[test]
    fn the_first_word_waits_for_the_next_ones() {
        let quiet = || VoicePrint {
            level: 0.0,
            ..voice(3)
        };
        let mut grouping = Grouping::new(|_, octaves| octaves);
        let mut until = 0;
        for print in [quiet(), quiet(), quiet(), voice(0), quiet(), quiet()] {
            for step in grouping.push(print).into_iter().flatten() {
                until = step.until;
            }
        }
        assert!(until <= 3, "nobody has said the word yet");
        // Alone, it is let go.
        for _ in 0..5 {
            for step in grouping.push(quiet()).into_iter().flatten() {
                until = step.until;
            }
        }
        assert_eq!(until, 9);
        assert!(!grouping.knows(0));
        assert!(grouping.lone().is_some());
    }
}

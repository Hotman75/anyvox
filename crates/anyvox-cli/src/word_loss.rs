//! Word loss between a reference text and a transcription: both are
//! normalised, aligned word by word (Levenshtein distance on words) and the
//! differences counted, overall and by position (thirds of the reference,
//! first and last sentence).
//!
//! Counts only: the words themselves are never printed.

use std::fmt::Write as _;

/// What an aligned reference word became.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Match,
    Substituted,
    Lost,
}

/// Counts of one stretch of the reference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    /// Reference words in the stretch.
    pub words: usize,
    /// Of those, the ones missing from what was heard.
    pub lost: usize,
}

/// Result of the comparison.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WordLoss {
    /// Words of the reference.
    pub reference_words: usize,
    /// Reference words missing from what was heard.
    pub lost: usize,
    /// Heard words with no counterpart in the reference.
    pub inserted: usize,
    /// Reference words heard as another word.
    pub substituted: usize,
    /// First, middle and last third of the reference.
    pub thirds: [Span; 3],
    /// First sentence of the reference.
    pub first_sentence: Span,
    /// Last sentence of the reference.
    pub last_sentence: Span,
}

/// Lowercase words of `text`, punctuation dropped (apostrophes and hyphens
/// split words, the same way on both sides).
pub fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Words of each sentence of `text` (sentences end with `.`, `!`, `?` or
/// `…`); sentences without a word are dropped.
fn sentences(text: &str) -> Vec<Vec<String>> {
    text.split(['.', '!', '?', '…', '\n'])
        .map(words)
        .filter(|sentence| !sentence.is_empty())
        .collect()
}

/// Aligns `heard` on `reference`: the operation of each reference word and
/// the number of inserted words.
fn align(reference: &[String], heard: &[String]) -> (Vec<Op>, usize) {
    let (n, m) = (reference.len(), heard.len());
    // cost[i][j]: distance between the first i reference words and j heard.
    let mut cost = vec![vec![0_usize; m + 1]; n + 1];
    for (i, row) in cost.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in cost[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let diagonal = cost[i - 1][j - 1] + usize::from(reference[i - 1] != heard[j - 1]);
            cost[i][j] = diagonal.min(cost[i - 1][j] + 1).min(cost[i][j - 1] + 1);
        }
    }
    let mut ops = vec![Op::Lost; n];
    let mut inserted = 0;
    let (mut i, mut j) = (n, m);
    while i > 0 || j > 0 {
        if i > 0 && j > 0 {
            let same = reference[i - 1] == heard[j - 1];
            if cost[i][j] == cost[i - 1][j - 1] + usize::from(!same) {
                ops[i - 1] = if same { Op::Match } else { Op::Substituted };
                i -= 1;
                j -= 1;
                continue;
            }
        }
        if i > 0 && cost[i][j] == cost[i - 1][j] + 1 {
            ops[i - 1] = Op::Lost;
            i -= 1;
        } else {
            inserted += 1;
            j -= 1;
        }
    }
    (ops, inserted)
}

fn span(ops: &[Op]) -> Span {
    Span {
        words: ops.len(),
        lost: ops.iter().filter(|op| **op == Op::Lost).count(),
    }
}

/// Compares what was `heard` with the `reference` text.
pub fn compare(reference: &str, heard: &str) -> WordLoss {
    let sentences = sentences(reference);
    let reference_words: Vec<String> = sentences.iter().flatten().cloned().collect();
    let (ops, inserted) = align(&reference_words, &words(heard));
    let n = ops.len();
    let mut thirds = [Span::default(); 3];
    for (index, op) in ops.iter().enumerate() {
        let third = &mut thirds[index * 3 / n];
        third.words += 1;
        third.lost += usize::from(*op == Op::Lost);
    }
    let first = sentences.first().map_or(0, Vec::len);
    let last = sentences.last().map_or(0, Vec::len);
    WordLoss {
        reference_words: n,
        lost: ops.iter().filter(|op| **op == Op::Lost).count(),
        inserted,
        substituted: ops.iter().filter(|op| **op == Op::Substituted).count(),
        thirds,
        first_sentence: span(&ops[..first]),
        last_sentence: span(&ops[n - last..]),
    }
}

impl WordLoss {
    /// The JSON document, numbers only.
    pub fn to_json(self) -> String {
        let mut out = String::from("{\n");
        let mut field = |name: &str, value: usize| {
            let _ = writeln!(out, "  \"{name}\": {value},");
        };
        field("reference_words", self.reference_words);
        field("lost", self.lost);
        field("inserted", self.inserted);
        field("substituted", self.substituted);
        for (name, span) in ["begin", "middle", "end"].iter().zip(self.thirds) {
            field(&format!("{name}_words"), span.words);
            field(&format!("{name}_lost"), span.lost);
        }
        field("first_sentence_words", self.first_sentence.words);
        field("first_sentence_lost", self.first_sentence.lost);
        field("last_sentence_words", self.last_sentence.words);
        let _ = write!(
            out,
            "  \"last_sentence_lost\": {}\n}}\n",
            self.last_sentence.lost
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFERENCE: &str = "Un deux trois. Quatre cinq six. Sept huit neuf.";

    #[test]
    fn identical_text_loses_nothing() {
        let loss = compare(
            REFERENCE,
            "un, deux, trois ! quatre cinq six sept huit NEUF",
        );
        assert_eq!(loss.reference_words, 9);
        assert_eq!((loss.lost, loss.inserted, loss.substituted), (0, 0, 0));
    }

    #[test]
    fn a_missing_first_word_is_lost_in_the_first_third_and_sentence() {
        let loss = compare(REFERENCE, "deux trois quatre cinq six sept huit neuf");
        assert_eq!(loss.lost, 1);
        assert_eq!(loss.thirds[0], Span { words: 3, lost: 1 });
        assert_eq!(loss.thirds[1].lost + loss.thirds[2].lost, 0);
        assert_eq!(loss.first_sentence, Span { words: 3, lost: 1 });
        assert_eq!(loss.last_sentence.lost, 0);
    }

    #[test]
    fn a_missing_end_is_lost_in_the_last_third_and_sentence() {
        let loss = compare(REFERENCE, "un deux trois quatre cinq six sept");
        assert_eq!(loss.lost, 2);
        assert_eq!(loss.thirds[2], Span { words: 3, lost: 2 });
        assert_eq!(loss.last_sentence, Span { words: 3, lost: 2 });
        assert_eq!(loss.first_sentence.lost, 0);
    }

    #[test]
    fn an_added_word_is_inserted_and_a_changed_one_substituted() {
        let loss = compare(
            REFERENCE,
            "un deux trois quatre cinq six sept huit voila neuf",
        );
        assert_eq!((loss.lost, loss.inserted, loss.substituted), (0, 1, 0));
        let loss = compare(REFERENCE, "un deux trois quatre cinq six sept huit dix");
        assert_eq!((loss.lost, loss.inserted, loss.substituted), (0, 0, 1));
    }

    #[test]
    fn nothing_heard_loses_everything() {
        let loss = compare(REFERENCE, "");
        assert_eq!(loss.lost, 9);
        assert!(loss.to_json().contains("\"last_sentence_lost\": 3\n}"));
    }
}

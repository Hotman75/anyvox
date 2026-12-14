//! `word-loss`: compares a reference text with a transcription and prints
//! the word counts as JSON (numbers only).

use crate::args::WordLossArgs;
use crate::cmd::CommandError;
use crate::console;
use crate::word_loss::compare;

/// Reads both texts and prints the comparison.
pub fn run(args: &WordLossArgs) -> Result<(), CommandError> {
    let reference = std::fs::read_to_string(&args.reference)?;
    let heard = std::fs::read_to_string(&args.heard)?;
    let loss = compare(&reference, &heard);
    if loss.reference_words == 0 {
        return Err("the reference text has no word".into());
    }
    console::out(format_args!("{}", loss.to_json().trim_end()));
    Ok(())
}

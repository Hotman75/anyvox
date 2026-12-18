//! Which voice a new person gets: the first two suit deep voices, the last
//! two high ones.

use crate::people::MAX_PEOPLE;

/// Pitch under which a voice is deep, in hertz.
const DEEP_BELOW: f32 = 165.0;

/// Voice for a person speaking at `pitch`, among those not `taken`: one
/// close to theirs if any is left. `None` once all are taken.
pub fn free_voice(pitch: Option<f32>, taken: &[usize]) -> Option<usize> {
    let high = pitch.is_some_and(|pitch| pitch >= DEEP_BELOW);
    let first = if high { MAX_PEOPLE / 2 } else { 0 };
    (0..MAX_PEOPLE)
        .map(|index| (first + index) % MAX_PEOPLE)
        .find(|voice| !taken.contains(voice))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_to_the_persons_own_while_some_are_left() {
        assert_eq!(free_voice(Some(110.0), &[]), Some(0));
        assert_eq!(free_voice(Some(210.0), &[0]), Some(2));
        assert_eq!(free_voice(Some(120.0), &[0, 2]), Some(1));
        assert_eq!(free_voice(Some(120.0), &[0, 1]), Some(2));
        assert_eq!(free_voice(Some(220.0), &[2, 3]), Some(0));
        assert_eq!(free_voice(None, &[0]), Some(1));
        assert_eq!(free_voice(None, &[0, 1, 2, 3]), None);
    }
}

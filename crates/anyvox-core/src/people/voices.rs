//! Which voice a new person gets: the first two suit deep voices, the last
//! two high ones.

use crate::people::MAX_PEOPLE;

/// Voice for a person whose own is `high` or deep, `given` being those the
/// others have: never one of the other kind, so the third deep voice of a
/// conversation shares the first one's rather than sound like a high one.
pub fn voice_for(high: bool, given: &[usize]) -> usize {
    let kind = MAX_PEOPLE / 2;
    let first = if high { kind } else { 0 };
    let shared = |voice: &usize| given.iter().filter(|other| *other == voice).count();
    (first..first + kind).min_by_key(shared).unwrap_or(first)
}

/// Whether `voice` suits a person whose own is `high` or deep.
pub fn suits(high: bool, voice: usize) -> bool {
    high == (voice >= MAX_PEOPLE / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn always_of_the_persons_own_kind() {
        assert_eq!(voice_for(false, &[]), 0);
        assert_eq!(voice_for(true, &[0]), 2);
        assert_eq!(voice_for(false, &[0, 2]), 1);
        assert_eq!(voice_for(true, &[2]), 3);
        assert_eq!(voice_for(false, &[0, 1]), 0);
        assert_eq!(voice_for(false, &[0, 1, 0]), 1);
        assert_eq!(voice_for(true, &[2, 3]), 2);
    }
}

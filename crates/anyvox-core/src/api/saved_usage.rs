//! What became of the usage saved by the previous runs.

/// Whether the day's and the month's figures go on from the saved ones. The
/// failure happens before any window is open: kept in the snapshot, so a
/// window opened later still tells it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SavedUsage {
    /// The figures include what was saved, if anything was.
    #[default]
    Read,
    /// What was saved cannot be read for now: the figures leave it out until
    /// a later try succeeds.
    Unread,
    /// What was saved made no sense and was put aside: the figures start
    /// again from zero. Stays until the user dismisses it; the next run
    /// starts without it.
    Reset,
}

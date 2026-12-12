//! `goAway` announcement, and the closure that follows if the client stays.

use std::time::Duration;

/// Sends `goAway` `after` the `setupComplete` message, then closes with
/// `1008` once `time_left` has passed if the client is still connected
/// (observed: `timeLeft` `"50s"` at 57 min 10 s, closure at 58 min).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoAwayBehavior {
    /// Delay after `setupComplete` (scenario time).
    pub after: Duration,
    /// Value announced in `goAway.timeLeft`.
    pub time_left: Duration,
    /// Closes with `1008` when `time_left` has passed.
    pub close_if_ignored: bool,
}

impl GoAwayBehavior {
    /// The observed timing: `goAway` at 3 430 s, 50 s left, then `1008`.
    pub fn observed() -> Self {
        Self {
            after: Duration::from_secs(3430),
            time_left: Duration::from_secs(50),
            close_if_ignored: true,
        }
    }
}

/// `timeLeft` as the service writes it: protobuf JSON duration, such as
/// `"50s"` (observed) or `"1.5s"`.
pub fn format_time_left(time_left: Duration) -> String {
    if time_left.subsec_nanos() == 0 {
        format!("{}s", time_left.as_secs())
    } else {
        let text = format!("{:.9}", time_left.as_secs_f64());
        format!("{}s", text.trim_end_matches('0'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_the_service() {
        assert_eq!(format_time_left(Duration::from_secs(50)), "50s");
        assert_eq!(format_time_left(Duration::from_millis(1500)), "1.5s");
    }
}

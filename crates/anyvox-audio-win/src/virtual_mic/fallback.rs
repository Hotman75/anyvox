//! Falling back to another playback end of the virtual cable when the one
//! asked for is busy.
//!
//! VB-Cable serves one playback stream at a time on an end: when another
//! application already plays into it (the cable chosen as the Windows
//! default output, say), opening it is refused as in use. The cable has
//! other playback ends feeding the same recording end, so playing into one
//! of them reaches the call application all the same.
//!
//! Pure logic, kept apart from WASAPI so it is tested without devices.

use std::cmp::Ordering;

use anyvox_core::ports::devices::DeviceId;

/// One playback end of the cable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CableEnd {
    pub(crate) id: DeviceId,
    /// Channels of the end's own device format, when known.
    pub(crate) channels: Option<u16>,
}

/// Preferred end first: the fewest channels (VB-Cable also exposes a
/// 16-channel playback end feeding the same cable), then the smallest id, so
/// the order is stable.
pub(crate) fn preference(
    a_channels: Option<u16>,
    a_id: &DeviceId,
    b_channels: Option<u16>,
    b_id: &DeviceId,
) -> Ordering {
    let channels = |c: Option<u16>| c.unwrap_or(u16::MAX);
    channels(a_channels)
        .cmp(&channels(b_channels))
        .then_with(|| a_id.as_str().cmp(b_id.as_str()))
}

/// The other ends of the cable to try, in order of preference, when
/// `refused` was refused. Empty when `refused` is not an end of the cable:
/// any other endpoint keeps its own error.
pub(crate) fn fallback_order(refused: &DeviceId, ends: &[CableEnd]) -> Vec<DeviceId> {
    if !ends.iter().any(|end| &end.id == refused) {
        return Vec::new();
    }
    let mut others: Vec<&CableEnd> = ends.iter().filter(|end| &end.id != refused).collect();
    others.sort_by(|a, b| preference(a.channels, &a.id, b.channels, &b.id));
    let mut order: Vec<DeviceId> = Vec::with_capacity(others.len());
    for end in others {
        if !order.contains(&end.id) {
            order.push(end.id.clone());
        }
    }
    order
}

/// What [`open_with_fallback`] opened.
#[derive(Debug)]
pub(crate) struct Opened<T> {
    pub(crate) stream: T,
    /// Another end of the cable than the one asked for.
    pub(crate) fell_back: bool,
}

/// Opens `requested` with `open`; when that is refused because the endpoint
/// is busy (`is_busy`), tries in turn the ends `alternatives` gives (asked
/// for only then) and keeps the first that opens.
///
/// Any other failure, or no end that opens, returns the first error: the
/// caller sees the endpoint it asked for as busy.
pub(crate) fn open_with_fallback<T, E>(
    requested: &DeviceId,
    mut open: impl FnMut(&DeviceId) -> Result<T, E>,
    is_busy: impl Fn(&E) -> bool,
    alternatives: impl FnOnce(&DeviceId) -> Vec<DeviceId>,
) -> Result<Opened<T>, E> {
    let refusal = match open(requested) {
        Ok(stream) => {
            return Ok(Opened {
                stream,
                fell_back: false,
            });
        }
        Err(err) => err,
    };
    if !is_busy(&refusal) {
        return Err(refusal);
    }
    for id in alternatives(requested) {
        if let Ok(stream) = open(&id) {
            return Ok(Opened {
                stream,
                fell_back: true,
            });
        }
    }
    Err(refusal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> DeviceId {
        DeviceId::new(text)
    }

    fn end(text: &str, channels: Option<u16>) -> CableEnd {
        CableEnd {
            id: id(text),
            channels,
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Fail {
        Busy,
        Other,
    }

    fn is_busy(err: &Fail) -> bool {
        *err == Fail::Busy
    }

    #[test]
    fn the_other_ends_come_in_order_of_preference() {
        let ends = [
            end("c", Some(16)),
            end("input", Some(2)),
            end("b", None),
            end("a", Some(16)),
        ];
        assert_eq!(
            fallback_order(&id("input"), &ends),
            [id("a"), id("c"), id("b")]
        );
    }

    #[test]
    fn the_preferred_end_is_a_fallback_for_the_16_channel_one() {
        let ends = [end("in16", Some(16)), end("input", Some(2))];
        assert_eq!(fallback_order(&id("in16"), &ends), [id("input")]);
    }

    #[test]
    fn no_fallback_for_an_endpoint_outside_the_cable() {
        let ends = [end("input", Some(2)), end("in16", Some(16))];
        assert!(fallback_order(&id("headphones"), &ends).is_empty());
    }

    #[test]
    fn no_fallback_for_a_cable_with_a_single_end() {
        assert!(fallback_order(&id("input"), &[end("input", Some(2))]).is_empty());
    }

    #[test]
    fn an_end_listed_twice_is_tried_once() {
        let ends = [
            end("input", Some(2)),
            end("in16", Some(16)),
            end("in16", Some(16)),
        ];
        assert_eq!(fallback_order(&id("input"), &ends), [id("in16")]);
    }

    #[test]
    fn the_requested_end_is_kept_when_it_opens() {
        let mut asked = false;
        let opened = open_with_fallback(
            &id("input"),
            |id| Ok::<_, Fail>(id.clone()),
            is_busy,
            |_| {
                asked = true;
                vec![id("in16")]
            },
        )
        .expect("opens");
        assert_eq!(opened.stream, id("input"));
        assert!(!opened.fell_back);
        assert!(!asked, "no enumeration when the first opening works");
    }

    #[test]
    fn a_busy_end_falls_back_to_the_next_that_opens() {
        let mut tried = Vec::new();
        let opened = open_with_fallback(
            &id("input"),
            |id| {
                tried.push(id.clone());
                match id.as_str() {
                    "input" | "first" => Err(Fail::Busy),
                    _ => Ok(id.clone()),
                }
            },
            is_busy,
            |refused| {
                assert_eq!(refused, &id("input"));
                vec![id("first"), id("second"), id("third")]
            },
        )
        .expect("falls back");
        assert_eq!(opened.stream, id("second"));
        assert!(opened.fell_back);
        assert_eq!(tried, [id("input"), id("first"), id("second")]);
    }

    #[test]
    fn another_failure_does_not_fall_back() {
        let result = open_with_fallback(
            &id("input"),
            |id| match id.as_str() {
                "input" => Err(Fail::Other),
                _ => Ok(()),
            },
            is_busy,
            |_| panic!("no fallback for a failure other than busy"),
        );
        assert_eq!(result.err(), Some(Fail::Other));
    }

    #[test]
    fn every_end_busy_reports_the_first_refusal() {
        let result = open_with_fallback(
            &id("input"),
            |id| match id.as_str() {
                "input" => Err::<(), _>(Fail::Busy),
                _ => Err(Fail::Other),
            },
            is_busy,
            |_| vec![id("in16")],
        );
        assert_eq!(result.err(), Some(Fail::Busy));
    }

    #[test]
    fn a_busy_endpoint_without_alternatives_keeps_its_error() {
        let result = open_with_fallback(
            &id("headphones"),
            |_| Err::<(), _>(Fail::Busy),
            is_busy,
            |_| Vec::new(),
        );
        assert_eq!(result.err(), Some(Fail::Busy));
    }
}

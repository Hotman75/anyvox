//! Turns of the previews: one at a time, the latest the user asked for.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::dto::request::RequestDto;
use crate::request_order::RequestOrder;

/// A preview's turn: over as soon as another one starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

impl Ticket {
    /// Turn of a request that came too late: turns count from 1, and a
    /// later one has started.
    const OVER: Self = Self(0);
}

/// Gives the turns.
#[derive(Debug, Default)]
pub struct Turns {
    order: RequestOrder,
    turn: AtomicU64,
}

impl Turns {
    /// Starts the turn of `request`, which ends the previous one. Already
    /// over when a later request was seen first.
    pub fn begin(&self, request: RequestDto) -> Ticket {
        self.order
            .run(request, || self.next())
            .unwrap_or(Ticket::OVER)
    }

    /// Ends the turn under way, if any.
    pub fn end(&self) {
        let _ = self.next();
    }

    /// Whether `ticket`'s turn is over.
    pub fn is_over(&self, ticket: Ticket) -> bool {
        self.turn.load(Ordering::Acquire) != ticket.0
    }

    fn next(&self) -> Ticket {
        Ticket(self.turn.fetch_add(1, Ordering::AcqRel) + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn request(number: u64) -> RequestDto {
        RequestDto { page: 1, number }
    }

    #[test]
    fn the_latest_request_keeps_its_turn_whatever_the_arrival() {
        let turns = Turns::default();
        let second = turns.begin(request(2));
        let first = turns.begin(request(1));
        assert!(turns.is_over(first));
        assert!(!turns.is_over(second));
        turns.end();
        assert!(turns.is_over(second));
    }
}

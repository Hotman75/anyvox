//! Keeps the order the user asked things in, whatever order the commands
//! run in: a request that arrives after a later one does nothing.

use std::sync::{Mutex, PoisonError};

use crate::dto::request::RequestDto;

/// The latest request carried out.
#[derive(Debug, Default)]
pub struct RequestOrder(Mutex<Option<RequestDto>>);

impl RequestOrder {
    /// Runs `work` unless a later request than `request` already ran;
    /// `None` then. One at a time, so works end in the order of their
    /// requests: `work` must be quick.
    pub fn run<T>(&self, request: RequestDto, work: impl FnOnce() -> T) -> Option<T> {
        let mut latest = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if latest.is_some_and(|latest| !request.is_after(latest)) {
            return None;
        }
        *latest = Some(request);
        Some(work())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn request(page: u64, number: u64) -> RequestDto {
        RequestDto { page, number }
    }

    #[test]
    fn a_late_request_does_nothing() {
        let order = RequestOrder::default();
        assert_eq!(order.run(request(1, 2), || "second"), Some("second"));
        assert_eq!(order.run(request(1, 1), || "first"), None);
        assert_eq!(order.run(request(1, 3), || "third"), Some("third"));
    }

    #[test]
    fn a_new_page_starts_its_own_numbers() {
        let order = RequestOrder::default();
        assert_eq!(order.run(request(5, 9), || ()), Some(()));
        // Even after the clock that names pages went back.
        assert_eq!(order.run(request(4, 1), || ()), Some(()));
        assert_eq!(order.run(request(4, 1), || ()), None);
    }
}

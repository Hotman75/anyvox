//! Number a page gives to its requests, for those whose order matters:
//! asynchronous commands run in any order.

use serde::Deserialize;

/// A request's place among those of its page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestDto {
    /// The page that asks, told apart from the one shown before it.
    pub page: u64,
    /// Grows with each request of the page.
    pub number: u64,
}

impl RequestDto {
    /// Whether the user asked for this after `other`. Pages follow one
    /// another: a request of another page is always the later one.
    pub const fn is_after(self, other: Self) -> bool {
        self.page != other.page || self.number > other.number
    }
}

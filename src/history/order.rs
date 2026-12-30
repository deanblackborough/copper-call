// The orders the history list can be shown in. Nothing in here draws anything.

use crate::history::{self, Entry, Outcome};

/// What the list is ordered by. Within each, the newest come first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Newest,
    Url,
    Method,
    Status,
}

impl Order {
    /// Every order, for the dropdown to offer.
    pub const ALL: [Order; 4] = [Order::Newest, Order::Url, Order::Method, Order::Status];

    /// What the dropdown calls it.
    pub fn name(self) -> &'static str {
        match self {
            Order::Newest => "Newest first",
            Order::Url => "By URL",
            Order::Method => "By method",
            Order::Status => "By status",
        }
    }

    /// Puts entries that are newest first into this order.
    pub fn sort(self, entries: &mut [&Entry]) {
        // These sorts are "stable": entries that compare equal stay as they
        // were, which here is newest first.
        match self {
            Order::Newest => {}
            // "cached" works each key out once, rather than at every comparison,
            // as making one means making a new `String`.
            Order::Url => entries.sort_by_cached_key(|entry| history::after_scheme(&entry.url)),
            // `cmp` says which of two comes first, like PHP's `<=>`.
            Order::Method => entries.sort_by(|a, b| a.method.as_str().cmp(b.method.as_str())),
            Order::Status => entries.sort_by_key(|entry| status_rank(entry.outcome)),
        }
    }
}

/// Where an outcome comes by status: the codes from low to high, then the calls
/// that failed, then one still waiting. No code is as high as 1000.
fn status_rank(outcome: Outcome) -> u16 {
    match outcome {
        Outcome::Replied(status) => status.as_u16(),
        Outcome::Failed => 1000,
        Outcome::Waiting => 1001,
    }
}

#[cfg(test)]
mod tests {
    use chrono::Local;
    use http::{Method, StatusCode};

    use super::*;

    fn entry(method: Method, url: &str, outcome: Outcome) -> Entry {
        Entry {
            method,
            url: url.to_string(),
            sent_at: Local::now(),
            outcome,
        }
    }

    /// The URLs of these entries once they are in `order`.
    fn urls_in(order: Order, newest_first: &[Entry]) -> Vec<&str> {
        let mut entries: Vec<&Entry> = newest_first.iter().collect();
        order.sort(&mut entries);
        entries.iter().map(|entry| entry.url.as_str()).collect()
    }

    #[test]
    fn each_order_puts_the_same_entries_its_own_way() {
        let entries: [Entry; 3] = [
            entry(Method::GET, "http://localhost/teams", Outcome::Failed),
            entry(
                Method::POST,
                "https://example.com/Users",
                Outcome::Replied(StatusCode::NOT_FOUND),
            ),
            entry(
                Method::GET,
                "https://example.com/users",
                Outcome::Replied(StatusCode::OK),
            ),
        ];
        let [teams, capital_users, users]: [&str; 3] = [
            "http://localhost/teams",
            "https://example.com/Users",
            "https://example.com/users",
        ];

        assert_eq!(
            urls_in(Order::Newest, &entries),
            [teams, capital_users, users]
        );
        // By server and path, whatever the scheme and the case of the letters.
        assert_eq!(urls_in(Order::Url, &entries), [capital_users, users, teams]);
        assert_eq!(
            urls_in(Order::Method, &entries),
            [teams, users, capital_users]
        );
        assert_eq!(
            urls_in(Order::Status, &entries),
            [users, capital_users, teams]
        );
    }
}

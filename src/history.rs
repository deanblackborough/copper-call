// What has been sent since the app started, listed once for each method and URL.
// It is kept in memory only, so closing the app forgets it.

use chrono::{DateTime, Local};
use http::{Method, StatusCode};

/// How the latest call of an entry ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Sent, and no reply yet.
    Waiting,
    /// The server answered, with this code.
    Replied(StatusCode),
    /// Nothing came back, so there is no code.
    Failed,
}

/// One method and URL, and what happened the last time it was sent.
pub struct Entry {
    pub method: Method,
    pub url: String,
    // `<Local>` is the time zone: the one your computer is set to.
    pub sent_at: DateTime<Local>,
    pub outcome: Outcome,
}

#[derive(Default)]
pub struct History {
    // `Vec` is a list that can grow, like a PHP array with numbered keys. The
    // most recently sent is at the end. It isn't `pub`, so only the methods
    // below can change it.
    entries: Vec<Entry>,
}

impl History {
    /// Notes a request that is going out now. A method and URL already listed
    /// move to the end with the new time, so they are never listed twice.
    pub fn record(&mut self, method: Method, url: String) {
        // `retain` keeps the entries the closure answers `true` for, like PHP's
        // `array_filter`. Here that is every entry except an older copy of this.
        self.entries
            .retain(|entry| entry.method != method || entry.url != url);

        self.entries.push(Entry {
            method,
            url,
            sent_at: Local::now(),
            outcome: Outcome::Waiting,
        });
    }

    /// Records how the waiting call ended. Only one call is made at a time, so
    /// it can only be the last entry. With nothing waiting, nothing changes.
    pub fn finish(&mut self, outcome: Outcome) {
        // `last_mut` lends out the last entry to be changed, if there is one.
        if let Some(entry) = self.entries.last_mut()
            && entry.outcome == Outcome::Waiting
        {
            entry.outcome = outcome;
        }
    }

    /// The entries, least recently sent first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}

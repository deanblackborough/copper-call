// What has been sent, listed once for each method and URL. It is written to a
// file after every change, so that it is still there next time.

// Reading and writing that file is in `src/history/file.rs`.
pub mod file;

use std::path::PathBuf;

use chrono::{DateTime, Local};
use http::{Method, StatusCode};

use crate::request::url_parts;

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
    // `DateTime` is "generic": the type in `<>` is its time zone. `Local` is the
    // one your computer is set to.
    pub sent_at: DateTime<Local>,
    pub outcome: Outcome,
}

#[derive(Default)]
pub struct History {
    // `Vec` is a list that can grow, like a PHP array with numbered keys. The
    // most recently sent is at the end. It isn't `pub`, so only the methods
    // below can change it.
    entries: Vec<Entry>,
    // Where changes are written. `None` keeps the history in memory only.
    path: Option<PathBuf>,
    // Why the file couldn't be read or written, to be shown.
    problem: Option<String>,
}

impl History {
    /// Reads the history in the file at `path`, and writes later changes to it.
    pub fn kept_in(path: PathBuf) -> History {
        match file::read(&path) {
            Ok(entries) => History {
                entries,
                path: Some(path),
                problem: None,
            },
            // Without knowing what is in the file, it is safer to leave it alone
            // than to write over it.
            Err(error) => History {
                problem: Some(format!("History is not being saved: {error}")),
                ..History::default()
            },
        }
    }

    /// Notes a request that is going out now. A method and URL already listed
    /// move to the end with the new time, so they are never listed twice. A login
    /// in the URL is not kept, as the file is plain text.
    pub fn record(&mut self, method: Method, url: String) {
        // Done here, so that no caller can forget it. A second `url` hides the
        // first for the rest of the function, which is called "shadowing".
        let url: String = url_parts::without_login(&url);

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
        self.save();
    }

    /// Records how the waiting call ended. Only one call is made at a time, so
    /// it can only be the last entry. With nothing waiting, nothing changes.
    pub fn finish(&mut self, outcome: Outcome) {
        // `last_mut` lends out the last entry to be changed, if there is one.
        if let Some(entry) = self.entries.last_mut()
            && entry.outcome == Outcome::Waiting
        {
            entry.outcome = outcome;
            self.save();
        }
    }

    /// The bytes held by the list and the URLs in it.
    pub fn held_bytes(&self) -> usize {
        let list: usize = self.entries.capacity() * std::mem::size_of::<Entry>();
        // `map` turns each entry into its URL's size, and `sum` adds them up.
        let urls: usize = self.entries.iter().map(|entry| entry.url.capacity()).sum();
        list + urls
    }

    /// The entries, least recently sent first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Past URLs that have `typed` in them, ignoring their scheme and the case
    /// of the letters. Those that start with it come first, and the latest used
    /// first among each. `current`, the URL as it stands, is left out.
    pub fn urls_matching(&self, typed: &str, current: &str, limit: usize) -> Vec<String> {
        let typed: String = typed.trim().to_ascii_lowercase();
        if typed.is_empty() {
            return Vec::new();
        }

        // These borrow the URLs, so only the ones handed back are copied.
        let mut starting: Vec<&str> = Vec::new();
        let mut containing: Vec<&str> = Vec::new();

        // Newest first.
        for entry in self.entries.iter().rev() {
            // Nothing found from here on could make it into the answer.
            if starting.len() == limit {
                break;
            }

            let url: &str = &entry.url;
            if url == current {
                continue;
            }
            // `map_or` gives the first value for `None`, and otherwise what the
            // closure makes of what is inside.
            let after_scheme: String = url
                .split_once("://")
                .map_or(url, |(_, rest)| rest)
                .to_ascii_lowercase();

            let list: &mut Vec<&str> = if after_scheme.starts_with(&typed) {
                &mut starting
            } else if containing.len() < limit && after_scheme.contains(&typed) {
                &mut containing
            } else {
                continue;
            };
            // A URL sent with two methods is in the history twice.
            if !list.contains(&url) {
                list.push(url);
            }
        }

        // `chain` walks one list and then the other.
        starting
            .into_iter()
            .chain(containing)
            .take(limit)
            .map(str::to_string)
            .collect()
    }

    /// What has gone wrong with the file, if anything.
    pub fn problem(&self) -> Option<&str> {
        // `as_deref` lends the text inside as a `&str`, without copying it.
        self.problem.as_deref()
    }

    /// Writes the history to its file, if it has one.
    fn save(&mut self) {
        let Some(path) = &self.path else {
            return;
        };
        // `err` gives `None` when it worked, which also clears an old problem.
        self.problem = file::write(path, &self.entries)
            .err()
            .map(|error| format!("History was not saved: {error}"));
    }
}

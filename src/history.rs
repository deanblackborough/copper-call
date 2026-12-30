// What has been sent, listed once for each method and URL. It is written to a
// file after every change, so that it is still there next time.

// Reading and writing that file is in `src/history/file.rs`, and the orders the
// list can be shown in are in `src/history/order.rs`.
pub mod file;
pub mod order;

use std::collections::HashSet;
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

impl Outcome {
    /// The few characters a row shows for it. The search looks at these too, so
    /// what you can see is what you can find.
    pub fn label(&self) -> &str {
        match self {
            Outcome::Waiting => "…",
            Outcome::Replied(status) => status.as_str(),
            Outcome::Failed => "ERR",
        }
    }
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
            Ok(saved) => {
                // An older version may have saved what is no longer kept.
                let (entries, changed): (Vec<Entry>, bool) = cleaned(saved);
                let mut history: History = History {
                    entries,
                    path: Some(path),
                    problem: None,
                };
                // Written back at once, so that what was taken out leaves the
                // disk now, not at the next call.
                if changed {
                    history.save();
                }
                history
            }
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
    /// or a query in the URL is not kept, as the file is plain text.
    pub fn record(&mut self, method: Method, url: String) {
        // Done here, so that no caller can forget it. A second `url` hides the
        // first for the rest of the function, which is called "shadowing".
        let url: String = url_to_keep(&url);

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

    /// Takes this method and URL off the list, if they are on it. There can only
    /// be one such entry, as `record` never lists two.
    pub fn remove(&mut self, method: &Method, url: &str) {
        // `method` is borrowed here, and `*` reads the value it points at.
        self.entries
            .retain(|entry| entry.method != *method || entry.url != url);
        self.save();
    }

    /// Takes everything off the list.
    pub fn clear(&mut self) {
        self.entries.clear();
        // `clear` keeps the room the list had, in case it fills again. This
        // hands it back.
        self.entries.shrink_to_fit();
        self.save();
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

    /// The entries with every word of `text` somewhere in their method, URL or
    /// status, newest first. With no words, that is all of them.
    pub fn search(&self, text: &str) -> Vec<&Entry> {
        let words: Vec<String> = text
            .split_whitespace()
            .map(str::to_ascii_lowercase)
            .collect();

        // These are borrowed entries (`&Entry`), so nothing in them is copied.
        self.entries
            .iter()
            .rev()
            .filter(|entry| shows_all(entry, &words))
            .collect()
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
            let rest: String = after_scheme(url);

            let list: &mut Vec<&str> = if rest.starts_with(&typed) {
                &mut starting
            } else if containing.len() < limit && rest.contains(&typed) {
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

/// A URL without its scheme and in lower case, for matching and ordering.
fn after_scheme(url: &str) -> String {
    // `map_or` gives the first value for `None`, and otherwise what the closure
    // makes of what is inside.
    url.split_once("://")
        .map_or(url, |(_, rest)| rest)
        .to_ascii_lowercase()
}

/// Whether what a row shows has every one of `words` in it, ignoring case.
fn shows_all(entry: &Entry, words: &[String]) -> bool {
    // Saves putting the text together for each entry while nothing is searched.
    if words.is_empty() {
        return true;
    }

    let shown: String = format!(
        "{} {} {}",
        entry.method,
        url_parts::without_https(&entry.url),
        entry.outcome.label()
    )
    .to_ascii_lowercase();

    // `all` is true if the closure answers `true` for every word.
    words.iter().all(|word| shown.contains(word))
}

/// The URL as the history may keep it.
fn url_to_keep(url: &str) -> String {
    let url: String = url_parts::without_login(url);
    url_parts::without_query(&url).to_string()
}

/// The saved entries as they may be kept now, and whether any had to change.
/// Version 1.0.0 saved queries. With those gone, two rows may turn out to have
/// the same method and URL, and then only the newer one stays.
fn cleaned(saved: Vec<Entry>) -> (Vec<Entry>, bool) {
    // A `HashSet` holds each value once, like the keys of a PHP array.
    let mut seen: HashSet<(Method, String)> = HashSet::new();
    let mut kept: Vec<Entry> = Vec::new();
    let mut changed: bool = false;

    // Newest first, so that it is the newest of each that stays. `into_iter`
    // moves the entries out of `saved`, so each is ours to change and keep.
    for mut entry in saved.into_iter().rev() {
        let url: String = url_to_keep(&entry.url);
        if url != entry.url {
            entry.url = url;
            changed = true;
        }
        // `insert` answers `false` if the set already had it.
        if seen.insert((entry.method.clone(), entry.url.clone())) {
            kept.push(entry);
        } else {
            changed = true;
        }
    }

    // Back to oldest first.
    kept.reverse();
    (kept, changed)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A file for one test, well away from the real history. The name keeps the
    /// tests apart, and the process id keeps two runs of them apart.
    fn temporary_file(test: &str) -> PathBuf {
        let name: String = format!("copper-call-{test}-{}.jsonl", std::process::id());
        std::env::temp_dir().join(name)
    }

    #[test]
    fn removing_an_entry_leaves_the_others() {
        let mut history: History = History::default();
        history.record(Method::GET, "https://example.com/users".to_string());
        history.record(Method::HEAD, "https://example.com/users".to_string());
        history.record(Method::GET, "https://example.com/teams".to_string());

        history.remove(&Method::GET, "https://example.com/users");

        assert_eq!(history.entries().len(), 2);
        assert_eq!(history.entries()[0].method, Method::HEAD);
        assert_eq!(history.entries()[1].url, "https://example.com/teams");
    }

    #[test]
    fn a_reply_to_a_removed_entry_changes_no_other() {
        let mut history: History = History::default();
        history.record(Method::GET, "https://example.com/users".to_string());
        history.finish(Outcome::Failed);
        history.record(Method::GET, "https://example.com/teams".to_string());

        // Deleted while its reply is still on the way.
        history.remove(&Method::GET, "https://example.com/teams");
        history.finish(Outcome::Replied(StatusCode::OK));

        assert_eq!(history.entries()[0].outcome, Outcome::Failed);
    }

    #[test]
    fn a_cleared_history_is_still_empty_when_read_again() {
        let path: PathBuf = temporary_file("cleared");
        let mut history: History = History::kept_in(path.clone());
        history.record(Method::GET, "https://example.com/users".to_string());

        history.clear();
        let read_again: History = History::kept_in(path.clone());
        fs::remove_file(&path).expect("the temporary file should be removed");

        assert!(read_again.entries().is_empty());
    }

    /// Three requests that differ in every way a search looks at.
    fn three_requests() -> History {
        let mut history: History = History::default();
        history.record(Method::GET, "https://example.com/users".to_string());
        history.finish(Outcome::Replied(StatusCode::OK));
        history.record(Method::POST, "https://example.com/Users".to_string());
        history.finish(Outcome::Replied(StatusCode::NOT_FOUND));
        history.record(Method::GET, "http://localhost/teams".to_string());
        history.finish(Outcome::Failed);
        history
    }

    /// The URLs a search finds, copied to make them easy to compare.
    fn found(history: &History, text: &str) -> Vec<String> {
        history
            .search(text)
            .iter()
            .map(|entry| entry.url.clone())
            .collect()
    }

    #[test]
    fn a_search_ignores_case_and_lists_the_newest_first() {
        let history: History = three_requests();

        assert_eq!(found(&history, "").len(), 3);
        // `vec!` makes a `Vec` from the values written out.
        assert_eq!(
            found(&history, "USERS"),
            vec!["https://example.com/Users", "https://example.com/users"]
        );
        assert!(found(&history, "nothing").is_empty());
    }

    #[test]
    fn every_word_of_a_search_has_to_be_in_the_row() {
        let history: History = three_requests();

        assert_eq!(
            found(&history, "post users"),
            vec!["https://example.com/Users"]
        );
        assert_eq!(found(&history, "404"), vec!["https://example.com/Users"]);
        assert_eq!(found(&history, "err"), vec!["http://localhost/teams"]);
        // A row leaves `https://` out, so only the `http://` one has "http".
        assert_eq!(found(&history, "http"), vec!["http://localhost/teams"]);
    }

    #[test]
    fn a_query_is_never_kept() {
        // A `default` history has no file, so nothing is written.
        let mut history: History = History::default();
        let url: String = "https://example.com/users?api_key=secret#top".to_string();

        history.record(Method::GET, url);

        assert_eq!(history.entries()[0].url, "https://example.com/users");
    }

    #[test]
    fn urls_that_differ_only_in_their_query_share_a_row() {
        let mut history: History = History::default();

        history.record(Method::GET, "https://example.com/users?page=1".to_string());
        history.record(Method::GET, "https://example.com/users?page=2".to_string());
        // Another method still has a row of its own.
        history.record(Method::HEAD, "https://example.com/users?page=2".to_string());

        assert_eq!(history.entries().len(), 2);
    }

    #[test]
    fn a_saved_query_is_removed_from_the_file_when_it_is_read() {
        let path: PathBuf = temporary_file("saved-query");
        // Two lines as 1.0.0 would have saved them. `r#"..."#` is a "raw" string,
        // in which quotes need no backslash. `concat!` joins them into one.
        let saved: &str = concat!(
            r#"{"method":"GET","url":"https://example.com/users?key=old","sent_at":"2026-12-01T10:00:00Z","status":200}"#,
            "\n",
            r#"{"method":"GET","url":"https://example.com/users?key=new","sent_at":"2026-12-02T10:00:00Z","status":404}"#,
            "\n",
        );
        // `expect` stops the test with this message if it didn't work.
        fs::write(&path, saved).expect("the temporary file should be written");

        let history: History = History::kept_in(path.clone());
        let written: String = fs::read_to_string(&path).expect("the file should still be there");
        fs::remove_file(&path).expect("the temporary file should be removed");

        // One row, from the newer of the two.
        assert_eq!(history.entries().len(), 1);
        assert_eq!(history.entries()[0].url, "https://example.com/users");
        assert_eq!(
            history.entries()[0].outcome,
            Outcome::Replied(StatusCode::NOT_FOUND)
        );
        assert!(!written.contains("key="));
    }
}

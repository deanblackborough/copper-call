// Reads and writes the history file: one request to a line, as JSON, oldest
// first. No bodies and no headers are written, as either may hold secrets, and
// `History` takes any login and query off a URL before it gets here. Nothing in
// here draws anything.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use http::{Method, StatusCode};
use serde::{Deserialize, Serialize};

use crate::history::{Entry, Outcome};

// The most the file may hold: 1 MB. The oldest requests are left out past that.
const LARGEST_FILE: usize = 1024 * 1024;

// A debug build has a file of its own, so that trying things out leaves the real
// history alone. `cfg!` is `true` or `false`, decided while compiling.
const FILE_NAME: &str = if cfg!(debug_assertions) {
    "history-dev.jsonl"
} else {
    "history.jsonl"
};

/// One line of the file. `Method` and `StatusCode` can't be written out as they
/// are, so this holds plain text and a number.
// `derive` writes the code that turns this into JSON and back, much like
// `json_encode` and `json_decode` but checked against these types.
#[derive(Serialize, Deserialize)]
struct Line {
    method: String,
    url: String,
    sent_at: DateTime<Local>,
    // `None`, written as `null`, if no reply came.
    status: Option<u16>,
}

/// Where the history is kept: the Mac's folder for each app's own data.
pub fn default_path() -> Option<PathBuf> {
    let home: PathBuf = std::env::home_dir()?;
    let folder: PathBuf = home.join("Library/Application Support/Copper Call");

    Some(folder.join(FILE_NAME))
}

/// The entries in the file, oldest first. A file that isn't there yet is an empty
/// history, and a line that makes no sense is skipped.
pub fn read(path: &Path) -> io::Result<Vec<Entry>> {
    // Read as bytes, so that one damaged line doesn't spoil the others.
    let bytes: Vec<u8> = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };

    // `filter_map` keeps what is inside each `Some`, and drops each `None`.
    Ok(bytes
        .split(|byte| *byte == b'\n')
        .filter_map(from_line)
        .collect())
}

/// Replaces the file with these entries, making its folder if need be.
pub fn write(path: &Path, entries: &[Entry]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }

    // Written beside the old file and then moved over it, so that quitting half
    // way through can't leave half a history.
    let unfinished: PathBuf = path.with_extension("tmp");
    fs::write(&unfinished, to_text(entries, LARGEST_FILE))?;
    fs::rename(&unfinished, path)
}

/// The newest entries that fit in `limit` bytes, one to a line, oldest first.
fn to_text(entries: &[Entry], limit: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut size: usize = 0;

    // Newest first, so that it is the oldest that get left out.
    for line in entries.iter().rev().filter_map(to_line) {
        size += line.len();
        if size > limit {
            break;
        }
        lines.push(line);
    }

    lines.reverse();
    lines.concat()
}

/// An entry as one line, with its line break.
fn to_line(entry: &Entry) -> Option<String> {
    let status: Option<u16> = match entry.outcome {
        Outcome::Replied(status) => Some(status.as_u16()),
        // Still waiting when the app quits means that no reply ever came.
        Outcome::Waiting | Outcome::Failed => None,
    };
    let line: Line = Line {
        method: entry.method.as_str().to_string(),
        url: entry.url.clone(),
        sent_at: entry.sent_at,
        status,
    };

    // JSON writes a line break inside text as `\n`, so this stays on one line.
    let json: String = serde_json::to_string(&line).ok()?;
    Some(format!("{json}\n"))
}

fn from_line(line: &[u8]) -> Option<Entry> {
    let line: Line = serde_json::from_slice(line).ok()?;
    let outcome: Outcome = match line.status {
        Some(code) => Outcome::Replied(StatusCode::from_u16(code).ok()?),
        None => Outcome::Failed,
    };

    Some(Entry {
        method: Method::from_bytes(line.method.as_bytes()).ok()?,
        url: line.url,
        sent_at: line.sent_at,
        outcome,
    })
}

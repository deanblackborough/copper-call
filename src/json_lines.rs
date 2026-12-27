// Tidied JSON, with a note of where each of its lines starts, so that any one line
// can be had without reading through those before it. Nothing in here draws
// anything.

// Nothing asks for a line until the JSON view is drawn from these, and Rust warns
// about unused code. `expect` silences that, and unlike `allow` it complains once
// there is nothing left to silence, so it won't be forgotten. `#!` means it covers
// the whole file.
#![expect(dead_code, reason = "the JSON view will use these")]

pub struct JsonLines {
    text: String,
    // Where each line starts, counted in bytes from the start of `text`.
    starts: Vec<usize>,
}

impl JsonLines {
    /// Reads through `text` once, noting the line starts. The `String` is moved
    /// in, not copied.
    pub fn new(text: String) -> JsonLines {
        let mut starts: Vec<usize> = vec![0];
        // `match_indices` gives each match with its position. `_` ignores the
        // match itself, which is always the line break.
        for (line_break, _) in text.match_indices('\n') {
            // The next line starts just past the break, which is one byte long.
            starts.push(line_break + 1);
        }

        JsonLines { text, starts }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn into_text(self) -> String {
        self.text
    }

    pub fn count(&self) -> usize {
        self.starts.len()
    }

    /// The line at `row`, counting from 0, without its line break. `None` if
    /// there is no such line.
    // The `&str` is a "slice": a view into `self.text`, with nothing copied. In
    // full this is `fn line<'a>(&'a self, ..) -> Option<&'a str>`, so a line
    // can't be kept after the `JsonLines` is gone. Rust lets us leave the `'a`
    // out when there is only `&self` it could be borrowing from.
    pub fn line(&self, row: usize) -> Option<&str> {
        // `get` gives `None` past the end, where `[row]` would crash.
        let start: usize = *self.starts.get(row)?;
        let end: usize = match self.starts.get(row + 1) {
            // Just before the next line is this line's break.
            Some(next_start) => next_start - 1,
            None => self.text.len(),
        };

        Some(&self.text[start..end])
    }
}

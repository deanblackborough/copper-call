// Tidied JSON, with a note of where each of its lines starts, so that any one line
// can be had without reading through those before it. Nothing in here draws
// anything.

// Lives in `src/json_lines/`. `pub` lets the view reach it.
pub mod tokens;

// The most of one line that is shown, in characters.
const LONGEST_SHOWN: usize = 2_000;

pub struct JsonLines {
    text: String,
    // Where each line starts, counted in bytes from the start of `text`.
    starts: Vec<usize>,
    // How many characters the widest line takes up, as shown.
    widest: usize,
}

impl JsonLines {
    /// Reads through `text` once, noting where each line starts and how wide the
    /// widest is. The `String` is moved in, not copied.
    pub fn new(text: String) -> JsonLines {
        let mut starts: Vec<usize> = Vec::new();
        let mut widest: usize = 0;
        let mut start: usize = 0;

        // `split` hands out each line in turn, without its line break.
        for line in text.split('\n') {
            starts.push(start);
            widest = widest.max(shown_width(line));
            // The next line is past this one and its break, which is one byte.
            start += line.len() + 1;
        }

        JsonLines {
            text,
            starts,
            widest,
        }
    }

    pub fn widest(&self) -> usize {
        self.widest
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    // Taking `self`, not `&self`, uses up the `JsonLines`, so the `String` is
    // moved out rather than copied.
    pub fn into_text(self) -> String {
        self.text
    }

    /// The bytes held by the text, and by the note of where its lines start.
    // `capacity` is the room set aside, which can be more than is filled.
    pub fn text_bytes(&self) -> usize {
        self.text.capacity()
    }

    pub fn position_bytes(&self) -> usize {
        self.starts.capacity() * std::mem::size_of::<usize>()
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

/// The part of `line` that is shown, and how many characters that leaves out.
pub fn cut(line: &str) -> (&str, usize) {
    // A `&str` is measured in bytes, and `é` takes two, so `&line[..2000]` could
    // land inside a character and crash. `char_indices` says where each one
    // starts, and `nth` counts from 0, so this is the first one past the limit.
    match line.char_indices().nth(LONGEST_SHOWN) {
        Some((end, _)) => (&line[..end], line[end..].chars().count()),
        None => (line, 0),
    }
}

/// What follows a line that was cut.
pub fn note(left_out: usize) -> String {
    let noun: &str = if left_out == 1 {
        "character"
    } else {
        "characters"
    };

    format!(" … {left_out} more {noun}")
}

/// How many characters `line` takes up on screen, any note included.
fn shown_width(line: &str) -> usize {
    let (shown, left_out): (&str, usize) = cut(line);
    let note_width: usize = if left_out > 0 {
        note(left_out).chars().count()
    } else {
        0
    };

    shown.chars().count() + note_width
}

// Text with a note of where each of its lines starts, so that any one line can be
// had without reading through those before it. Tidy and the JSON view show one.
// Nothing in here draws anything.

// Lives in `src/text_lines/`. `pub` lets the Raw view reach it.
pub mod wrap;

// The most of one line that is shown, in characters.
const LONGEST_SHOWN: usize = 2_000;

// How many characters wide egui draws a tab.
const TAB_WIDTH: usize = 4;

pub struct TextLines {
    text: String,
    // Where each line starts, counted in bytes from the start of `text`.
    starts: Vec<usize>,
    // How many characters the widest line takes up, as shown.
    widest: usize,
}

impl TextLines {
    /// Reads through `text` once, noting where each line starts and how wide the
    /// widest is. The `String` is moved in, not copied.
    pub fn new(mut text: String) -> TextLines {
        let mut starts: Vec<usize> = Vec::new();
        let mut widest: usize = 0;
        let mut start: usize = 0;

        // `split` hands out each line in turn, without its line break.
        for line in text.split('\n') {
            starts.push(start);
            widest = widest.max(shown_width(without_return(line)));
            // The next line is past this one and its break, which is one byte.
            start += line.len() + 1;
        }

        // A `String` or `Vec` that grows sets aside more room than it needs, so
        // that it needn't grow at every `push`. These won't grow again, and are
        // kept as long as the reply is, so the spare room is handed back.
        text.shrink_to_fit();
        starts.shrink_to_fit();

        TextLines {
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
    // can't be kept after the `TextLines` is gone. Rust lets us leave the `'a`
    // out when there is only `&self` it could be borrowing from.
    pub fn line(&self, row: usize) -> Option<&str> {
        // `get` gives `None` past the end, where `[row]` would crash.
        let start: usize = *self.starts.get(row)?;
        let end: usize = match self.starts.get(row + 1) {
            // Just before the next line is this line's break.
            Some(next_start) => next_start - 1,
            None => self.text.len(),
        };

        Some(without_return(&self.text[start..end]))
    }
}

/// Windows ends a line with `\r\n`, and HTML from a server often does. We split at
/// the `\n`, which leaves the `\r` to be dropped here.
fn without_return(line: &str) -> &str {
    line.strip_suffix('\r').unwrap_or(line)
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

    let shown_width: usize = shown
        .chars()
        .map(|character| if character == '\t' { TAB_WIDTH } else { 1 })
        .sum();

    shown_width + note_width
}

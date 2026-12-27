// Cuts one line of JSON into tokens, so that each can have its own colour.
// Nothing in here draws anything.

// What can sit between one value and the next.
const BETWEEN: [char; 10] = [' ', '\t', '\r', '\n', '{', '}', '[', ']', ':', ','];

/// What sort of thing a token is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    // A string with a `:` after it.
    Key,
    // Any other string.
    Text,
    Number,
    // `true`, `false` or `null`.
    Word,
    // Brackets, commas, colons and spaces.
    Punctuation,
}

pub struct Token<'a> {
    pub kind: Kind,
    // A view into the line, not a copy, so it can't outlive the line.
    pub text: &'a str,
}

/// The tokens of `line`, in order. Joined back together they are exactly it.
pub fn split(line: &str) -> Vec<Token<'_>> {
    let mut tokens: Vec<Token<'_>> = Vec::new();
    // What is still to be split. Each turn takes one token off the front.
    let mut rest: &str = line;

    // `while let` goes round for as long as there is a first character.
    while let Some(first) = rest.chars().next() {
        // The first character says what comes next. The arms are tried in order,
        // and `length` is in bytes.
        let (kind, length): (Kind, usize) = match first {
            '"' => {
                let length: usize = string_length(rest);
                if rest[length..].trim_start().starts_with(':') {
                    (Kind::Key, length)
                } else {
                    (Kind::Text, length)
                }
            }
            // The `if` is a "guard": the arm is only taken if it is true too.
            _ if BETWEEN.contains(&first) => {
                let end: Option<usize> = rest.find(|next: char| !BETWEEN.contains(&next));
                (Kind::Punctuation, end.unwrap_or(rest.len()))
            }
            // `..=` is a range, including both ends.
            '-' | '0'..='9' => (Kind::Number, value_length(rest)),
            _ => (Kind::Word, value_length(rest)),
        };

        // `split_at` gives what is before a position and what is after it.
        let (text, after): (&str, &str) = rest.split_at(length);
        tokens.push(Token { kind, text });
        rest = after;
    }

    tokens
}

/// How many bytes the string at the start of `text` takes, quotes included.
fn string_length(text: &str) -> usize {
    // Set after a `\`, which makes the next character part of the string, even
    // if it is a quote.
    let mut escaped: bool = false;

    // `skip(1)` passes over the opening quote.
    for (position, character) in text.char_indices().skip(1) {
        match character {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return position + 1,
            _ => {}
        }
    }

    text.len()
}

/// How many bytes a number or a word takes: up to whatever comes between values.
fn value_length(text: &str) -> usize {
    text.find(BETWEEN).unwrap_or(text.len())
}

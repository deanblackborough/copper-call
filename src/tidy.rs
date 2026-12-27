// Adds line breaks and indents to JSON, HTML and XML, for the Tidy view and the
// request's body. Nothing in here draws anything.

use std::iter::Peekable;
use std::str::Chars;

use serde_json::value::RawValue;

use crate::text_lines::TextLines;

const INDENT: &str = "  ";

// Stop indenting here, so that a strange page can't make the text enormous.
const DEEPEST: usize = 40;

// HTML elements that never have a closing tag, so nothing goes inside them.
const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

// HTML elements that are often left unclosed, and end when the next one starts.
const SIBLINGS: &[&str] = &["dd", "dt", "li", "option", "p", "td", "th", "tr"];

// Elements whose contents are not markup, or whose spacing matters.
const VERBATIM: &[&str] = &["script", "style", "pre", "textarea"];

/// What becomes of the `\` escapes in JSON's strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Escapes {
    // Written as the characters they stand for, where possible, to be read.
    Plain,
    // Left alone, for text that is to be sent.
    AsWritten,
}

/// A tidied copy of a document, marked with the sort of document it was.
pub enum Tidied {
    Json(TextLines),
    // HTML or XML.
    Markup(TextLines),
}

impl Tidied {
    /// The bytes held by the text, and by any note of where its lines start.
    pub fn held_bytes(&self) -> (usize, usize) {
        match self {
            // Either case holds the same sort of thing, so one arm takes both.
            Tidied::Json(lines) | Tidied::Markup(lines) => {
                (lines.text_bytes(), lines.position_bytes())
            }
        }
    }
}

/// One part of an HTML or XML document.
// `'a` is a "lifetime". Each piece is a view into the document, not a copy, and
// this promises the compiler that a piece won't outlive the text it looks at.
#[derive(Clone, Copy)]
enum Piece<'a> {
    Open(&'a str),
    Close(&'a str),
    // A tag with nothing inside: `<br/>`, a comment or a doctype.
    Single(&'a str),
    Text(&'a str),
    // The inside of a `<script>` and the like, left exactly as it was.
    Verbatim(&'a str),
}

/// A readable copy of `text`, or `None` if it isn't something we can tidy.
pub fn tidy(text: &str) -> Option<Tidied> {
    // Some files start with an invisible "byte order mark".
    let text: &str = text.trim_start_matches('\u{feff}').trim();

    // The first character says what kind of document this is. `?` gives up with
    // `None` if there is no first character.
    match text.chars().next()? {
        // `map` changes what is inside a `Some` and leaves `None` alone. It takes
        // a function, and a case's name is one too: it wraps a value in the case.
        '{' | '[' => tidy_json(text, Escapes::Plain)
            .map(TextLines::new)
            .map(Tidied::Json),
        '<' => Some(Tidied::Markup(TextLines::new(tidy_markup(text)))),
        _ => None,
    }
}

/// The request's body, indented. Nothing but the spacing changes, so what was
/// typed is what gets sent. `None` unless it is a JSON object or list.
pub fn indent_json(text: &str) -> Option<String> {
    let text: &str = text.trim_start_matches('\u{feff}').trim();
    // An array of characters matches any one of them.
    if !text.starts_with(['{', '[']) {
        return None;
    }
    let mut indented: String = tidy_json(text, Escapes::AsWritten)?;
    // The request box keeps this, so hand back the room set aside for growing.
    indented.shrink_to_fit();
    Some(indented)
}

/// JSON laid out over lines, or `None` if the text turns out not to be JSON.
///
/// The text is copied across piece by piece, rather than read into a value and
/// written out again. A value can only hold one of two keys with the same name,
/// so the other would vanish.
fn tidy_json(text: &str, escapes: Escapes) -> Option<String> {
    // A `RawValue` checks that the text is JSON without building anything from
    // it. Everything below relies on that.
    serde_json::from_str::<&RawValue>(text).ok()?;

    let mut output: String = String::new();
    // How many objects and lists we are inside.
    let mut depth: usize = 0;
    // `peekable` lets us look at the next character without taking it.
    let mut characters: Peekable<Chars<'_>> = text.chars().peekable();

    while let Some(character) = characters.next() {
        match character {
            '"' => {
                let string: String = read_string(&mut characters);
                match escapes {
                    Escapes::Plain => output.push_str(&plain_escapes(string)),
                    Escapes::AsWritten => output.push_str(&string),
                }
            }
            '{' | '[' => {
                output.push(character);
                skip_spaces(&mut characters);
                // An empty object or list stays on one line, as `{}` or `[]`.
                // `next_if` only takes the next character if the closure says so.
                if let Some(closing) = characters.next_if(|next| matches!(next, '}' | ']')) {
                    output.push(closing);
                } else {
                    depth += 1;
                    new_line(&mut output, depth);
                }
            }
            '}' | ']' => {
                depth -= 1;
                new_line(&mut output, depth);
                output.push(character);
            }
            ',' => {
                output.push(character);
                new_line(&mut output, depth);
            }
            ':' => output.push_str(": "),
            // The old spacing is dropped.
            ' ' | '\t' | '\n' | '\r' => {}
            // Numbers, `true`, `false` and `null` are copied as they are.
            _ => output.push(character),
        }
    }

    Some(output)
}

/// Takes the rest of a string, and gives back all of it, quotes included.
fn read_string(characters: &mut Peekable<Chars<'_>>) -> String {
    // The opening quote has already been taken.
    let mut string: String = String::from('"');

    while let Some(character) = characters.next() {
        string.push(character);
        match character {
            // Whatever follows a `\` belongs to the string, even a quote. `extend`
            // adds the next character if there is one.
            '\\' => string.extend(characters.next()),
            '"' => break,
            _ => {}
        }
    }

    string
}

/// Writes a string's escapes the plain way, so that `\/` shows as `/` and
/// `\u00e9` as `é`. What the string holds doesn't change.
fn plain_escapes(string: String) -> String {
    if !string.contains('\\') {
        return string;
    }

    // Reads the string, then writes it out again. `and_then` does the second
    // only if the first worked.
    serde_json::from_str::<String>(&string)
        .and_then(|held| serde_json::to_string(&held))
        // Half of a `\u` pair can't be read as text, so it stays as written.
        .unwrap_or(string)
}

fn skip_spaces(characters: &mut Peekable<Chars<'_>>) {
    while characters
        .next_if(|next| next.is_ascii_whitespace())
        .is_some()
    {}
}

/// Ends a line of JSON and indents the next.
fn new_line(output: &mut String, depth: usize) {
    output.push('\n');
    // Adds to the text in place, without making a new string for each line.
    for _ in 0..depth.min(DEEPEST) {
        output.push_str(INDENT);
    }
}

/// Puts each tag on its own line, indented by how many elements it is inside.
fn tidy_markup(text: &str) -> String {
    let pieces: Vec<Piece<'_>> = split_markup(text);
    // XML has no void elements: a `<link>` in a feed does have contents.
    let is_xml: bool = text.starts_with("<?xml");

    let mut output: String = String::new();
    // The names of the elements we are inside, outermost first.
    let mut inside: Vec<String> = Vec::new();
    let mut index: usize = 0;

    while index < pieces.len() {
        match pieces[index] {
            Piece::Open(tag) => {
                let name: String = tag_name(tag);

                // A second `<li>` sits beside the first, not inside it.
                if !is_xml && inside.last() == Some(&name) && SIBLINGS.contains(&name.as_str()) {
                    inside.pop();
                }

                // Keeps `<title>Home</title>` and `<td></td>` on one line.
                if let Some((line, used)) = one_line(tag, &name, &pieces[index + 1..]) {
                    add_line(&mut output, inside.len(), &line);
                    index += 1 + used;
                    continue;
                }

                add_line(&mut output, inside.len(), tag);
                let is_void: bool = !is_xml && VOID.contains(&name.as_str());
                if !is_void && inside.len() < DEEPEST {
                    inside.push(name);
                }
            }
            Piece::Close(tag) => {
                // HTML lets some elements go unclosed, so go back to where this
                // one began, which drops any left open inside it.
                let name: String = tag_name(tag);
                // `rposition` searches from the end.
                if let Some(depth) = inside.iter().rposition(|open| *open == name) {
                    inside.truncate(depth);
                }
                add_line(&mut output, inside.len(), tag);
            }
            Piece::Single(tag) => add_line(&mut output, inside.len(), tag),
            Piece::Text(words) => {
                for line in words.lines() {
                    add_line(&mut output, inside.len(), line.trim());
                }
            }
            Piece::Verbatim(contents) => add_line(&mut output, 0, contents),
        }
        index += 1;
    }

    output
}

/// If an element holds nothing, or one short run of text, gives the whole of it
/// as one line, with how many of the following pieces that used up.
fn one_line(open: &str, name: &str, following: &[Piece<'_>]) -> Option<(String, usize)> {
    // These are "slice patterns": they match on the first few items of a list.
    match following {
        [Piece::Close(close), ..] if tag_name(close) == name => Some((format!("{open}{close}"), 1)),
        // `|` here takes either kind of piece, naming what is in it `words`.
        [
            Piece::Text(words) | Piece::Verbatim(words),
            Piece::Close(close),
            ..,
        ] if tag_name(close) == name && !words.contains('\n') => {
            Some((format!("{open}{words}{close}"), 2))
        }
        _ => None,
    }
}

fn add_line(output: &mut String, depth: usize, line: &str) {
    output.push_str(&INDENT.repeat(depth));
    output.push_str(line);
    output.push('\n');
}

/// `<A href="/">` and `</a>` both give `a`.
fn tag_name(tag: &str) -> String {
    tag.trim_start_matches(['<', '/'])
        .split(|character: char| character.is_whitespace() || character == '/' || character == '>')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Cuts a document into tags and the text between them.
fn split_markup(text: &str) -> Vec<Piece<'_>> {
    // For finding closing tags in any case. Only ASCII letters change, so every
    // position is the same as in `text`.
    let lower: String = text.to_ascii_lowercase();
    let mut pieces: Vec<Piece<'_>> = Vec::new();
    let mut position: usize = 0;

    while position < text.len() {
        // `&text[position..]` is a view from `position` to the end.
        let rest: &str = &text[position..];

        if !starts_a_tag(rest) {
            let length: usize = text_length(rest);
            let words: &str = rest[..length].trim();
            if !words.is_empty() {
                pieces.push(Piece::Text(words));
            }
            position += length;
            continue;
        }

        let length: usize = if rest.starts_with("<!--") {
            length_through(rest, "-->")
        } else if rest.starts_with("<![CDATA[") {
            length_through(rest, "]]>")
        } else {
            tag_length(rest)
        };
        let tag: &str = &rest[..length];
        position += length;

        if tag.starts_with("</") {
            pieces.push(Piece::Close(tag));
        } else if tag.starts_with("<!") || tag.starts_with("<?") || tag.ends_with("/>") {
            pieces.push(Piece::Single(tag));
        } else {
            pieces.push(Piece::Open(tag));

            let name: String = tag_name(tag);
            if VERBATIM.contains(&name.as_str()) {
                // Everything up to its closing tag is one piece, `<` and all.
                let closing: String = format!("</{name}");
                let end: usize = lower[position..]
                    .find(&closing)
                    .map_or(text.len(), |found| position + found);
                let contents: &str = text[position..end].trim_matches(['\r', '\n']);
                if !contents.trim().is_empty() {
                    pieces.push(Piece::Verbatim(contents));
                }
                position = end;
            }
        }
    }

    pieces
}

/// A `<` only begins a tag if a name, `/`, `!` or `?` comes next. So the one in
/// `a < b` is just text.
fn starts_a_tag(text: &str) -> bool {
    let mut characters: Chars<'_> = text.chars();
    characters.next() == Some('<')
        && characters
            .next()
            .is_some_and(|next| next.is_ascii_alphabetic() || matches!(next, '/' | '!' | '?'))
}

/// How many bytes of text there are before the next tag.
fn text_length(text: &str) -> usize {
    text.match_indices('<')
        .map(|(index, _)| index)
        .find(|&index| index > 0 && starts_a_tag(&text[index..]))
        .unwrap_or(text.len())
}

/// How many bytes there are up to and including `end`, or all of them.
fn length_through(text: &str, end: &str) -> usize {
    text.find(end).map_or(text.len(), |found| found + end.len())
}

/// How many bytes the tag takes. A `>` inside quotes doesn't end it.
fn tag_length(tag: &str) -> usize {
    // The quote mark we are inside, if any.
    let mut quote: Option<char> = None;

    // `char_indices` gives each character with its position in bytes.
    for (index, character) in tag.char_indices() {
        match quote {
            Some(opened) if character == opened => quote = None,
            Some(_) => {}
            None if character == '"' || character == '\'' => quote = Some(character),
            None if character == '>' => return index + 1,
            None => {}
        }
    }

    tag.len()
}

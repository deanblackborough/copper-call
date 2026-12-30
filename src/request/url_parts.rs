// Joins and splits the parts of a URL typed in the top row: its scheme, and the
// params in its query. Nothing in here draws anything.

use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};

// What would be read wrongly if left as it is in a query. `CONTROLS` is the
// invisible characters, and anything outside ASCII is encoded as well.
const ENCODED: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'&')
    .add(b'+')
    .add(b'<')
    .add(b'=')
    .add(b'>');

/// The start of a URL, chosen from the dropdown.
// `derive` writes the code for common abilities. `Debug` prints a value for
// programmers, `PartialEq` and `Eq` allow `==`, and `Default` gives a starting
// value. `Copy` means assigning a `Scheme` copies it, like a number. `Method`
// can't do that, which is why the top bar has to `clone` one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scheme {
    #[default]
    Https,
    Http,
}

impl Scheme {
    /// What goes in front of the address.
    pub fn prefix(self) -> &'static str {
        match self {
            Scheme::Https => "https://",
            Scheme::Http => "http://",
        }
    }
}

/// Puts the two halves together, ready to send.
pub fn full_url(scheme: Scheme, address: &str) -> String {
    // `format!` builds a new `String`. A name ending in `!` is a "macro", which
    // writes code for us while compiling. `trim` leaves out spaces at both ends.
    format!("{}{}", scheme.prefix(), address.trim())
}

/// Why `address` can't be sent, in words, or `None` if there is nothing wrong
/// that we can tell before trying.
// `&'static str` is text built into the program, so it lasts as long as the
// program does, and can be handed out without copying it.
pub fn problem(address: &str) -> Option<&'static str> {
    // Spaces at both ends are taken off before sending, so they do no harm.
    let address: &str = address.trim();
    if address.is_empty() {
        return Some("Type a URL first");
    }
    // Filling in Params before typing a server name gives `?page=2`.
    if address.starts_with(['/', '?', '#']) {
        return Some("The URL has no server name. Start it with one, such as example.com.");
    }

    // What follows a `#` is never sent, so a space there does no harm.
    let sent: &str = address
        .split_once('#')
        .map_or(address, |(sent, _fragment)| sent);
    // `char::is_whitespace` is true for tabs and line breaks too.
    if sent.contains(char::is_whitespace) {
        return Some("The URL has a space in it. In a path or query, write it as %20.");
    }

    None
}

/// A URL with `https://` taken off the front, to save room where it is shown.
/// `http://` is left on, so the unusual one stands out.
pub fn without_https(url: &str) -> &str {
    // `strip_prefix` gives `None` if the text doesn't start that way, and then
    // `unwrap_or` hands back the whole URL.
    url.strip_prefix(Scheme::Https.prefix()).unwrap_or(url)
}

/// A URL with any `user:password@` taken out, for where it is going to be kept.
pub fn without_login(url: &str) -> String {
    // `to_string` makes our own copy of the text, to hand back unchanged.
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    // The server's name ends where the path, query or fragment starts. An `@`
    // after that, as in `?email=a@b.com`, is not a login.
    let server_end: usize = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (server, after): (&str, &str) = rest.split_at(server_end);

    // `rsplit_once` cuts at the last `@`, as a password may have one of its own.
    match server.rsplit_once('@') {
        Some((_login, server)) => format!("{scheme}://{server}{after}"),
        None => url.to_string(),
    }
}

/// A URL without its query or `#fragment`, for where it is going to be kept.
/// Either may hold a key or a token.
pub fn without_query(url: &str) -> &str {
    // `find` gives where the first `?` or `#` is, if there is one.
    match url.find(['?', '#']) {
        // `[..start]` is the text up to that point, like PHP's `substr`, but it
        // is a view into `url`, so nothing is copied.
        Some(start) => &url[..start],
        None => url,
    }
}

/// If `address` starts with `https://` or `http://`, removes that and selects it
/// in `scheme` instead, so it is never written twice.
pub fn take_scheme(address: &mut String, scheme: &mut Scheme) {
    // `split_once` gives the text either side of the first "://", or `None` if
    // there isn't one. `let ... else` leaves the function in that case.
    let Some((name, rest)) = address.trim_start().split_once("://") else {
        return;
    };

    let found_scheme: Scheme = match name.to_ascii_lowercase().as_str() {
        "https" => Scheme::Https,
        "http" => Scheme::Http,
        // `_` is every other value, like `default` in a PHP `switch`.
        _ => return,
    };

    // `rest` is a view into `address`, so it is copied before `address` changes.
    *address = rest.to_owned();
    *scheme = found_scheme;
}

/// One `name=value` from a URL's query, as plain text.
#[derive(Debug, Default)]
pub struct Param {
    pub name: String,
    pub value: String,
}

impl Param {
    pub fn is_empty(&self) -> bool {
        self.name.is_empty() && self.value.is_empty()
    }
}

/// The params in the address, in order.
pub fn params(address: &str) -> Vec<Param> {
    // `iter`, `map` and `collect` together are like PHP's `array_map`.
    segments(address)
        .iter()
        .map(|segment| {
            // With no `=`, it is all name.
            let (name, value): (&str, &str) = segment.split_once('=').unwrap_or((segment, ""));
            Param {
                name: decode(name),
                value: decode(value),
            }
        })
        .collect()
}

/// Writes one param into the address, leaving the others exactly as they were.
/// An `index` one past the last adds it.
pub fn set_param(address: &mut String, index: usize, param: &Param) {
    let segment: String = if param.value.is_empty() {
        encode(&param.name)
    } else {
        format!("{}={}", encode(&param.name), encode(&param.value))
    };

    let mut segments: Vec<String> = segments(address);
    // `get_mut` gives `None` when there is no such item. `segments[index]` would
    // "panic" instead, which is Rust stopping with an error.
    match segments.get_mut(index) {
        Some(existing) => *existing = segment,
        None => segments.push(segment),
    }
    write_query(address, &segments);
}

pub fn remove_param(address: &mut String, index: usize) {
    let mut segments: Vec<String> = segments(address);
    if index < segments.len() {
        segments.remove(index);
        write_query(address, &segments);
    }
}

/// Cuts the address into what comes before the query, the query if there is a
/// `?`, and the `#fragment`, which may be empty.
fn split_query(address: &str) -> (&str, Option<&str>, &str) {
    // A space at either end would be in the middle once a param was added.
    let address: &str = address.trim();

    // The fragment starts at the first `#`, and may have a `?` of its own.
    let fragment_start: usize = address.find('#').unwrap_or(address.len());
    let (before_fragment, fragment): (&str, &str) = address.split_at(fragment_start);

    match before_fragment.split_once('?') {
        Some((base, query)) => (base, Some(query), fragment),
        None => (before_fragment, None, fragment),
    }
}

/// Each `name=value` in the query, still encoded.
fn segments(address: &str) -> Vec<String> {
    match split_query(address) {
        (_, Some(query), _) if !query.is_empty() => query.split('&').map(str::to_owned).collect(),
        _ => Vec::new(),
    }
}

fn write_query(address: &mut String, segments: &[String]) {
    let (base, _, fragment): (&str, Option<&str>, &str) = split_query(address);
    let query: String = segments.join("&");
    // No params, no `?`.
    let question_mark: &str = if query.is_empty() { "" } else { "?" };

    *address = format!("{base}{question_mark}{query}{fragment}");
}

fn encode(text: &str) -> String {
    utf8_percent_encode(text, ENCODED).to_string()
}

fn decode(text: &str) -> String {
    // In a query a `+` means a space, which is how PHP reads it.
    let spaced: String = text.replace('+', " ");
    percent_decode_str(&spaced).decode_utf8_lossy().into_owned()
}

// The tests for this file. `cfg(test)` means they are only compiled for
// `cargo test`, so none of this ends up in the app.
#[cfg(test)]
mod tests {
    // `super` is the module one level up, which is the code above. `*` brings in
    // all of it, private functions included.
    use super::*;

    // `#[test]` marks a function for `cargo test` to run, much like a PHPUnit
    // test method. It passes if it gets to the end, and fails if an `assert` in
    // it doesn't hold. The name says what should be true.
    #[test]
    fn full_url_puts_the_scheme_on_a_trimmed_address() {
        let url: String = full_url(Scheme::Https, "  example.com/users  ");

        // Fails unless the two are equal, and then prints both.
        assert_eq!(url, "https://example.com/users");
    }

    #[test]
    fn a_pasted_scheme_moves_to_the_dropdown() {
        let mut address: String = String::from("HTTP://example.com");
        let mut scheme: Scheme = Scheme::Https;

        take_scheme(&mut address, &mut scheme);

        assert_eq!(address, "example.com");
        assert_eq!(scheme, Scheme::Http);
    }

    #[test]
    fn a_login_is_taken_out_of_the_url() {
        // Two `@`s, as a password may have one of its own.
        let url: String = without_login("https://sam:p@ss@example.com/users");

        assert_eq!(url, "https://example.com/users");
    }

    #[test]
    fn an_at_sign_in_the_query_is_not_a_login() {
        let url: String = without_login("https://example.com/find?email=sam@example.com");

        assert_eq!(url, "https://example.com/find?email=sam@example.com");
    }

    #[test]
    fn the_query_and_fragment_are_taken_off() {
        let with_both: &str = without_query("https://example.com/users?page=1#top");
        // A `#` with no query goes too.
        let with_fragment: &str = without_query("https://example.com/#top");

        assert_eq!(with_both, "https://example.com/users");
        assert_eq!(with_fragment, "https://example.com/");
    }

    #[test]
    fn params_are_read_as_plain_text() {
        let found: Vec<Param> = params("example.com/find?name=Ada+Lovelace&city=New%20York#top");

        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "name");
        assert_eq!(found[0].value, "Ada Lovelace");
        assert_eq!(found[1].value, "New York");
    }

    #[test]
    fn changing_a_param_leaves_the_rest_as_it_was() {
        let mut address: String = String::from("example.com/find?q=a+b&page=1#top");
        let page: Param = Param {
            name: String::from("page"),
            value: String::from("2 3"),
        };

        set_param(&mut address, 1, &page);

        // `q` keeps its `+`: only the param that changed is written afresh.
        assert_eq!(address, "example.com/find?q=a+b&page=2%203#top");
    }

    #[test]
    fn removing_the_only_param_removes_the_question_mark() {
        let mut address: String = String::from("example.com/find?page=1#top");

        remove_param(&mut address, 0);

        assert_eq!(address, "example.com/find#top");
    }

    #[test]
    fn a_space_matters_only_in_the_part_that_is_sent() {
        // `assert!` takes one thing, which has to be `true`.
        assert!(problem("example.com/a b").is_some());
        assert_eq!(problem("example.com/a#b c"), None);
    }
}

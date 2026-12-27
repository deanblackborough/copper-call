// Writes a request as a `curl` command for a Mac or Linux shell. Nothing in here
// draws anything.

use http::{HeaderMap, HeaderName, HeaderValue, Method, header};

use crate::sending::client;

/// The command that sends what Copper Call would send.
pub fn command(
    method: &Method,
    url: &str,
    headers: &HeaderMap,
    body: &str,
    include_token: bool,
) -> String {
    // Each part goes on a line of its own.
    let mut parts: Vec<String> = vec![format!("curl {}", quote(url))];
    // `--head` is for a reply with no body, and `curl` won't send one with it.
    let sends_body: bool = client::sends_body(method, body) && *method != Method::HEAD;

    // `curl` picks POST when there is data and GET when there isn't. Naming
    // the method anyway would make it keep that method after a redirect.
    let implied: Method = if sends_body {
        Method::POST
    } else {
        Method::GET
    };
    let mut method_named: bool = false;
    if *method == Method::HEAD {
        parts.push("--head".to_string());
    } else if *method != implied {
        parts.push(format!("-X {method}"));
        method_named = true;
    }

    for (name, value) in headers {
        let argument: String = header_argument(name, value, include_token);
        parts.push(format!("-H {argument}"));
    }

    if sends_body {
        if !headers.contains_key(header::CONTENT_TYPE) {
            // Stops `curl` adding a `content-type` that we don't send.
            parts.push("-H 'content-type:'".to_string());
        }
        parts.push(format!("--data-raw {}", quote(body)));
    }

    // Copper Call follows redirects and unpacks replies without being asked.
    // With `-X`, though, `curl` repeats that method after any redirect, where we
    // only do after a 307 or 308. Better to stop there than to send a `DELETE`
    // somewhere the app wouldn't.
    if !method_named {
        parts.push("--location".to_string());
    }
    parts.push("--compressed".to_string());
    // Otherwise `curl` reads brackets as a list of addresses to fetch.
    if url.contains(['[', ']', '{', '}']) {
        parts.push("--globoff".to_string());
    }

    // A `\` at the end of a line tells the shell that the command goes on.
    parts.join(" \\\n  ")
}

/// What goes after `-H` for one header.
fn header_argument(name: &HeaderName, value: &HeaderValue, include_token: bool) -> String {
    // Every value here was made from text, so this doesn't fail.
    let value: &str = value.to_str().unwrap_or_default();

    if value.is_empty() {
        // To `curl`, `name:` removes a header and `name;` sends it empty.
        return quote(&format!("{name};"));
    }

    if *name == header::AUTHORIZATION && !include_token {
        // Keeps a word such as `Bearer`, and leaves the secret to the shell.
        let start: String = match value.split_once(' ') {
            Some((scheme, _)) => format!("{name}: {scheme} "),
            None => format!("{name}: "),
        };
        // Single quotes keep `$TOKEN` as written, so it goes in double quotes.
        return format!("{}\"$TOKEN\"", quote(&start));
    }

    quote(&format!("{name}: {value}"))
}

/// Wraps text in single quotes, inside which a shell changes nothing. A single
/// quote in the text has to step outside them: `'\''`.
fn quote(text: &str) -> String {
    // `r"..."` is a "raw" string, where a backslash is only a backslash.
    format!("'{}'", text.replace('\'', r"'\''"))
}

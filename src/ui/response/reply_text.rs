// Turns a reply into the text of the Headers and Details tabs, and writes sizes
// out. Nothing in here draws anything.

use std::borrow::Cow;
use std::str::Split;
use std::time::Duration;

use http::{HeaderMap, HeaderName, header};

use crate::sending::client::{Content, Reply};

const KB: usize = 1024;

pub fn headers(reply: &Reply) -> String {
    let mut text: String = String::from("Reply headers\n");
    add_header_lines(&mut text, &reply.reply_headers);

    text.push_str("\nSent headers\n");
    // `last` is `None` when the list is empty, so this runs only after a redirect.
    if let Some(url) = reply.redirects.last() {
        text.push_str(&format!("(for the first address; redirected to {url})\n"));
    }
    add_header_lines(&mut text, &reply.sent_headers);

    text
}

pub fn details(reply: &Reply) -> String {
    let (content_type, charset): (String, String) = content_type(&reply.reply_headers);
    // If the body was too big we gave up part way, so the time isn't a total.
    let total_label: &str = match reply.content {
        Content::Read { .. } => "total",
        Content::TooLarge => "stopped reading after",
    };

    // A `\` at the end of a line joins it to the next, skipping the indent.
    // `{:?}` uses a value's `Debug` form, meant for programmers: "HTTP/1.1".
    format!(
        "HTTP version: {:?}\n\
         \n\
         Time\n\
         first byte: {}\n\
         {total_label}: {}\n\
         \n\
         Size\n\
         {}\n\
         \n\
         Content\n\
         type: {content_type}\n\
         charset: {charset}\n\
         compression: {}\n\
         \n\
         Redirects\n\
         {}\n\
         final URL: {}\n",
        reply.version,
        time_text(reply.first_byte),
        time_text(reply.total),
        size_lines(&reply.content),
        header_text(&reply.reply_headers, header::CONTENT_ENCODING, "none"),
        redirect_lines(&reply.redirects),
        reply.final_url,
    )
}

fn add_header_lines(text: &mut String, headers: &HeaderMap) {
    for (name, value) in headers {
        // The token is hidden where it is typed, so it is hidden here too.
        if value.is_sensitive() {
            text.push_str(&format!("{name}: Bearer (hidden)\n"));
            continue;
        }

        // A header's value is bytes, which may not be UTF-8. A `Cow` is text that
        // is only copied if something had to be replaced, and borrowed if not.
        let value: Cow<'_, str> = String::from_utf8_lossy(value.as_bytes());
        text.push_str(&format!("{name}: {value}\n"));
    }
}

/// The value of one header, or `missing` if the reply didn't have it.
fn header_text(headers: &HeaderMap, name: HeaderName, missing: &str) -> String {
    match headers.get(name) {
        Some(value) => String::from_utf8_lossy(value.as_bytes()).into_owned(),
        None => missing.to_string(),
    }
}

/// Splits `text/html; charset=utf-8` into the type and the charset.
fn content_type(headers: &HeaderMap) -> (String, String) {
    let value: String = header_text(headers, header::CONTENT_TYPE, "not given");

    // `split` hands out the pieces between each `;` one at a time, and `next`
    // takes the first.
    let mut parts: Split<'_, char> = value.split(';');
    let kind: String = parts.next().unwrap_or_default().trim().to_string();

    // The charset is whichever of the other pieces is named `charset`.
    let charset: String = parts
        .filter_map(|part| part.trim().split_once('='))
        .find(|(name, _)| name.eq_ignore_ascii_case("charset"))
        .map(|(_, charset)| charset.trim_matches('"').to_string())
        .unwrap_or_else(|| "not given".to_string());

    (kind, charset)
}

fn size_lines(content: &Content) -> String {
    match content {
        // The names must match the fields. `..` would skip any not wanted.
        Content::Read {
            received_bytes,
            unpacked_bytes,
            text: _,
            tidied: _,
        } => format!(
            "received: {}\nunpacked: {}",
            size_text(*received_bytes),
            size_text(*unpacked_bytes)
        ),
        Content::TooLarge => "more than 10 MB, so the body was not kept".to_string(),
    }
}

fn redirect_lines(redirects: &[String]) -> String {
    if redirects.is_empty() {
        return "none".to_string();
    }

    let lines: Vec<String> = redirects.iter().map(|url| format!("to {url}")).collect();
    lines.join("\n")
}

fn time_text(time: Duration) -> String {
    if time.as_secs() >= 1 {
        // `.2` keeps two decimal places.
        format!("{:.2} s", time.as_secs_f64())
    } else {
        format!("{} ms", time.as_millis())
    }
}

/// A size to read at a glance, with the exact count.
fn size_text(bytes: usize) -> String {
    let short: String = short_size(bytes);
    // Under 1 KB, the short form is the exact count already.
    if bytes < KB {
        short
    } else {
        format!("{short} ({bytes} bytes)")
    }
}

/// A size to read at a glance. 1 KB is 1024 bytes here.
pub fn short_size(bytes: usize) -> String {
    const MB: usize = 1024 * KB;

    // `as` converts a number type, here so the division keeps its fraction.
    if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} bytes")
    }
}

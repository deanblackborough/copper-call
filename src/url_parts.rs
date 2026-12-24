// Joins and splits the two halves of a URL typed in the top row. Nothing in here
// draws anything.

/// The start of a URL, chosen from the dropdown.
// `Copy` means assigning a `Scheme` copies it, like a number. `Method` can't do
// that, which is why it needed `clone`.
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
    // `format!` builds a new `String`. `trim` leaves out spaces at both ends.
    format!("{}{}", scheme.prefix(), address.trim())
}

/// A URL with `https://` taken off the front, to save room where it is shown.
/// `http://` is left on, so the unusual one stands out.
pub fn without_https(url: &str) -> &str {
    // `strip_prefix` gives `None` if the text doesn't start that way, and then
    // `unwrap_or` hands back the whole URL.
    url.strip_prefix(Scheme::Https.prefix()).unwrap_or(url)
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

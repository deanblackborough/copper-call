// Joins and splits the two halves of a URL typed in the top row. Nothing in here
// draws anything, which is what makes it easy to test.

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

// `cfg(test)` means this part is only compiled by `cargo test`.
#[cfg(test)]
mod tests {
    // A module starts with nothing in scope. This brings in everything above.
    use super::*;

    #[test]
    fn https_is_the_default() {
        assert_eq!(Scheme::default(), Scheme::Https);
    }

    #[test]
    fn full_url_puts_the_scheme_in_front() {
        let url: String = full_url(Scheme::Http, " localhost:8000/users ");

        assert_eq!(url, "http://localhost:8000/users");
    }

    #[test]
    fn a_pasted_url_is_split() {
        let mut address: String = String::from("http://example.com/users");
        let mut scheme: Scheme = Scheme::Https;

        take_scheme(&mut address, &mut scheme);

        assert_eq!(address, "example.com/users");
        assert_eq!(scheme, Scheme::Http);
    }

    #[test]
    fn capitals_and_leading_spaces_are_accepted() {
        let mut address: String = String::from("  HTTPS://Example.com");
        let mut scheme: Scheme = Scheme::Http;

        take_scheme(&mut address, &mut scheme);

        assert_eq!(address, "Example.com");
        assert_eq!(scheme, Scheme::Https);
    }

    #[test]
    fn other_text_is_left_alone() {
        // One test over several inputs, like a PHPUnit data provider.
        let inputs: [&str; 4] = [
            "example.com",
            "https:/",
            "ftp://example.com",
            "example.com/login?next=http://example.org",
        ];

        for input in inputs {
            let mut address: String = String::from(input);
            let mut scheme: Scheme = Scheme::Http;

            take_scheme(&mut address, &mut scheme);

            assert_eq!(address, input);
            assert_eq!(scheme, Scheme::Http);
        }
    }
}

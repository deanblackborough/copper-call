// The headers typed in the request's Headers tab, and turning them into real
// ones. Nothing in here draws anything.

use http::{HeaderMap, HeaderName, HeaderValue};

/// One row of the Headers tab, as typed.
#[derive(Debug, Default)]
pub struct HeaderRow {
    pub name: String,
    pub value: String,
}

impl HeaderRow {
    pub fn is_empty(&self) -> bool {
        self.name.is_empty() && self.value.is_empty()
    }
}

/// The rows as headers, or what is wrong with one of them.
pub fn to_header_map(rows: &[HeaderRow]) -> Result<HeaderMap, String> {
    // A variable can't be changed after `let` unless it is declared `mut`.
    let mut headers: HeaderMap = HeaderMap::new();

    for row in rows {
        // Pasted text often brings spaces with it.
        let name: &str = row.name.trim();
        let value: &str = row.value.trim();

        if name.is_empty() && value.is_empty() {
            continue;
        }
        if name.is_empty() {
            return Err(format!("The header value \"{value}\" has no name"));
        }

        // `let ... else` takes the value out of an `Ok`, or else leaves.
        let Ok(header_name) = HeaderName::from_bytes(name.as_bytes()) else {
            return Err(format!("\"{name}\" can't be a header name"));
        };
        let Ok(header_value) = HeaderValue::from_str(value) else {
            return Err(format!(
                "The value of \"{name}\" has a character that can't be sent"
            ));
        };

        // `append` keeps both when a name is typed twice. `insert` would not.
        headers.append(header_name, header_value);
    }

    Ok(headers)
}

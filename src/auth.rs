// The Bearer token typed on the Auth tab, and the header it becomes. Nothing in
// here draws anything.

use http::HeaderValue;

/// The `authorization` header for a token, or `None` if no token is typed.
pub fn bearer_header(token: &str) -> Result<Option<HeaderValue>, String> {
    let token: &str = token.trim();
    // Tokens are often copied with the word already in front. Declaring `token`
    // again "shadows" the one before: this one is used from here on.
    let token: &str = token.strip_prefix("Bearer ").unwrap_or(token).trim();
    if token.is_empty() {
        return Ok(None);
    }

    let Ok(mut value) = HeaderValue::from_str(&format!("Bearer {token}")) else {
        return Err("The Bearer token has a character that can't be sent".to_string());
    };
    // Marks it as a secret, so that it is hidden where headers are shown.
    value.set_sensitive(true);

    Ok(Some(value))
}

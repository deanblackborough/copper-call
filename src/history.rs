// What has been sent since the app started. It is kept in memory only, so closing
// the app forgets it.

use chrono::{DateTime, Local};
use http::Method;

/// One request that has been sent.
pub struct Entry {
    pub method: Method,
    pub url: String,
    // `<Local>` is the time zone: the one your computer is set to.
    pub sent_at: DateTime<Local>,
}

impl Entry {
    /// An entry stamped with the time now.
    pub fn new(method: Method, url: String) -> Self {
        // `Self` means `Entry`. A field filled from a variable of the same name
        // only needs naming once.
        Self {
            method,
            url,
            sent_at: Local::now(),
        }
    }
}

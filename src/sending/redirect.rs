// Works out where a redirect leads, and how the request changes to follow it.
// `ureq` can follow them itself, but it gives up rather than send a body a second
// time, which is what a 307 or 308 asks for. Nothing in here sends or draws
// anything.

use http::{HeaderMap, Method, StatusCode, Uri, header};
use url::{Origin, Url};

/// A request on its way out. A redirect changes parts of it.
pub struct Outgoing {
    pub method: Method,
    pub url: Uri,
    pub headers: HeaderMap,
    // `None` is no body at all, which is not the same as an empty one.
    pub body: Option<String>,
}

impl Outgoing {
    /// Turns this request into the one that a redirect asks for.
    pub fn follow(&mut self, status: StatusCode, url: Uri) {
        // These are secrets for one server, so they are not passed to another.
        // This has to be asked before `self.url` changes.
        if !same_server(&self.url, &url) {
            self.headers.remove(header::AUTHORIZATION);
            self.headers.remove(header::COOKIE);
        }
        self.url = url;

        // The body may be about to go, so this is worked out afresh.
        self.headers.remove(header::CONTENT_LENGTH);

        // 307 and 308 mean "the same request, over there", so nothing else
        // changes. The older codes turn it into a `GET` with no body, except
        // that `HEAD` stays `HEAD`. Browsers only do that to a `POST` on a 301
        // or 302. We do it to any method, so that a `DELETE` is only repeated
        // when the server asks for that with a 307 or 308.
        let same_request: bool = matches!(
            status,
            StatusCode::TEMPORARY_REDIRECT | StatusCode::PERMANENT_REDIRECT
        );
        if !same_request {
            if self.method != Method::HEAD {
                self.method = Method::GET;
            }
            self.body = None;
        }
    }
}

/// Whether two addresses have the same scheme, server name and port.
fn same_server(first: &Uri, second: &Uri) -> bool {
    let first: Option<Origin> = origin_of(first);
    // `is_some`, so that two addresses that can't be read don't count as a match.
    first.is_some() && first == origin_of(second)
}

/// The `url` crate calls those three an "origin". It fills in the usual port, so
/// `https://example.com` and `https://example.com:443` come out the same.
fn origin_of(address: &Uri) -> Option<Origin> {
    let url: Url = Url::parse(&address.to_string()).ok()?;
    Some(url.origin())
}

/// Where a reply says to go next, or `None` if it is one to show.
pub fn target(
    status: StatusCode,
    reply_headers: &HeaderMap,
    from: &Uri,
) -> Result<Option<Uri>, ureq::Error> {
    // 304 has a 3xx number but sends us nowhere.
    if !status.is_redirection() || status == StatusCode::NOT_MODIFIED {
        return Ok(None);
    }
    // Without a `location` there is nowhere to go, so the reply is shown.
    let Some(location) = reply_headers.get(header::LOCATION) else {
        return Ok(None);
    };

    let location: String = String::from_utf8_lossy(location.as_bytes()).into_owned();
    match resolve(from, &location) {
        Some(url) => Ok(Some(url)),
        None => Err(ureq::Error::BadUri(location)),
    }
}

/// Reads `location`, which may be only a path such as `/login`, against `from`.
fn resolve(from: &Uri, location: &str) -> Option<Uri> {
    let base: Url = Url::parse(&from.to_string()).ok()?;
    let joined: Url = base.join(location).ok()?;
    joined.as_str().parse::<Uri>().ok()
}

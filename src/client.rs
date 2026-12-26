use std::io::{Read, Take};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use flate2::read::MultiGzDecoder;
use http::uri::Scheme;
use http::{HeaderMap, HeaderValue, Method, Request, Response, StatusCode, Uri, header};
use ureq::tls::{RootCerts, TlsConfig};
// `ResponseExt` is a trait. Importing it adds `get_uri` to a response.
use ureq::{Agent, Body, ResponseExt};

// `env!` reads these from `Cargo.toml` while compiling, giving "copper-call/0.1.0".
const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

// The most we will read, or unpack: 10 MB.
const LARGEST_BODY: u64 = 10 * 1024 * 1024;

/// The parts of a server's reply that we show, and what was sent to get it.
pub struct Reply {
    pub status: StatusCode,
    pub body: String,
    pub reply_headers: HeaderMap,
    pub sent_headers: HeaderMap,
    // Where the reply came from, only if the server sent us somewhere else.
    pub redirected_to: Option<String>,
}

/// Where the latest call has got to. A Rust `enum` differs from a PHP one in
/// that each case can carry its own data.
#[derive(Default)]
pub enum CallState {
    // The case that `CallState::default()` gives.
    #[default]
    NotSent,
    // Holds our end of the channel the reply will arrive on.
    Waiting(Receiver<Result<Reply, ureq::Error>>),
    Replied(Reply),
    Failed(String),
}

impl CallState {
    /// Moves on from `Waiting` if the other thread has answered.
    pub fn check_for_reply(&mut self) {
        // `if let` is a `match` that only cares about one case.
        if let CallState::Waiting(receiver) = self {
            // `try_recv` looks in the channel and returns at once, full or empty.
            match receiver.try_recv() {
                Ok(Ok(reply)) => *self = CallState::Replied(reply),
                Ok(Err(error)) => *self = CallState::Failed(error.to_string()),
                Err(TryRecvError::Empty) => {}
                // The thread ended without answering, so stop waiting.
                Err(TryRecvError::Disconnected) => {
                    *self = CallState::Failed("The request stopped unexpectedly".to_string());
                }
            }
        }
    }
}

/// Sends requests. Keeping one of these lets `ureq` reuse open connections.
// Cloning is cheap: every clone shares the same connections.
#[derive(Clone)]
pub struct Client {
    agent: Agent,
}

// The app derives `Default`, so each of its fields needs a default, this included.
impl Default for Client {
    fn default() -> Self {
        let tls_config: TlsConfig = TlsConfig::builder()
            // Trust what macOS trusts, so local development certificates work.
            .root_certs(RootCerts::PlatformVerifier)
            .build();

        let config: ureq::config::Config = Agent::config_builder()
            .tls_config(tls_config)
            // A 404 or 500 is still a reply to show, not a failure.
            .http_status_as_error(false)
            // Without a limit, a silent server would keep us waiting for ever.
            .timeout_global(Some(Duration::from_secs(30)))
            .build();

        Client {
            agent: Agent::new_with_config(config),
        }
    }
}

impl Client {
    /// Starts sending on a new thread and returns straight away. The reply, or
    /// the error, arrives later on the returned channel.
    pub fn send_in_background(
        &self,
        method: Method,
        url: String,
        body: String,
        // A function to call once the answer is in. `Send` means it is safe to
        // hand to another thread, `'static` that it borrows nothing temporary.
        when_done: impl FnOnce() + Send + 'static,
    ) -> Receiver<Result<Reply, ureq::Error>> {
        // A channel is a one-way pipe between threads.
        let (sender, receiver): (Sender<_>, Receiver<_>) = mpsc::channel();
        let client: Client = self.clone();

        // `move` gives the new thread ownership of everything the closure uses,
        // because it may still be running after this function has returned.
        thread::spawn(move || {
            let result: Result<Reply, ureq::Error> = client.send(&method, &url, &body);

            // This fails only if nobody is listening any more, which is fine.
            let _ = sender.send(result);
            when_done();
        });

        receiver
    }

    /// Sends a request and waits until the whole reply has arrived.
    fn send(&self, method: &Method, url: &str, body: &str) -> Result<Reply, ureq::Error> {
        let mut builder: http::request::Builder = Request::builder().method(method).uri(url);

        let our_headers: HeaderMap = our_headers();
        for (name, value) in &our_headers {
            builder = builder.header(name, value);
        }

        // Servers expect a body from these three, even an empty one.
        // `matches!` is true if the value fits any of the patterns.
        let expects_body: bool = matches!(*method, Method::POST | Method::PUT | Method::PATCH);
        let sends_body: bool = expects_body || !body.is_empty();

        // `()` means "no body at all", which is not the same as empty text.
        // A `?` hands any error straight back to whoever called us.
        let mut response: Response<Body> = if sends_body {
            self.agent.run(builder.body(body)?)?
        } else {
            self.agent.run(builder.body(())?)?
        };

        // `parse` makes whatever type is asked for on the left, here a `Uri`.
        let asked_for: Uri = url.parse::<Uri>().map_err(http::Error::from)?;
        // `len` of a `&str` counts bytes, which is what `content-length` wants.
        let body_length: Option<usize> = sends_body.then_some(body.len());
        let sent_headers: HeaderMap = headers_as_sent(&asked_for, our_headers, body_length);

        let came_from: &Uri = response.get_uri();
        let redirected_to: Option<String> =
            (*came_from != asked_for).then(|| came_from.to_string());

        let status: StatusCode = response.status();
        let reply_headers: HeaderMap = response.headers().clone();
        let received: Vec<u8> = response
            .body_mut()
            .with_config()
            .limit(LARGEST_BODY)
            .read_to_vec()?;
        let unpacked: Vec<u8> = unpack(&reply_headers, received)?;
        // Bytes that are not valid UTF-8 are shown as "�".
        let body: String = String::from_utf8_lossy(&unpacked).into_owned();

        Ok(Reply {
            status,
            body,
            reply_headers,
            sent_headers,
            redirected_to,
        })
    }
}

/// The headers we set on every request. Left alone, `ureq` would add its own,
/// and we could not say what had been sent.
fn our_headers() -> HeaderMap {
    let mut headers: HeaderMap = HeaderMap::new();
    headers.insert(header::USER_AGENT, HeaderValue::from_static(USER_AGENT));
    headers.insert(header::ACCEPT, HeaderValue::from_static("*/*"));
    // Says that we can take a gzipped reply. `unpack` is what makes that true.
    headers.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("gzip"));
    headers
}

/// Ours, plus the two `ureq` still adds by itself, worked out the way it does.
fn headers_as_sent(url: &Uri, ours: HeaderMap, body_length: Option<usize>) -> HeaderMap {
    let mut headers: HeaderMap = HeaderMap::new();

    if let Some(host) = host_header(url) {
        headers.insert(header::HOST, host);
    }
    headers.extend(ours);
    if let Some(length) = body_length {
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    }

    headers
}

/// The server's name, with the port only if it isn't the usual one.
fn host_header(url: &Uri) -> Option<HeaderValue> {
    // In a function returning `Option`, `?` leaves with `None` if there is no host.
    let host: &str = url.host()?;
    let usual_port: u16 = if url.scheme() == Some(&Scheme::HTTP) {
        80
    } else {
        443
    };

    let text: String = match url.port_u16() {
        // An `if` after a pattern is a "guard": both must hold.
        Some(port) if port != usual_port => format!("{host}:{port}"),
        _ => host.to_string(),
    };

    // `ok` turns a `Result` into an `Option`, dropping the error.
    HeaderValue::from_str(&text).ok()
}

/// Unpacks a gzipped reply. `ureq` can do this itself, but then it removes the
/// `content-encoding` and `content-length` headers, which we want to show.
fn unpack(headers: &HeaderMap, received: Vec<u8>) -> Result<Vec<u8>, ureq::Error> {
    let is_gzip: bool = headers
        .get(header::CONTENT_ENCODING)
        .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"gzip"));

    // A reply to `HEAD` can say gzip and have nothing to unpack.
    if !is_gzip || received.is_empty() {
        return Ok(received);
    }

    // A small download can unpack into a huge one, so stop just past the limit.
    // `as_slice` lets the bytes be read as if they were a file.
    let decoder: MultiGzDecoder<&[u8]> = MultiGzDecoder::new(received.as_slice());
    let mut limited: Take<MultiGzDecoder<&[u8]>> = decoder.take(LARGEST_BODY + 1);
    let mut unpacked: Vec<u8> = Vec::new();
    limited.read_to_end(&mut unpacked)?;

    if unpacked.len() as u64 > LARGEST_BODY {
        return Err(ureq::Error::BodyExceedsLimit(LARGEST_BODY));
    }

    Ok(unpacked)
}

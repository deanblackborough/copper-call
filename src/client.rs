use std::io::{Read, Take};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use flate2::read::MultiGzDecoder;
use http::uri::Scheme;
use http::{HeaderMap, HeaderValue, Method, Request, Response, StatusCode, Uri, Version, header};
use ureq::tls::{RootCerts, TlsConfig};
// `ResponseExt` is a trait. Importing it adds `get_uri` and
// `get_redirect_history` to a response.
use ureq::{Agent, Body, ResponseExt};

use crate::tidy;

// `env!` reads these from `Cargo.toml` while compiling, giving "copper-call/0.1.0".
const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

// The most we will read, or unpack: 10 MB.
const LARGEST_BODY: u64 = 10 * 1024 * 1024;

/// The parts of a server's reply that we show, and what was sent to get it.
pub struct Reply {
    pub status: StatusCode,
    pub version: Version,
    pub content: Content,
    pub reply_headers: HeaderMap,
    pub sent_headers: HeaderMap,
    // Each address the server sent us on to, in order. Usually empty.
    pub redirects: Vec<String>,
    // The address the reply came from.
    pub final_url: String,
    // Both count from just before sending: to the reply's headers arriving, and
    // to the end of reading.
    pub first_byte: Duration,
    pub total: Duration,
}

/// The body of a reply.
pub enum Content {
    Read {
        text: String,
        // For the Tidy view. `None` if there is nothing we know how to tidy.
        tidied: Option<String>,
        // The size as it arrived, and once unpacked.
        received_bytes: usize,
        unpacked_bytes: usize,
    },
    // Bigger than `LARGEST_BODY`, so it was not kept.
    TooLarge,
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
    // An `enum` is as big as its biggest case. A `Box` keeps the reply on the
    // heap, so this case only holds a pointer to it.
    Replied(Box<Reply>),
    Failed(String),
}

impl CallState {
    /// Moves on from `Waiting` if the other thread has answered. Hands back the
    /// reply only on the one occasion that it has just arrived.
    pub fn check_for_reply(&mut self) -> Option<&Reply> {
        // `let ... else` leaves the function unless we are waiting.
        let CallState::Waiting(receiver) = self else {
            return None;
        };

        // `try_recv` looks in the channel and returns at once, full or empty.
        match receiver.try_recv() {
            Ok(Ok(reply)) => *self = CallState::Replied(Box::new(reply)),
            Ok(Err(error)) => *self = CallState::Failed(error.to_string()),
            Err(TryRecvError::Empty) => {}
            // The thread ended without answering, so stop waiting.
            Err(TryRecvError::Disconnected) => {
                *self = CallState::Failed("The request stopped unexpectedly".to_string());
            }
        }

        if let CallState::Replied(reply) = self {
            Some(reply)
        } else {
            None
        }
    }
}

/// What the request body is, which decides the headers sent with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BodyFormat {
    // Sent as typed, with no `Content-Type`, and any reply is welcome.
    #[default]
    Raw,
    // Says that the body is JSON, and asks for JSON back.
    Json,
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
            // Redirects are followed either way; this keeps note of them.
            .save_redirect_history(true)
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
        format: BodyFormat,
        typed_headers: HeaderMap,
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
            let result: Result<Reply, ureq::Error> =
                client.send(&method, &url, &body, format, typed_headers);

            // This fails only if nobody is listening any more, which is fine.
            let _ = sender.send(result);
            when_done();
        });

        receiver
    }

    /// Sends a request and waits until the whole reply has arrived.
    fn send(
        &self,
        method: &Method,
        url: &str,
        body: &str,
        format: BodyFormat,
        typed_headers: HeaderMap,
    ) -> Result<Reply, ureq::Error> {
        let mut builder: http::request::Builder = Request::builder().method(method).uri(url);

        let mut headers: HeaderMap = our_headers(format, body);
        // Extending a `HeaderMap` replaces the values of every name it brings,
        // so a typed header wins over one of ours.
        headers.extend(typed_headers);
        for (name, value) in &headers {
            builder = builder.header(name, value);
        }

        // Servers expect a body from these three, even an empty one.
        // `matches!` is true if the value fits any of the patterns.
        let expects_body: bool = matches!(*method, Method::POST | Method::PUT | Method::PATCH);
        let sends_body: bool = expects_body || !body.is_empty();

        // An `Instant` is a point on a clock that only goes forwards.
        let started: Instant = Instant::now();

        // `()` means "no body at all", which is not the same as empty text.
        // A `?` hands any error straight back to whoever called us.
        let mut response: Response<Body> = if sends_body {
            self.agent.run(builder.body(body)?)?
        } else {
            self.agent.run(builder.body(())?)?
        };
        // `run` returns once the headers are in, with the body still to be read.
        let first_byte: Duration = started.elapsed();

        // `parse` makes whatever type is asked for on the left, here a `Uri`.
        let asked_for: Uri = url.parse::<Uri>().map_err(http::Error::from)?;
        // `len` of a `&str` counts bytes, which is what `content-length` wants.
        let body_length: Option<usize> = sends_body.then_some(body.len());
        let sent_headers: HeaderMap = headers_as_sent(&asked_for, headers, body_length);

        let final_url: String = response.get_uri().to_string();
        // The history starts with the address asked for, so `skip` leaves it out.
        let redirects: Vec<String> = response
            .get_redirect_history()
            .unwrap_or_default()
            .iter()
            .skip(1)
            .map(Uri::to_string)
            .collect();

        let status: StatusCode = response.status();
        let version: Version = response.version();
        let reply_headers: HeaderMap = response.headers().clone();
        // Too big a body isn't a failure: the rest of the reply is worth showing.
        let content: Content = match read_content(&mut response, &reply_headers) {
            Ok(content) => content,
            Err(ureq::Error::BodyExceedsLimit(_)) => Content::TooLarge,
            Err(error) => return Err(error),
        };
        let total: Duration = started.elapsed();

        Ok(Reply {
            status,
            version,
            content,
            reply_headers,
            sent_headers,
            redirects,
            final_url,
            first_byte,
            total,
        })
    }
}

/// Reads the body, and unpacks it if it is gzipped.
fn read_content(
    response: &mut Response<Body>,
    headers: &HeaderMap,
) -> Result<Content, ureq::Error> {
    let received: Vec<u8> = response
        .body_mut()
        .with_config()
        .limit(LARGEST_BODY)
        .read_to_vec()?;
    // Noted now, because `unpack` takes ownership of the bytes.
    let received_bytes: usize = received.len();
    let unpacked: Vec<u8> = unpack(headers, received)?;
    // Bytes that are not valid UTF-8 are shown as "�".
    let text: String = String::from_utf8_lossy(&unpacked).into_owned();
    // Done here, once, on the background thread. The window is redrawn often,
    // and a big reply takes a moment to tidy.
    let tidied: Option<String> = tidy::tidy(&text);

    Ok(Content::Read {
        text,
        tidied,
        received_bytes,
        unpacked_bytes: unpacked.len(),
    })
}

/// The headers we set by ourselves. Left alone, `ureq` would add its own, and we
/// could not say what had been sent.
fn our_headers(format: BodyFormat, body: &str) -> HeaderMap {
    let accept: &'static str = match format {
        BodyFormat::Raw => "*/*",
        BodyFormat::Json => "application/json",
    };

    let mut headers: HeaderMap = HeaderMap::new();
    headers.insert(header::USER_AGENT, HeaderValue::from_static(USER_AGENT));
    headers.insert(header::ACCEPT, HeaderValue::from_static(accept));
    // Says that we can take a gzipped reply. `unpack` is what makes that true.
    headers.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("gzip"));
    // It describes the body, so it is only sent when there is one.
    if format == BodyFormat::Json && !body.is_empty() {
        let json: HeaderValue = HeaderValue::from_static("application/json");
        headers.insert(header::CONTENT_TYPE, json);
    }
    headers
}

/// The headers we set, plus the two `ureq` adds when we haven't, worked out the
/// way it does.
fn headers_as_sent(url: &Uri, set: HeaderMap, body_length: Option<usize>) -> HeaderMap {
    let mut headers: HeaderMap = HeaderMap::new();

    if let Some(host) = host_header(url) {
        headers.insert(header::HOST, host);
    }
    // A typed `host` replaces the one above.
    headers.extend(set);

    let length_given: bool = headers.contains_key(header::CONTENT_LENGTH)
        || headers.contains_key(header::TRANSFER_ENCODING);
    if let Some(length) = body_length
        && !length_given
    {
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

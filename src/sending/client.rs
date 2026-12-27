use std::io::{Read, Take};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use flate2::read::MultiGzDecoder;
use http::uri::Scheme;
use http::{HeaderMap, HeaderValue, Method, Request, Response, StatusCode, Uri, Version, header};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Agent, Body, Timeout};

use crate::sending::redirect::{self, Outgoing};
use crate::tidy::{self, Tidied};

// `env!` reads these from `Cargo.toml` while compiling, giving "copper-call/0.1.0".
const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

// The most we will read, or unpack: 10 MB.
const LARGEST_BODY: u64 = 10 * 1024 * 1024;

// Without a limit, a silent server would keep us waiting for ever.
const TIME_LIMIT: Duration = Duration::from_secs(30);

// Two addresses that send us to each other would otherwise never stop.
const MOST_REDIRECTS: usize = 10;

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
        tidied: Option<Tidied>,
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
            .timeout_global(Some(TIME_LIMIT))
            // None: each redirect is handed back, for `send` to follow.
            .max_redirects(0)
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

    /// Sends a request, follows any redirects, and waits until the whole of the
    /// last reply has arrived.
    fn send(
        &self,
        method: &Method,
        url: &str,
        body: &str,
        format: BodyFormat,
        typed_headers: HeaderMap,
    ) -> Result<Reply, ureq::Error> {
        // `parse` can make many types from text, and `::<Uri>` (the "turbofish")
        // says which. A `?` hands an error straight back to whoever called us,
        // turned into their type of error if Rust knows how. It doesn't know how
        // from this one, so `map_err` first makes it an `http::Error`.
        let asked_for: Uri = url.parse::<Uri>().map_err(http::Error::from)?;
        let headers: HeaderMap = headers_to_send(format, body, typed_headers);
        // `then` gives `Some` of what the closure returns, or `None` if false.
        let body: Option<String> = sends_body(method, body).then(|| body.to_string());
        // `len` of a `String` counts bytes, which is what `content-length` wants.
        let body_length: Option<usize> = body.as_ref().map(String::len);
        let sent_headers: HeaderMap = headers_as_sent(&asked_for, headers.clone(), body_length);

        let mut request: Outgoing = Outgoing {
            method: method.clone(),
            url: asked_for,
            headers,
            body,
        };
        let mut redirects: Vec<String> = Vec::new();

        // An `Instant` is a point on a clock that only goes forwards.
        let started: Instant = Instant::now();

        // `loop` runs until a `break`, which here also hands out the value.
        let mut response: Response<Body> = loop {
            let mut response: Response<Body> = self.send_once(&request)?;
            let status: StatusCode = response.status();
            let Some(next) = redirect::target(status, response.headers(), &request.url)? else {
                break response;
            };

            if redirects.len() == MOST_REDIRECTS {
                return Err(ureq::Error::TooManyRedirects);
            }
            // Stops a chain of slow redirects from going on for minutes.
            if started.elapsed() > TIME_LIMIT {
                return Err(ureq::Error::Timeout(Timeout::Global));
            }
            // Reading the rest of this reply lets its connection be used again.
            // It doesn't matter if that fails, hence the `_`.
            let _ = response.body_mut().read_to_vec();

            redirects.push(next.to_string());
            request.follow(status, next);
        };
        // The reply's headers are in, with the body still to be read.
        let first_byte: Duration = started.elapsed();
        let final_url: String = request.url.to_string();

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

    /// Sends one request and returns its reply, redirect or not.
    fn send_once(&self, request: &Outgoing) -> Result<Response<Body>, ureq::Error> {
        let mut builder: http::request::Builder = Request::builder()
            .method(&request.method)
            .uri(request.url.clone());
        for (name, value) in &request.headers {
            builder = builder.header(name, value);
        }

        // `()` means "no body at all". The two arms build different types of
        // request, so each needs its own call to `run`.
        match &request.body {
            Some(body) => self.agent.run(builder.body(body.as_str())?),
            None => self.agent.run(builder.body(())?),
        }
    }
}

/// Whether a body goes with the request, even an empty one.
pub fn sends_body(method: &Method, body: &str) -> bool {
    // Servers expect a body from these three. `matches!` is true if the value
    // fits any of the patterns.
    matches!(*method, Method::POST | Method::PUT | Method::PATCH) || !body.is_empty()
}

/// Every header we set: ours, then what was typed.
pub fn headers_to_send(format: BodyFormat, body: &str, typed_headers: HeaderMap) -> HeaderMap {
    let mut headers: HeaderMap = our_headers(format, body);
    // Extending a `HeaderMap` replaces the values of every name it brings, so a
    // typed header wins over one of ours.
    headers.extend(typed_headers);
    headers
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
    let mut text: String = String::from_utf8_lossy(&unpacked).into_owned();
    // "�" is three bytes, so a body that isn't text can grow as it is converted,
    // and set aside much more room than it ends up using.
    text.shrink_to_fit();
    // Done here, once, on the background thread. The window is redrawn often,
    // and a big reply takes a moment to tidy.
    let tidied: Option<Tidied> = tidy::tidy(&text);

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
    // `'static` means the text is built into the program, so it lasts for as
    // long as the program runs.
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

/// The headers we set, plus `host` and `content-length`, which `ureq` adds when
/// we haven't, worked out the way it does. It also makes an `authorization`
/// header from a login in the URL, which is not listed here.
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

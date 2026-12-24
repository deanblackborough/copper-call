use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use http::{Method, Request, Response, StatusCode};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Agent, Body};

/// The parts of a server's reply that we show.
pub struct Reply {
    pub status: StatusCode,
    pub body: String,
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
        let builder: http::request::Builder = Request::builder().method(method).uri(url);

        // Servers expect a body from these three, even an empty one.
        // `matches!` is true if the value fits any of the patterns.
        let expects_body: bool = matches!(*method, Method::POST | Method::PUT | Method::PATCH);

        // `()` means "no body at all", which is not the same as empty text.
        // A `?` hands any error straight back to whoever called us.
        let mut response: Response<Body> = if body.is_empty() && !expects_body {
            self.agent.run(builder.body(())?)?
        } else {
            self.agent.run(builder.body(body)?)?
        };

        let status: StatusCode = response.status();
        let body: String = response.body_mut().read_to_string()?;

        Ok(Reply { status, body })
    }
}

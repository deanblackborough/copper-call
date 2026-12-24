use std::time::Duration;

use http::{Method, Request, Response, StatusCode};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Agent, Body};

/// The parts of a server's reply that we show.
pub struct Reply {
    pub status: StatusCode,
    pub body: String,
}

/// Sends requests. Keeping one of these lets `ureq` reuse open connections.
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
    /// Sends a request and waits until the whole reply has arrived.
    pub fn send(&self, method: &Method, url: &str, body: &str) -> Result<Reply, ureq::Error> {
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

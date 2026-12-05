//! One request to S3-compatible storage, sent through `ureq`, the one client for calls that leave
//! the server (ARCH-HTTP-EDGE; ADR-0052 as amended on 2026-12-05): the same TLS (`rustls` with
//! `ring`) and the same public roots as every other outgoing call, and no second HTTP stack.
//!
//! `ureq` blocks, so each request runs on a thread of its own, never on a worker of the async
//! runtime. A request body is whole in memory (one part at most), and so is an answer (one range at
//! most, or a short answer in XML): a longer answer is refused. No redirect is followed, so a
//! signed address is never sent on to another place. An error names the method and the status,
//! never the address: it carries a signature.

use std::io;
use std::time::Duration;

use rusty_s3::Method;
use url::Url;

use super::RANGE_BYTES;

/// The longest answer read: a range or an answer in XML fits with room to spare.
const ANSWER_BYTES_MAX: u64 = 2 * RANGE_BYTES;

/// How long a connection may take to open, and a whole request (a part at most).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_mins(2);

/// What the store answered.
pub(super) struct Answer {
    pub(super) status: u16,
    /// The tag of an object or of a part.
    pub(super) etag: Option<String>,
    /// The length the answer names (the size of an object for `HEAD`).
    pub(super) length: Option<u64>,
    pub(super) body: Vec<u8>,
}

impl Answer {
    /// Whether the store did what it was asked.
    pub(super) fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The error of an answer that is not a success.
    pub(super) fn refused(&self, method: Method) -> io::Error {
        tracing::warn!(
            method = method.to_str(),
            status = self.status,
            "the file storage refused a request"
        );
        io::Error::other(format!(
            "the file storage answered {} to {}",
            self.status,
            method.to_str()
        ))
    }
}

/// The client of the store: one `ureq` agent with time limits and no redirects.
#[derive(Clone)]
pub(super) struct Client(ureq::Agent);

impl Client {
    pub(super) fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_global(Some(REQUEST_TIMEOUT))
            .max_redirects(0)
            .http_status_as_error(false)
            .build();
        Self(ureq::Agent::new_with_config(config))
    }

    /// Sends one request to the signed address `url`, on a thread of its own.
    pub(super) async fn send(
        &self,
        method: Method,
        url: Url,
        headers: Vec<(&'static str, String)>,
        body: Vec<u8>,
    ) -> io::Result<Answer> {
        let agent = self.0.clone();
        tokio::task::spawn_blocking(move || send_blocking(&agent, method, &url, &headers, body))
            .await
            .map_err(io::Error::other)?
    }
}

fn send_blocking(
    agent: &ureq::Agent,
    method: Method,
    url: &Url,
    headers: &[(&'static str, String)],
    body: Vec<u8>,
) -> io::Result<Answer> {
    let failed = |error: ureq::Error| {
        tracing::warn!(
            method = method.to_str(),
            timed_out = matches!(error, ureq::Error::Timeout(_)),
            "the file storage could not be reached"
        );
        io::Error::other(format!(
            "the file storage could not be reached for {}",
            method.to_str()
        ))
    };
    let mut request = ureq::http::Request::builder()
        .method(method.to_str())
        .uri(url.as_str());
    for (name, value) in headers {
        request = request.header(*name, value);
    }
    let request = request.body(body).map_err(io::Error::other)?;
    let mut response = agent.run(request).map_err(failed)?;
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    let etag = header("etag");
    let length = header("content-length").and_then(|text| text.parse().ok());
    let status = response.status().as_u16();
    let body = if method == Method::Head {
        Vec::new()
    } else {
        response
            .body_mut()
            .with_config()
            .limit(ANSWER_BYTES_MAX)
            .read_to_vec()
            .map_err(failed)?
    };
    Ok(Answer {
        status,
        etag,
        length,
        body,
    })
}

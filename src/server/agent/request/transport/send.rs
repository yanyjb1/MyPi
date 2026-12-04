// One request on the session's own connection: send its bytes, hand the body back as a line reader.

use std::borrow::Cow;
use std::io::BufRead;
use std::sync::Arc;

use anyhow::Result;

use super::client::Client;
use super::headers::Round;
use super::link::Link;
use crate::platform::http::{Method, Request as Http};
use crate::server::agent::request::protocol::WireRequest;
use crate::server::agent::request::protocol::stream::SILENCE;
use crate::server::agent::request::retry::Failure;

// One request, on the connection the session keeps. The head may wait `retry.timeout`; the body may sit silent `SILENCE` between reads.
pub(crate) fn send(
    client: &Client,
    link: &Arc<Link>,
    wire: &WireRequest,
    round: &mut Round<'_>,
) -> Result<Box<dyn BufRead>> {
    let request = Http {
        method: Method::Post,
        url: wire.url.clone(),
        headers: round.lines(&wire.headers, client.custom()),
        body: Cow::Borrowed(wire.body.as_ref()),
    };
    let mut response = link
        .exchange(&request, client.retry.timeout, SILENCE)
        .map_err(|e| {
            anyhow::Error::new(Failure::NoResponse {
                source: e.to_string(),
            })
        })?;
    let status = response.status;
    if !(200..300).contains(&status) {
        let body = std::io::read_to_string(&mut response.body).unwrap_or_default();
        return Err(anyhow::Error::new(Failure::Http { status, body }));
    }
    Ok(Box::new(std::io::BufReader::new(response.body)))
}

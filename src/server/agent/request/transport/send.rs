// One request on the session's worker child: hand it the bytes and read its output back.

use std::io::BufRead;
use std::sync::Arc;

use anyhow::{Result, anyhow};

use super::client::Client;
use super::worker::{ChannelReader, SessionWorker};
use crate::server::agent::request::protocol::WireRequest;
use crate::server::agent::request::protocol::stream::SILENCE;
use crate::server::agent::request::retry::Failure;

// One request, on the child that owns the session's sockets.
pub(crate) fn send(
    client: &Client,
    worker: &Arc<SessionWorker>,
    wire: &WireRequest,
) -> Result<Box<dyn BufRead>> {
    let shared = worker.request().ok_or_else(|| {
        anyhow::Error::new(Failure::NoResponse {
            source: "the HTTP worker did not start".into(),
        })
    })?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let url = wire.url.clone();
    let body = wire.body.clone();
    let headers = wire.headers.clone();
    let timeout_ms = client.retry.timeout.as_millis() as u64;
    let first_ms = SILENCE.as_millis() as u64;
    let idle_ms = first_ms;
    std::thread::spawn(move || {
        let result = shared
            .lock()
            .map_err(|_| anyhow!("HTTP worker lock poisoned"))
            .and_then(|mut w| {
                w.stream(
                    &url,
                    body,
                    &headers,
                    timeout_ms,
                    first_ms,
                    idle_ms,
                    |line| tx.send(line.to_string()).is_ok(),
                )
            });
        if let Err(e) = result {
            let _ = tx.send(format!("__WORKER_ERROR__{e}"));
        }
    });
    Ok(Box::new(std::io::BufReader::new(ChannelReader {
        rx,
        pending: Vec::new(),
    })))
}

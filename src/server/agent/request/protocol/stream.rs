// One SSE stream: read `data:` payloads and say whether the turn was cancelled.

use std::io::BufRead;
use std::time::Duration;

use anyhow::Context as _;

use crate::platform::stop::Stop;
use crate::server::agent::request::retry::Failure;

// The longest a provider may stay silent, before the first payload and between two.
pub const SILENCE: Duration = Duration::from_secs(600);

// Read `data:` payloads until the stream ends; `take` returns `false` to stop reading. The answer is true only when the turn was cancelled rather than the stream ending.
pub fn data(
    reader: &mut dyn BufRead,
    cancel: &Stop,
    mut take: impl FnMut(&str) -> anyhow::Result<bool>,
) -> anyhow::Result<bool> {
    let mut buf: Vec<u8> = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) => return Ok(cancel.is_stopped()),
            Ok(_) => {}
            Err(e) => {
                if cancel.is_stopped() {
                    return Ok(true);
                }
                // A transport read failure is a no-response failure: retryable while nothing has been shown yet.
                return Err(anyhow::Error::new(Failure::NoResponse {
                    source: e.to_string(),
                }))
                .context("stream read interrupted");
            }
        }

        let line = String::from_utf8_lossy(&buf);
        let line = line.strip_suffix('\n').unwrap_or(&line);
        let line = line.strip_suffix('\r').unwrap_or(line);
        let Some(rest) = line.strip_prefix("data:") else {
            continue;
        };
        let payload = rest.strip_prefix(' ').unwrap_or(rest);
        if payload == "[DONE]" {
            return Ok(false);
        }
        if !take(payload)? {
            return Ok(false);
        }
    }
}

// The one HTTP walk an image source makes: a GET on the shared client, read whole, handed out as text or JSON.

use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use serde_json::Value;

use crate::platform::http::{Connector, Request};
use crate::platform::stop::Stop;

// A descriptive agent, so a public API sees who is asking rather than a blank client.
const AGENT: &str = "mypi-image-search/0.1 (a personal terminal agent; one query per call)";
// How long the dial and the head may take before the host is called unreachable.
const CONNECT: Duration = Duration::from_secs(20);
// A slow host may sit silent while it assembles a paper's full text, so the body gets a looser deadline than the head.
const READ: Duration = Duration::from_secs(60);

// A GET read to the end as text; `stop` cuts a read already blocked on the socket.
pub(super) fn get(url: &str, stop: &Arc<Stop>) -> Result<String> {
    let mut req = Request::get(url);
    req.headers
        .push(("User-Agent".to_string(), AGENT.to_string()));
    req.headers.push((
        "Accept".to_string(),
        "application/json, text/html;q=0.9, */*;q=0.8".to_string(),
    ));
    let mut connector = Connector::new();
    let mut response = connector.exchange(&req, Some(stop), false, Some(CONNECT))?;
    if response.status == 429 {
        bail!("rate limited (HTTP 429)");
    }
    if !(200..300).contains(&response.status) {
        bail!("HTTP {} from {url}", response.status);
    }
    response.body.set_read_timeout(READ);
    let mut text = String::new();
    response.body.read_to_string(&mut text)?;
    Ok(text)
}

pub(super) fn get_json(url: &str, stop: &Arc<Stop>) -> Result<Value> {
    let text = get(url, stop)?;
    serde_json::from_str(&text).map_err(|e| anyhow!("bad JSON from {url}: {e}"))
}

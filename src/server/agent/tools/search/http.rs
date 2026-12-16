// The one HTTP walk a source makes: a GET on the shared client, read whole, handed out as text or JSON.

use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use serde_json::Value;

use crate::platform::http::{Connector, Request};
use crate::platform::stop::Stop;

// A descriptive agent, so a public API sees who is asking rather than a blank client.
const AGENT: &str = "mypi-search/0.1 (a personal terminal agent; one query per call)";
// The fingerprint an engine page is read with; without it the engines answer a gate rather than results.
const BROWSER: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
// How long the dial and the head may take before the host is called unreachable.
const CONNECT: Duration = Duration::from_secs(20);
// A slow host may sit silent while it assembles a full text, so the body gets a looser deadline than the head.
const READ: Duration = Duration::from_secs(60);
// A redirect is followed once: an engine's own move to a gate page is answered, not chased.
const HOPS: usize = 1;

// A GET read to the end as text; `stop` cuts a read already blocked on the socket.
pub(crate) fn get(url: &str, stop: &Arc<Stop>) -> Result<String> {
    walk(url, &api_headers(), stop, HOPS)
}

pub(crate) fn get_json(url: &str, stop: &Arc<Stop>) -> Result<Value> {
    let text = get(url, stop)?;
    serde_json::from_str(&text).map_err(|e| anyhow!("bad JSON from {url}: {e}"))
}

// A GET of a result page, read as the browser the engines expect; `lang` is the language they are asked for.
pub(crate) fn page(url: &str, lang: &str, stop: &Arc<Stop>) -> Result<String> {
    walk(url, &page_headers(lang), stop, HOPS)
}

fn api_headers() -> Vec<(String, String)> {
    vec![
        ("User-Agent".to_string(), AGENT.to_string()),
        (
            "Accept".to_string(),
            "application/json, text/html;q=0.9, */*;q=0.8".to_string(),
        ),
    ]
}

fn page_headers(lang: &str) -> Vec<(String, String)> {
    vec![
        ("User-Agent".to_string(), BROWSER.to_string()),
        (
            "Accept".to_string(),
            "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8".to_string(),
        ),
        ("Accept-Language".to_string(), lang.to_string()),
    ]
}

fn walk(url: &str, headers: &[(String, String)], stop: &Arc<Stop>, hops: usize) -> Result<String> {
    let mut req = Request::get(url);
    req.headers = headers.to_vec();
    let mut connector = Connector::new();
    let mut response = connector.exchange(&req, Some(stop), false, Some(CONNECT))?;
    if matches!(response.status, 301 | 302 | 303 | 307 | 308)
        && let Some(location) = response.header("location")
    {
        if hops == 0 {
            bail!("{url} redirects again, to {location}");
        }
        // A gate that moves the caller elsewhere is followed once, so the answer is the page arrived at.
        let target = follow(url, location)?;
        return walk(&target, headers, stop, hops - 1);
    }
    if response.status == 429 {
        bail!("rate limited (HTTP 429) from {url}");
    }
    if !(200..300).contains(&response.status) {
        bail!("HTTP {} from {url}", response.status);
    }
    response.body.set_read_timeout(READ);
    let mut raw = Vec::new();
    response.body.read_to_end(&mut raw)?;
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

fn follow(from: &str, location: &str) -> Result<String> {
    if location.starts_with("http://") || location.starts_with("https://") {
        return Ok(location.to_string());
    }
    let (scheme, rest) = from
        .split_once("://")
        .ok_or_else(|| anyhow!("{from} is not an absolute address"))?;
    let authority = rest.split('/').next().unwrap_or_default();
    if let Some(after) = location.strip_prefix("//") {
        return Ok(format!("{scheme}://{after}"));
    }
    let origin = format!("{scheme}://{authority}");
    // A `Location` is an address head: one beginning with `/` continues the host's root, and anything else continues the page's own directory.
    if let Some(path) = location.strip_prefix('/') {
        return Ok(format!("{origin}/{path}"));
    }
    let head = from.split(['?', '#']).next().unwrap_or(from);
    let directory = match head.rfind('/') {
        Some(at) if at + 1 > origin.len() => &head[..at],
        _ => &origin,
    };
    Ok(format!("{directory}/{location}"))
}

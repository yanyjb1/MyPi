// Search's thin wrapper over `platform::http::send`: presets headers, timeouts, and a 1-hop redirect limit.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, anyhow};
use serde_json::Value;

use crate::platform::http::{self, GetOptions, Method};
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
// Guardrail against unexpectedly huge search responses.
const MAX_BYTES: usize = 8 * 1024 * 1024;

// A GET read to the end as text; `stop` cuts a read already blocked on the socket.
pub(crate) fn get(url: &str, stop: &Arc<Stop>) -> Result<String> {
    run(Method::Get, url, &[], api_headers(), stop)
}

pub(crate) fn get_json(url: &str, stop: &Arc<Stop>) -> Result<Value> {
    let text = get(url, stop)?;
    serde_json::from_str(&text).map_err(|e| anyhow!("bad JSON from {url}: {e}"))
}

// A GET of a result page, read as the browser the engines expect; `lang` is the language they are asked for.
pub(crate) fn page(url: &str, lang: &str, stop: &Arc<Stop>) -> Result<String> {
    run(Method::Get, url, &[], page_headers(lang), stop)
}

// A JSON POST read to the end as text; extra headers override defaults only where needed.
pub(crate) fn post_json(
    url: &str,
    body: &str,
    extra: &[(&str, &str)],
    stop: &Arc<Stop>,
) -> Result<String> {
    let mut headers = api_headers();
    headers.push(("Content-Type".to_string(), "application/json".to_string()));
    for &(name, value) in extra {
        headers.retain(|(existing, _)| !existing.eq_ignore_ascii_case(name));
        headers.push((name.to_string(), value.to_string()));
    }
    run(Method::Post, url, body.as_bytes(), headers, stop)
}

// A form-encoded POST of a search page, read with browser headers.
pub(crate) fn post_form(url: &str, body: &str, lang: &str, stop: &Arc<Stop>) -> Result<String> {
    let mut headers = page_headers(lang);
    headers.push((
        "Content-Type".to_string(),
        "application/x-www-form-urlencoded".to_string(),
    ));
    run(Method::Post, url, body.as_bytes(), headers, stop)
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

fn run(
    method: Method,
    url: &str,
    body: &[u8],
    headers: Vec<(String, String)>,
    stop: &Arc<Stop>,
) -> Result<String> {
    let opts = GetOptions {
        headers,
        max_hops: HOPS,
        max_bytes: MAX_BYTES,
        max_binary_bytes: 0,
        connect_timeout: CONNECT,
        read_timeout: READ,
    };
    let page = http::send(method, url, body, &opts, stop)?;
    Ok(String::from_utf8_lossy(&page.body).into_owned())
}

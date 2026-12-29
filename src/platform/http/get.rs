// High-level HTTP GET with bounded multi-hop redirects and capped body reading.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, bail};

use crate::platform::stop::Stop;
use crate::platform::url;

use super::client::{Connector, Method, Request};

pub(crate) struct GetOptions {
    pub headers: Vec<(String, String)>,
    pub max_hops: usize,
    pub max_bytes: usize,
    pub max_binary_bytes: usize,
    pub connect_timeout: Duration,
    pub read_timeout: Duration,
}

pub(crate) struct Page {
    pub url: String,
    pub mime: String,
    pub filename: Option<String>,
    pub is_file: bool,
    pub body: Vec<u8>,
    pub truncated: bool,
}

// Perform a GET request following up to `opts.max_hops` redirects, capping the response body.
pub(crate) fn get(initial_url: &str, opts: &GetOptions, stop: &Arc<Stop>) -> Result<Page> {
    send(Method::Get, initial_url, &[], opts, stop)
}

// Perform a GET or POST request following up to `opts.max_hops` redirects, capping the response body.
pub(crate) fn send(
    method: Method,
    initial_url: &str,
    body: &[u8],
    opts: &GetOptions,
    stop: &Arc<Stop>,
) -> Result<Page> {
    let mut current = initial_url.to_string();
    let mut visited = HashSet::new();
    visited.insert(current.clone());
    let mut hops = 0usize;
    let mut method = method;
    let mut payload = body;

    loop {
        if stop.is_stopped() {
            bail!("cancelled");
        }
        let mut req = match method {
            Method::Get => Request::get(&current),
            Method::Post => Request::post(&current, payload),
            Method::Put => Request {
                method,
                url: current.clone(),
                headers: Vec::new(),
                body: payload.into(),
            },
        };
        req.headers = opts.headers.clone();
        let mut connector = Connector::new();
        let mut response =
            connector.exchange(&req, Some(stop), false, Some(opts.connect_timeout))?;

        if matches!(response.status, 301 | 302 | 303 | 307 | 308)
            && let Some(location) = response.header("location")
        {
            if hops >= opts.max_hops {
                bail!(
                    "too many redirects (>{}) starting from {initial_url}",
                    opts.max_hops
                );
            }
            let next = url::resolve(&current, location);
            let lower = next.to_ascii_lowercase();
            if !lower.starts_with("http://") && !lower.starts_with("https://") {
                bail!("redirect target has unsupported scheme: {next}");
            }
            if !visited.insert(next.clone()) {
                bail!("redirect loop detected at {next}");
            }
            if response.status == 303 {
                method = Method::Get;
                payload = &[];
            }
            current = next;
            hops += 1;
            continue;
        }

        if response.status == 429 {
            bail!("rate limited (HTTP 429) from {current}");
        }
        if !(200..300).contains(&response.status) {
            bail!("HTTP {} from {current}", response.status);
        }

        let mime = normalize_mime(response.content_type().unwrap_or_default());
        let disposition = response.header("content-disposition");
        let is_attachment = disposition.is_some_and(|d| {
            d.trim_start()
                .to_ascii_lowercase()
                .starts_with("attachment")
        });
        let filename = disposition.and_then(parse_disposition_filename);
        let is_file = is_attachment || is_binary_mime(&mime);

        let limit = if is_file {
            if opts.max_binary_bytes == 0 {
                let size = response
                    .content_length()
                    .map(|n| format!(", {n} bytes"))
                    .unwrap_or_default();
                bail!("binary content ({mime}{size}) is not supported");
            }
            if let Some(len) = response.content_length()
                && len > opts.max_binary_bytes as u64
            {
                bail!(
                    "file too large ({len} bytes, limit {} bytes, type {mime})",
                    opts.max_binary_bytes
                );
            }
            opts.max_binary_bytes
        } else {
            opts.max_bytes
        };

        response.body.set_read_timeout(opts.read_timeout);
        let (body, truncated) = response.body.read_capped(limit)?;

        return Ok(Page {
            url: current,
            mime,
            filename,
            is_file,
            body,
            truncated,
        });
    }
}

fn normalize_mime(content_type: &str) -> String {
    content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

fn parse_disposition_filename(header: &str) -> Option<String> {
    for part in header.split(';').skip(1) {
        let Some((key, raw)) = part.trim().split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let val = raw.trim().trim_matches('"').trim_matches('\'');
        if key == "filename*" {
            let encoded = val.split("''").nth(1).unwrap_or(val);
            let decoded = url::decode_url(encoded);
            if !decoded.is_empty() {
                return Some(decoded);
            }
        } else if key == "filename" && !val.is_empty() {
            return Some(val.to_string());
        }
    }
    None
}

fn is_binary_mime(mime: &str) -> bool {
    if mime.is_empty() || mime.starts_with("text/") {
        return false;
    }
    if matches!(
        mime,
        "application/json"
            | "application/xml"
            | "application/xhtml+xml"
            | "application/javascript"
            | "application/ecmascript"
            | "application/yaml"
            | "application/x-yaml"
            | "application/toml"
            | "application/x-www-form-urlencoded"
    ) {
        return false;
    }
    if mime.ends_with("+json") || mime.ends_with("+xml") {
        return false;
    }
    true
}

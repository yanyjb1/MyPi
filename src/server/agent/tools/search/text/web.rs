// What the three engines' result pages share: address resolution, the redirect shims they mint, and the gate they answer instead.

use crate::platform::url::decode_url;

// Phrasings by which an engine answers a verification page rather than results.
const GATES: [&str; 6] = [
    "enablejs",
    "/sorry/",
    "安全验证",
    "wappass",
    "unusual traffic",
    "captcha",
];

// The hosts whose own links are a redirect shim rather than a destination.
const SHIMS: [&str; 3] = ["google.com", "bing.com", "baidu.com"];

// Whether a page that yielded nothing is a gate rather than a real empty result set.
pub(super) fn gated(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    GATES.iter().any(|mark| lower.contains(mark))
}

// What a gated page is reported as, so the model knows the source is blocked rather than empty.
pub(super) const GATE_ANSWER: &str = "the engine answered a verification page instead of results; \
     name another source, or the same engine as a bare name when a browser is installed";

// A result address from the href a page carries: made whole, its redirect shim unwrapped, its own hosts dropped.
pub(super) fn resolve(href: &str, page: &str, blocked: &[&str]) -> Option<String> {
    let direct = absolute(href, page)?;
    let direct_host = host(&direct);
    let target = if SHIMS.iter().any(|site| same_site(&direct_host, site)) {
        unwrap_shim(&direct)?
    } else {
        direct
    };
    let target_host = host(&target);
    let dropped = SHIMS
        .iter()
        .copied()
        .chain(blocked.iter().copied())
        .any(|block| same_site(&target_host, block));
    (!dropped).then_some(target)
}

// The destination an engine's own redirect carries; a link that is not one answers nothing.
fn unwrap_shim(url: &str) -> Option<String> {
    let (path, query) = url.split_once('?')?;
    if path.contains("/ck/a") {
        let carried = param(query, "u")?;
        let payload = carried.strip_prefix("a1").unwrap_or(&carried);
        return base64url(payload).or_else(|| plain(payload));
    }
    if path.ends_with("/url") || path.ends_with("/link") {
        let carried = param(query, "q").or_else(|| param(query, "url"))?;
        // Google carries the address percent-encoded and Baidu carries it base64url, so the plain reading is tried first.
        return plain(&carried).or_else(|| base64url(&carried));
    }
    None
}

// The value a query carries under a key; a carried address is encoded, so the next `&` is the engine's own.
fn param(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then(|| value.to_string())
    })
}

// The payload when it is not base64 at all: an engine that wrote the address percent-encoded instead.
fn plain(payload: &str) -> Option<String> {
    let text = decode_url(payload);
    text.starts_with("http").then_some(text)
}

// An address made whole against the page it was read on.
fn absolute(href: &str, page: &str) -> Option<String> {
    let href = href.trim();
    if href.starts_with("http://") || href.starts_with("https://") {
        return Some(href.to_string());
    }
    if let Some(rest) = href.strip_prefix("//") {
        return Some(format!("https:{rest}"));
    }
    // A `#` anchor or a scheme that is not the web names nothing a caller can open.
    let head = href.split(['/', '?', '#']).next().unwrap_or_default();
    if href.starts_with('#') || head.contains(':') {
        return None;
    }
    let origin = origin(page)?;
    Some(match href.strip_prefix('/') {
        Some(rest) => format!("{origin}/{rest}"),
        None => format!("{origin}/{href}"),
    })
}

// The scheme and host a page was read from, without a trailing slash.
fn origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let host = rest.split('/').next()?;
    (!host.is_empty()).then(|| format!("{scheme}://{host}"))
}

// The host of an address, lowercased, without the port or a leading `www.`.
fn host(url: &str) -> String {
    let rest = match url.find("://") {
        Some(at) => &url[at + 3..],
        None => url,
    };
    let authority = rest.split('/').next().unwrap_or_default();
    let bare = authority.split(':').next().unwrap_or_default();
    let lower = bare.to_ascii_lowercase();
    lower.strip_prefix("www.").unwrap_or(&lower).to_string()
}

// Whether one host is the other or sits under it, so a blocked site reaches its own subdomains.
fn same_site(host: &str, site: &str) -> bool {
    host == site || host.ends_with(&format!(".{site}"))
}

// The text a base64url payload stands for, when it is UTF-8 that starts an address.
fn base64url(payload: &str) -> Option<String> {
    let mut acc: u32 = 0;
    let mut bits = 0u32;
    let mut out = Vec::with_capacity(payload.len() * 3 / 4);
    for byte in payload.trim_end_matches('=').bytes() {
        let value = match byte {
            b'A'..=b'Z' => (byte - b'A') as u32,
            b'a'..=b'z' => (byte - b'a') as u32 + 26,
            b'0'..=b'9' => (byte - b'0') as u32 + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    let text = String::from_utf8(out).ok()?;
    text.starts_with("http").then_some(text)
}

// Query-string percent-encoding and the reverse: the unreserved characters pass through, every other byte becomes %XX.

pub(crate) fn encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

// An address a query string carried, its %XX sequences decoded; a `+` stays itself, because inside an address it is a real character.
pub(crate) fn decode_url(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0usize;
    while at < bytes.len() {
        if bytes[at] == b'%' && at + 2 < bytes.len() {
            let hi = (bytes[at + 1] as char).to_digit(16);
            let lo = (bytes[at + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi * 16 + lo) as u8);
                at += 3;
                continue;
            }
        }
        out.push(bytes[at]);
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// Split an absolute http(s) URL into `(host, path)` with query and fragment stripped, for site-rule matching.
pub(crate) fn split_host_path(raw: &str) -> Option<(String, String)> {
    let (_, rest) = raw.split_once("://")?;
    let head = rest.split(['?', '#']).next().unwrap_or(rest);
    let (authority, path) = match head.find('/') {
        Some(at) => (&head[..at], &head[at..]),
        None => (head, "/"),
    };
    let authority = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = if let Some(inner) = authority.strip_prefix('[') {
        inner.split_once(']')?.0
    } else {
        authority.split_once(':').map_or(authority, |(h, _)| h)
    };
    if host.is_empty() {
        return None;
    }
    Some((host.to_ascii_lowercase(), path.to_string()))
}

// Resolve a relative URL reference against an absolute base URL (RFC 3986 subset for links and redirects).
pub(crate) fn resolve(base: &str, reference: &str) -> String {
    let reference = reference.trim();
    if reference.is_empty() {
        return base.to_string();
    }
    if reference.starts_with('#') {
        let head = base.split('#').next().unwrap_or(base);
        return format!("{head}{reference}");
    }
    if has_scheme(reference) {
        return reference.to_string();
    }
    let Some((scheme, rest)) = base.split_once("://") else {
        return reference.to_string();
    };
    if let Some(after) = reference.strip_prefix("//") {
        return format!("{scheme}://{after}");
    }
    let base_no_frag = rest.split('#').next().unwrap_or(rest);
    let (base_no_query, _) = base_no_frag
        .split_once('?')
        .unwrap_or((base_no_frag, ""));
    let (authority, base_path) = match base_no_query.find('/') {
        Some(at) => (&base_no_query[..at], &base_no_query[at..]),
        None => (base_no_query, "/"),
    };
    let origin = format!("{scheme}://{authority}");
    if reference.starts_with('?') {
        return format!("{origin}{base_path}{reference}");
    }
    let (ref_path, tail) = split_tail(reference);
    let combined = if ref_path.starts_with('/') {
        ref_path.to_string()
    } else {
        let dir = match base_path.rfind('/') {
            Some(at) => &base_path[..=at],
            None => "/",
        };
        format!("{dir}{ref_path}")
    };
    let normalized = normalize_path(&combined);
    format!("{origin}{normalized}{tail}")
}

fn has_scheme(raw: &str) -> bool {
    let Some((scheme, _)) = raw.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn split_tail(raw: &str) -> (&str, &str) {
    match raw.find(['?', '#']) {
        Some(at) => (&raw[..at], &raw[at..]),
        None => (raw, ""),
    }
}

fn normalize_path(path: &str) -> String {
    let trailing = path.ends_with('/') || path.ends_with("/.") || path.ends_with("/..");
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            other => stack.push(other),
        }
    }
    let mut out = String::from("/");
    out.push_str(&stack.join("/"));
    if trailing && !out.ends_with('/') {
        out.push('/');
    }
    out
}

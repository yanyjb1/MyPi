use anyhow::{anyhow, bail};

pub(crate) fn base64_decode(s: &str) -> anyhow::Result<Vec<u8>> {
    fn val(c: u8) -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a') as u32 + 26),
            b'0'..=b'9' => Some((c - b'0') as u32 + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = s.bytes().filter(|b| !b" \n\r\t".contains(b)).collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0u32;
    for &c in &clean {
        if c == b'=' {
            break;
        }
        let v = val(c).ok_or_else(|| anyhow!("bad base64 byte {c:#x}"))?;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

pub(crate) fn normalize(raw: &str) -> anyhow::Result<String> {
    let url = raw.trim();
    if url.is_empty() {
        bail!("url is empty");
    }
    let lower = url.to_ascii_lowercase();
    for scheme in ["file:", "data:", "ftp:", "chrome:", "javascript:"] {
        if lower.starts_with(scheme) {
            bail!("scheme not allowed: {scheme}");
        }
    }
    Ok(
        if lower.starts_with("http://") || lower.starts_with("https://") {
            url.to_string()
        } else {
            format!("https://{url}")
        },
    )
}

// What a page's files are called: the site it came from, shaped to a file name.
pub(crate) fn site(address: &str) -> String {
    let host = ::url::Url::parse(address)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_string))
        .unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let name: String = host
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    if name.is_empty() {
        "page".to_string()
    } else {
        name
    }
}

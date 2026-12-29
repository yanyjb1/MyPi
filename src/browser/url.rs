use anyhow::bail;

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
    let host = crate::platform::url::split_host_path(address)
        .map(|(host, _)| host)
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

// The `fetch` tool: plain HTTP GET with multi-hop redirects, capped body, and shared HTML-to-Markdown filtering.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};

use crate::platform::html::{self, Region};
use crate::platform::http::{self, GetOptions};
use crate::platform::url;

use super::super::contract::env::Env;
use super::super::contract::output::ToolOutput;
use super::super::contract::view::CallRecord;
use super::super::spec::{Args, Kind, Param, Tool, ToolProgress};
use super::super::summary;

const URL_ARG: usize = 0;
const RAW_ARG: usize = 1;

const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const MAX_HOPS: usize = 5;
const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_BINARY_BYTES: usize = 20 * 1024 * 1024;
const INLINE_LIMIT: usize = 32 * 1024;
const PREVIEW_LIMIT: usize = 8 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const READ_TIMEOUT: Duration = Duration::from_secs(45);

const PARAMS: &[Param] = &[
    Param::req("url", Kind::Text, "The HTTP or HTTPS URL to fetch."),
    Param::df(
        "raw",
        Kind::Flag,
        "Return raw HTML text instead of filtered Markdown for HTML pages.",
        "false",
    ),
];

pub(crate) const TOOL: Tool = Tool {
    name: "fetch",
    about: "Fetch a URL over plain HTTP without a browser: converts HTML pages to filtered \
            Markdown using site rules, returns plain text/JSON/XML directly, and downloads \
            concrete files (such as PDFs or images) to a local temp path. Prefer this for \
            static docs, APIs, downloadable files, and pages that do not need JavaScript or \
            interaction.",
    fields: "url: http(s) address to fetch. raw: true skips HTML-to-Markdown conversion.",
    params: PARAMS,
    run,
    summary,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    let target = normalize(&args.str(URL_ARG)?)?;
    let raw = args.flag(RAW_ARG)?;

    let opts = GetOptions {
        headers: vec![
            ("User-Agent".to_string(), USER_AGENT.to_string()),
            (
                "Accept".to_string(),
                "text/html,application/xhtml+xml,application/json,text/plain;q=0.9,*/*;q=0.8"
                    .to_string(),
            ),
            ("Accept-Language".to_string(), "en-US,en;q=0.9".to_string()),
        ],
        max_hops: MAX_HOPS,
        max_bytes: MAX_BYTES,
        max_binary_bytes: MAX_BINARY_BYTES,
        connect_timeout: CONNECT_TIMEOUT,
        read_timeout: READ_TIMEOUT,
    };

    let page = http::get(&target, &opts, &env.stop)?;

    let mut header = String::new();
    if page.url != target {
        header.push_str(&format!("url: {}\n", page.url));
    }

    if page.is_file {
        if page.truncated {
            header.push_str(&format!(
                "note: file exceeded {MAX_BINARY_BYTES} bytes and was truncated\n"
            ));
        }
        let (stem, ext) = download_name(&page.url, page.filename.as_deref(), &page.mime);
        let path = save_file(&stem, &ext, &page.body)?;
        let kind = if page.mime.is_empty() {
            "application/octet-stream"
        } else {
            &page.mime
        };
        return Ok(ToolOutput::text(format!(
            "{header}downloaded ({kind}, {} bytes): {}",
            page.body.len(),
            path.display()
        )));
    }

    let decoded = String::from_utf8_lossy(&page.body);
    let is_html = looks_html(&page.mime, &decoded);

    let (body, ext) = if is_html && !raw {
        let parts = url::split_host_path(&page.url)
            .map(|(host, path)| env.defaults.rules.regions(&host, &path))
            .unwrap_or(&[]);
        let regions: Vec<Region<'_>> = parts
            .iter()
            .map(|part| Region {
                selector: part.selector(),
                drops: part.drops(),
                plaintify: part.plaintify(),
            })
            .collect();
        let md = html::render(&decoded, &page.url, &regions);
        if md.trim().is_empty() {
            return Ok(ToolOutput::text(format!(
                "url: {}\ntarget url has no readable body (the page may require JavaScript)",
                page.url
            )));
        }
        (md, "md")
    } else {
        (decoded.into_owned(), text_extension(&page.mime, is_html))
    };

    if page.truncated {
        header.push_str(&format!(
            "note: response exceeded {MAX_BYTES} bytes and was truncated\n"
        ));
    }

    if body.len() <= INLINE_LIMIT {
        return Ok(ToolOutput::text(format!("{header}{body}")));
    }

    let site = site_name(&page.url);
    let path = save_file(&site, ext, body.as_bytes())?;
    let cut = floor_char_boundary(&body, PREVIEW_LIMIT);
    let preview = &body[..cut];
    Ok(ToolOutput::text(format!(
        "{header}saved ({} bytes): {}\n\n{preview}\n\n... (truncated; use `read` on {} for the rest)",
        body.len(),
        path.display(),
        path.display()
    )))
}

fn summary(call: &CallRecord) -> String {
    summary::flat(&summary::field(call, "url").unwrap_or_default())
}

fn normalize(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("url is empty");
    }
    let lower = trimmed.to_ascii_lowercase();
    for scheme in ["file:", "data:", "ftp:", "chrome:", "javascript:"] {
        if lower.starts_with(scheme) {
            bail!("scheme not allowed: {scheme}");
        }
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Ok(trimmed.to_string())
    } else if trimmed.contains("://") {
        bail!("only http and https URLs are supported");
    } else {
        Ok(format!("https://{trimmed}"))
    }
}

fn looks_html(mime: &str, body: &str) -> bool {
    if mime == "text/html" || mime == "application/xhtml+xml" {
        return true;
    }
    if !mime.is_empty() {
        return false;
    }
    let head = body.trim_start();
    let probe: String = head.chars().take(15).collect::<String>().to_ascii_lowercase();
    probe.starts_with("<!doctype html") || probe.starts_with("<html")
}

fn text_extension(mime: &str, is_html: bool) -> &'static str {
    if is_html {
        return "html";
    }
    if mime.contains("json") {
        "json"
    } else if mime.contains("xml") {
        "xml"
    } else if mime.contains("yaml") {
        "yaml"
    } else if mime.contains("markdown") {
        "md"
    } else if mime.contains("csv") {
        "csv"
    } else {
        "txt"
    }
}

fn binary_extension(mime: &str) -> &'static str {
    match mime {
        "application/pdf" => "pdf",
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/svg+xml" => "svg",
        "application/zip" => "zip",
        "application/gzip" | "application/x-gzip" => "gz",
        "application/x-tar" => "tar",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => "docx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => "xlsx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" => "pptx",
        "text/csv" => "csv",
        _ => "bin",
    }
}

fn download_name(address: &str, disposition_name: Option<&str>, mime: &str) -> (String, String) {
    let raw = disposition_name
        .map(str::to_string)
        .or_else(|| {
            let (_, path) = url::split_host_path(address)?;
            let seg = path.rsplit('/').find(|s| !s.is_empty())?;
            Some(url::decode_url(seg))
        })
        .unwrap_or_default();

    let base = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let (raw_stem, raw_ext) = match base.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && !e.is_empty() && e.len() <= 8 => (s, Some(e)),
        _ => (base, None),
    };

    let stem = sanitize(raw_stem, 64);
    let stem = if stem.is_empty() {
        site_name(address)
    } else {
        stem
    };
    let ext = raw_ext
        .map(|e| sanitize(e, 8).to_ascii_lowercase())
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| binary_extension(mime).to_string());
    (stem, ext)
}

fn sanitize(raw: &str, max_len: usize) -> String {
    let mut out = String::new();
    for c in raw.chars() {
        let mapped = if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
            c
        } else {
            '-'
        };
        if mapped == '-' && out.ends_with('-') {
            continue;
        }
        out.push(mapped);
        if out.len() >= max_len {
            break;
        }
    }
    out.trim_matches(['-', '.']).to_string()
}

fn site_name(address: &str) -> String {
    let host = url::split_host_path(address)
        .map(|(h, _)| h)
        .unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let clean = sanitize(host, 64);
    if clean.is_empty() {
        "page".to_string()
    } else {
        clean
    }
}

fn save_file(stem: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf> {
    let dir = std::env::temp_dir().join("mypi").join("fetch");
    std::fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    for n in 1.. {
        let name = if n == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem}-{n}.{ext}")
        };
        let path = dir.join(name);
        let mut file = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("cannot create {}", path.display())),
        };
        std::io::Write::write_all(&mut file, bytes)
            .with_context(|| format!("cannot write {}", path.display()))?;
        return Ok(path);
    }
    Err(anyhow!("no free name left in {}", dir.display()))
}

fn floor_char_boundary(s: &str, max: usize) -> usize {
    if max >= s.len() {
        return s.len();
    }
    let mut at = max;
    while at > 0 && !s.is_char_boundary(at) {
        at -= 1;
    }
    at
}

// HTTP routing, static assets, paginated snapshots, and live SSE streaming for the orchestra viewer.

use std::io::BufReader;
use std::net::TcpStream;
use std::time::Duration;

use anyhow::Result;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::platform::http::server::{self, ServerRequest};

use super::hub::WebViewer;
use super::stream::BranchSnapshot;

const RESET_CSS: &str = include_str!("../../bridge/adapter/web/styles/01-reset.css");
const TOKENS_CSS: &str = include_str!("../../bridge/adapter/web/styles/02-tokens.css");
const STYLE_CSS: &str = include_str!("style.css");
const INDEX_HTML: &str = include_str!("index.html");
const I18N_JS: &str = include_str!("i18n.js");
const RENDER_JS: &str = include_str!("render.js");
const APP_JS: &str = include_str!("app.js");

const STATIC_ASSETS: &[(&str, &str, &str)] = &[
    ("/", "text/html; charset=utf-8", INDEX_HTML),
    ("/reset.css", "text/css; charset=utf-8", RESET_CSS),
    ("/tokens.css", "text/css; charset=utf-8", TOKENS_CSS),
    ("/style.css", "text/css; charset=utf-8", STYLE_CSS),
    ("/i18n.js", "application/javascript; charset=utf-8", I18N_JS),
    (
        "/render.js",
        "application/javascript; charset=utf-8",
        RENDER_JS,
    ),
    ("/app.js", "application/javascript; charset=utf-8", APP_JS),
];

const DEFAULT_EVENT_LIMIT: usize = 80;
const DEFAULT_PROBE_LIMIT: usize = 50;
const MAX_PAGE_LIMIT: usize = 200;
const MAX_BODY: usize = 256 * 1024;

#[derive(Debug, Deserialize)]
struct ReplyBody {
    role: String,
    text: String,
}

pub(super) fn handle_conn(stream: TcpStream, viewer: &WebViewer) -> Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let req = match server::read_request(&mut reader, MAX_BODY) {
        Ok(req) => req,
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(()),
        Err(e) => return Err(e.into()),
    };

    let mut out = stream;
    if req.method == "GET"
        && let Some((_, ctype, body)) = STATIC_ASSETS.iter().find(|(p, _, _)| *p == req.path)
    {
        server::write_response(
            &mut out,
            "200 OK",
            ctype,
            body.as_bytes(),
            false,
            "no-store",
        )?;
        return Ok(());
    }

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/meta") => {
            let pending = viewer.pending_input();
            let payload = json!({ "meta": viewer.meta(), "pending": pending });
            server::write_json(&mut out, "200 OK", &payload, false, "no-store")?;
        }
        ("GET", "/api/branch/events") => {
            let payload = query_branch_events(viewer, &req);
            server::write_json(&mut out, "200 OK", &payload, false, "no-store")?;
        }
        ("GET", "/api/branch/probes") => {
            let payload = query_branch_probes(viewer, &req);
            server::write_json(&mut out, "200 OK", &payload, false, "no-store")?;
        }
        ("POST", "/api/reply") => match serde_json::from_slice::<ReplyBody>(&req.body) {
            Ok(rb) => {
                if viewer.submit_reply(rb.role, rb.text) {
                    server::write_json(
                        &mut out,
                        "200 OK",
                        &json!({"ok": true}),
                        false,
                        "no-store",
                    )?;
                } else {
                    server::write_json(
                        &mut out,
                        "409 Conflict",
                        &json!({"ok": false}),
                        false,
                        "no-store",
                    )?;
                }
            }
            Err(_) => {
                server::write_json(
                    &mut out,
                    "400 Bad Request",
                    &json!({"ok": false}),
                    false,
                    "no-store",
                )?;
            }
        },
        ("GET", "/events") => {
            let branch = resolve_branch(viewer, &req);
            let after = req.query_usize("after");
            serve_sse(&mut out, viewer, &branch, after)?;
        }
        _ => {
            server::write_response(
                &mut out,
                "404 Not Found",
                "text/plain; charset=utf-8",
                b"not found",
                false,
                "no-store",
            )?;
        }
    }
    Ok(())
}

fn query_branch_events(viewer: &WebViewer, req: &ServerRequest) -> Value {
    let branch = resolve_branch(viewer, req);
    let before = req.query_usize("before");
    let limit = req
        .query_usize("limit")
        .unwrap_or(DEFAULT_EVENT_LIMIT)
        .clamp(1, MAX_PAGE_LIMIT);
    let include_logs = matches!(req.query_param("include_logs"), Some("1" | "true"));
    let pending = viewer.pending_input();
    let streams = viewer.streams().lock().unwrap();
    match streams.get(&branch) {
        Some(s) => {
            let (total, items, start, end) = if include_logs {
                let total = s.events.len();
                let end = before.unwrap_or(total).min(total);
                let start = end.saturating_sub(limit);
                (total, s.events[start..end].to_vec(), start, end)
            } else {
                let total = s.clean_indices.len();
                let end = before.unwrap_or(total).min(total);
                let start = end.saturating_sub(limit);
                let slice = s.clean_indices[start..end]
                    .iter()
                    .map(|&i| s.events[i].clone())
                    .collect();
                (total, slice, start, end)
            };
            json!({
                "branch": branch,
                "items": items,
                "start": start,
                "end": end,
                "total": total,
                "has_more": start > 0,
                "sse_cursor": s.live_len(),
                "snapshot": s.snapshot,
                "pending": pending,
            })
        }
        None => json!({
            "branch": branch,
            "items": [],
            "start": 0,
            "end": 0,
            "total": 0,
            "has_more": false,
            "sse_cursor": 0,
            "snapshot": BranchSnapshot::default(),
            "pending": pending,
        }),
    }
}

fn query_branch_probes(viewer: &WebViewer, req: &ServerRequest) -> Value {
    let branch = resolve_branch(viewer, req);
    let before = req.query_usize("before");
    let limit = req
        .query_usize("limit")
        .unwrap_or(DEFAULT_PROBE_LIMIT)
        .clamp(1, MAX_PAGE_LIMIT);
    let streams = viewer.streams().lock().unwrap();
    match streams.get(&branch) {
        Some(s) => {
            let total = s.probes.len();
            let end = before.unwrap_or(total).min(total);
            let start = end.saturating_sub(limit);
            json!({
                "branch": branch,
                "items": &s.probes[start..end],
                "start": start,
                "end": end,
                "total": total,
                "has_more": start > 0,
            })
        }
        None => json!({
            "branch": branch,
            "items": [],
            "start": 0,
            "end": 0,
            "total": 0,
            "has_more": false,
        }),
    }
}

fn resolve_branch(viewer: &WebViewer, req: &ServerRequest) -> String {
    req.query_param("branch")
        .map(str::to_string)
        .or_else(|| viewer.meta().branches.first().cloned())
        .unwrap_or_else(|| "b0".to_string())
}

fn serve_sse(
    out: &mut TcpStream,
    viewer: &WebViewer,
    branch_id: &str,
    after: Option<usize>,
) -> Result<()> {
    server::begin_sse(out, true)?;

    let mut cursor = {
        let streams = viewer.streams().lock().unwrap();
        let len = streams.get(branch_id).map(|s| s.live_len()).unwrap_or(0);
        after.map(|a| a.min(len)).unwrap_or(len)
    };

    loop {
        let batch: Vec<Value> = {
            let mut streams = viewer.streams().lock().unwrap();
            loop {
                let len = streams.get(branch_id).map(|s| s.live_len()).unwrap_or(0);
                if len > cursor {
                    let s = streams.get(branch_id).unwrap();
                    let slice = (cursor..len)
                        .filter_map(|seq| s.materialize_live(seq))
                        .collect();
                    cursor = len;
                    break slice;
                }
                let (guard, timeout) = viewer
                    .notify()
                    .wait_timeout(streams, Duration::from_secs(15))
                    .unwrap();
                streams = guard;
                if timeout.timed_out() {
                    break Vec::new();
                }
            }
        };
        if batch.is_empty() {
            if server::write_sse_ping(out).is_err() {
                return Ok(());
            }
            continue;
        }
        for item in batch {
            if server::write_sse_data(out, &item.to_string()).is_err() {
                return Ok(());
            }
        }
    }
}

// Minimal local HTTP + SSE server for watching experiments and driving human turns in a browser.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::log::{EventRecord, ProbeRecord};
use super::spec::{CircleKind, Experiment};
use super::syntax::{self, Line};

const RESET_CSS: &str = include_str!("../bridge/adapter/web/styles/01-reset.css");
const TOKENS_CSS: &str = include_str!("../bridge/adapter/web/styles/02-tokens.css");
const STYLE_CSS: &str = include_str!("web/style.css");
const INDEX_HTML: &str = include_str!("web/index.html");
const APP_JS: &str = include_str!("web/app.js");

#[derive(Debug, Clone, Serialize)]
struct MetaPayload {
    name: String,
    roles: Vec<RoleMeta>,
    circles: Vec<CircleMeta>,
}

#[derive(Debug, Clone, Serialize)]
struct RoleMeta {
    name: String,
    title: String,
    human: bool,
    default_target: Option<String>,
    card: String,
}

#[derive(Debug, Clone, Serialize)]
struct CircleMeta {
    name: String,
    kind: String,
    members: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
struct PendingInput {
    role: String,
    prompt: String,
    default_target: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ReplyBody {
    role: String,
    text: String,
}

struct InputSlot {
    pending: Option<PendingInput>,
    submitted: Option<(String, String)>,
}

pub(crate) struct WebHub {
    addr: String,
    meta: MetaPayload,
    history: Mutex<Vec<Value>>,
    notify: Condvar,
    input: Mutex<InputSlot>,
    input_cv: Condvar,
}

impl WebHub {
    pub(crate) fn start(exp: &Experiment) -> Result<Arc<Self>> {
        let listener = bind_local()?;
        let addr = format!("http://{}", listener.local_addr()?);
        let meta = build_meta(exp);
        let hub = Arc::new(Self {
            addr,
            meta,
            history: Mutex::new(Vec::new()),
            notify: Condvar::new(),
            input: Mutex::new(InputSlot {
                pending: None,
                submitted: None,
            }),
            input_cv: Condvar::new(),
        });

        let serve_hub = hub.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let h = serve_hub.clone();
                std::thread::spawn(move || {
                    let _ = handle_conn(stream, &h);
                });
            }
        });

        Ok(hub)
    }

    pub(crate) fn url(&self) -> &str {
        &self.addr
    }

    pub(crate) fn push_tick(&self, tick: usize, wake: &[String]) {
        self.push(json!({ "type": "tick", "tick": tick, "wake": wake }));
    }

    pub(crate) fn push_events(&self, events: &[EventRecord]) {
        let total_roles = self.meta.roles.len();
        let mut seen_circle = std::collections::BTreeSet::new();
        for ev in events {
            match ev {
                EventRecord::Org { tick, op, who, circle } => {
                    self.push(json!({
                        "type": "event",
                        "event": { "type": "org", "tick": tick, "op": op, "who": who, "circle": circle }
                    }));
                }
                EventRecord::Relation { tick, a, b, by } => {
                    self.push(json!({
                        "type": "event",
                        "event": { "type": "relation", "tick": tick, "a": a, "b": b, "by": by }
                    }));
                }
                EventRecord::Message { tick, from, targets, thought, delivered, raw, .. } => {
                    if *thought {
                        self.push(json!({
                            "type": "event",
                            "event": {
                                "type": "message",
                                "tick": tick,
                                "kind": "thought",
                                "from": from,
                                "to": [],
                                "text": raw,
                            }
                        }));
                        continue;
                    }
                    if from == "旁白" {
                        let to: Vec<String> = if targets.len() >= total_roles && total_roles > 0 {
                            vec!["all".to_string()]
                        } else {
                            targets.clone()
                        };
                        self.push(json!({
                            "type": "event",
                            "event": {
                                "type": "message",
                                "tick": tick,
                                "kind": "narrate",
                                "from": from,
                                "to": to,
                                "text": raw,
                            }
                        }));
                        continue;
                    }
                    if !*delivered {
                        continue;
                    }
                    let body = strip_at_prefix(raw);
                    if let Some(first) = targets.first()
                        && let Some((circle, _)) = first.split_once(':')
                    {
                        if !seen_circle.insert((*tick, from.clone(), circle.to_string(), raw.clone())) {
                            continue;
                        }
                        self.push(json!({
                            "type": "event",
                            "event": {
                                "type": "message",
                                "tick": tick,
                                "kind": "circle",
                                "from": from,
                                "to": [circle],
                                "text": body,
                            }
                        }));
                    } else {
                        self.push(json!({
                            "type": "event",
                            "event": {
                                "type": "message",
                                "tick": tick,
                                "kind": "direct",
                                "from": from,
                                "to": targets,
                                "text": body,
                            }
                        }));
                    }
                }
            }
        }
    }

    pub(crate) fn push_probe(&self, probe: &ProbeRecord) {
        self.push(json!({ "type": "probe", "probe": probe }));
    }

    pub(crate) fn push_done(&self) {
        self.push(json!({ "type": "done" }));
    }

    pub(crate) fn request_human_reply(
        &self,
        role: &str,
        prompt: &str,
        default_target: Option<&str>,
    ) -> Result<String> {
        let pending = PendingInput {
            role: role.to_string(),
            prompt: prompt.to_string(),
            default_target: default_target.map(str::to_string),
        };
        {
            let mut slot = self.input.lock().unwrap();
            slot.pending = Some(pending.clone());
            slot.submitted = None;
        }
        self.push(json!({
            "type": "need_input",
            "role": pending.role,
            "prompt": pending.prompt,
            "default_target": pending.default_target,
        }));

        let reply = {
            let mut slot = self.input.lock().unwrap();
            loop {
                if let Some((who, text)) = slot.submitted.take()
                    && who == role
                {
                    slot.pending = None;
                    break text;
                }
                slot = self.input_cv.wait(slot).unwrap();
            }
        };
        self.push(json!({ "type": "input_done", "role": role }));
        Ok(reply)
    }

    fn submit_reply(&self, role: String, text: String) -> bool {
        let mut slot = self.input.lock().unwrap();
        if slot.pending.as_ref().is_some_and(|p| p.role == role) {
            slot.submitted = Some((role, text));
            self.input_cv.notify_all();
            true
        } else {
            false
        }
    }

    fn push(&self, mut value: Value) {
        let mut hist = self.history.lock().unwrap();
        let seq = hist.len();
        if let Some(obj) = value.as_object_mut() {
            obj.insert("seq".to_string(), json!(seq));
        }
        hist.push(value);
        self.notify.notify_all();
    }
}

fn bind_local() -> Result<TcpListener> {
    for port in 7890..=7910 {
        if let Ok(l) = TcpListener::bind(("127.0.0.1", port)) {
            return Ok(l);
        }
    }
    TcpListener::bind(("127.0.0.1", 0)).context("cannot bind orchestra web port")
}

fn build_meta(exp: &Experiment) -> MetaPayload {
    let Some(first) = exp.branches.first() else {
        return MetaPayload {
            name: exp.name.clone(),
            roles: Vec::new(),
            circles: Vec::new(),
        };
    };
    let roles = first
        .spec
        .roles
        .iter()
        .map(|(name, r)| {
            let card = r
                .card
                .as_deref()
                .and_then(|rel| {
                    let p = std::path::Path::new(rel);
                    let full = if p.is_absolute() {
                        p.to_path_buf()
                    } else {
                        exp.base_dir.join(p)
                    };
                    std::fs::read_to_string(full).ok()
                })
                .unwrap_or_default();
            RoleMeta {
                name: name.clone(),
                title: r.title.clone().unwrap_or_else(|| name.clone()),
                human: r.human,
                default_target: r.default_target.clone(),
                card: card.trim().to_string(),
            }
        })
        .collect();
    let circles = first
        .spec
        .circles
        .iter()
        .map(|(name, c)| CircleMeta {
            name: name.clone(),
            kind: match c.kind {
                CircleKind::Family => "family".to_string(),
                CircleKind::Org => "org".to_string(),
            },
            members: c.members.clone(),
        })
        .collect();
    MetaPayload {
        name: exp.name.clone(),
        roles,
        circles,
    }
}

fn strip_at_prefix(raw: &str) -> String {
    match syntax::parse_reply(raw).into_iter().next() {
        Some(Line::Speech { body, .. }) => body,
        _ => raw.to_string(),
    }
}

fn handle_conn(stream: TcpStream, hub: &WebHub) -> Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line)? == 0 {
        return Ok(());
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Ok(());
    }
    let method = parts[0];
    let path = parts[1].split('?').next().unwrap_or(parts[1]);

    let mut content_len: usize = 0;
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
        {
            content_len = v.trim().parse().unwrap_or(0);
        }
    }

    let mut body = vec![0u8; content_len.min(256 * 1024)];
    if !body.is_empty() {
        reader.read_exact(&mut body)?;
    }

    let mut out = stream;
    match (method, path) {
        ("GET", "/") => write_res(&mut out, "200 OK", "text/html; charset=utf-8", INDEX_HTML.as_bytes()),
        ("GET", "/reset.css") => write_res(&mut out, "200 OK", "text/css; charset=utf-8", RESET_CSS.as_bytes()),
        ("GET", "/tokens.css") => write_res(&mut out, "200 OK", "text/css; charset=utf-8", TOKENS_CSS.as_bytes()),
        ("GET", "/style.css") => write_res(&mut out, "200 OK", "text/css; charset=utf-8", STYLE_CSS.as_bytes()),
        ("GET", "/app.js") => write_res(&mut out, "200 OK", "application/javascript; charset=utf-8", APP_JS.as_bytes()),
        ("GET", "/api/meta") => {
            let pending = hub.input.lock().unwrap().pending.clone();
            let payload = json!({ "meta": hub.meta, "pending": pending });
            write_res(&mut out, "200 OK", "application/json; charset=utf-8", payload.to_string().as_bytes())
        }
        ("POST", "/api/reply") => {
            let parsed: Result<ReplyBody, _> = serde_json::from_slice(&body);
            match parsed {
                Ok(rb) => {
                    if hub.submit_reply(rb.role, rb.text) {
                        write_res(&mut out, "200 OK", "application/json; charset=utf-8", b"{\"ok\":true}")
                    } else {
                        write_res(&mut out, "409 Conflict", "application/json; charset=utf-8", b"{\"ok\":false}")
                    }
                }
                Err(_) => write_res(&mut out, "400 Bad Request", "application/json; charset=utf-8", b"{\"ok\":false}"),
            }
        }
        ("GET", "/events") => serve_sse(&mut out, hub),
        _ => write_res(&mut out, "404 Not Found", "text/plain; charset=utf-8", b"not found"),
    }
}

fn write_res(out: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) -> Result<()> {
    write!(
        out,
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    out.write_all(body)?;
    out.flush()?;
    Ok(())
}

fn serve_sse(out: &mut TcpStream, hub: &WebHub) -> Result<()> {
    write!(
        out,
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n\r\n"
    )?;
    out.flush()?;

    let mut cursor = 0usize;
    loop {
        let batch: Vec<Value> = {
            let mut hist = hub.history.lock().unwrap();
            while hist.len() <= cursor {
                hist = hub.notify.wait(hist).unwrap();
            }
            let slice = hist[cursor..].to_vec();
            cursor = hist.len();
            slice
        };
        for item in batch {
            let line = format!("data: {}\n\n", item);
            if out.write_all(line.as_bytes()).is_err() || out.flush().is_err() {
                return Ok(());
            }
        }
    }
}

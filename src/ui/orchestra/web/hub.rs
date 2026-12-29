// Local HTTP + SSE observer that tails `events.jsonl` and `probes.jsonl` from disk,
// serves paginated history snapshots, streams live deltas over SSE, and bridges human turns.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::super::run::HumanInput;
use super::super::spec::Experiment;

const RESET_CSS: &str = include_str!("../../bridge/adapter/web/styles/01-reset.css");
const TOKENS_CSS: &str = include_str!("../../bridge/adapter/web/styles/02-tokens.css");
const STYLE_CSS: &str = include_str!("style.css");
const INDEX_HTML: &str = include_str!("index.html");
const I18N_JS: &str = include_str!("i18n.js");
const RENDER_JS: &str = include_str!("render.js");
const APP_JS: &str = include_str!("app.js");

const DEFAULT_EVENT_LIMIT: usize = 80;
const DEFAULT_PROBE_LIMIT: usize = 50;
const MAX_PAGE_LIMIT: usize = 200;

#[derive(Debug, Clone, Serialize)]
struct MetaPayload {
    name: String,
    lang: String,
    branches: Vec<String>,
    roles: Vec<RoleMeta>,
}

#[derive(Debug, Clone, Serialize)]
struct RoleMeta {
    name: String,
    title: String,
    human: bool,
    vars: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
struct PendingInput {
    role: String,
    prompt: String,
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

#[derive(Debug, Clone, Serialize, Default)]
struct BranchSnapshot {
    round: u64,
    waking: Vec<String>,
    paused: Option<String>,
    done: bool,
    has_display_logs: bool,
    probe_total: usize,
}

enum LiveEntry {
    Event { idx: usize, clean: bool },
    Status(Value),
    Probe(usize),
    Control(Value),
}

struct BranchStream {
    events: Vec<Value>,
    clean_indices: Vec<usize>,
    probes: Vec<Value>,
    live: Vec<LiveEntry>,
    snapshot: BranchSnapshot,
    events_offset: u64,
    probes_offset: u64,
}

impl BranchStream {
    fn new() -> Self {
        Self {
            events: Vec::new(),
            clean_indices: Vec::new(),
            probes: Vec::new(),
            live: Vec::new(),
            snapshot: BranchSnapshot::default(),
            events_offset: 0,
            probes_offset: 0,
        }
    }

    fn push_event(&mut self, ev: Value) {
        let ev_type = ev.get("type").and_then(Value::as_str).unwrap_or("");
        match ev_type {
            "round" => {
                if let Some(r) = ev.get("round").and_then(Value::as_u64) {
                    self.snapshot.round = r;
                }
                self.snapshot.paused = None;
            }
            "wake" => {
                self.snapshot.waking = ev
                    .get("who")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                self.snapshot.paused = None;
                self.live.push(LiveEntry::Status(ev));
                return;
            }
            "done" => {
                self.snapshot.done = true;
                self.snapshot.paused = None;
                self.snapshot.waking.clear();
            }
            "pause" => {
                self.snapshot.paused = Some(
                    ev.get("reason")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                );
                self.snapshot.waking.clear();
            }
            "reply" => {
                if let Some(from) = ev.get("from").and_then(Value::as_str) {
                    self.snapshot.waking.retain(|w| w != from);
                }
            }
            "log" => {
                if is_display_log(&ev) {
                    self.snapshot.has_display_logs = true;
                }
            }
            _ => {}
        }

        let clean = is_clean_event(&ev);
        let idx = self.events.len();
        self.events.push(ev);
        if clean {
            self.clean_indices.push(idx);
        }
        self.live.push(LiveEntry::Event { idx, clean });
    }

    fn push_probe(&mut self, pr: Value) {
        let idx = self.probes.len();
        self.probes.push(pr);
        self.snapshot.probe_total = self.probes.len();
        self.live.push(LiveEntry::Probe(idx));
    }

    fn push_control(&mut self, payload: Value) {
        self.live.push(LiveEntry::Control(payload));
    }

    fn materialize_live(&self, seq: usize) -> Option<Value> {
        let entry = self.live.get(seq)?;
        match entry {
            LiveEntry::Event { idx, clean } => Some(json!({
                "seq": seq,
                "kind": "event",
                "clean": clean,
                "event": self.events[*idx],
            })),
            LiveEntry::Status(ev) => Some(json!({
                "seq": seq,
                "kind": "event",
                "clean": true,
                "event": ev,
            })),
            LiveEntry::Probe(idx) => Some(json!({
                "seq": seq,
                "kind": "probe",
                "probe": self.probes[*idx],
            })),
            LiveEntry::Control(payload) => {
                let mut item = payload.clone();
                if let Some(obj) = item.as_object_mut() {
                    obj.insert("seq".to_string(), json!(seq));
                }
                Some(item)
            }
        }
    }
}

fn is_display_log(ev: &Value) -> bool {
    if ev.get("type").and_then(Value::as_str) != Some("log") {
        return false;
    }
    let Some(data) = ev.get("data").and_then(Value::as_object) else {
        return false;
    };
    if data.contains_key("type") {
        return false;
    }
    matches!(
        data.get("kind").and_then(Value::as_str),
        Some(
            "public"
                | "whisper"
                | "radio"
                | "phase"
                | "ending"
                | "broadcast"
                | "settlement"
                | "ledger"
                | "receipt"
        )
    )
}

fn is_clean_event(ev: &Value) -> bool {
    match ev.get("type").and_then(Value::as_str) {
        Some("say" | "reply" | "fail" | "pause" | "round" | "done") => true,
        Some("log") => {
            let Some(data) = ev.get("data").and_then(Value::as_object) else {
                return true;
            };
            if is_display_log(ev) {
                return true;
            }
            match data.get("type").and_then(Value::as_str) {
                Some("retry_error") => true,
                Some(
                    "action" | "relation" | "unmatched" | "missing_required" | "wake_skipped"
                    | "say_skipped",
                ) => false,
                _ => data.get("text").and_then(Value::as_str).is_some(),
            }
        }
        _ => false,
    }
}

pub(crate) struct WebViewer {
    addr: String,
    meta: MetaPayload,
    streams: Mutex<BTreeMap<String, BranchStream>>,
    notify: Condvar,
    input: Mutex<InputSlot>,
    input_cv: Condvar,
}

impl WebViewer {
    pub(crate) fn start(exp: &Experiment, out_dir: &Path, lang: &str) -> Result<Arc<Self>> {
        let listener = bind_local()?;
        let addr = format!("http://{}", listener.local_addr()?);
        let meta = build_meta(exp, lang);
        let mut map = BTreeMap::new();
        for b in &meta.branches {
            map.insert(b.clone(), BranchStream::new());
        }
        let viewer = Arc::new(Self {
            addr,
            meta,
            streams: Mutex::new(map),
            notify: Condvar::new(),
            input: Mutex::new(InputSlot {
                pending: None,
                submitted: None,
            }),
            input_cv: Condvar::new(),
        });

        let poll_viewer = Arc::clone(&viewer);
        let poll_dir = out_dir.to_path_buf();
        std::thread::spawn(move || poll_jsonl_loop(&poll_viewer, &poll_dir));

        let serve_viewer = Arc::clone(&viewer);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let v = Arc::clone(&serve_viewer);
                std::thread::spawn(move || {
                    let _ = handle_conn(stream, &v);
                });
            }
        });

        Ok(viewer)
    }

    pub(crate) fn url(&self) -> &str {
        &self.addr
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

    fn push_control_all(&self, payload: Value) {
        let mut streams = self.streams.lock().unwrap();
        for branch in streams.values_mut() {
            branch.push_control(payload.clone());
        }
        self.notify.notify_all();
    }
}

impl HumanInput for WebViewer {
    fn ask(&self, role: &str, prompt: &str) -> Result<String> {
        let pending = PendingInput {
            role: role.to_string(),
            prompt: prompt.to_string(),
        };
        {
            let mut slot = self.input.lock().unwrap();
            slot.pending = Some(pending.clone());
            slot.submitted = None;
        }
        self.push_control_all(json!({
            "kind": "need_input",
            "role": pending.role,
            "prompt": pending.prompt,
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
        self.push_control_all(json!({
            "kind": "input_done",
            "role": role,
        }));
        Ok(reply)
    }
}

fn poll_jsonl_loop(viewer: &WebViewer, out_dir: &Path) {
    let branch_ids = viewer.meta.branches.clone();
    loop {
        let mut changed = false;
        for branch_id in &branch_ids {
            let branch_dir = out_dir.join(branch_id);
            let (ev_off, pr_off) = {
                let streams = viewer.streams.lock().unwrap();
                match streams.get(branch_id) {
                    Some(s) => (s.events_offset, s.probes_offset),
                    None => continue,
                }
            };
            let (new_events, next_ev_off) =
                read_jsonl_tail(&branch_dir.join("events.jsonl"), ev_off);
            let (new_probes, next_pr_off) =
                read_jsonl_tail(&branch_dir.join("probes.jsonl"), pr_off);

            if !new_events.is_empty() || !new_probes.is_empty() {
                let mut streams = viewer.streams.lock().unwrap();
                if let Some(s) = streams.get_mut(branch_id) {
                    s.events_offset = next_ev_off;
                    s.probes_offset = next_pr_off;
                    for ev in new_events {
                        s.push_event(ev);
                    }
                    for pr in new_probes {
                        s.push_probe(pr);
                    }
                    changed = true;
                }
            }
        }
        if changed {
            viewer.notify.notify_all();
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

fn read_jsonl_tail(path: &Path, mut offset: u64) -> (Vec<Value>, u64) {
    let Ok(mut file) = File::open(path) else {
        return (Vec::new(), offset);
    };
    let Ok(meta) = file.metadata() else {
        return (Vec::new(), offset);
    };
    let len = meta.len();
    if len < offset {
        offset = 0;
    }
    if len == offset {
        return (Vec::new(), offset);
    }
    if file.seek(SeekFrom::Start(offset)).is_err() {
        return (Vec::new(), offset);
    }
    let mut reader = BufReader::new(file);
    let mut out = Vec::new();
    let mut line = String::new();
    loop {
        line.clear();
        let Ok(n) = reader.read_line(&mut line) else {
            break;
        };
        if n == 0 {
            break;
        }
        if !line.ends_with('\n') {
            break;
        }
        offset += n as u64;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
            out.push(val);
        }
    }
    (out, offset)
}

fn bind_local() -> Result<TcpListener> {
    for port in 7890..=7910 {
        if let Ok(l) = TcpListener::bind(("127.0.0.1", port)) {
            return Ok(l);
        }
    }
    TcpListener::bind(("127.0.0.1", 0)).context("cannot bind orchestra web port")
}

fn build_meta(exp: &Experiment, lang: &str) -> MetaPayload {
    let branches: Vec<String> = exp.branches.iter().map(|b| b.branch_id.clone()).collect();
    let roles = exp
        .branches
        .first()
        .map(|first| {
            first
                .spec
                .roles
                .iter()
                .map(|(name, r)| RoleMeta {
                    name: name.clone(),
                    title: r.label.clone().unwrap_or_else(|| name.clone()),
                    human: r.human,
                    vars: r.vars.clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    MetaPayload {
        name: exp.name.clone(),
        lang: if lang == "zh" { "zh" } else { "en" }.to_string(),
        branches,
        roles,
    }
}

fn handle_conn(stream: TcpStream, viewer: &WebViewer) -> Result<()> {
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
    let (path, query) = parts[1].split_once('?').unwrap_or((parts[1], ""));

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
        ("GET", "/") => write_res(
            &mut out,
            "200 OK",
            "text/html; charset=utf-8",
            INDEX_HTML.as_bytes(),
        ),
        ("GET", "/reset.css") => write_res(
            &mut out,
            "200 OK",
            "text/css; charset=utf-8",
            RESET_CSS.as_bytes(),
        ),
        ("GET", "/tokens.css") => write_res(
            &mut out,
            "200 OK",
            "text/css; charset=utf-8",
            TOKENS_CSS.as_bytes(),
        ),
        ("GET", "/style.css") => write_res(
            &mut out,
            "200 OK",
            "text/css; charset=utf-8",
            STYLE_CSS.as_bytes(),
        ),
        ("GET", "/i18n.js") => write_res(
            &mut out,
            "200 OK",
            "application/javascript; charset=utf-8",
            I18N_JS.as_bytes(),
        ),
        ("GET", "/render.js") => write_res(
            &mut out,
            "200 OK",
            "application/javascript; charset=utf-8",
            RENDER_JS.as_bytes(),
        ),
        ("GET", "/app.js") => write_res(
            &mut out,
            "200 OK",
            "application/javascript; charset=utf-8",
            APP_JS.as_bytes(),
        ),
        ("GET", "/api/meta") => {
            let pending = viewer.input.lock().unwrap().pending.clone();
            let payload = json!({ "meta": viewer.meta, "pending": pending });
            write_res(
                &mut out,
                "200 OK",
                "application/json; charset=utf-8",
                payload.to_string().as_bytes(),
            )
        }
        ("GET", "/api/branch/events") => {
            let branch = resolve_branch(viewer, query);
            let before = query_usize(query, "before");
            let limit = query_usize(query, "limit")
                .unwrap_or(DEFAULT_EVENT_LIMIT)
                .clamp(1, MAX_PAGE_LIMIT);
            let include_logs = matches!(
                query_param(query, "include_logs").as_deref(),
                Some("1" | "true")
            );
            let pending = viewer.input.lock().unwrap().pending.clone();
            let payload = {
                let streams = viewer.streams.lock().unwrap();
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
                            "sse_cursor": s.live.len(),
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
            };
            write_res(
                &mut out,
                "200 OK",
                "application/json; charset=utf-8",
                payload.to_string().as_bytes(),
            )
        }
        ("GET", "/api/branch/probes") => {
            let branch = resolve_branch(viewer, query);
            let before = query_usize(query, "before");
            let limit = query_usize(query, "limit")
                .unwrap_or(DEFAULT_PROBE_LIMIT)
                .clamp(1, MAX_PAGE_LIMIT);
            let payload = {
                let streams = viewer.streams.lock().unwrap();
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
            };
            write_res(
                &mut out,
                "200 OK",
                "application/json; charset=utf-8",
                payload.to_string().as_bytes(),
            )
        }
        ("POST", "/api/reply") => {
            let parsed: Result<ReplyBody, _> = serde_json::from_slice(&body);
            match parsed {
                Ok(rb) => {
                    if viewer.submit_reply(rb.role, rb.text) {
                        write_res(
                            &mut out,
                            "200 OK",
                            "application/json; charset=utf-8",
                            b"{\"ok\":true}",
                        )
                    } else {
                        write_res(
                            &mut out,
                            "409 Conflict",
                            "application/json; charset=utf-8",
                            b"{\"ok\":false}",
                        )
                    }
                }
                Err(_) => write_res(
                    &mut out,
                    "400 Bad Request",
                    "application/json; charset=utf-8",
                    b"{\"ok\":false}",
                ),
            }
        }
        ("GET", "/events") => {
            let branch = resolve_branch(viewer, query);
            let after = query_usize(query, "after");
            serve_sse(&mut out, viewer, &branch, after)
        }
        _ => write_res(
            &mut out,
            "404 Not Found",
            "text/plain; charset=utf-8",
            b"not found",
        ),
    }
}

fn resolve_branch(viewer: &WebViewer, query: &str) -> String {
    query_param(query, "branch")
        .or_else(|| viewer.meta.branches.first().cloned())
        .unwrap_or_else(|| "b0".to_string())
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k == key
            && !v.is_empty()
        {
            return Some(v.to_string());
        }
    }
    None
}

fn query_usize(query: &str, key: &str) -> Option<usize> {
    query_param(query, key).and_then(|v| v.parse().ok())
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

fn serve_sse(
    out: &mut TcpStream,
    viewer: &WebViewer,
    branch_id: &str,
    after: Option<usize>,
) -> Result<()> {
    write!(
        out,
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n\r\n"
    )?;
    out.flush()?;

    let mut cursor = {
        let streams = viewer.streams.lock().unwrap();
        let len = streams.get(branch_id).map(|s| s.live.len()).unwrap_or(0);
        after.map(|a| a.min(len)).unwrap_or(len)
    };

    loop {
        let batch: Vec<Value> = {
            let mut streams = viewer.streams.lock().unwrap();
            loop {
                let len = streams.get(branch_id).map(|s| s.live.len()).unwrap_or(0);
                if len > cursor {
                    let s = streams.get(branch_id).unwrap();
                    let slice = (cursor..len)
                        .filter_map(|seq| s.materialize_live(seq))
                        .collect();
                    cursor = len;
                    break slice;
                }
                let (guard, timeout) = viewer
                    .notify
                    .wait_timeout(streams, Duration::from_secs(15))
                    .unwrap();
                streams = guard;
                if timeout.timed_out() {
                    break Vec::new();
                }
            }
        };
        if batch.is_empty() {
            if out.write_all(b": ping\n\n").is_err() || out.flush().is_err() {
                return Ok(());
            }
            continue;
        }
        for item in batch {
            let line = format!("data: {}\n\n", item);
            if out.write_all(line.as_bytes()).is_err() || out.flush().is_err() {
                return Ok(());
            }
        }
    }
}

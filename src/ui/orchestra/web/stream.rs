// Per-branch event/probe stream buffers, clean-view filters, and JSONL tail reader.

use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};

#[derive(Debug, Clone, Serialize, Default)]
pub(super) struct BranchSnapshot {
    pub(super) round: u64,
    pub(super) waking: Vec<String>,
    pub(super) paused: Option<String>,
    pub(super) done: bool,
    pub(super) has_display_logs: bool,
    pub(super) probe_total: usize,
}

enum LiveEntry {
    Event { idx: usize, clean: bool },
    Status(Value),
    Probe(usize),
    Control(Value),
}

pub(super) struct BranchStream {
    pub(super) events: Vec<Value>,
    pub(super) clean_indices: Vec<usize>,
    pub(super) probes: Vec<Value>,
    live: Vec<LiveEntry>,
    pub(super) snapshot: BranchSnapshot,
    pub(super) events_offset: u64,
    pub(super) probes_offset: u64,
}

impl BranchStream {
    pub(super) fn new() -> Self {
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

    pub(super) fn live_len(&self) -> usize {
        self.live.len()
    }

    pub(super) fn push_event(&mut self, ev: Value) {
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

    pub(super) fn push_probe(&mut self, pr: Value) {
        let idx = self.probes.len();
        self.probes.push(pr);
        self.snapshot.probe_total = self.probes.len();
        self.live.push(LiveEntry::Probe(idx));
    }

    pub(super) fn push_control(&mut self, payload: Value) {
        self.live.push(LiveEntry::Control(payload));
    }

    pub(super) fn materialize_live(&self, seq: usize) -> Option<Value> {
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

pub(super) fn is_display_log(ev: &Value) -> bool {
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

// Read newly appended complete JSONL records starting from `offset`.
pub(super) fn read_jsonl_tail(path: &Path, mut offset: u64) -> (Vec<Value>, u64) {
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
        if n == 0 || !line.ends_with('\n') {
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

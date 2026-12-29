// Local observer server lifecycle, JSONL polling loop, and human-turn input bridge.

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::{Value, json};

use super::super::run::HumanInput;
use super::super::spec::Experiment;
use super::routes;
use super::stream::{BranchStream, read_jsonl_tail};

#[derive(Debug, Clone, Serialize)]
pub(super) struct MetaPayload {
    pub(super) name: String,
    pub(super) lang: String,
    pub(super) branches: Vec<String>,
    pub(super) roles: Vec<RoleMeta>,
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct RoleMeta {
    pub(super) name: String,
    pub(super) title: String,
    pub(super) human: bool,
    pub(super) vars: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct PendingInput {
    pub(super) role: String,
    pub(super) prompt: String,
}

struct InputSlot {
    pending: Option<PendingInput>,
    submitted: Option<(String, String)>,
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
                    let _ = routes::handle_conn(stream, &v);
                });
            }
        });

        Ok(viewer)
    }

    pub(crate) fn url(&self) -> &str {
        &self.addr
    }

    pub(super) fn meta(&self) -> &MetaPayload {
        &self.meta
    }

    pub(super) fn streams(&self) -> &Mutex<BTreeMap<String, BranchStream>> {
        &self.streams
    }

    pub(super) fn notify(&self) -> &Condvar {
        &self.notify
    }

    pub(super) fn pending_input(&self) -> Option<PendingInput> {
        self.input.lock().unwrap().pending.clone()
    }

    pub(super) fn submit_reply(&self, role: String, text: String) -> bool {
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

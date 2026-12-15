// Server-side approval hub: bridges blocking tool-side `Auditor` calls to watching front ends over `Relay` and manages session, project, and global allowlists.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::platform::log;
use crate::server::agent::tools::contract::env::{
    AuditDecision, AuditPolicy, AuditRequest, AuditRules, Auditor,
};

use super::relay::{Relay, Signal};

// Polling interval while waiting for a front end to answer, so stop signals and disconnects wake promptly.
const POLL: Duration = Duration::from_millis(100);

const AUDIT_FILE: &str = "audit.json";

struct Pending {
    session: i64,
    group: String,
    cwd: PathBuf,
    patterns: Vec<String>,
    tx: Sender<AuditDecision>,
}

#[derive(Default)]
struct State {
    pending: HashMap<String, Pending>,
    // Session-scoped wildcard patterns approved by the user, keyed by `(session, group)`.
    allowed: HashMap<(i64, String), Vec<String>>,
    // Session-scoped wildcard patterns blocked by the user, keyed by `(session, group)`.
    blocked: HashMap<(i64, String), Vec<String>>,
}

// One process-wide approval coordinator shared between `Api` and `Loop`.
pub(crate) struct AuditHub {
    relay: Relay,
    global_file: Option<PathBuf>,
    state: Mutex<State>,
    next: AtomicU64,
}

impl AuditHub {
    pub(crate) fn new(relay: Relay, global_file: Option<PathBuf>) -> Self {
        Self {
            relay,
            global_file,
            state: Mutex::new(State::default()),
            next: AtomicU64::new(1),
        }
    }

    // Record a front end's decision for one pending approval and wake the waiting tool thread.
    pub(crate) fn resolve(
        &self,
        session: i64,
        id: &str,
        decision: &str,
        reason: Option<String>,
    ) -> bool {
        let pending = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let matches = state
                .pending
                .get(id)
                .is_some_and(|p| p.session == session);
            if !matches {
                return false;
            }
            let Some(p) = state.pending.remove(id) else {
                return false;
            };
            let key = (session, p.group.clone());
            if matches!(decision, "allow_session" | "allow_pattern" | "allow_project")
                && !p.patterns.is_empty()
            {
                if let Some(blocked) = state.blocked.get_mut(&key) {
                    blocked.retain(|item| !p.patterns.contains(item));
                }
                let entry = state.allowed.entry(key).or_default();
                for pat in &p.patterns {
                    if !entry.contains(pat) {
                        entry.push(pat.clone());
                    }
                }
            } else if matches!(decision, "deny_session" | "deny_project") && !p.patterns.is_empty()
            {
                if let Some(allowed) = state.allowed.get_mut(&key) {
                    allowed.retain(|item| !p.patterns.contains(item));
                }
                let entry = state.blocked.entry(key).or_default();
                for pat in &p.patterns {
                    if !entry.contains(pat) {
                        entry.push(pat.clone());
                    }
                }
            }
            p
        };

        if matches!(decision, "allow_project" | "deny_project") && !pending.patterns.is_empty() {
            let block = decision == "deny_project";
            let path = project_file(&pending.cwd);
            if let Err(err) = persist_patterns(&path, &pending.group, &pending.patterns, block) {
                log::warn(
                    "audit",
                    format!("failed to write {}: {err:#}", path.display()),
                );
            }
        }

        let verdict = match decision {
            "allow" | "allow_session" | "allow_pattern" | "allow_project" => AuditDecision::Allow,
            "deny_session" => AuditDecision::Deny(
                reason.or_else(|| Some("blocked for this session".to_string())),
            ),
            "deny_project" => {
                AuditDecision::Deny(reason.or_else(|| Some("blocked in project".to_string())))
            }
            _ => AuditDecision::Deny(reason),
        };
        let _ = pending.tx.send(verdict);
        self.relay.signal(Signal {
            session,
            name: "audit_done",
            content: json!({ "id": id }),
        });
        true
    }

    // Drop any pending approvals and session-scoped patterns when a session is unloaded or closed.
    pub(crate) fn drop_session(&self, session: i64) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.allowed.retain(|(s, _), _| *s != session);
        state.blocked.retain(|(s, _), _| *s != session);
        let ids: Vec<String> = state
            .pending
            .iter()
            .filter(|(_, p)| p.session == session)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            if let Some(p) = state.pending.remove(&id) {
                let _ = p.tx.send(AuditDecision::Deny(Some(
                    "session detached".to_string(),
                )));
            }
        }
    }
}

impl Auditor for AuditHub {
    fn policy(&self, session: i64, tool: &str, cwd: &Path) -> AuditPolicy {
        let (session_allow, session_block) = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let key = (session, tool.to_string());
            (
                state.allowed.get(&key).cloned().unwrap_or_default(),
                state.blocked.get(&key).cloned().unwrap_or_default(),
            )
        };
        let project = load_rules(&project_file(cwd), tool);
        let global = self
            .global_file
            .as_deref()
            .map(|path| load_rules(path, tool))
            .unwrap_or_default();
        AuditPolicy {
            session_allow,
            session_block,
            project,
            global,
        }
    }

    fn audit(&self, req: AuditRequest<'_>) -> Result<AuditDecision> {
        if !self.relay.has_watcher(req.session) {
            return Ok(AuditDecision::Deny(Some(
                "no active viewer watching session".to_string(),
            )));
        }
        let id = format!("a{}", self.next.fetch_add(1, Ordering::Relaxed));
        let (tx, rx) = mpsc::channel();
        // `kairos` command tasks share the `"shell"` wildcard approval namespace with `shell`.
        let group = if req.tool == "kairos" {
            "shell".to_string()
        } else {
            req.tool.to_string()
        };
        {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            state.pending.insert(
                id.clone(),
                Pending {
                    session: req.session,
                    group,
                    cwd: req.cwd.to_path_buf(),
                    patterns: req.patterns.to_vec(),
                    tx,
                },
            );
        }

        let spans_val = req
            .spans
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok());
        self.relay.signal(Signal {
            session: req.session,
            name: "audit",
            content: json!({
                "id": id,
                "tool": req.tool,
                "reasons": req.reasons,
                "detail": req.detail,
                "patterns": req.patterns,
                "spans": spans_val,
            }),
        });

        loop {
            match rx.recv_timeout(POLL) {
                Ok(decision) => return Ok(decision),
                Err(RecvTimeoutError::Disconnected) => {
                    return Ok(AuditDecision::Deny(Some("approval cancelled".to_string())));
                }
                Err(RecvTimeoutError::Timeout) => {
                    let interrupted = req.stop.is_stopped();
                    let unwatched = !self.relay.has_watcher(req.session);
                    if interrupted || unwatched {
                        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                        state.pending.remove(&id);
                        drop(state);
                        self.relay.signal(Signal {
                            session: req.session,
                            name: "audit_done",
                            content: json!({ "id": id }),
                        });
                        let why = if interrupted {
                            "interrupted"
                        } else {
                            "viewer disconnected"
                        };
                        return Ok(AuditDecision::Deny(Some(why.to_string())));
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct FileRules {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    allow: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    warn: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    block: Vec<String>,
}

// Accept both `{ "allow": [...], "warn": [...], "block": [...] }` and legacy flat `[...]` allowlists.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum FileEntry {
    Rules(FileRules),
    LegacyAllow(Vec<String>),
}

impl FileEntry {
    fn into_rules(self) -> FileRules {
        match self {
            FileEntry::Rules(r) => r,
            FileEntry::LegacyAllow(allow) => FileRules {
                allow,
                warn: Vec::new(),
                block: Vec::new(),
            },
        }
    }
}

fn project_file(cwd: &Path) -> PathBuf {
    cwd.join(".mypi").join(AUDIT_FILE)
}

fn load_table(path: &Path) -> BTreeMap<String, FileRules> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    let Ok(raw) = serde_json::from_str::<BTreeMap<String, FileEntry>>(&text) else {
        return BTreeMap::new();
    };
    raw.into_iter()
        .map(|(k, v)| (k, v.into_rules()))
        .collect()
}

fn load_rules(path: &Path, tool: &str) -> AuditRules {
    let table = load_table(path);
    match table.get(tool) {
        Some(r) => AuditRules {
            allow: r.allow.clone(),
            warn: r.warn.clone(),
            block: r.block.clone(),
        },
        None => AuditRules::default(),
    }
}

fn persist_patterns(path: &Path, group: &str, patterns: &[String], block: bool) -> Result<()> {
    let mut table = load_table(path);
    let entry = table.entry(group.to_string()).or_default();
    entry.warn.retain(|item| !patterns.contains(item));
    let (target, opposite) = if block {
        (&mut entry.block, &mut entry.allow)
    } else {
        (&mut entry.allow, &mut entry.block)
    };
    opposite.retain(|item| !patterns.contains(item));
    for pat in patterns {
        if !target.contains(pat) {
            target.push(pat.clone());
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let body = serde_json::to_string_pretty(&table)?;
    std::fs::write(path, format!("{body}\n"))?;
    Ok(())
}

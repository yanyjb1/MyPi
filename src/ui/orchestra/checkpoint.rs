// Per-branch checkpoint persistence for resuming after inference failures, judge errors, or interrupts.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::log::RecordRef;
use super::runtime::judge::RoleInfo;

const CHECKPOINT_FILE: &str = "checkpoint.json";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct ProbeKey {
    pub probe_idx: usize,
    pub who: String,
    pub question_idx: usize,
    pub attempt: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum PendingCall {
    InitBeforeProbes {
        #[serde(default)]
        probe_done: BTreeSet<ProbeKey>,
    },
    Wake {
        turns: BTreeMap<String, String>,
        #[serde(default)]
        replies: BTreeMap<String, RecordRef>,
    },
    Probe {
        who: BTreeSet<String>,
        ask: Vec<String>,
        times: usize,
        #[serde(default)]
        answers: BTreeMap<String, Vec<RecordRef>>,
        #[serde(default)]
        probe_done: BTreeSet<ProbeKey>,
    },
    NextRound {
        #[serde(default)]
        advanced: bool,
        #[serde(default)]
        probe_done: BTreeSet<ProbeKey>,
    },
    Stop {
        #[serde(default)]
        probe_done: BTreeSet<ProbeKey>,
    },
    Retry {
        role: String,
        session: i64,
        #[serde(default)]
        prompt: String,
        #[serde(default)]
        replies: BTreeMap<String, RecordRef>,
        #[serde(default)]
        rewound: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub(crate) enum UndeliveredEvent {
    Start {
        round: usize,
        roles: Vec<RoleInfo>,
        params: BTreeMap<String, Value>,
    },
    Result {
        call: String,
        round: usize,
        result: Value,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Checkpoint {
    pub branch_id: String,
    pub round: usize,
    pub done: bool,
    // Latest clean backend session id per AI role.
    pub sessions: BTreeMap<String, i64>,
    // Queued `say` messages not yet drained by `wake`.
    #[serde(default)]
    pub inboxes: BTreeMap<String, Vec<String>>,
    // Opaque state echoed back by judge on each call so a restarted judge resumes cleanly.
    #[serde(default)]
    pub judge_state: Value,
    // Call received from judge (or startup before-probes) that has not finished executing yet.
    #[serde(default)]
    pub pending_call: Option<PendingCall>,
    // Event produced by the engine that judge has not yet responded to with a valid next call.
    #[serde(default)]
    pub undelivered_event: Option<UndeliveredEvent>,
}

impl Checkpoint {
    pub(crate) fn path(branch_dir: &Path) -> PathBuf {
        branch_dir.join(CHECKPOINT_FILE)
    }

    pub(crate) fn load(branch_dir: &Path) -> Result<Option<Self>> {
        let path = Self::path(branch_dir);
        if !path.exists() {
            return Ok(None);
        }
        let text = fs::read_to_string(&path)
            .with_context(|| format!("cannot read checkpoint `{}`", path.display()))?;
        let cp: Self = serde_json::from_str(&text)
            .with_context(|| format!("invalid checkpoint JSON in `{}`", path.display()))?;
        Ok(Some(cp))
    }

    pub(crate) fn save(&self, branch_dir: &Path) -> Result<()> {
        use std::io::{BufWriter, Write};

        fs::create_dir_all(branch_dir)
            .with_context(|| format!("cannot create `{}`", branch_dir.display()))?;
        let path = Self::path(branch_dir);
        let tmp = branch_dir.join("checkpoint.json.tmp");
        let file =
            fs::File::create(&tmp).with_context(|| format!("cannot write `{}`", tmp.display()))?;
        let mut writer = BufWriter::new(file);
        serde_json::to_writer(&mut writer, self)?;
        writer
            .flush()
            .with_context(|| format!("cannot flush `{}`", tmp.display()))?;
        fs::rename(&tmp, &path)
            .with_context(|| format!("cannot commit checkpoint `{}`", path.display()))?;
        Ok(())
    }
}

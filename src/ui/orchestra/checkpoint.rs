// Per-branch checkpoint persistence for resuming after an exhausted retry or interruption.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const CHECKPOINT_FILE: &str = "checkpoint.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Checkpoint {
    pub branch_id: String,
    pub next_tick: usize,
    pub done: bool,
    // Latest clean backend session id per AI role.
    pub sessions: BTreeMap<String, i64>,
    // Queued narration messages not yet drained.
    #[serde(default)]
    pub inboxes: BTreeMap<String, Vec<String>>,
    // Wake instructions returned by the external script for `next_tick`.
    #[serde(default)]
    pub next_wake: Option<BTreeMap<String, String>>,
    // Whether the external script has already been asked for tick 0's opening turn.
    #[serde(default)]
    pub judge_opened: bool,
    // Opaque state echoed back by the external script so a restarted script resumes cleanly.
    #[serde(default)]
    pub judge_state: Value,
    // Mid-tick failure resume: turns that still need to run on `next_tick`.
    #[serde(default)]
    pub pending_turns: BTreeMap<String, String>,
    // Mid-tick failure resume: replies already collected on `next_tick` before failure.
    #[serde(default)]
    pub completed_replies: BTreeMap<String, String>,
    // True once all turns for `next_tick` finished, so a resume skips inference and finishes probes/judge.
    #[serde(default)]
    pub tick_inferred: bool,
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
        fs::create_dir_all(branch_dir)
            .with_context(|| format!("cannot create `{}`", branch_dir.display()))?;
        let path = Self::path(branch_dir);
        let tmp = branch_dir.join("checkpoint.json.tmp");
        let text = serde_json::to_string_pretty(self)?;
        fs::write(&tmp, text).with_context(|| format!("cannot write `{}`", tmp.display()))?;
        fs::rename(&tmp, &path)
            .with_context(|| format!("cannot commit checkpoint `{}`", path.display()))?;
        Ok(())
    }
}

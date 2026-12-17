// JSONL output writers for `runs/<exp>/index.jsonl`, `events.jsonl`, and `probes.jsonl`.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::spec::ProbeWhen;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct IndexRecord {
    pub branch_id: String,
    pub repeat: usize,
    pub seed: u64,
    pub params: BTreeMap<String, Value>,
}

// Every line in `events.jsonl` is self-contained and consumed directly by post-run tools or the web viewer.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(crate) enum EventRecord {
    Round {
        round: usize,
    },
    Say {
        round: usize,
        to: String,
        text: String,
    },
    Wake {
        round: usize,
        who: Vec<String>,
    },
    Reply {
        round: usize,
        from: String,
        text: String,
    },
    Log {
        round: usize,
        data: Value,
    },
    Fail {
        round: usize,
        who: String,
        attempt: usize,
        failed_session: i64,
        next_session: i64,
        error: String,
    },
    Pause {
        round: usize,
        reason: String,
    },
    Done {
        round: usize,
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ProbeRecord {
    pub round: usize,
    pub when: ProbeWhen,
    pub who: String,
    pub question: String,
    pub attempt: usize,
    pub answer: String,
    pub fork_session: i64,
}

// Write `runs/<exp>/index.jsonl` with one row per branch.
pub(crate) fn write_index(out_dir: &Path, rows: &[IndexRecord]) -> Result<()> {
    fs::create_dir_all(out_dir)
        .with_context(|| format!("cannot create output directory `{}`", out_dir.display()))?;
    let path = out_dir.join("index.jsonl");
    let file =
        File::create(&path).with_context(|| format!("cannot create `{}`", path.display()))?;
    let mut writer = BufWriter::new(file);
    for row in rows {
        serde_json::to_writer(&mut writer, row)?;
        writer.write_all(b"\n")?;
    }
    writer.flush()?;
    Ok(())
}

// Per-branch append-only writers for `events.jsonl` and `probes.jsonl`.
pub(crate) struct BranchLog {
    events: BufWriter<File>,
    probes_path: PathBuf,
    probes: Option<BufWriter<File>>,
    append: bool,
}

impl BranchLog {
    pub(crate) fn open(branch_dir: &Path, append: bool) -> Result<Self> {
        fs::create_dir_all(branch_dir)
            .with_context(|| format!("cannot create `{}`", branch_dir.display()))?;
        let events_path = branch_dir.join("events.jsonl");
        let events_file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(&events_path)
            .with_context(|| format!("cannot open `{}`", events_path.display()))?;
        Ok(BranchLog {
            events: BufWriter::new(events_file),
            probes_path: branch_dir.join("probes.jsonl"),
            probes: None,
            append,
        })
    }

    pub(crate) fn write_event(&mut self, rec: &EventRecord) -> Result<()> {
        serde_json::to_writer(&mut self.events, rec)?;
        self.events.write_all(b"\n")?;
        self.events.flush()?;
        Ok(())
    }

    pub(crate) fn write_events(&mut self, records: &[EventRecord]) -> Result<()> {
        if records.is_empty() {
            return Ok(());
        }
        for rec in records {
            serde_json::to_writer(&mut self.events, rec)?;
            self.events.write_all(b"\n")?;
        }
        self.events.flush()?;
        Ok(())
    }

    pub(crate) fn write_probe(&mut self, record: &ProbeRecord) -> Result<()> {
        if self.probes.is_none() {
            let file = OpenOptions::new()
                .create(true)
                .write(true)
                .append(self.append)
                .truncate(!self.append)
                .open(&self.probes_path)
                .with_context(|| format!("cannot open `{}`", self.probes_path.display()))?;
            self.probes = Some(BufWriter::new(file));
        }
        let writer = self.probes.as_mut().expect("probes writer initialized");
        serde_json::to_writer(&mut *writer, record)?;
        writer.write_all(b"\n")?;
        writer.flush()?;
        Ok(())
    }
}

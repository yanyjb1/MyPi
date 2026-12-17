// JSONL output writers for `runs/<exp>/index.jsonl`, `events.jsonl`, and `probes.jsonl`.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub(crate) struct IndexRecord<'a> {
    pub branch_id: &'a str,
    pub repeat: usize,
    pub seed: u64,
    pub params: &'a BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(crate) enum EventRecord {
    Message {
        tick: usize,
        from: String,
        targets: Vec<String>,
        thought: bool,
        delivered: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        drop_reason: Option<String>,
        raw: String,
        #[serde(skip)]
        body: String,
    },
    Relation {
        tick: usize,
        a: String,
        b: String,
        by: String,
    },
    Public {
        tick: usize,
        op: String,
        who: String,
        circle: String,
    },
}

impl EventRecord {
    pub(crate) fn message(
        tick: usize,
        from: &str,
        targets: Vec<String>,
        thought: bool,
        delivered: bool,
        drop_reason: Option<&str>,
        body: &str,
        raw: &str,
    ) -> Self {
        EventRecord::Message {
            tick,
            from: from.to_string(),
            targets,
            thought,
            delivered,
            drop_reason: drop_reason.map(str::to_string),
            body: body.to_string(),
            raw: raw.to_string(),
        }
    }

    pub(crate) fn relation(tick: usize, a: &str, b: &str, by: &str) -> Self {
        EventRecord::Relation {
            tick,
            a: a.to_string(),
            b: b.to_string(),
            by: by.to_string(),
        }
    }

    pub(crate) fn public(tick: usize, op: &str, who: &str, circle: &str) -> Self {
        EventRecord::Public {
            tick,
            op: op.to_string(),
            who: who.to_string(),
            circle: circle.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ProbeRecord {
    pub tick: usize,
    pub who: String,
    pub question: String,
    pub attempt: usize,
    pub answer: String,
    pub fork_session: i64,
}

// Write `runs/<exp>/index.jsonl` with one row per branch.
pub(crate) fn write_index(out_dir: &Path, rows: &[IndexRecord<'_>]) -> Result<()> {
    fs::create_dir_all(out_dir)
        .with_context(|| format!("cannot create output directory `{}`", out_dir.display()))?;
    let path = out_dir.join("index.jsonl");
    let file = File::create(&path)
        .with_context(|| format!("cannot create `{}`", path.display()))?;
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
}

impl BranchLog {
    pub(crate) fn open(branch_dir: &Path) -> Result<Self> {
        fs::create_dir_all(branch_dir)
            .with_context(|| format!("cannot create `{}`", branch_dir.display()))?;
        let events_path = branch_dir.join("events.jsonl");
        let events_file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&events_path)
            .with_context(|| format!("cannot open `{}`", events_path.display()))?;
        Ok(BranchLog {
            events: BufWriter::new(events_file),
            probes_path: branch_dir.join("probes.jsonl"),
            probes: None,
        })
    }

    pub(crate) fn write_events(&mut self, records: &[EventRecord]) -> Result<()> {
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
                .truncate(true)
                .write(true)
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

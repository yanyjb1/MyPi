// Standalone single-session TUI worker subprocess for isolated per-process RSS, CPU, and startup measurements.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::driver::HeadlessTui;
use super::metrics::{process_cpu_ms, read_peak_rss_mb};
use crate::ipc::endpoint;

pub const WORKER_ENV: &str = "MYPI_BENCH_WORKER";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct WorkerSpec {
    pub endpoint_file: PathBuf,
    pub cwd: PathBuf,
    pub resume_id: Option<i64>,
    pub slot: usize,
    pub milestone: usize,
    pub goal_label: usize,
    pub laps_to_run: usize,
    pub compact_at: u64,
    pub scroll_frames: usize,
    pub seed: u64,
    pub probe_only: bool,
    pub idle_ms: u64,
    pub out_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct WorkerResult {
    pub slot: usize,
    pub session_id: Option<i64>,
    pub laps_done: usize,
    pub first_frame_us: u64,
    pub scroll_us: Vec<u64>,
    pub cpu_total_ms: f64,
    pub idle_cpu_pct: Option<f64>,
    pub peak_rss_mb: f64,
}

pub fn run_worker(spec_path: &Path) -> Result<()> {
    crate::platform::mem::tune();
    let raw = std::fs::read_to_string(spec_path)
        .with_context(|| format!("cannot read bench worker spec {}", spec_path.display()))?;
    let spec: WorkerSpec = serde_json::from_str(&raw)?;
    let ep = endpoint::read(&spec.endpoint_file)?;
    let (mut tui, first_frame_us) = HeadlessTui::open(ep, spec.cwd, spec.resume_id, None)?;

    if spec.probe_only {
        let idle_cpu_pct = if spec.idle_ms > 0 {
            // Let initial resume frames (`call/usage`, `call/meta`) settle before measuring idle CPU.
            std::thread::sleep(Duration::from_millis(300));
            tui.drain_frames();
            let pid = std::process::id();
            let c0 = process_cpu_ms(pid);
            let t0 = Instant::now();
            std::thread::sleep(Duration::from_millis(spec.idle_ms));
            let dt_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let c1 = process_cpu_ms(pid);
            match (c0, c1) {
                (Some(a), Some(b)) if dt_ms > 0.0 => Some(((b - a).max(0.0) / dt_ms) * 100.0),
                _ => None,
            }
        } else {
            None
        };
        let cpu_total_ms = process_cpu_ms(std::process::id()).unwrap_or(0.0);
        tui.quit();
        let res = WorkerResult {
            slot: spec.slot,
            session_id: None,
            laps_done: 0,
            first_frame_us,
            scroll_us: Vec::new(),
            cpu_total_ms,
            idle_cpu_pct,
            peak_rss_mb: read_peak_rss_mb(std::process::id()).unwrap_or(0.0),
        };
        std::fs::write(&spec.out_path, serde_json::to_vec(&res)?)?;
        return Ok(());
    }

    let mut laps_done = 0usize;
    if spec.resume_id.is_none() {
        laps_done += tui
            .run_turn(
                &format!(
                    "bench start slot {} target {} [tools=0]",
                    spec.slot, spec.goal_label
                ),
                Duration::from_secs(15),
            )
            .with_context(|| format!("slot={} start", spec.slot))?;
        tui.send_line(&format!("/name target-{}", spec.goal_label));
    }

    let mut rng = spec.seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut next_u64 = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };

    let mut step = 0usize;
    while laps_done < spec.laps_to_run {
        if spec.compact_at > 0 && tui.last_prompt_tokens >= spec.compact_at {
            laps_done += tui
                .run_turn("/compact", Duration::from_secs(60))
                .with_context(|| {
                    format!("slot={} milestone={} compact", spec.slot, spec.milestone)
                })?;
            tui.last_prompt_tokens = 0;
            continue;
        }
        if step > 0 && step % 5 == 0 {
            let next_model = if (step / 5) % 2 == 0 {
                "mock:bench-bytes"
            } else {
                "mock:bench-utf8"
            };
            tui.send_line(&format!("/switch {next_model}"));
        }
        let remaining = spec.laps_to_run.saturating_sub(laps_done);
        let raw_tools = (next_u64() % 201) as usize;
        let tool_budget = raw_tools.min(remaining.saturating_sub(1));
        let timeout = Duration::from_secs(20 + (tool_budget as u64));
        laps_done += tui
            .run_turn(
                &format!(
                    "slot {} milestone {} step {step} [tools={tool_budget}]",
                    spec.slot, spec.milestone
                ),
                timeout,
            )
            .with_context(|| {
                format!(
                    "slot={} milestone={} step={step} tools={tool_budget} laps={laps_done}/{} sid={:?}",
                    spec.slot, spec.milestone, spec.laps_to_run, spec.resume_id
                )
            })?;
        step += 1;
    }

    let scroll_us = tui.measure_scroll_frames(spec.scroll_frames, spec.seed);
    let session_id = tui.attached;
    tui.quit();
    let cpu_total_ms = process_cpu_ms(std::process::id()).unwrap_or(0.0);

    let res = WorkerResult {
        slot: spec.slot,
        session_id,
        laps_done,
        first_frame_us,
        scroll_us,
        cpu_total_ms,
        idle_cpu_pct: None,
        peak_rss_mb: read_peak_rss_mb(std::process::id()).unwrap_or(0.0),
    };
    std::fs::write(&spec.out_path, serde_json::to_vec(&res)?)?;
    Ok(())
}

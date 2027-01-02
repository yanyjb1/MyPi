// Standalone single-session TUI worker subprocess for isolated per-process RSS, CPU, startup, and frame measurements.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::driver::HeadlessTui;
use super::typer::Typer;
use crate::bench::metrics::{process_cpu_ms, read_peak_rss_mb};
use crate::ipc::endpoint;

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
    // Run the pure-scroll and reflow passes only (the isolated frame phase), instead of driving turns.
    pub scroll_only: bool,
    pub probe_only: bool,
    pub idle_ms: u64,
    pub active_typer: bool,
    pub typing_burst_ms: u64,
    pub out_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct WorkerResult {
    pub slot: usize,
    pub session_id: Option<i64>,
    // Model requests this worker drove (one per streamed answer).
    pub laps_done: usize,
    // User turns this worker drove; requests over turns is the average tool-loop depth.
    pub turns: usize,
    pub first_frame_us: u64,
    pub scroll_wall_us: Vec<u64>,
    pub scroll_cpu_us: Vec<u64>,
    pub reflow_us: Vec<u64>,
    pub live_typing_us: Vec<u64>,
    pub burst_typing_us: Vec<u64>,
    pub scroll_bytes: u64,
    pub cpu_total_ms: f64,
    pub idle_cpu_pct: Option<f64>,
    pub peak_rss_mb: f64,
}

pub(crate) fn run_worker(raw: &str) -> Result<()> {
    crate::platform::mem::tune();
    let spec: WorkerSpec = serde_json::from_str(raw)?;
    let ep = endpoint::read(&spec.endpoint_file)?;

    if spec.scroll_only {
        return run_scroll(&spec, ep);
    }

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
        let mut res = empty_result(spec.slot, first_frame_us, cpu_total_ms);
        res.idle_cpu_pct = idle_cpu_pct;
        write_result(&spec.out_path, &res)?;
        return Ok(());
    }

    let mut laps_done = 0usize;
    let mut turns = 0usize;
    let mut typer = spec.active_typer.then(|| Typer::new(spec.seed ^ 0x55AA_33CC));
    let mut live_typing_us = Vec::new();
    if spec.resume_id.is_none() {
        laps_done += tui
            .run_turn(
                &format!(
                    "bench start slot {} target {} [tools=0]",
                    spec.slot, spec.goal_label
                ),
                Duration::from_secs(15),
                None,
                &mut live_typing_us,
            )
            .with_context(|| format!("slot={} start", spec.slot))?;
        turns += 1;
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
                .run_turn(
                    "/compact",
                    Duration::from_secs(60),
                    typer.as_mut(),
                    &mut live_typing_us,
                )
                .with_context(|| {
                    format!("slot={} milestone={} compact", spec.slot, spec.milestone)
                })?;
            turns += 1;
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
                typer.as_mut(),
                &mut live_typing_us,
            )
            .with_context(|| {
                format!(
                    "slot={} milestone={} step={step} tools={tool_budget} laps={laps_done}/{} sid={:?}",
                    spec.slot, spec.milestone, spec.laps_to_run, spec.resume_id
                )
            })?;
        turns += 1;
        step += 1;
    }

    let session_id = tui.attached;
    tui.quit();
    let cpu_total_ms = process_cpu_ms(std::process::id()).unwrap_or(0.0);

    let mut res = empty_result(spec.slot, first_frame_us, cpu_total_ms);
    res.session_id = session_id;
    res.laps_done = laps_done;
    res.turns = turns;
    res.live_typing_us = live_typing_us;
    write_result(&spec.out_path, &res)?;
    Ok(())
}

// The isolated frame phase: attach to an already-warm session on an otherwise idle machine, then time pure scroll and the fold toggles apart.
fn run_scroll(spec: &WorkerSpec, ep: endpoint::Endpoint) -> Result<()> {
    let (mut tui, first_frame_us) = HeadlessTui::open(ep, spec.cwd.clone(), spec.resume_id, None)?;
    let run = tui.measure_scroll(spec.scroll_frames, spec.seed);
    let reflow = tui.measure_reflow(spec.scroll_frames / 10);
    let burst = if spec.typing_burst_ms > 0 {
        tui.measure_typing_burst(
            Duration::from_millis(spec.typing_burst_ms),
            spec.seed ^ 0xA5A5_5A5A,
        )
    } else {
        Vec::new()
    };
    let session_id = tui.attached;
    tui.quit();
    let cpu_total_ms = process_cpu_ms(std::process::id()).unwrap_or(0.0);
    let mut res = empty_result(spec.slot, first_frame_us, cpu_total_ms);
    res.session_id = session_id;
    res.scroll_wall_us = run.wall_us;
    res.scroll_cpu_us = run.cpu_us;
    res.reflow_us = reflow;
    res.burst_typing_us = burst;
    res.scroll_bytes = run.bytes;
    write_result(&spec.out_path, &res)?;
    Ok(())
}

fn empty_result(slot: usize, first_frame_us: u64, cpu_total_ms: f64) -> WorkerResult {
    WorkerResult {
        slot,
        session_id: None,
        laps_done: 0,
        turns: 0,
        first_frame_us,
        scroll_wall_us: Vec::new(),
        scroll_cpu_us: Vec::new(),
        reflow_us: Vec::new(),
        live_typing_us: Vec::new(),
        burst_typing_us: Vec::new(),
        scroll_bytes: 0,
        cpu_total_ms,
        idle_cpu_pct: None,
        peak_rss_mb: read_peak_rss_mb(std::process::id()).unwrap_or(0.0),
    }
}

fn write_result(path: &Path, res: &WorkerResult) -> Result<()> {
    std::fs::write(path, serde_json::to_vec(res)?)?;
    Ok(())
}

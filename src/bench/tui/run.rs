// Orchestrates cold starts, five-stage multi-process TUI benchmarks, isolated scroll/resize passes, and idle checks.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use anyhow::{Context, Result};

use super::env::BenchEnv;
use super::fixtures::generate_fixtures;
use super::worker::{WorkerResult, WorkerSpec};
use crate::bench::gateway::Gateway;
use crate::bench::metrics::{
    BenchReport, LatencyStats, Sampler, StageReport, read_host_info, read_peak_rss_mb,
};
use crate::bench::run::platform_string;

const TARGETS: [usize; 5] = [500, 750, 1000, 1500, 2000];
const CONTEXT_WINDOW: u64 = 1_000_000;
const COMPACT_AT: u64 = 800_000;
const SCROLL_FRAMES_PER_SESSION: usize = 600;
const TYPING_BURST_MS: u64 = 3000;
const RESIZE_STEPS: usize = 60;

pub(crate) fn run(rate: usize) -> Result<BenchReport> {
    let wall_start = Instant::now();
    let targets = TARGETS.map(|t| t.saturating_mul(rate));

    let mut env = BenchEnv::setup()?;
    let fixtures = generate_fixtures(&env.work_dir)?;
    let gateway = Gateway::start(fixtures)?;
    env.write_config(&gateway.url, CONTEXT_WINDOW)?;

    // Measure cold start 1: spawn the server from zero, then a standalone TUI up to its first frame (end-to-end wall clock).
    let cold_zero = Instant::now();
    let (server_pid, endpoint) = env.start_server()?;
    let _ = env.run_probe("cold1")?;
    let cold_start_with_server_ms = cold_zero.elapsed().as_micros() as f64 / 1000.0;

    // Hold one idle IPC connection so the server does not auto-exit between stages when all workers /q.
    let keepalive = crate::ui::session::Session::open(endpoint, None)?;

    // Measure cold start 2: server already running, a fresh standalone TUI process up to its first frame (end-to-end wall clock).
    let warm_zero = Instant::now();
    let _ = env.run_probe("cold2")?;
    let cold_start_warm_server_ms = warm_zero.elapsed().as_micros() as f64 / 1000.0;

    let sampler = Arc::new(Sampler::start(server_pid));

    // Five sessions walk the request milestones concurrently; frames are measured afterwards, one session at a time.
    let mut session_ids: [Option<i64>; 5] = [None; 5];
    let mut completed_laps: [usize; 5] = [0; 5];
    let mut stages = Vec::new();
    let mut tui_cpu_total_ms = 0.0_f64;
    let mut tui_peak_rss_mb = 0.0_f64;
    let mut total_requests = 0usize;
    let mut total_turns = 0usize;
    let mut turns_wall_secs = 0.0_f64;
    let mut all_scroll_cpu_us = Vec::new();
    let mut all_live_typing_us = Vec::new();
    let mut all_burst_typing_us = Vec::new();
    let mut all_resize_us = Vec::new();
    let mut total_resize_bytes = 0u64;

    for (stage_idx, &milestone) in targets.iter().enumerate() {
        let stage_t0 = Instant::now();
        sampler.begin_stage();
        let mut handles = Vec::new();
        let eligible: Vec<usize> = (0..5).filter(|&s| completed_laps[s] < targets[s]).collect();
        let typer_slot = eligible.get(stage_idx % eligible.len().max(1)).copied();
        let mut active_slots = Vec::new();
        for slot in eligible {
            let target_now = milestone.min(targets[slot]);
            let laps_to_run = target_now.saturating_sub(completed_laps[slot]);
            let spec = WorkerSpec {
                resume_id: session_ids[slot],
                slot,
                milestone,
                goal_label: targets[slot],
                laps_to_run,
                compact_at: COMPACT_AT,
                seed: ((stage_idx as u64 + 1) * 1000) + slot as u64,
                active_typer: typer_slot == Some(slot),
                ..Default::default()
            };
            let (mut child, out_path) =
                env.spawn_worker(&format!("s{stage_idx}_slot{slot}"), spec)?;
            let pid = child.id();
            sampler.register_tui(pid);
            let sampler_ref = Arc::clone(&sampler);
            let is_resume = session_ids[slot].is_some();

            handles.push(std::thread::spawn(
                move || -> Result<(WorkerResult, bool)> {
                    let status = child.wait().context("failed waiting for bench worker")?;
                    sampler_ref.unregister_tui(pid);
                    if !status.success() {
                        anyhow::bail!(
                            "bench worker slot={slot} stage={stage_idx} exited with {status}"
                        );
                    }
                    let raw = std::fs::read_to_string(&out_path).with_context(|| {
                        format!("missing bench worker output {}", out_path.display())
                    })?;
                    let res: WorkerResult = serde_json::from_str(&raw)?;
                    Ok((res, is_resume))
                },
            ));
            active_slots.push(slot);
        }

        let active_count = handles.len();
        let mut stage_requests = 0usize;
        let mut resume_samples = Vec::new();
        for h in handles {
            let (res, is_resume) = h
                .join()
                .map_err(|_| anyhow::anyhow!("bench wait thread panicked"))??;
            if res.session_id.is_some() {
                session_ids[res.slot] = res.session_id;
            }
            completed_laps[res.slot] += res.laps_done;
            stage_requests += res.laps_done;
            total_requests += res.laps_done;
            total_turns += res.turns;
            tui_cpu_total_ms += res.cpu_total_ms;
            tui_peak_rss_mb = tui_peak_rss_mb.max(res.peak_rss_mb);
            all_live_typing_us.extend_from_slice(&res.live_typing_us);
            if is_resume {
                resume_samples.push(res.first_frame_us);
            }
            resume_samples.extend_from_slice(&res.resume_first_frames_us);
        }
        let stage_turn_secs = stage_t0.elapsed().as_secs_f64();
        turns_wall_secs += stage_turn_secs;
        let stage_srv = sampler.end_stage();
        let stage_req_per_sec = if stage_turn_secs > 0.0 {
            stage_requests as f64 / stage_turn_secs
        } else {
            0.0
        };
        let stage_srv_cpu_ms_per_req = stage_srv.cpu_total_ms / stage_requests.max(1) as f64;

        // Isolated frame phase: with every turn worker gone the machine is quiet, so measure one session at a time and never under contention.
        let mut scroll_wall = Vec::new();
        let mut scroll_cpu = Vec::new();
        let mut reflow = Vec::new();
        let mut scroll_bytes = 0u64;
        let is_last_stage = stage_idx + 1 == targets.len();
        for &slot in &active_slots {
            let Some(sid) = session_ids[slot] else {
                continue;
            };
            let burst_ms = if is_last_stage { TYPING_BURST_MS } else { 0 };
            let resize_steps = if is_last_stage { RESIZE_STEPS } else { 0 };
            let res = env.run_scroll(
                &format!("scroll_s{stage_idx}_slot{slot}"),
                slot,
                sid,
                SCROLL_FRAMES_PER_SESSION,
                burst_ms,
                resize_steps,
                (stage_idx as u64 + 1) * 9973 + slot as u64,
            )?;
            resume_samples.push(res.first_frame_us);
            scroll_wall.extend_from_slice(&res.scroll_wall_us);
            scroll_cpu.extend_from_slice(&res.scroll_cpu_us);
            reflow.extend_from_slice(&res.reflow_us);
            all_burst_typing_us.extend_from_slice(&res.burst_typing_us);
            all_resize_us.extend_from_slice(&res.resize_us);
            total_resize_bytes += res.resize_bytes;
            scroll_bytes += res.scroll_bytes;
            tui_cpu_total_ms += res.cpu_total_ms;
            tui_peak_rss_mb = tui_peak_rss_mb.max(res.peak_rss_mb);
        }
        all_scroll_cpu_us.extend_from_slice(&scroll_cpu);

        eprintln!(
            "[bench] stage {}/{} milestone={} sessions={} reqs={} turns={:.1}s ({:.1} req/s) total={:.1}s",
            stage_idx + 1,
            targets.len(),
            milestone,
            active_count,
            stage_requests,
            stage_turn_secs,
            stage_req_per_sec,
            stage_t0.elapsed().as_secs_f64()
        );
        stages.push(StageReport {
            milestone,
            sessions_active: active_count,
            requests: stage_requests,
            wall_secs: stage_turn_secs,
            req_per_sec: stage_req_per_sec,
            server_cpu_ms_per_req: stage_srv_cpu_ms_per_req,
            server_cpu_avg_pct: stage_srv.cpu_avg_pct,
            server_cpu_peak_pct: stage_srv.cpu_peak_pct,
            server_rss_avg_mb: stage_srv.rss_avg_mb,
            server_rss_peak_mb: stage_srv.rss_peak_mb,
            server_threads_peak: stage_srv.threads_peak,
            server_fd_peak: stage_srv.fd_peak,
            resume_first_frame: LatencyStats::from_micros(resume_samples),
            scroll_frames: LatencyStats::from_micros(scroll_wall),
            scroll_cpu: LatencyStats::from_micros(scroll_cpu),
            reflow: LatencyStats::from_micros(reflow),
            scroll_bytes,
        });
    }

    let concurrent_scroll = run_concurrent_scroll(&env, &session_ids)?;

    let sampler = Arc::try_unwrap(sampler)
        .ok()
        .expect("all bench wait threads joined");
    let sample_summary = sampler.finish();
    let mut server_proc = sample_summary.server;
    let mut tui_proc = sample_summary.tui;
    if tui_cpu_total_ms > 0.0 {
        tui_proc.cpu_total_ms = tui_cpu_total_ms;
    }
    if let Some(peak) = read_peak_rss_mb(server_pid) {
        server_proc.rss_peak_mb = peak;
    }
    if tui_peak_rss_mb > 0.0 {
        tui_proc.rss_peak_mb = tui_peak_rss_mb;
    }

    let (server_idle_cpu_pct, tui_idle_cpu_pct) =
        env.measure_idle(server_pid, session_ids.into_iter().rev().flatten().next());

    keepalive.hang_up();
    let total_http_requests = gateway.requests.load(Ordering::Relaxed);
    gateway.stop();
    env.stop_server();

    let reqs = total_http_requests.max(1) as f64;
    let server_cpu_ms_per_req = server_proc.cpu_total_ms / reqs;
    let server_daily_cpu_pct = (server_cpu_ms_per_req / 10_000.0) * 100.0;
    let tui_cpu_ms_per_req = tui_proc.cpu_total_ms / reqs;
    let avg_requests_per_turn = total_requests as f64 / total_turns.max(1) as f64;
    let tui_scroll_60fps_cpu_pct = if all_scroll_cpu_us.is_empty() {
        0.0
    } else {
        let mean_ms =
            all_scroll_cpu_us.iter().sum::<u64>() as f64 / all_scroll_cpu_us.len() as f64 / 1000.0;
        // One frame's CPU at 60 frames a second, as a share of a single core-second.
        mean_ms * 6.0
    };
    let resize_bytes_per_frame = if all_resize_us.is_empty() {
        0
    } else {
        total_resize_bytes / all_resize_us.len() as u64
    };

    let report = BenchReport {
        mode: "tui".to_string(),
        platform: platform_string(),
        host: read_host_info(),
        cold_start_with_server_ms,
        cold_start_warm_server_ms,
        total_http_requests,
        turns_wall_secs,
        wall_secs: wall_start.elapsed().as_secs_f64(),
        server_proc,
        server_threads_peak: sample_summary.server_threads_peak,
        server_fd_peak: sample_summary.server_fd_peak,
        tui_proc,
        server_cpu_ms_per_req,
        server_daily_cpu_pct,
        tui_cpu_ms_per_req,
        avg_requests_per_turn,
        tui_scroll_60fps_cpu_pct,
        server_idle_cpu_pct,
        tui_idle_cpu_pct,
        concurrent_scroll,
        live_typing: LatencyStats::from_micros(all_live_typing_us),
        typing_burst: LatencyStats::from_micros(all_burst_typing_us),
        resize: LatencyStats::from_micros(all_resize_us),
        resize_bytes_per_frame,
        stages,
        orchestra: None,
    };

    drop(env);
    Ok(report)
}

// Contention stress: all live sessions scrolling at once, reported apart as a scheduler-pressure figure, never as per-frame latency.
fn run_concurrent_scroll(env: &BenchEnv, session_ids: &[Option<i64>; 5]) -> Result<LatencyStats> {
    let live: Vec<(usize, i64)> = session_ids
        .iter()
        .enumerate()
        .filter_map(|(s, id)| id.map(|i| (s, i)))
        .collect();
    if live.len() <= 1 {
        return Ok(LatencyStats::default());
    }
    let mut children = Vec::new();
    for (slot, sid) in live {
        let spec = WorkerSpec {
            resume_id: Some(sid),
            slot,
            scroll_frames: SCROLL_FRAMES_PER_SESSION,
            seed: 7000 + slot as u64,
            scroll_only: true,
            ..Default::default()
        };
        children.push(env.spawn_worker(&format!("conc_slot{slot}"), spec)?);
    }
    let mut concurrent = Vec::new();
    for (mut child, out_path) in children {
        let status = child
            .wait()
            .context("failed waiting for concurrent scroll worker")?;
        if status.success()
            && let Ok(raw) = std::fs::read_to_string(&out_path)
            && let Ok(res) = serde_json::from_str::<WorkerResult>(&raw)
        {
            concurrent.extend_from_slice(&res.scroll_wall_us);
        }
    }
    Ok(LatencyStats::from_micros(concurrent))
}

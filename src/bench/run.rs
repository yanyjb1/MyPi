// Orchestrates isolated environment setup, mock gateway, cold starts, and 5-session multi-process benchmarks.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::gateway::Gateway;
use super::metrics::{
    BenchReport, LatencyStats, ProcStats, Sampler, StageReport, process_cpu_ms, read_host_info,
    read_peak_rss_mb, write_reports,
};
use super::orchestra;
use super::worker::{WORKER_ENV, WorkerResult, WorkerSpec};
use crate::ipc::endpoint::{self, Endpoint};
use crate::server::storage::DB_FILE;

const TARGETS: [usize; 5] = [100, 250, 500, 1000, 2000];
const CONTEXT_WINDOW: u64 = 1_000_000;
const COMPACT_AT: u64 = 800_000;
const SCROLL_FRAMES_PER_SESSION: usize = 600;

struct BenchGuard {
    root: PathBuf,
    server: Option<Child>,
}

impl Drop for BenchGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.server.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

// Which front end the bench measures.
pub enum Mode {
    Tui,
    Orch,
    Both,
}

// Entry point: run the chosen halves, then write one report.
pub fn run(mode: Mode, rate: usize) -> Result<()> {
    let rate = rate.max(1);
    let mut report = if matches!(mode, Mode::Orch) {
        orch_only_report()
    } else {
        run_tui(rate)?
    };
    if !matches!(mode, Mode::Tui) {
        report.orchestra = Some(orchestra::run(rate)?);
    }
    let out_dir = std::env::current_dir().unwrap_or_else(|_| std::env::temp_dir());
    write_reports(&report, &out_dir)?;
    Ok(())
}

// The zeroed report an orchestra-only run starts from; only shared header fields carry values.
fn orch_only_report() -> BenchReport {
    BenchReport {
        mode: "orch".to_string(),
        platform: platform_string(),
        host: read_host_info(),
        cold_start_with_server_ms: 0.0,
        cold_start_warm_server_ms: 0.0,
        total_http_requests: 0,
        wall_secs: 0.0,
        server_proc: ProcStats::default(),
        tui_proc: ProcStats::default(),
        server_cpu_ms_per_req: 0.0,
        server_daily_cpu_pct: 0.0,
        tui_cpu_ms_per_req: 0.0,
        avg_requests_per_turn: 0.0,
        tui_scroll_60fps_cpu_pct: 0.0,
        server_idle_cpu_pct: 0.0,
        tui_idle_cpu_pct: 0.0,
        concurrent_scroll: LatencyStats::default(),
        stages: Vec::new(),
        orchestra: None,
    }
}

fn platform_string() -> String {
    if cfg!(all(target_os = "linux", target_env = "musl")) {
        format!("{}-{}-musl", std::env::consts::OS, std::env::consts::ARCH)
    } else {
        format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
    }
}

fn run_tui(rate: usize) -> Result<BenchReport> {
    let wall_start = Instant::now();
    let mode = "tui";
    let targets = TARGETS.map(|t| t.saturating_mul(rate));
    let context_window = CONTEXT_WINDOW;
    let compact_at = COMPACT_AT;

    let root = std::env::temp_dir().join(format!("mypi-bench-{}", std::process::id()));
    let mut guard = BenchGuard {
        root: root.clone(),
        server: None,
    };
    let cfg_dir = root.join("config");
    let data_dir = root.join("data");
    let work_dir = root.join("workspace");
    let run_dir = root.join("workers");
    std::fs::create_dir_all(&cfg_dir)?;
    std::fs::create_dir_all(&data_dir)?;
    std::fs::create_dir_all(&work_dir)?;
    std::fs::create_dir_all(&run_dir)?;

    // Isolate the current process before spawning children so Endpoint::file_path matches on both Unix and Windows.
    unsafe {
        std::env::set_var("MYPI_CONFIG_DIR", &cfg_dir);
        std::env::set_var("XDG_CONFIG_HOME", &cfg_dir);
        std::env::set_var("XDG_DATA_HOME", &data_dir);
        std::env::set_var("APPDATA", &cfg_dir);
        std::env::set_var("LOCALAPPDATA", &data_dir);
    }

    let fixtures = generate_fixtures(&work_dir)?;
    let gateway = Gateway::start(fixtures)?;
    write_isolated_config(&cfg_dir, &gateway.url, context_window)?;

    let db_path = data_dir.join("mypi").join(DB_FILE);
    std::fs::create_dir_all(db_path.parent().unwrap())?;
    let endpoint_file = Endpoint::file_path(&db_path);

    // Measure cold start 1: spawn the server from zero, then a standalone TUI up to its first frame (end-to-end wall clock).
    let cold_zero = Instant::now();
    let server_child = spawn_isolated_server(&cfg_dir, &data_dir)?;
    let server_pid = server_child.id();
    guard.server = Some(server_child);
    let endpoint = wait_for_endpoint(&endpoint_file)?;
    let _ = run_probe(&cfg_dir, &data_dir, &run_dir, &endpoint_file, &work_dir, "cold1")?;
    let cold_start_with_server_ms = cold_zero.elapsed().as_micros() as f64 / 1000.0;

    // Hold one idle IPC connection so the server does not auto-exit between stages when all workers /q.
    let keepalive = crate::ui::session::Session::open(endpoint, None)?;

    // Measure cold start 2: server already running, a fresh standalone TUI process up to its first frame (end-to-end wall clock).
    let warm_zero = Instant::now();
    let _ = run_probe(&cfg_dir, &data_dir, &run_dir, &endpoint_file, &work_dir, "cold2")?;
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
    let mut all_scroll_cpu_us = Vec::new();

    for (stage_idx, &milestone) in targets.iter().enumerate() {
        let stage_t0 = Instant::now();
        let mut handles = Vec::new();
        let mut active_slots = Vec::new();
        for slot in 0..5 {
            if completed_laps[slot] >= targets[slot] {
                continue;
            }
            let target_now = milestone.min(targets[slot]);
            let laps_to_run = target_now.saturating_sub(completed_laps[slot]);
            let spec_path = run_dir.join(format!("spec_s{stage_idx}_slot{slot}.json"));
            let out_path = run_dir.join(format!("out_s{stage_idx}_slot{slot}.json"));
            let spec = WorkerSpec {
                endpoint_file: endpoint_file.clone(),
                cwd: work_dir.clone(),
                resume_id: session_ids[slot],
                slot,
                milestone,
                goal_label: targets[slot],
                laps_to_run,
                compact_at,
                scroll_frames: 0,
                seed: ((stage_idx as u64 + 1) * 1000) + slot as u64,
                scroll_only: false,
                probe_only: false,
                idle_ms: 0,
                out_path: out_path.clone(),
            };
            std::fs::write(&spec_path, serde_json::to_vec(&spec)?)?;

            let mut child = spawn_worker(&cfg_dir, &data_dir, &spec_path)?;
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
        let mut resume_samples = Vec::new();
        for h in handles {
            let (res, is_resume) = h
                .join()
                .map_err(|_| anyhow::anyhow!("bench wait thread panicked"))??;
            if res.session_id.is_some() {
                session_ids[res.slot] = res.session_id;
            }
            completed_laps[res.slot] += res.laps_done;
            total_requests += res.laps_done;
            total_turns += res.turns;
            tui_cpu_total_ms += res.cpu_total_ms;
            tui_peak_rss_mb = tui_peak_rss_mb.max(res.peak_rss_mb);
            if is_resume {
                resume_samples.push(res.first_frame_us);
            }
        }

        // Isolated frame phase: with every turn worker gone the machine is quiet, so measure one session at a time and never under contention.
        let mut scroll_wall = Vec::new();
        let mut scroll_cpu = Vec::new();
        let mut reflow = Vec::new();
        let mut scroll_bytes = 0u64;
        for &slot in &active_slots {
            let Some(sid) = session_ids[slot] else {
                continue;
            };
            let res = run_scroll_worker(
                &cfg_dir,
                &data_dir,
                &run_dir,
                &endpoint_file,
                &work_dir,
                slot,
                sid,
                SCROLL_FRAMES_PER_SESSION,
                (stage_idx as u64 + 1) * 9973 + slot as u64,
                &format!("scroll_s{stage_idx}_slot{slot}"),
            )?;
            scroll_wall.extend_from_slice(&res.scroll_wall_us);
            scroll_cpu.extend_from_slice(&res.scroll_cpu_us);
            reflow.extend_from_slice(&res.reflow_us);
            scroll_bytes += res.scroll_bytes;
            tui_cpu_total_ms += res.cpu_total_ms;
            tui_peak_rss_mb = tui_peak_rss_mb.max(res.peak_rss_mb);
        }
        all_scroll_cpu_us.extend_from_slice(&scroll_cpu);

        eprintln!(
            "[bench] stage {}/{} milestone={} sessions={} done in {:.1}s",
            stage_idx + 1,
            targets.len(),
            milestone,
            active_count,
            stage_t0.elapsed().as_secs_f64()
        );
        stages.push(StageReport {
            milestone,
            sessions_active: active_count,
            resume_first_frame: LatencyStats::from_micros(resume_samples),
            scroll_frames: LatencyStats::from_micros(scroll_wall),
            scroll_cpu: LatencyStats::from_micros(scroll_cpu),
            reflow: LatencyStats::from_micros(reflow),
            scroll_bytes,
        });
    }

    // Contention stress: all live sessions scrolling at once, reported apart as a scheduler-pressure figure, never as per-frame latency.
    let mut concurrent_scroll = LatencyStats::default();
    let live: Vec<(usize, i64)> = session_ids
        .iter()
        .enumerate()
        .filter_map(|(s, id)| id.map(|i| (s, i)))
        .collect();
    if live.len() > 1 {
        let mut children = Vec::new();
        for (slot, sid) in live {
            let spec_path = run_dir.join(format!("spec_conc_slot{slot}.json"));
            let out_path = run_dir.join(format!("out_conc_slot{slot}.json"));
            let spec = WorkerSpec {
                endpoint_file: endpoint_file.clone(),
                cwd: work_dir.clone(),
                resume_id: Some(sid),
                slot,
                milestone: 0,
                goal_label: 0,
                laps_to_run: 0,
                compact_at: 0,
                scroll_frames: SCROLL_FRAMES_PER_SESSION,
                seed: 7000 + slot as u64,
                scroll_only: true,
                probe_only: false,
                idle_ms: 0,
                out_path: out_path.clone(),
            };
            std::fs::write(&spec_path, serde_json::to_vec(&spec)?)?;
            let child = spawn_worker(&cfg_dir, &data_dir, &spec_path)?;
            children.push((child, out_path));
        }
        let mut concurrent = Vec::new();
        for (mut child, out_path) in children {
            let status = child.wait().context("failed waiting for concurrent scroll worker")?;
            if status.success()
                && let Ok(raw) = std::fs::read_to_string(&out_path)
                && let Ok(res) = serde_json::from_str::<WorkerResult>(&raw)
            {
                concurrent.extend_from_slice(&res.scroll_wall_us);
            }
        }
        concurrent_scroll = LatencyStats::from_micros(concurrent);
    }

    let sampler = Arc::try_unwrap(sampler)
        .ok()
        .expect("all bench wait threads joined");
    let (server_proc, mut tui_proc) = sampler.finish();
    if tui_cpu_total_ms > 0.0 {
        tui_proc.cpu_total_ms = tui_cpu_total_ms;
    }

    let mut server_proc = server_proc;
    if let Some(peak) = read_peak_rss_mb(server_pid) {
        server_proc.rss_peak_mb = peak;
    }
    if tui_peak_rss_mb > 0.0 {
        tui_proc.rss_peak_mb = tui_peak_rss_mb;
    }

    // 1-second idle check on the heaviest session to catch busy-loops without slowing down the main run.
    let (server_idle_cpu_pct, tui_idle_cpu_pct) = measure_idle(
        &cfg_dir,
        &data_dir,
        &run_dir,
        &endpoint_file,
        &work_dir,
        server_pid,
        session_ids.into_iter().rev().flatten().next(),
    );

    keepalive.hang_up();
    let total_http_requests = gateway.requests.load(Ordering::Relaxed);
    gateway.stop();
    if let Some(mut child) = guard.server.take() {
        let _ = child.kill();
        let _ = child.wait();
    }

    let reqs = total_http_requests.max(1) as f64;
    let server_cpu_ms_per_req = server_proc.cpu_total_ms / reqs;
    let server_daily_cpu_pct = (server_cpu_ms_per_req / 10_000.0) * 100.0;
    let tui_cpu_ms_per_req = tui_proc.cpu_total_ms / reqs;
    let avg_requests_per_turn = total_requests as f64 / total_turns.max(1) as f64;
    let tui_scroll_60fps_cpu_pct = if all_scroll_cpu_us.is_empty() {
        0.0
    } else {
        let mean_ms = all_scroll_cpu_us.iter().sum::<u64>() as f64
            / all_scroll_cpu_us.len() as f64
            / 1000.0;
        // One frame's CPU at 60 frames a second, as a share of a single core-second.
        mean_ms * 6.0
    };

    let report = BenchReport {
        mode: mode.to_string(),
        platform: platform_string(),
        host: read_host_info(),
        cold_start_with_server_ms,
        cold_start_warm_server_ms,
        total_http_requests,
        wall_secs: wall_start.elapsed().as_secs_f64(),
        server_proc,
        tui_proc,
        server_cpu_ms_per_req,
        server_daily_cpu_pct,
        tui_cpu_ms_per_req,
        avg_requests_per_turn,
        tui_scroll_60fps_cpu_pct,
        server_idle_cpu_pct,
        tui_idle_cpu_pct,
        concurrent_scroll,
        stages,
        orchestra: None,
    };

    drop(guard);
    Ok(report)
}

fn run_probe(
    cfg_dir: &Path,
    data_dir: &Path,
    run_dir: &Path,
    endpoint_file: &Path,
    work_dir: &Path,
    tag: &str,
) -> Result<WorkerResult> {
    let spec_path = run_dir.join(format!("spec_{tag}.json"));
    let out_path = run_dir.join(format!("out_{tag}.json"));
    let spec = WorkerSpec {
        endpoint_file: endpoint_file.to_path_buf(),
        cwd: work_dir.to_path_buf(),
        resume_id: None,
        slot: 0,
        milestone: 0,
        goal_label: 0,
        laps_to_run: 0,
        compact_at: 0,
        scroll_frames: 0,
        seed: 0,
        scroll_only: false,
        probe_only: true,
        idle_ms: 0,
        out_path: out_path.clone(),
    };
    std::fs::write(&spec_path, serde_json::to_vec(&spec)?)?;
    let mut child = spawn_worker(cfg_dir, data_dir, &spec_path)?;
    let status = child.wait().context("failed waiting for probe worker")?;
    if !status.success() {
        anyhow::bail!("bench probe `{tag}` exited with {status}");
    }
    let raw = std::fs::read_to_string(&out_path)?;
    Ok(serde_json::from_str(&raw)?)
}

fn run_scroll_worker(
    cfg_dir: &Path,
    data_dir: &Path,
    run_dir: &Path,
    endpoint_file: &Path,
    work_dir: &Path,
    slot: usize,
    resume_id: i64,
    frames: usize,
    seed: u64,
    tag: &str,
) -> Result<WorkerResult> {
    let spec_path = run_dir.join(format!("spec_{tag}.json"));
    let out_path = run_dir.join(format!("out_{tag}.json"));
    let spec = WorkerSpec {
        endpoint_file: endpoint_file.to_path_buf(),
        cwd: work_dir.to_path_buf(),
        resume_id: Some(resume_id),
        slot,
        milestone: 0,
        goal_label: 0,
        laps_to_run: 0,
        compact_at: 0,
        scroll_frames: frames,
        seed,
        scroll_only: true,
        probe_only: false,
        idle_ms: 0,
        out_path: out_path.clone(),
    };
    std::fs::write(&spec_path, serde_json::to_vec(&spec)?)?;
    let mut child = spawn_worker(cfg_dir, data_dir, &spec_path)?;
    let status = child.wait().context("failed waiting for scroll worker")?;
    if !status.success() {
        anyhow::bail!("bench scroll worker `{tag}` exited with {status}");
    }
    let raw = std::fs::read_to_string(&out_path)?;
    Ok(serde_json::from_str(&raw)?)
}

fn measure_idle(
    cfg_dir: &Path,
    data_dir: &Path,
    run_dir: &Path,
    endpoint_file: &Path,
    work_dir: &Path,
    server_pid: u32,
    resume_id: Option<i64>,
) -> (f64, f64) {
    let spec_path = run_dir.join("spec_idle.json");
    let out_path = run_dir.join("out_idle.json");
    let spec = WorkerSpec {
        endpoint_file: endpoint_file.to_path_buf(),
        cwd: work_dir.to_path_buf(),
        resume_id,
        slot: 0,
        milestone: 0,
        goal_label: 0,
        laps_to_run: 0,
        compact_at: 0,
        scroll_frames: 0,
        seed: 0,
        scroll_only: false,
        probe_only: true,
        idle_ms: 1000,
        out_path: out_path.clone(),
    };
    if std::fs::write(&spec_path, serde_json::to_vec(&spec).unwrap_or_default()).is_err() {
        return (0.0, 0.0);
    }
    let Ok(mut child) = spawn_worker(cfg_dir, data_dir, &spec_path) else {
        return (0.0, 0.0);
    };
    std::thread::sleep(Duration::from_millis(450));
    let s0 = process_cpu_ms(server_pid);
    let t0 = Instant::now();
    std::thread::sleep(Duration::from_millis(800));
    let dt_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let s1 = process_cpu_ms(server_pid);
    let server_idle = match (s0, s1) {
        (Some(a), Some(b)) if dt_ms > 0.0 => ((b - a).max(0.0) / dt_ms) * 100.0,
        _ => 0.0,
    };
    let _ = child.wait();
    let tui_idle = std::fs::read_to_string(&out_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<WorkerResult>(&raw).ok())
        .and_then(|res| res.idle_cpu_pct)
        .unwrap_or(0.0);
    (server_idle, tui_idle)
}

fn spawn_worker(cfg_dir: &Path, data_dir: &Path, spec_path: &Path) -> Result<Child> {
    let exe = std::env::current_exe().context("cannot locate current executable")?;
    let mut cmd = Command::new(exe);
    cmd.env(WORKER_ENV, spec_path)
        .env("MYPI_CONFIG_DIR", cfg_dir)
        .env("XDG_CONFIG_HOME", cfg_dir)
        .env("XDG_DATA_HOME", data_dir)
        .env("APPDATA", cfg_dir)
        .env("LOCALAPPDATA", data_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    cmd.spawn().context("cannot spawn bench TUI worker")
}

fn generate_fixtures(work_dir: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for idx in 0..4 {
        let name = format!("fixture_{idx}.txt");
        let mut content = String::new();
        for line in 1..=200 {
            let parity = if line % 2 == 0 { "even" } else { "odd" };
            content.push_str(&format!(
                "L{line:04} {parity}_line_payload_digit_{}\n",
                line % 10
            ));
        }
        std::fs::write(work_dir.join(&name), content)?;
        names.push(name);
    }
    // Copy this repo's own `src/ui` tree when available so `grep` benchmarks real Rust code; fall back to generated modules otherwise.
    std::fs::write(
        work_dir.join("Cargo.toml"),
        "[package]\nname = \"bench_workspace\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )?;
    let src_dir = work_dir.join("src");
    std::fs::create_dir_all(&src_dir)?;
    let self_ui = std::env::current_dir()
        .ok()
        .map(|d| d.join("src").join("ui"))
        .filter(|p| p.is_dir());
    if let Some(ui_src) = self_ui {
        copy_rs_tree(&ui_src, &src_dir.join("ui"))?;
    } else {
        for idx in 0..4 {
            let mut rs = String::new();
            for fn_idx in 0..10 {
                rs.push_str(&format!(
                    "// TODO_BENCH module {idx} fn {fn_idx}\npub fn bench_fn_{idx}_{fn_idx}(x: usize) -> usize {{\n    let parity_line = x % 2;\n    let payload_digit = (x + {fn_idx}) % 10;\n    parity_line + payload_digit\n}}\n\n"
                ));
            }
            std::fs::write(src_dir.join(format!("bench_mod_{idx}.rs")), rs)?;
        }
    }
    Ok(names)
}

fn copy_rs_tree(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_rs_tree(&from, &to)?;
        } else if ty.is_file() && from.extension().and_then(|e| e.to_str()) == Some("rs") {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

fn write_isolated_config(cfg_dir: &Path, base_url: &str, context_window: u64) -> Result<()> {
    let models_yml = format!(
        "\
providers:
  mock:
    baseUrl: {base_url}
    protocol: openai-deepseek
    apiKey: bench-key
    models:
      - id: bench-utf8
        maxOutputTokens: 4096
        contextWindow: {context_window}
      - id: bench-bytes
        maxOutputTokens: 4096
        contextWindow: {context_window}
"
    );
    let config_yaml = "\
config:
  server:
    api:
      defaultModel: mock:bench-utf8
    agent:
      skillAutoInjection: false
";
    std::fs::write(cfg_dir.join("models.yml"), models_yml)?;
    std::fs::write(cfg_dir.join("config.yaml"), config_yaml)?;
    Ok(())
}

fn spawn_isolated_server(cfg_dir: &Path, data_dir: &Path) -> Result<Child> {
    let exe = std::env::current_exe().context("cannot locate current executable")?;
    let mut cmd = Command::new(exe);
    cmd.arg("--server")
        .env("MYPI_CONFIG_DIR", cfg_dir)
        .env("XDG_CONFIG_HOME", cfg_dir)
        .env("XDG_DATA_HOME", data_dir)
        .env("APPDATA", cfg_dir)
        .env("LOCALAPPDATA", data_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn().context("cannot spawn isolated bench server")
}

fn wait_for_endpoint(file: &PathBuf) -> Result<Endpoint> {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(ep) = endpoint::read(file) {
            return Ok(ep);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    anyhow::bail!("bench server did not write endpoint at {}", file.display())
}

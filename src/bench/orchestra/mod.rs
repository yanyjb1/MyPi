// Orchestra load benchmark: three concurrency tiers, each an isolated server + in-process conduct run.

mod judge;
mod spec;

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use super::metrics::{
    OrchTierReport, OrchestraReport, ProcStats, read_cpu_ticks, read_fd_count, read_rss_mb,
    read_threads, ticks_per_sec,
};
use super::worker::WORKER_ENV;
use crate::bench::gateway::Gateway;
use crate::ipc::endpoint::{self, Endpoint};
use crate::server::storage::DB_FILE;
use crate::ui::orchestra;
use spec::{orch_yaml, write_config};

pub(crate) use judge::run_judge;

// Base tiers multiplied by `--rate`; both the concurrency and the role count scale together.
const TIERS: [usize; 3] = [16, 32, 64];
const BASE_ROLES: usize = 800;

// Drive every tier: each gets its own directory, server subprocess, and history.db, then a direct conduct.
pub fn run(rate: usize) -> Result<OrchestraReport> {
    let root = std::env::temp_dir().join(format!("mypi-bench-orch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root)?;
    let exe = std::env::current_exe().context("cannot locate current executable")?;
    let mut tiers = Vec::with_capacity(TIERS.len());
    for (index, &base) in TIERS.iter().enumerate() {
        let concurrency = base.saturating_mul(rate);
        let roles = BASE_ROLES.saturating_mul(rate);
        eprintln!("[bench orch] tier {}/{} concurrency={concurrency} roles={roles}", index + 1, TIERS.len());
        tiers.push(run_tier(&root.join(format!("tier{index}")), &exe, concurrency, roles)?);
    }
    let _ = std::fs::remove_dir_all(&root);
    Ok(OrchestraReport { tiers })
}

fn run_tier(tier_dir: &Path, exe: &Path, concurrency: usize, roles: usize) -> Result<OrchTierReport> {
    let cfg_dir = tier_dir.join("config");
    let data_dir = tier_dir.join("data");
    let work_dir = tier_dir.join("workspace");
    let out_dir = tier_dir.join("run");
    for dir in [&cfg_dir, &data_dir, &work_dir, &out_dir] {
        std::fs::create_dir_all(dir)?;
    }

    let gateway = Gateway::start_plain_text()?;
    write_config(&cfg_dir, &gateway.url)?;

    let db = data_dir.join("mypi").join(DB_FILE);
    std::fs::create_dir_all(db.parent().unwrap())?;
    let endpoint_file = Endpoint::file_path(&db);
    let server = spawn_server(&cfg_dir, &data_dir, &db)?;
    let server_pid = server.id();
    let _server_guard = ServerGuard(server);
    let endpoint = wait_for_endpoint(&endpoint_file)?;

    // Point WORKER_ENV at a judge spec so the judge the conductor spawns re-enters bench as the judge.
    let judge_spec = tier_dir.join("judge.json");
    std::fs::write(&judge_spec, br#"{"kind":"judge"}"#)?;
    unsafe {
        std::env::set_var(WORKER_ENV, &judge_spec);
    }
    let spec_file = tier_dir.join("bench.orch.yml");
    std::fs::write(&spec_file, orch_yaml(&exe.to_string_lossy(), concurrency, roles))?;

    let sampler = Occupancy::start(server_pid);
    let started = Instant::now();
    let outcome = orchestra::conduct(
        endpoint,
        &spec_file,
        out_dir.clone(),
        orchestra::Options {
            web: false,
            resuming: false,
        },
    );
    let wall_secs = started.elapsed().as_secs_f64();
    let cluster = sampler.finish();
    gateway.stop();
    outcome?;

    let (turns, probes, fails) = tally(&out_dir.join("b0"))?;
    Ok(OrchTierReport {
        concurrency,
        roles,
        turns,
        probes,
        fails,
        wall_secs,
        turns_per_sec: ratio(turns, wall_secs),
        probes_per_sec: ratio(probes, wall_secs),
        server_proc: cluster.server,
        orch_proc: cluster.orch,
        server_threads_peak: cluster.server_threads_peak,
        server_fd_peak: cluster.server_fd_peak,
        orch_threads_peak: cluster.orch_threads_peak,
        orch_fd_peak: cluster.orch_fd_peak,
    })
}

// Kill the server subprocess when the tier ends, however it ends.
struct ServerGuard(Child);

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[derive(Default)]
struct Acc {
    rss: Vec<f64>,
    cpu: Vec<f64>,
    threads_peak: usize,
    fd_peak: usize,
    start_ticks: Option<u64>,
    prev_ticks: Option<u64>,
    prev_at: Option<Instant>,
}

impl Acc {
    fn sample(&mut self, pid: u32, now: Instant) {
        if let Some(mb) = read_rss_mb(pid) {
            self.rss.push(mb);
        }
        if let Some(threads) = read_threads(pid) {
            self.threads_peak = self.threads_peak.max(threads);
        }
        if let Some(fds) = read_fd_count(pid) {
            self.fd_peak = self.fd_peak.max(fds);
        }
        let ticks = read_cpu_ticks(pid);
        if self.start_ticks.is_none() {
            self.start_ticks = ticks;
        }
        if let (Some(a), Some(b), Some(prev_at)) = (self.prev_ticks, ticks, self.prev_at) {
            let dt = now.duration_since(prev_at).as_secs_f64().max(0.001);
            self.cpu.push((b.saturating_sub(a) as f64 / ticks_per_sec() / dt) * 100.0);
        }
        if ticks.is_some() {
            self.prev_ticks = ticks;
            self.prev_at = Some(now);
        }
    }

    fn summarize(&self, pid: u32) -> ProcStats {
        let end = read_cpu_ticks(pid).or(self.prev_ticks).or(self.start_ticks);
        let cpu_total_ms = match (self.start_ticks, end) {
            (Some(a), Some(b)) => (b.saturating_sub(a) as f64 / ticks_per_sec()) * 1000.0,
            _ => 0.0,
        };
        let avg = |v: &[f64]| if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 };
        let peak = |v: &[f64]| v.iter().copied().fold(0.0_f64, f64::max);
        ProcStats {
            samples: self.rss.len().max(self.cpu.len()),
            rss_avg_mb: avg(&self.rss),
            rss_peak_mb: peak(&self.rss),
            cpu_avg_pct: avg(&self.cpu),
            cpu_peak_pct: peak(&self.cpu),
            cpu_total_ms,
        }
    }
}

// What one tier's sampling produces: the server's and this orchestra process's occupancy.
struct ClusterStats {
    server: ProcStats,
    orch: ProcStats,
    server_threads_peak: usize,
    server_fd_peak: usize,
    orch_threads_peak: usize,
    orch_fd_peak: usize,
}

struct Occupancy {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<ClusterStats>>,
}

impl Occupancy {
    fn start(server_pid: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let orch_pid = std::process::id();
        let handle = std::thread::Builder::new()
            .name("bench-orch-sampler".to_string())
            .spawn(move || {
                let mut server = Acc::default();
                let mut orch = Acc::default();
                while !flag.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(100));
                    let now = Instant::now();
                    server.sample(server_pid, now);
                    orch.sample(orch_pid, now);
                }
                ClusterStats {
                    server: server.summarize(server_pid),
                    orch: orch.summarize(orch_pid),
                    server_threads_peak: server.threads_peak,
                    server_fd_peak: server.fd_peak,
                    orch_threads_peak: orch.threads_peak,
                    orch_fd_peak: orch.fd_peak,
                }
            })
            .ok();
        Self { stop, handle }
    }

    fn finish(mut self) -> ClusterStats {
        self.stop.store(true, Ordering::Release);
        self.handle.take().and_then(|h| h.join().ok()).unwrap_or(ClusterStats {
            server: ProcStats::default(),
            orch: ProcStats::default(),
            server_threads_peak: 0,
            server_fd_peak: 0,
            orch_threads_peak: 0,
            orch_fd_peak: 0,
        })
    }
}

// Count reply turns, probe records, and fail events from one branch's JSONL logs.
fn tally(branch_dir: &Path) -> Result<(usize, usize, usize)> {
    let mut turns = 0usize;
    let mut fails = 0usize;
    let events = std::fs::read_to_string(branch_dir.join("events.jsonl")).unwrap_or_default();
    for line in events.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        match value["type"].as_str() {
            Some("reply") => turns += 1,
            Some("fail") => fails += 1,
            _ => {}
        }
    }
    let probes = std::fs::read_to_string(branch_dir.join("probes.jsonl"))
        .map(|text| text.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);
    Ok((turns, probes, fails))
}

fn ratio(count: usize, secs: f64) -> f64 {
    if secs > 0.0 { count as f64 / secs } else { 0.0 }
}

fn spawn_server(cfg_dir: &Path, data_dir: &Path, db: &Path) -> Result<Child> {
    let exe = std::env::current_exe().context("cannot locate current executable")?;
    let mut cmd = Command::new(exe);
    cmd.arg("--server")
        .arg("--db")
        .arg(db)
        .env_remove(WORKER_ENV)
        .env("MYPI_CONFIG_DIR", cfg_dir)
        .env("XDG_CONFIG_HOME", cfg_dir)
        .env("XDG_DATA_HOME", data_dir)
        .env("APPDATA", cfg_dir)
        .env("LOCALAPPDATA", data_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn().context("cannot spawn orchestra bench server")
}

fn wait_for_endpoint(file: &Path) -> Result<Endpoint> {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(ep) = endpoint::read(file) {
            return Ok(ep);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    bail!("orchestra bench server did not write endpoint at {}", file.display())
}

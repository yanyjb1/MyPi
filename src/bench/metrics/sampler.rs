// Background per-PID RSS, CPU, thread, and FD sampling threads for TUI and orchestra benchmarks.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::sys::{read_cpu_ticks, read_fd_count, read_rss_mb, read_threads, ticks_per_sec};
use super::types::ProcStats;

pub(crate) struct StageServerStats {
    pub rss_avg_mb: f64,
    pub rss_peak_mb: f64,
    pub cpu_avg_pct: f64,
    pub cpu_peak_pct: f64,
    pub cpu_total_ms: f64,
    pub threads_peak: Option<usize>,
    pub fd_peak: Option<usize>,
}

impl Default for StageServerStats {
    fn default() -> Self {
        Self {
            rss_avg_mb: 0.0,
            rss_peak_mb: 0.0,
            cpu_avg_pct: 0.0,
            cpu_peak_pct: 0.0,
            cpu_total_ms: 0.0,
            threads_peak: None,
            fd_peak: None,
        }
    }
}

#[derive(Default)]
struct StageAcc {
    rss: Vec<f64>,
    cpu: Vec<f64>,
    start_ticks: Option<u64>,
    threads_peak: Option<usize>,
    fd_peak: Option<usize>,
}

pub(crate) struct TuiSampleSummary {
    pub server: ProcStats,
    pub tui: ProcStats,
    pub server_threads_peak: Option<usize>,
    pub server_fd_peak: Option<usize>,
}

impl Default for TuiSampleSummary {
    fn default() -> Self {
        Self {
            server: ProcStats::default(),
            tui: ProcStats::default(),
            server_threads_peak: None,
            server_fd_peak: None,
        }
    }
}

pub(crate) struct Sampler {
    stop: Arc<AtomicBool>,
    server_pid: u32,
    tui_pids: Arc<Mutex<Vec<u32>>>,
    stage: Arc<Mutex<Option<StageAcc>>>,
    handle: Option<std::thread::JoinHandle<TuiSampleSummary>>,
}

impl Sampler {
    pub fn start(server_pid: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let tui_pids = Arc::new(Mutex::new(Vec::new()));
        let stage = Arc::new(Mutex::new(None));
        let flag = Arc::clone(&stop);
        let pids = Arc::clone(&tui_pids);
        let stage_ref = Arc::clone(&stage);
        let handle = std::thread::Builder::new()
            .name("bench-sampler".to_string())
            .spawn(move || sample_loop(flag, server_pid, pids, stage_ref))
            .ok();
        Self {
            stop,
            server_pid,
            tui_pids,
            stage,
            handle,
        }
    }

    pub fn begin_stage(&self) {
        let mut acc = StageAcc {
            start_ticks: read_cpu_ticks(self.server_pid),
            threads_peak: read_threads(self.server_pid),
            fd_peak: read_fd_count(self.server_pid),
            ..Default::default()
        };
        if let Some(mb) = read_rss_mb(self.server_pid) {
            acc.rss.push(mb);
        }
        if let Ok(mut slot) = self.stage.lock() {
            *slot = Some(acc);
        }
    }

    pub fn end_stage(&self) -> StageServerStats {
        let mut acc = self
            .stage
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
            .unwrap_or_default();
        if let Some(mb) = read_rss_mb(self.server_pid) {
            acc.rss.push(mb);
        }
        if let Some(thr) = read_threads(self.server_pid) {
            acc.threads_peak = Some(acc.threads_peak.unwrap_or(0).max(thr));
        }
        if let Some(fds) = read_fd_count(self.server_pid) {
            acc.fd_peak = Some(acc.fd_peak.unwrap_or(0).max(fds));
        }
        let end_ticks = read_cpu_ticks(self.server_pid);
        let cpu_total_ms = match (acc.start_ticks, end_ticks) {
            (Some(a), Some(b)) => (b.saturating_sub(a) as f64 / ticks_per_sec()) * 1000.0,
            _ => 0.0,
        };
        let proc = summarize_proc(&acc.rss, &acc.cpu, cpu_total_ms);
        StageServerStats {
            rss_avg_mb: proc.rss_avg_mb,
            rss_peak_mb: proc.rss_peak_mb,
            cpu_avg_pct: proc.cpu_avg_pct,
            cpu_peak_pct: proc.cpu_peak_pct,
            cpu_total_ms: proc.cpu_total_ms,
            threads_peak: acc.threads_peak,
            fd_peak: acc.fd_peak,
        }
    }

    pub fn register_tui(&self, pid: u32) {
        if let Ok(mut list) = self.tui_pids.lock()
            && !list.contains(&pid)
        {
            list.push(pid);
        }
    }

    pub fn unregister_tui(&self, pid: u32) {
        if let Ok(mut list) = self.tui_pids.lock() {
            list.retain(|&p| p != pid);
        }
    }

    pub fn finish(mut self) -> TuiSampleSummary {
        self.stop.store(true, Ordering::Release);
        self.handle
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_default()
    }
}

// External cluster sampler for one orchestra tier: monitors isolated server and conduct subprocesses from the parent.
pub(crate) struct ClusterStats {
    pub server: ProcStats,
    pub orch: ProcStats,
    pub server_threads_peak: Option<usize>,
    pub server_fd_peak: Option<usize>,
    pub orch_threads_peak: Option<usize>,
    pub orch_fd_peak: Option<usize>,
}

impl Default for ClusterStats {
    fn default() -> Self {
        Self {
            server: ProcStats::default(),
            orch: ProcStats::default(),
            server_threads_peak: None,
            server_fd_peak: None,
            orch_threads_peak: None,
            orch_fd_peak: None,
        }
    }
}

pub(crate) struct ClusterSampler {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<ClusterStats>>,
}

impl ClusterSampler {
    pub fn start(server_pid: u32, orch_pid: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let handle = std::thread::Builder::new()
            .name("bench-orch-sampler".to_string())
            .spawn(move || {
                let mut server = ProcAcc::default();
                let mut orch = ProcAcc::default();
                // Sample immediately once so very fast tiers still record initial readings.
                let now = Instant::now();
                server.sample(server_pid, now);
                orch.sample(orch_pid, now);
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

    pub fn finish(mut self) -> ClusterStats {
        self.stop.store(true, Ordering::Release);
        self.handle
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_default()
    }
}

#[derive(Default)]
struct ProcAcc {
    rss: Vec<f64>,
    cpu: Vec<f64>,
    threads_peak: Option<usize>,
    fd_peak: Option<usize>,
    start_ticks: Option<u64>,
    prev_ticks: Option<u64>,
    prev_at: Option<Instant>,
}

impl ProcAcc {
    fn sample(&mut self, pid: u32, now: Instant) {
        if let Some(mb) = read_rss_mb(pid) {
            self.rss.push(mb);
        }
        if let Some(threads) = read_threads(pid) {
            self.threads_peak = Some(self.threads_peak.unwrap_or(0).max(threads));
        }
        if let Some(fds) = read_fd_count(pid) {
            self.fd_peak = Some(self.fd_peak.unwrap_or(0).max(fds));
        }
        let ticks = read_cpu_ticks(pid);
        if self.start_ticks.is_none() {
            self.start_ticks = ticks;
        }
        if let (Some(a), Some(b), Some(prev_at)) = (self.prev_ticks, ticks, self.prev_at) {
            let dt = now.duration_since(prev_at).as_secs_f64().max(0.001);
            self.cpu
                .push((b.saturating_sub(a) as f64 / ticks_per_sec() / dt) * 100.0);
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
        summarize_proc(&self.rss, &self.cpu, cpu_total_ms)
    }
}

fn sample_loop(
    stop: Arc<AtomicBool>,
    server_pid: u32,
    tui_pids: Arc<Mutex<Vec<u32>>>,
    stage: Arc<Mutex<Option<StageAcc>>>,
) -> TuiSampleSummary {
    let mut s_rss = Vec::new();
    let mut s_cpu = Vec::new();
    let mut t_rss = Vec::new();
    let mut t_cpu = Vec::new();
    let mut s_threads_peak: Option<usize> = read_threads(server_pid);
    let mut s_fd_peak: Option<usize> = read_fd_count(server_pid);
    let start_s = read_cpu_ticks(server_pid);
    let mut prev_s = start_s;
    let mut prev_tui: HashMap<u32, (u64, Instant)> = HashMap::new();
    let mut prev_s_time = Instant::now();
    let mut t_cpu_total_ms = 0.0_f64;

    while !stop.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(200));
        let now = Instant::now();
        let dt_s = now.duration_since(prev_s_time).as_secs_f64().max(0.001);
        prev_s_time = now;

        let mb = read_rss_mb(server_pid);
        let thr = read_threads(server_pid);
        let fds = read_fd_count(server_pid);
        let now_s = read_cpu_ticks(server_pid);
        let cpu_pct = match (prev_s, now_s) {
            (Some(a), Some(b)) => {
                Some(((b.saturating_sub(a)) as f64 / ticks_per_sec() / dt_s) * 100.0)
            }
            _ => None,
        };
        prev_s = now_s;

        if let Some(v) = mb {
            s_rss.push(v);
        }
        if let Some(v) = thr {
            s_threads_peak = Some(s_threads_peak.unwrap_or(0).max(v));
        }
        if let Some(v) = fds {
            s_fd_peak = Some(s_fd_peak.unwrap_or(0).max(v));
        }
        if let Ok(mut slot) = stage.lock()
            && let Some(acc) = slot.as_mut()
        {
            if let Some(v) = mb {
                acc.rss.push(v);
            }
            if let Some(v) = cpu_pct {
                acc.cpu.push(v);
                // Only count burst CPU during active turn stages so isolated scroll/idle windows do not dilute the mean.
                s_cpu.push(v);
            }
            if let Some(v) = thr {
                acc.threads_peak = Some(acc.threads_peak.unwrap_or(0).max(v));
            }
            if let Some(v) = fds {
                acc.fd_peak = Some(acc.fd_peak.unwrap_or(0).max(v));
            }
        }

        let active: Vec<u32> = tui_pids.lock().map(|v| v.clone()).unwrap_or_default();
        prev_tui.retain(|pid, _| active.contains(pid));
        for pid in active {
            if let Some(mb) = read_rss_mb(pid) {
                t_rss.push(mb);
            }
            if let Some(ticks) = read_cpu_ticks(pid) {
                if let Some((prev_ticks, prev_at)) = prev_tui.insert(pid, (ticks, now)) {
                    let delta = ticks.saturating_sub(prev_ticks) as f64;
                    let dt = now.duration_since(prev_at).as_secs_f64().max(0.001);
                    t_cpu_total_ms += (delta / ticks_per_sec()) * 1000.0;
                    t_cpu.push((delta / ticks_per_sec() / dt) * 100.0);
                }
            }
        }
    }

    let end_s = read_cpu_ticks(server_pid).or(prev_s);
    let s_cpu_total_ms = match (start_s, end_s) {
        (Some(a), Some(b)) => (b.saturating_sub(a) as f64 / ticks_per_sec()) * 1000.0,
        _ => 0.0,
    };
    TuiSampleSummary {
        server: summarize_proc(&s_rss, &s_cpu, s_cpu_total_ms),
        tui: summarize_proc(&t_rss, &t_cpu, t_cpu_total_ms),
        server_threads_peak: s_threads_peak,
        server_fd_peak: s_fd_peak,
    }
}

fn summarize_proc(rss: &[f64], cpu: &[f64], cpu_total_ms: f64) -> ProcStats {
    let avg = |v: &[f64]| {
        if v.is_empty() {
            0.0
        } else {
            v.iter().sum::<f64>() / v.len() as f64
        }
    };
    let peak = |v: &[f64]| v.iter().copied().fold(0.0_f64, f64::max);
    ProcStats {
        samples: rss.len().max(cpu.len()),
        rss_avg_mb: avg(rss),
        rss_peak_mb: peak(rss),
        cpu_avg_pct: avg(cpu),
        cpu_peak_pct: peak(cpu),
        cpu_total_ms,
    }
}

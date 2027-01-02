// Background per-PID RSS, CPU, thread, and FD sampling threads for TUI and orchestra benchmarks.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::sys::{read_cpu_ticks, read_fd_count, read_rss_mb, read_threads, ticks_per_sec};
use super::types::ProcStats;

pub(crate) struct Sampler {
    stop: Arc<AtomicBool>,
    server_pid: u32,
    tui_pids: Arc<Mutex<Vec<u32>>>,
    stage_rss: Arc<Mutex<Option<Vec<f64>>>>,
    handle: Option<std::thread::JoinHandle<(ProcStats, ProcStats)>>,
}

impl Sampler {
    pub fn start(server_pid: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let tui_pids = Arc::new(Mutex::new(Vec::new()));
        let stage_rss = Arc::new(Mutex::new(None));
        let flag = Arc::clone(&stop);
        let pids = Arc::clone(&tui_pids);
        let stage = Arc::clone(&stage_rss);
        let handle = std::thread::Builder::new()
            .name("bench-sampler".to_string())
            .spawn(move || sample_loop(flag, server_pid, pids, stage))
            .ok();
        Self {
            stop,
            server_pid,
            tui_pids,
            stage_rss,
            handle,
        }
    }

    pub fn begin_stage(&self) {
        let mut init = Vec::new();
        if let Some(mb) = read_rss_mb(self.server_pid) {
            init.push(mb);
        }
        if let Ok(mut slot) = self.stage_rss.lock() {
            *slot = Some(init);
        }
    }

    pub fn end_stage(&self) -> (f64, f64) {
        let mut samples = self
            .stage_rss
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
            .unwrap_or_default();
        if let Some(mb) = read_rss_mb(self.server_pid) {
            samples.push(mb);
        }
        if samples.is_empty() {
            return (0.0, 0.0);
        }
        let avg = samples.iter().sum::<f64>() / samples.len() as f64;
        let peak = samples.iter().copied().fold(0.0_f64, f64::max);
        (avg, peak)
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

    pub fn finish(mut self) -> (ProcStats, ProcStats) {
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
    stage_rss: Arc<Mutex<Option<Vec<f64>>>>,
) -> (ProcStats, ProcStats) {
    let mut s_rss = Vec::new();
    let mut s_cpu = Vec::new();
    let mut t_rss = Vec::new();
    let mut t_cpu = Vec::new();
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

        if let Some(mb) = read_rss_mb(server_pid) {
            s_rss.push(mb);
            if let Ok(mut slot) = stage_rss.lock()
                && let Some(vec) = slot.as_mut()
            {
                vec.push(mb);
            }
        }
        let now_s = read_cpu_ticks(server_pid);
        if let (Some(a), Some(b)) = (prev_s, now_s) {
            s_cpu.push(((b.saturating_sub(a)) as f64 / ticks_per_sec() / dt_s) * 100.0);
        }
        prev_s = now_s;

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
    (
        summarize_proc(&s_rss, &s_cpu, s_cpu_total_ms),
        summarize_proc(&t_rss, &t_cpu, t_cpu_total_ms),
    )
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

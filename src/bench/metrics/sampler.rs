// Background per-PID RSS and CPU sampling thread.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::sys::{read_cpu_ticks, read_rss_mb, ticks_per_sec};
use super::types::ProcStats;

pub(crate) struct Sampler {
    stop: Arc<AtomicBool>,
    tui_pids: Arc<Mutex<Vec<u32>>>,
    handle: Option<std::thread::JoinHandle<(ProcStats, ProcStats)>>,
}

impl Sampler {
    pub fn start(server_pid: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let tui_pids = Arc::new(Mutex::new(Vec::new()));
        let flag = Arc::clone(&stop);
        let pids = Arc::clone(&tui_pids);
        let handle = std::thread::Builder::new()
            .name("bench-sampler".to_string())
            .spawn(move || sample_loop(flag, server_pid, pids))
            .ok();
        Self {
            stop,
            tui_pids,
            handle,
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

    pub fn finish(mut self) -> (ProcStats, ProcStats) {
        self.stop.store(true, Ordering::Release);
        self.handle
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_default()
    }
}

fn sample_loop(
    stop: Arc<AtomicBool>,
    server_pid: u32,
    tui_pids: Arc<Mutex<Vec<u32>>>,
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

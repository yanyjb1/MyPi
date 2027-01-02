// Serializable report and latency/process summary structures.

use serde::{Deserialize, Serialize};

use super::sys::HostInfo;

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct LatencyStats {
    pub samples: usize,
    pub p80_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    pub over_200ms: usize,
}

impl LatencyStats {
    pub fn from_micros(mut values: Vec<u64>) -> Self {
        if values.is_empty() {
            return Self::default();
        }
        values.sort_unstable();
        let n = values.len();
        let at = |pct: f64| -> f64 {
            let idx = ((n as f64 - 1.0) * pct).round() as usize;
            values[idx.min(n - 1)] as f64 / 1000.0
        };
        let over_200ms = values.iter().filter(|&&us| us > 200_000).count();
        Self {
            samples: n,
            p80_ms: at(0.80),
            p99_ms: at(0.99),
            max_ms: values[n - 1] as f64 / 1000.0,
            over_200ms,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct ProcStats {
    pub samples: usize,
    pub rss_avg_mb: f64,
    pub rss_peak_mb: f64,
    pub cpu_avg_pct: f64,
    pub cpu_peak_pct: f64,
    pub cpu_total_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct StageReport {
    pub milestone: usize,
    pub sessions_active: usize,
    pub requests: usize,
    pub wall_secs: f64,
    pub req_per_sec: f64,
    pub server_cpu_ms_per_req: f64,
    pub server_cpu_avg_pct: f64,
    pub server_cpu_peak_pct: f64,
    pub server_rss_avg_mb: f64,
    pub server_rss_peak_mb: f64,
    pub server_threads_peak: Option<usize>,
    pub server_fd_peak: Option<usize>,
    pub resume_first_frame: LatencyStats,
    // Isolated per-session pure scroll wall time, one session at a time on a quiet machine.
    pub scroll_frames: LatencyStats,
    // Raw CPU the TUI thread burned on that same scroll, the honest cost behind the wall number.
    pub scroll_cpu: LatencyStats,
    // Ctrl+O / Ctrl+T full relayout, timed apart so it never pollutes the scroll columns.
    pub reflow: LatencyStats,
    pub scroll_bytes: u64,
}

// One orchestra concurrency tier: throughput plus server/orchestra occupancy (no render columns).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct OrchTierReport {
    pub concurrency: usize,
    pub roles: usize,
    pub turns: usize,
    pub probes: usize,
    pub fails: usize,
    pub wall_secs: f64,
    pub turns_per_sec: f64,
    pub probes_per_sec: f64,
    pub server_proc: ProcStats,
    pub orch_proc: ProcStats,
    pub server_threads_peak: Option<usize>,
    pub server_fd_peak: Option<usize>,
    pub orch_threads_peak: Option<usize>,
    pub orch_fd_peak: Option<usize>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct OrchestraReport {
    pub tiers: Vec<OrchTierReport>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct BenchReport {
    pub mode: String,
    pub platform: String,
    pub host: HostInfo,
    pub cold_start_with_server_ms: f64,
    pub cold_start_warm_server_ms: f64,
    pub total_http_requests: u64,
    pub turns_wall_secs: f64,
    pub wall_secs: f64,
    pub server_proc: ProcStats,
    pub server_threads_peak: Option<usize>,
    pub server_fd_peak: Option<usize>,
    pub tui_proc: ProcStats,
    pub server_cpu_ms_per_req: f64,
    pub server_daily_cpu_pct: f64,
    pub tui_cpu_ms_per_req: f64,
    pub avg_requests_per_turn: f64,
    pub tui_scroll_60fps_cpu_pct: f64,
    pub server_idle_cpu_pct: f64,
    pub tui_idle_cpu_pct: f64,
    pub concurrent_scroll: LatencyStats,
    pub live_typing: LatencyStats,
    pub typing_burst: LatencyStats,
    pub resize: LatencyStats,
    pub resize_bytes_per_frame: u64,
    pub stages: Vec<StageReport>,
    // Present only when the orchestra tier ran; omitted from TUI-only runs.
    pub orchestra: Option<OrchestraReport>,
}

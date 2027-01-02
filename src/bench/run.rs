// Top-level benchmark dispatcher: runs TUI, orchestra, both halves, or an internal bench child mode.

use anyhow::{Context, Result, bail};

use super::metrics::{BenchReport, LatencyStats, ProcStats, read_host_info, write_reports};
use super::{orchestra, tui};

// Which front end the bench measures.
enum Mode {
    Tui,
    Orch,
    Both,
}

// Entry point: run internal child modes directly, otherwise run the chosen halves and write one report.
pub fn run(selected: Option<String>, rate: usize) -> Result<()> {
    let mode = match selected.as_deref() {
        None => Mode::Both,
        Some("tui") => Mode::Tui,
        Some("orch") => Mode::Orch,
        Some("judge") => return orchestra::run_judge(),
        Some(spec) => {
            let Some(path) = spec.strip_prefix("worker:") else {
                bail!("--bench expects `tui` or `orch`, got `{spec}`");
            };
            let raw = std::fs::read_to_string(path)
                .with_context(|| format!("cannot read bench worker spec {path}"))?;
            return tui::run_worker(&raw);
        }
    };
    let rate = rate.max(1);
    let mut report = if matches!(mode, Mode::Orch) {
        orch_only_report()
    } else {
        tui::run(rate)?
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
        turns_wall_secs: 0.0,
        wall_secs: 0.0,
        server_proc: ProcStats::default(),
        server_threads_peak: None,
        server_fd_peak: None,
        tui_proc: ProcStats::default(),
        server_cpu_ms_per_req: 0.0,
        server_daily_cpu_pct: 0.0,
        tui_cpu_ms_per_req: 0.0,
        avg_requests_per_turn: 0.0,
        tui_scroll_60fps_cpu_pct: 0.0,
        server_idle_cpu_pct: 0.0,
        tui_idle_cpu_pct: 0.0,
        concurrent_scroll: LatencyStats::default(),
        live_typing: LatencyStats::default(),
        typing_burst: LatencyStats::default(),
        resize: LatencyStats::default(),
        resize_bytes_per_frame: 0,
        stages: Vec::new(),
        orchestra: None,
    }
}

pub(super) fn platform_string() -> String {
    if cfg!(all(target_os = "linux", target_env = "musl")) {
        format!("{}-{}-musl", std::env::consts::OS, std::env::consts::ARCH)
    } else {
        format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
    }
}

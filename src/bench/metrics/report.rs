// Report formatting and output writers for terminal tables, Markdown, and JSON.

use std::path::Path;

use unicode_width::UnicodeWidthStr;

use super::BenchReport;
use super::types::{OrchTierReport, OrchestraReport};

const SRV_STAGE_HEADERS: [&str; 9] = [
    "Milestone",
    "Sessions",
    "Reqs",
    "Wall s",
    "req/s",
    "CPU ms/req",
    "Srv CPU avg/peak %",
    "Srv RSS avg/peak MB",
    "Srv thr/fd",
];

const TUI_STAGE_HEADERS: [&str; 8] = [
    "Milestone",
    "Sessions",
    "Resume 1st p80/p99/max (ms)",
    ">200ms",
    "Scroll wall p80/p99/max (ms)",
    "Scroll CPU p80/p99 (ms)",
    "Reflow p80/p99/max (ms)",
    "Bytes/frame",
];

const ORCH_HEADERS: [&str; 14] = [
    "Tier",
    "Roles",
    "Turns",
    "Probes",
    "Fails",
    "Wall s",
    "turn/s",
    "probe/s",
    "Srv RSS avg/peak MB",
    "Srv CPU avg/peak %",
    "Orch RSS avg/peak MB",
    "Orch CPU avg/peak %",
    "Srv thr/fd",
    "Orch thr/fd",
];

fn stage_range<F: Fn(&super::types::StageReport) -> f64>(r: &BenchReport, f: F) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for st in &r.stages {
        let v = f(st);
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if lo.is_finite() && hi.is_finite() {
        (lo, hi)
    } else {
        (0.0, 0.0)
    }
}

fn summary_lines(r: &BenchReport) -> Vec<String> {
    let (rss_lo, rss_hi) = stage_range(r, |s| s.server_rss_avg_mb);
    let (cpu_lo, cpu_hi) = stage_range(r, |s| s.server_cpu_avg_pct);
    let (ms_lo, ms_hi) = stage_range(r, |s| s.server_cpu_ms_per_req);
    vec![
        format!(
            "- Host: {} ({} cores / {:.1} GB RAM)",
            r.platform, r.host.cpu_cores, r.host.mem_gb
        ),
        format!(
            "- Cold start (with server): {:.2} ms",
            r.cold_start_with_server_ms
        ),
        format!(
            "- Cold start (warm server): {:.2} ms",
            r.cold_start_warm_server_ms
        ),
        format!(
            "- Total HTTP requests: {} (avg {:.1} per turn; turns {:.2} s @ {:.1} req/s, total bench wall {:.2} s)",
            r.total_http_requests,
            r.avg_requests_per_turn,
            r.turns_wall_secs,
            if r.turns_wall_secs > 0.0 {
                r.total_http_requests as f64 / r.turns_wall_secs
            } else {
                0.0
            },
            r.wall_secs
        ),
        format!(
            "- Server RSS (1~5 sess avg range / peak): {:.1} ~ {:.1} / {:.1} MB, burst CPU: {:.1}% ~ {:.1}% / {:.1}%, idle CPU: {:.2}‰, threads/fd peak: {}",
            rss_lo,
            rss_hi,
            r.server_proc.rss_peak_mb,
            cpu_lo,
            cpu_hi,
            r.server_proc.cpu_peak_pct,
            r.server_idle_cpu_pct * 10.0,
            fmt_opt_pair(r.server_threads_peak, r.server_fd_peak),
        ),
        format!(
            "- Server CPU (1~5 sess range): {:.2} ~ {:.2} ms/req (est. daily @10s/req: {:.2}%)",
            ms_lo, ms_hi, r.server_daily_cpu_pct
        ),
        format!(
            "- TUI (per-process) RSS avg/peak: {:.1} / {:.1} MB, burst CPU avg/peak: {:.1}% / {:.1}%, idle CPU: {:.2}‰",
            r.tui_proc.rss_avg_mb,
            r.tui_proc.rss_peak_mb,
            r.tui_proc.cpu_avg_pct,
            r.tui_proc.cpu_peak_pct,
            r.tui_idle_cpu_pct * 10.0
        ),
        format!(
            "- TUI CPU, whole mixed run: {:.2} ms/req",
            r.tui_cpu_ms_per_req
        ),
        format!(
            "- TUI scroll: {:.2}% of one core at a steady 60fps (raw CPU, one session on an idle machine)",
            r.tui_scroll_60fps_cpu_pct
        ),
        format!(
            "- Concurrent scroll stress (all sessions at once on {} cores; scheduler pressure, not per-frame latency): p80/p99/max {:.2} / {:.2} / {:.2} ms over {} frames",
            r.host.cpu_cores,
            r.concurrent_scroll.p80_ms,
            r.concurrent_scroll.p99_ms,
            r.concurrent_scroll.max_ms,
            r.concurrent_scroll.samples
        ),
        format!(
            "- Live typing under stream (1 focused session, CJK/undo/completion): p80/p99/max {:.2} / {:.2} / {:.2} ms over {} keys",
            r.live_typing.p80_ms, r.live_typing.p99_ms, r.live_typing.max_ms, r.live_typing.samples
        ),
        format!(
            "- 3s zero-gap typing burst after 2000 turns (CJK/undo/Ctrl+U/K/completion): p80/p99/max {:.2} / {:.2} / {:.2} ms over {} keys",
            r.typing_burst.p80_ms,
            r.typing_burst.p99_ms,
            r.typing_burst.max_ms,
            r.typing_burst.samples
        ),
        format!(
            "- Dynamic terminal resize after 2000 turns (60x24..160x50): p80/p99/max {:.2} / {:.2} / {:.2} ms ({} B/frame over {} frames)",
            r.resize.p80_ms,
            r.resize.p99_ms,
            r.resize.max_ms,
            r.resize_bytes_per_frame,
            r.resize.samples
        ),
    ]
}

fn fmt_latency_triple(st: &super::types::LatencyStats) -> String {
    if st.samples == 0 {
        "—".to_string()
    } else {
        format!("{:.2} / {:.2} / {:.2}", st.p80_ms, st.p99_ms, st.max_ms)
    }
}

fn fmt_latency_pair(st: &super::types::LatencyStats) -> String {
    if st.samples == 0 {
        "—".to_string()
    } else {
        format!("{:.2} / {:.2}", st.p80_ms, st.p99_ms)
    }
}

fn srv_stage_cells(r: &BenchReport) -> Vec<Vec<String>> {
    r.stages
        .iter()
        .map(|st| {
            vec![
                st.milestone.to_string(),
                st.sessions_active.to_string(),
                st.requests.to_string(),
                format!("{:.2}", st.wall_secs),
                format!("{:.1}", st.req_per_sec),
                format!("{:.2}", st.server_cpu_ms_per_req),
                format!(
                    "{:.1} / {:.1}",
                    st.server_cpu_avg_pct, st.server_cpu_peak_pct
                ),
                format!("{:.1} / {:.1}", st.server_rss_avg_mb, st.server_rss_peak_mb),
                fmt_opt_pair(st.server_threads_peak, st.server_fd_peak),
            ]
        })
        .collect()
}

fn tui_stage_cells(r: &BenchReport) -> Vec<Vec<String>> {
    r.stages
        .iter()
        .map(|st| {
            let rf = &st.resume_first_frame;
            let sc = &st.scroll_frames;
            let cpu = &st.scroll_cpu;
            let rl = &st.reflow;
            let bytes_per_frame = if sc.samples > 0 {
                st.scroll_bytes / sc.samples as u64
            } else {
                0
            };
            vec![
                st.milestone.to_string(),
                st.sessions_active.to_string(),
                fmt_latency_triple(rf),
                rf.over_200ms.to_string(),
                fmt_latency_triple(sc),
                fmt_latency_pair(cpu),
                fmt_latency_triple(rl),
                bytes_per_frame.to_string(),
            ]
        })
        .collect()
}

fn orch_cells(orch: &OrchestraReport) -> Vec<Vec<String>> {
    orch.tiers.iter().map(orch_row).collect()
}

fn fmt_opt_pair(a: Option<usize>, b: Option<usize>) -> String {
    match (a, b) {
        (Some(x), Some(y)) => format!("{x} / {y}"),
        (Some(x), None) => format!("{x} / —"),
        (None, Some(y)) => format!("— / {y}"),
        (None, None) => "—".to_string(),
    }
}

fn orch_row(tier: &OrchTierReport) -> Vec<String> {
    vec![
        tier.concurrency.to_string(),
        tier.roles.to_string(),
        tier.turns.to_string(),
        tier.probes.to_string(),
        tier.fails.to_string(),
        format!("{:.2}", tier.wall_secs),
        format!("{:.1}", tier.turns_per_sec),
        format!("{:.1}", tier.probes_per_sec),
        format!(
            "{:.1} / {:.1}",
            tier.server_proc.rss_avg_mb, tier.server_proc.rss_peak_mb
        ),
        format!(
            "{:.1} / {:.1}",
            tier.server_proc.cpu_avg_pct, tier.server_proc.cpu_peak_pct
        ),
        format!(
            "{:.1} / {:.1}",
            tier.orch_proc.rss_avg_mb, tier.orch_proc.rss_peak_mb
        ),
        format!(
            "{:.1} / {:.1}",
            tier.orch_proc.cpu_avg_pct, tier.orch_proc.cpu_peak_pct
        ),
        fmt_opt_pair(tier.server_threads_peak, tier.server_fd_peak),
        fmt_opt_pair(tier.orch_threads_peak, tier.orch_fd_peak),
    ]
}

fn render_table(headers: &[&str], rows: &[Vec<String>]) -> String {
    let cols = headers.len();
    let mut widths: Vec<usize> = headers.iter().map(|h| h.width()).collect();
    let mut numeric: Vec<bool> = vec![true; cols];
    for row in rows {
        for (i, cell) in row.iter().enumerate().take(cols) {
            widths[i] = widths[i].max(cell.width());
            numeric[i] &= cell.parse::<f64>().is_ok();
        }
    }
    let line = |cells: &[String]| -> String {
        let mut out = String::new();
        for (i, cell) in cells.iter().enumerate().take(cols) {
            if i > 0 {
                out.push_str(" │ ");
            }
            let pad = " ".repeat(widths[i].saturating_sub(cell.width()));
            if numeric[i] {
                out.push_str(&pad);
                out.push_str(cell);
            } else {
                out.push_str(cell);
                out.push_str(&pad);
            }
        }
        out
    };
    let head: Vec<String> = headers.iter().map(|h| h.to_string()).collect();
    let mut out = line(&head);
    out.push('\n');
    for (i, w) in widths.iter().enumerate() {
        if i > 0 {
            out.push_str("─┼─");
        }
        out.push_str(&"─".repeat(*w));
    }
    out.push('\n');
    for row in rows {
        out.push_str(&line(row));
        out.push('\n');
    }
    out
}

pub(crate) fn render_markdown(r: &BenchReport) -> String {
    let mut s = format!("# MyPi Benchmark Report ({} · {})\n\n", r.mode, r.platform);
    if r.mode != "orch" {
        for line in summary_lines(r) {
            s.push_str(&line);
            s.push('\n');
        }
        s.push_str("\n## Server Per-Stage Breakdown\n\n");
        s.push_str(&format!("| {} |\n", SRV_STAGE_HEADERS.join(" | ")));
        let srv_rule: Vec<&str> = SRV_STAGE_HEADERS.iter().map(|_| "---:").collect();
        s.push_str(&format!("|{}|\n", srv_rule.join("|")));
        for row in srv_stage_cells(r) {
            s.push_str(&format!("| {} |\n", row.join(" | ")));
        }
        s.push_str("\n## TUI Per-Stage Breakdown\n\n");
        s.push_str(&format!("| {} |\n", TUI_STAGE_HEADERS.join(" | ")));
        let tui_rule: Vec<&str> = TUI_STAGE_HEADERS.iter().map(|_| "---:").collect();
        s.push_str(&format!("|{}|\n", tui_rule.join("|")));
        for row in tui_stage_cells(r) {
            s.push_str(&format!("| {} |\n", row.join(" | ")));
        }
        s.push('\n');
    }
    if let Some(orch) = &r.orchestra {
        s.push_str("## Orchestra Benchmark\n\n");
        s.push_str(&format!("| {} |\n", ORCH_HEADERS.join(" | ")));
        let rule: Vec<&str> = ORCH_HEADERS.iter().map(|_| "---:").collect();
        s.push_str(&format!("|{}|\n", rule.join("|")));
        for row in orch_cells(orch) {
            s.push_str(&format!("| {} |\n", row.join(" | ")));
        }
    }
    s
}

pub(crate) fn render_terminal(r: &BenchReport) -> String {
    let mut s = String::new();
    if r.mode != "orch" {
        for line in summary_lines(r) {
            s.push_str(&line);
            s.push('\n');
        }
        s.push_str("\nServer Per-Stage Breakdown\n");
        s.push_str(&render_table(&SRV_STAGE_HEADERS, &srv_stage_cells(r)));
        s.push_str("\nTUI Per-Stage Breakdown\n");
        s.push_str(&render_table(&TUI_STAGE_HEADERS, &tui_stage_cells(r)));
        s.push('\n');
    }
    if let Some(orch) = &r.orchestra {
        s.push_str("Orchestra Benchmark\n");
        s.push_str(&render_table(&ORCH_HEADERS, &orch_cells(orch)));
    }
    s
}

pub(crate) fn write_reports(report: &BenchReport, dir: &Path) -> anyhow::Result<()> {
    let json_path = dir.join("bench_report.json");
    let md_path = dir.join("bench_report.md");
    std::fs::write(&json_path, serde_json::to_string_pretty(report)?)?;
    std::fs::write(&md_path, render_markdown(report))?;
    println!("{}", render_terminal(report));
    println!(
        "Reports saved to {} and {}",
        json_path.display(),
        md_path.display()
    );
    Ok(())
}

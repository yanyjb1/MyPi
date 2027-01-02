// Report formatting and output writers for terminal tables, Markdown, and JSON.

use std::path::Path;

use unicode_width::UnicodeWidthStr;

use super::BenchReport;
use super::types::{OrchTierReport, OrchestraReport};

const STAGE_HEADERS: [&str; 9] = [
    "Milestone",
    "Sessions",
    "Srv RSS avg/peak (MB)",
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

fn summary_lines(r: &BenchReport) -> Vec<String> {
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
            "- Total HTTP requests: {} (avg {:.1} per turn; wall {:.2} s)",
            r.total_http_requests, r.avg_requests_per_turn, r.wall_secs
        ),
        format!(
            "- Server RSS avg/peak: {:.1} / {:.1} MB, burst CPU avg/peak: {:.1}% / {:.1}%, idle CPU: {:.2}%",
            r.server_proc.rss_avg_mb,
            r.server_proc.rss_peak_mb,
            r.server_proc.cpu_avg_pct,
            r.server_proc.cpu_peak_pct,
            r.server_idle_cpu_pct
        ),
        format!(
            "- Server CPU, whole mixed run: {:.2} ms/req (est. daily @10s/req: {:.2}%)",
            r.server_cpu_ms_per_req, r.server_daily_cpu_pct
        ),
        format!(
            "- TUI (per-process) RSS avg/peak: {:.1} / {:.1} MB, burst CPU avg/peak: {:.1}% / {:.1}%, idle CPU: {:.2}%",
            r.tui_proc.rss_avg_mb,
            r.tui_proc.rss_peak_mb,
            r.tui_proc.cpu_avg_pct,
            r.tui_proc.cpu_peak_pct,
            r.tui_idle_cpu_pct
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
            r.live_typing.p80_ms,
            r.live_typing.p99_ms,
            r.live_typing.max_ms,
            r.live_typing.samples
        ),
        format!(
            "- 3s zero-gap typing burst after 2000 turns (CJK/undo/Ctrl+U/K/completion): p80/p99/max {:.2} / {:.2} / {:.2} ms over {} keys",
            r.typing_burst.p80_ms,
            r.typing_burst.p99_ms,
            r.typing_burst.max_ms,
            r.typing_burst.samples
        ),
    ]
}

fn stage_cells(r: &BenchReport) -> Vec<Vec<String>> {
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
                format!("{:.1} / {:.1}", st.server_rss_avg_mb, st.server_rss_peak_mb),
                format!("{:.2} / {:.2} / {:.2}", rf.p80_ms, rf.p99_ms, rf.max_ms),
                rf.over_200ms.to_string(),
                format!("{:.2} / {:.2} / {:.2}", sc.p80_ms, sc.p99_ms, sc.max_ms),
                format!("{:.2} / {:.2}", cpu.p80_ms, cpu.p99_ms),
                format!("{:.2} / {:.2} / {:.2}", rl.p80_ms, rl.p99_ms, rl.max_ms),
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
        _ => "—".to_string(),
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
        s.push('\n');
        s.push_str(&format!("| {} |\n", STAGE_HEADERS.join(" | ")));
        let rule: Vec<&str> = STAGE_HEADERS.iter().map(|_| "---:").collect();
        s.push_str(&format!("|{}|\n", rule.join("|")));
        for row in stage_cells(r) {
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
        s.push('\n');
        s.push_str(&render_table(&STAGE_HEADERS, &stage_cells(r)));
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

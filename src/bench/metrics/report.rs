// Report formatting and output writers for terminal tables, Markdown, and JSON.

use std::path::Path;

use unicode_width::UnicodeWidthStr;

use super::BenchReport;

const STAGE_HEADERS: [&str; 8] = [
    "Milestone",
    "Sessions",
    "Resume 1st p80/p99/max (ms)",
    ">200ms",
    "Scroll wall p80/p99/max (ms)",
    "Scroll CPU p80/p99 (ms)",
    "Reflow p80/p99/max (ms)",
    "Bytes/frame",
];

fn summary_lines(r: &BenchReport) -> Vec<String> {
    vec![
        format!("- Host: {} ({} cores / {:.1} GB RAM)", r.platform, r.host.cpu_cores, r.host.mem_gb),
        format!("- Cold start (with server): {:.2} ms", r.cold_start_with_server_ms),
        format!("- Cold start (warm server): {:.2} ms", r.cold_start_warm_server_ms),
        format!("- Total HTTP requests: {} (avg {:.1} per turn; wall {:.2} s)", r.total_http_requests, r.avg_requests_per_turn, r.wall_secs),
        format!("- Server RSS avg/peak: {:.1} / {:.1} MB, burst CPU avg/peak: {:.1}% / {:.1}%, idle CPU: {:.2}%", r.server_proc.rss_avg_mb, r.server_proc.rss_peak_mb, r.server_proc.cpu_avg_pct, r.server_proc.cpu_peak_pct, r.server_idle_cpu_pct),
        format!("- Server CPU, whole mixed run: {:.2} ms/req (est. daily @10s/req: {:.2}%)", r.server_cpu_ms_per_req, r.server_daily_cpu_pct),
        format!("- TUI (per-process) RSS avg/peak: {:.1} / {:.1} MB, burst CPU avg/peak: {:.1}% / {:.1}%, idle CPU: {:.2}%", r.tui_proc.rss_avg_mb, r.tui_proc.rss_peak_mb, r.tui_proc.cpu_avg_pct, r.tui_proc.cpu_peak_pct, r.tui_idle_cpu_pct),
        format!("- TUI CPU, whole mixed run: {:.2} ms/req", r.tui_cpu_ms_per_req),
        format!("- TUI scroll: {:.2}% of one core at a steady 60fps (raw CPU, one session on an idle machine)", r.tui_scroll_60fps_cpu_pct),
        format!("- Concurrent scroll stress (all sessions at once on {} cores; scheduler pressure, not per-frame latency): p80/p99/max {:.2} / {:.2} / {:.2} ms over {} frames", r.host.cpu_cores, r.concurrent_scroll.p80_ms, r.concurrent_scroll.p99_ms, r.concurrent_scroll.max_ms, r.concurrent_scroll.samples),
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
    s
}

pub(crate) fn render_terminal(r: &BenchReport) -> String {
    let mut s = String::new();
    for line in summary_lines(r) {
        s.push_str(&line);
        s.push('\n');
    }
    s.push('\n');
    s.push_str(&render_table(&STAGE_HEADERS, &stage_cells(r)));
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

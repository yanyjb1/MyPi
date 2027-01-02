// Top-level benchmark dispatcher: runs TUI, orchestra, both halves, or an internal bench child mode.

use anyhow::{Context, Result, bail};

use super::metrics::{BenchReport, read_host_info, write_reports};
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
        ..Default::default()
    }
}

pub(super) fn platform_string() -> String {
    if cfg!(all(target_os = "linux", target_env = "musl")) {
        format!("{}-{}-musl", std::env::consts::OS, std::env::consts::ARCH)
    } else {
        format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
    }
}

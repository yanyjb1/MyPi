// Linux procfs probes for per-process memory, CPU ticks, live-thread schedstat, threads, and FD counts.

fn read_status_field(pid: u32, key: &str) -> Option<u64> {
    let raw = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

pub(crate) fn read_rss_mb(pid: u32) -> Option<f64> {
    Some(read_status_field(pid, "VmRSS:")? as f64 / 1024.0)
}

pub(crate) fn read_peak_rss_mb(pid: u32) -> Option<f64> {
    Some(read_status_field(pid, "VmHWM:")? as f64 / 1024.0)
}

pub(crate) fn read_threads(pid: u32) -> Option<usize> {
    Some(read_status_field(pid, "Threads:")? as usize)
}

// Count open file descriptors under /proc/<pid>/fd.
pub(crate) fn read_fd_count(pid: u32) -> Option<usize> {
    Some(
        std::fs::read_dir(format!("/proc/{pid}/fd"))
            .ok()?
            .flatten()
            .count(),
    )
}

pub(super) fn read_threads_schedstat_ns(pid: u32) -> Option<u64> {
    let mut total = 0u64;
    let mut seen = false;
    for entry in std::fs::read_dir(format!("/proc/{pid}/task"))
        .ok()?
        .flatten()
    {
        let Ok(raw) = std::fs::read_to_string(entry.path().join("schedstat")) else {
            continue;
        };
        if let Some(ns) = raw
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<u64>().ok())
        {
            total = total.saturating_add(ns);
            seen = true;
        }
    }
    seen.then_some(total)
}

pub(crate) fn read_cpu_ticks(pid: u32) -> Option<u64> {
    let raw = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after = raw.rsplit_once(')')?.1;
    let fields: Vec<&str> = after.split_whitespace().collect();
    let utime: u64 = fields.get(11)?.parse().ok()?;
    let stime: u64 = fields.get(12)?.parse().ok()?;
    Some(utime + stime)
}

pub(super) fn read_total_mem_gb() -> f64 {
    let Ok(raw) = std::fs::read_to_string("/proc/meminfo") else {
        return 0.0;
    };
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            if let Ok(kb) = rest.split_whitespace().next().unwrap_or("").parse::<u64>() {
                return kb as f64 / (1024.0 * 1024.0);
            }
        }
    }
    0.0
}

pub(crate) fn ticks_per_sec() -> f64 {
    100.0
}

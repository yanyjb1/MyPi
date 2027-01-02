// Fallback no-op OS probes for targets without dedicated process inspection support.

pub(crate) fn read_rss_mb(_pid: u32) -> Option<f64> {
    None
}

pub(crate) fn read_peak_rss_mb(_pid: u32) -> Option<f64> {
    None
}

pub(crate) fn read_cpu_ticks(_pid: u32) -> Option<u64> {
    None
}

pub(crate) fn ticks_per_sec() -> f64 {
    1000.0
}

pub(crate) fn read_threads(_pid: u32) -> Option<usize> {
    None
}

pub(crate) fn read_fd_count(_pid: u32) -> Option<usize> {
    None
}

pub(super) fn read_total_mem_gb() -> f64 {
    0.0
}

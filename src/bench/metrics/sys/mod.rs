// Cross-platform OS probes for per-process RSS/CPU, per-thread CPU, and host hardware info.

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod fallback;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod probe;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use fallback as imp;
#[cfg(target_os = "linux")]
use linux as imp;
#[cfg(target_os = "macos")]
use macos as imp;
#[cfg(target_os = "windows")]
use windows as imp;

pub(crate) use imp::{
    read_cpu_ticks, read_fd_count, read_peak_rss_mb, read_rss_mb, read_threads, ticks_per_sec,
};
pub(crate) use probe::{
    HostInfo, process_cpu_ms, process_precise_cpu_ms, read_host_info, thread_cpu_us,
};

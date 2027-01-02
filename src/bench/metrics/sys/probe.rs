// Shared cross-platform CPU timing and host hardware probes backed by per-OS implementations.

use serde::Serialize;

use super::imp;

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct HostInfo {
    pub cpu_cores: usize,
    pub mem_gb: f64,
}

// Measure one process's cumulative CPU time in milliseconds.
pub(crate) fn process_cpu_ms(pid: u32) -> Option<f64> {
    let ticks = imp::read_cpu_ticks(pid)?;
    Some((ticks as f64 / imp::ticks_per_sec()) * 1000.0)
}

// High-resolution process CPU time for short idle windows (sums all live threads on Linux).
pub(crate) fn process_precise_cpu_ms(pid: u32) -> Option<f64> {
    #[cfg(target_os = "linux")]
    {
        if let Some(ns) = imp::read_threads_schedstat_ns(pid) {
            return Some(ns as f64 / 1_000_000.0);
        }
    }
    process_cpu_ms(pid)
}

// Measure the calling thread's cumulative CPU time in microseconds.
pub(crate) fn thread_cpu_us() -> Option<u64> {
    #[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
    {
        #[repr(C)]
        struct Timespec {
            tv_sec: std::ffi::c_long,
            tv_nsec: std::ffi::c_long,
        }
        unsafe extern "C" {
            fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
        }
        #[cfg(any(target_os = "linux", target_os = "android"))]
        const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
        #[cfg(target_os = "macos")]
        const CLOCK_THREAD_CPUTIME_ID: i32 = 16;

        let mut ts = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let rc = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
        if rc == 0 && ts.tv_sec >= 0 && ts.tv_nsec >= 0 {
            return Some((ts.tv_sec as u64) * 1_000_000 + (ts.tv_nsec as u64) / 1_000);
        }
        None
    }
    #[cfg(target_os = "windows")]
    {
        imp::read_thread_cpu_us()
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "windows"
    )))]
    {
        None
    }
}

pub(crate) fn read_host_info() -> HostInfo {
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(0);
    let mem_gb = (imp::read_total_mem_gb() * 10.0).round() / 10.0;
    HostInfo { cpu_cores, mem_gb }
}

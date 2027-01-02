// Cross-platform OS probes for per-process RSS/CPU, per-thread CPU, and host hardware info.

use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct HostInfo {
    pub cpu_cores: usize,
    pub mem_gb: f64,
}

// Measure one process's cumulative CPU time in milliseconds.
pub(crate) fn process_cpu_ms(pid: u32) -> Option<f64> {
    let ticks = read_cpu_ticks(pid)?;
    Some((ticks as f64 / ticks_per_sec()) * 1000.0)
}

// High-resolution process CPU time for short idle windows (sums all live threads on Linux).
pub(crate) fn process_precise_cpu_ms(pid: u32) -> Option<f64> {
    #[cfg(target_os = "linux")]
    {
        if let Some(ns) = read_linux_threads_schedstat_ns(pid) {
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
        win32::read_thread_cpu_us()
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
    let mem_gb = (read_total_mem_gb() * 10.0).round() / 10.0;
    HostInfo { cpu_cores, mem_gb }
}

#[cfg(target_os = "linux")]
pub(crate) fn read_rss_mb(pid: u32) -> Option<f64> {
    let raw = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kb: u64 = rest.split_whitespace().next()?.parse().ok()?;
            return Some(kb as f64 / 1024.0);
        }
    }
    None
}

#[cfg(target_os = "linux")]
pub(crate) fn read_peak_rss_mb(pid: u32) -> Option<f64> {
    let raw = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let kb: u64 = rest.split_whitespace().next()?.parse().ok()?;
            return Some(kb as f64 / 1024.0);
        }
    }
    None
}

// Parse the `Threads:` line from /proc/<pid>/status.
#[cfg(target_os = "linux")]
pub(crate) fn read_threads(pid: u32) -> Option<usize> {
    let raw = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("Threads:") {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

// Count open file descriptors under /proc/<pid>/fd.
#[cfg(target_os = "linux")]
pub(crate) fn read_fd_count(pid: u32) -> Option<usize> {
    Some(
        std::fs::read_dir(format!("/proc/{pid}/fd"))
            .ok()?
            .flatten()
            .count(),
    )
}

#[cfg(target_os = "linux")]
fn read_linux_threads_schedstat_ns(pid: u32) -> Option<u64> {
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

#[cfg(target_os = "linux")]
pub(crate) fn read_cpu_ticks(pid: u32) -> Option<u64> {
    let raw = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after = raw.rsplit_once(')')?.1;
    let fields: Vec<&str> = after.split_whitespace().collect();
    let utime: u64 = fields.get(11)?.parse().ok()?;
    let stime: u64 = fields.get(12)?.parse().ok()?;
    Some(utime + stime)
}

#[cfg(target_os = "linux")]
fn read_total_mem_gb() -> f64 {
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

#[cfg(target_os = "linux")]
pub(crate) fn ticks_per_sec() -> f64 {
    100.0
}

#[cfg(target_os = "windows")]
mod win32 {
    use std::ffi::c_void;
    use std::sync::OnceLock;
    use std::time::{Duration, Instant};

    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const INVALID_HANDLE_VALUE: isize = -1;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[repr(C)]
    #[derive(Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    impl FileTime {
        fn as_u64(&self) -> u64 {
            ((self.high as u64) << 32) | (self.low as u64)
        }
    }

    // PROCESS_MEMORY_COUNTERS_EX: identical prefix to PROCESS_MEMORY_COUNTERS plus private commit usage.
    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCountersEx {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
    }

    #[repr(C)]
    #[derive(Default)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn GetCurrentThread() -> isize;
        fn GetThreadTimes(
            handle: *mut c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn QueryThreadCycleTime(handle: *mut c_void, cycle_time: *mut u64) -> i32;
        fn QueryProcessCycleTime(handle: *mut c_void, cycle_time: *mut u64) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
        fn Process32FirstW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
        fn GetProcessTimes(
            handle: *mut c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn GetProcessHandleCount(handle: *mut c_void, count: *mut u32) -> i32;
        fn K32GetProcessMemoryInfo(
            handle: *mut c_void,
            counters: *mut ProcessMemoryCountersEx,
            cb: u32,
        ) -> i32;
    }

    fn read_memory_counters(pid: u32) -> Option<ProcessMemoryCountersEx> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle == 0 {
                return None;
            }
            let handle = handle as *mut c_void;
            let mut counters = ProcessMemoryCountersEx {
                cb: std::mem::size_of::<ProcessMemoryCountersEx>() as u32,
                ..Default::default()
            };
            let ok = K32GetProcessMemoryInfo(handle, &mut counters, counters.cb);
            CloseHandle(handle);
            (ok != 0).then_some(counters)
        }
    }

    // Prefer private committed bytes over working set so shared DLL pages and cache pressure do not skew results.
    pub fn read_rss_mb(pid: u32) -> Option<f64> {
        let counters = read_memory_counters(pid)?;
        let bytes = if counters.private_usage > 0 {
            counters.private_usage
        } else {
            counters.working_set_size
        };
        Some(bytes as f64 / (1024.0 * 1024.0))
    }

    // Match `read_rss_mb` with peak commit charge, falling back to peak working set if unavailable.
    pub fn read_peak_rss_mb(pid: u32) -> Option<f64> {
        let counters = read_memory_counters(pid)?;
        let bytes = if counters.peak_pagefile_usage > 0 {
            counters.peak_pagefile_usage
        } else {
            counters.peak_working_set_size
        };
        Some(bytes as f64 / (1024.0 * 1024.0))
    }

    pub fn read_handle_count(pid: u32) -> Option<usize> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle == 0 {
                return None;
            }
            let handle = handle as *mut c_void;
            let mut count: u32 = 0;
            let ok = GetProcessHandleCount(handle, &mut count);
            CloseHandle(handle);
            (ok != 0).then_some(count as usize)
        }
    }

    pub fn read_thread_count(pid: u32) -> Option<usize> {
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap == 0 {
                return None;
            }
            let snap = snap as *mut c_void;
            let mut entry = ProcessEntry32W {
                dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
                cnt_usage: 0,
                th32_process_id: 0,
                th32_default_heap_id: 0,
                th32_module_id: 0,
                cnt_threads: 0,
                th32_parent_process_id: 0,
                pc_pri_class_base: 0,
                dw_flags: 0,
                sz_exe_file: [0; 260],
            };
            let mut found = None;
            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    if entry.th32_process_id == pid {
                        found = Some(entry.cnt_threads as usize);
                        break;
                    }
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
            found
        }
    }

    // Prefer calibrated QueryProcessCycleTime for microsecond resolution; fall back to GetProcessTimes (100ns units).
    pub fn read_cpu_us(pid: u32) -> Option<u64> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle == 0 {
                return None;
            }
            let handle = handle as *mut c_void;
            if let Some(scale) = cycles_per_us() {
                let mut cycles: u64 = 0;
                let ok = QueryProcessCycleTime(handle, &mut cycles);
                if ok != 0 {
                    CloseHandle(handle);
                    return Some((cycles as f64 / scale) as u64);
                }
            }
            let (mut c, mut e, mut k, mut u) = (
                FileTime::default(),
                FileTime::default(),
                FileTime::default(),
                FileTime::default(),
            );
            let ok = GetProcessTimes(handle, &mut c, &mut e, &mut k, &mut u);
            CloseHandle(handle);
            (ok != 0).then(|| (k.as_u64() + u.as_u64()) / 10)
        }
    }

    fn thread_cycles() -> Option<u64> {
        unsafe {
            let mut cycles: u64 = 0;
            let ok = QueryThreadCycleTime(GetCurrentThread() as *mut c_void, &mut cycles);
            (ok != 0).then_some(cycles)
        }
    }

    // Calibrate cycles per microsecond once via a brief spin so frame CPU timing avoids the 15.6ms GetThreadTimes step.
    fn cycles_per_us() -> Option<f64> {
        static SCALE: OnceLock<Option<f64>> = OnceLock::new();
        *SCALE.get_or_init(|| {
            let c0 = thread_cycles()?;
            let t0 = Instant::now();
            let mut acc = 0u64;
            while t0.elapsed() < Duration::from_millis(2) {
                acc = std::hint::black_box(acc.wrapping_add(1));
            }
            let elapsed_us = t0.elapsed().as_nanos() as f64 / 1000.0;
            let c1 = thread_cycles()?;
            let dc = c1.saturating_sub(c0) as f64;
            if elapsed_us <= 0.0 || dc <= 0.0 {
                None
            } else {
                Some(dc / elapsed_us)
            }
        })
    }

    pub fn read_thread_cpu_us() -> Option<u64> {
        if let (Some(cycles), Some(scale)) = (thread_cycles(), cycles_per_us()) {
            return Some((cycles as f64 / scale) as u64);
        }
        unsafe {
            let handle = GetCurrentThread() as *mut c_void;
            let (mut c, mut e, mut k, mut u) = (
                FileTime::default(),
                FileTime::default(),
                FileTime::default(),
                FileTime::default(),
            );
            let ok = GetThreadTimes(handle, &mut c, &mut e, &mut k, &mut u);
            (ok != 0).then(|| (k.as_u64() + u.as_u64()) / 10)
        }
    }

    pub fn read_total_mem_gb() -> f64 {
        unsafe {
            let mut st = MemoryStatusEx {
                dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
                ..Default::default()
            };
            if GlobalMemoryStatusEx(&mut st) != 0 {
                st.ull_total_phys as f64 / (1024.0 * 1024.0 * 1024.0)
            } else {
                0.0
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn read_total_mem_gb() -> f64 {
    win32::read_total_mem_gb()
}

#[cfg(target_os = "windows")]
pub(crate) fn read_rss_mb(pid: u32) -> Option<f64> {
    win32::read_rss_mb(pid)
}

#[cfg(target_os = "windows")]
pub(crate) fn read_cpu_ticks(pid: u32) -> Option<u64> {
    win32::read_cpu_us(pid)
}

#[cfg(target_os = "windows")]
pub(crate) fn ticks_per_sec() -> f64 {
    1_000_000.0
}

#[cfg(target_os = "windows")]
pub(crate) fn read_peak_rss_mb(pid: u32) -> Option<f64> {
    win32::read_peak_rss_mb(pid)
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::c_void;

    const RUSAGE_INFO_V4: i32 = 4;
    const PROC_PIDLISTFDS: i32 = 1;
    const PROC_PIDTASKINFO: i32 = 4;
    const PROC_FDINFO_SIZE: usize = 8;

    #[repr(C)]
    #[derive(Default)]
    struct ProcTaskInfo {
        pti_virtual_size: u64,
        pti_resident_size: u64,
        pti_total_user: u64,
        pti_total_system: u64,
        pti_threads_user: u64,
        pti_threads_system: u64,
        pti_policy: i32,
        pti_faults: i32,
        pti_pageins: i32,
        pti_cow_faults: i32,
        pti_messages_sent: i32,
        pti_messages_received: i32,
        pti_syscalls_mach: i32,
        pti_syscalls_unix: i32,
        pti_csw: i32,
        pti_threadnum: i32,
        pti_numrunning: i32,
        pti_priority: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct RusageInfoV4 {
        ri_uuid: [u8; 16],
        ri_user_time: u64,
        ri_system_time: u64,
        ri_pkg_idle_wkups: u64,
        ri_interrupt_wkups: u64,
        ri_pageins: u64,
        ri_wired_size: u64,
        ri_resident_size: u64,
        ri_phys_footprint: u64,
        ri_proc_start_abstime: u64,
        ri_proc_exit_abstime: u64,
        ri_child_user_time: u64,
        ri_child_system_time: u64,
        ri_child_pkg_idle_wkups: u64,
        ri_child_interrupt_wkups: u64,
        ri_child_pageins: u64,
        ri_child_elapsed_abstime: u64,
        ri_diskio_bytesread: u64,
        ri_diskio_byteswritten: u64,
        ri_cpu_time_qos_default: u64,
        ri_cpu_time_qos_maintenance: u64,
        ri_cpu_time_qos_background: u64,
        ri_cpu_time_qos_utility: u64,
        ri_cpu_time_qos_legacy: u64,
        ri_cpu_time_qos_user_initiated: u64,
        ri_cpu_time_qos_user_interactive: u64,
        ri_billed_system_time: u64,
        ri_serviced_system_time: u64,
        ri_logical_writes: u64,
        ri_lifetime_max_phys_footprint: u64,
        ri_instructions: u64,
        ri_cycles: u64,
        ri_billed_energy: u64,
        ri_serviced_energy: u64,
        ri_interval_max_phys_footprint: u64,
        ri_runnable_time: u64,
    }

    #[repr(C)]
    #[derive(Default)]
    struct MachTimebaseInfo {
        numer: u32,
        denom: u32,
    }

    unsafe extern "C" {
        fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut c_void) -> i32;
        fn proc_pidinfo(
            pid: i32,
            flavor: i32,
            arg: u64,
            buffer: *mut c_void,
            buffersize: i32,
        ) -> i32;
        fn mach_timebase_info(info: *mut MachTimebaseInfo) -> i32;
        fn sysctlbyname(
            name: *const std::ffi::c_char,
            oldp: *mut c_void,
            oldlenp: *mut usize,
            newp: *const c_void,
            newlen: usize,
        ) -> i32;
    }

    fn info(pid: u32) -> Option<RusageInfoV4> {
        let mut buf = RusageInfoV4::default();
        // V4 writes the whole struct, so the buffer must cover every field or the kernel overruns it.
        let rc = unsafe {
            proc_pid_rusage(
                pid as i32,
                RUSAGE_INFO_V4,
                (&mut buf as *mut RusageInfoV4).cast(),
            )
        };
        (rc == 0).then_some(buf)
    }

    fn to_mb(bytes: u64) -> f64 {
        bytes as f64 / (1024.0 * 1024.0)
    }

    pub fn read_rss_mb(pid: u32) -> Option<f64> {
        let r = info(pid)?;
        let bytes = if r.ri_phys_footprint > 0 {
            r.ri_phys_footprint
        } else {
            r.ri_resident_size
        };
        Some(to_mb(bytes))
    }

    pub fn peak_rss_mb(pid: u32) -> Option<f64> {
        let r = info(pid)?;
        Some(to_mb(r.ri_lifetime_max_phys_footprint))
    }

    pub fn read_cpu_us(pid: u32) -> Option<u64> {
        let r = info(pid)?;
        let mut tb = MachTimebaseInfo::default();
        unsafe { mach_timebase_info(&mut tb) };
        let denom = tb.denom.max(1) as u128;
        let numer = tb.numer.max(1) as u128;
        let ns = ((r.ri_user_time as u128 + r.ri_system_time as u128) * numer) / denom;
        Some((ns / 1_000) as u64)
    }

    pub fn read_threads(pid: u32) -> Option<usize> {
        let mut buf = ProcTaskInfo::default();
        let size = std::mem::size_of::<ProcTaskInfo>() as i32;
        let rc = unsafe {
            proc_pidinfo(
                pid as i32,
                PROC_PIDTASKINFO,
                0,
                (&mut buf as *mut ProcTaskInfo).cast(),
                size,
            )
        };
        (rc >= size && buf.pti_threadnum >= 0).then_some(buf.pti_threadnum as usize)
    }

    pub fn read_fd_count(pid: u32) -> Option<usize> {
        let bytes =
            unsafe { proc_pidinfo(pid as i32, PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0) };
        (bytes >= 0).then_some(bytes as usize / PROC_FDINFO_SIZE)
    }

    pub fn read_total_mem_gb() -> f64 {
        let mut bytes: u64 = 0;
        let mut len = std::mem::size_of::<u64>();
        let rc = unsafe {
            sysctlbyname(
                c"hw.memsize".as_ptr(),
                (&mut bytes as *mut u64).cast(),
                &mut len,
                std::ptr::null(),
                0,
            )
        };
        if rc == 0 {
            bytes as f64 / (1024.0 * 1024.0 * 1024.0)
        } else {
            0.0
        }
    }
}

#[cfg(target_os = "macos")]
fn read_total_mem_gb() -> f64 {
    macos::read_total_mem_gb()
}

#[cfg(target_os = "macos")]
pub(crate) fn read_rss_mb(pid: u32) -> Option<f64> {
    macos::read_rss_mb(pid)
}

#[cfg(target_os = "macos")]
pub(crate) fn read_cpu_ticks(pid: u32) -> Option<u64> {
    macos::read_cpu_us(pid)
}

#[cfg(target_os = "macos")]
pub(crate) fn ticks_per_sec() -> f64 {
    1_000_000.0
}

#[cfg(target_os = "macos")]
pub(crate) fn read_peak_rss_mb(pid: u32) -> Option<f64> {
    macos::peak_rss_mb(pid)
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub(crate) fn read_rss_mb(_pid: u32) -> Option<f64> {
    None
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub(crate) fn read_cpu_ticks(_pid: u32) -> Option<u64> {
    None
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub(crate) fn ticks_per_sec() -> f64 {
    1000.0
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub(crate) fn read_peak_rss_mb(_pid: u32) -> Option<f64> {
    None
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn read_total_mem_gb() -> f64 {
    0.0
}

#[cfg(target_os = "windows")]
pub(crate) fn read_threads(pid: u32) -> Option<usize> {
    win32::read_thread_count(pid)
}

#[cfg(target_os = "windows")]
pub(crate) fn read_fd_count(pid: u32) -> Option<usize> {
    win32::read_handle_count(pid)
}

#[cfg(target_os = "macos")]
pub(crate) fn read_threads(pid: u32) -> Option<usize> {
    macos::read_threads(pid)
}

#[cfg(target_os = "macos")]
pub(crate) fn read_fd_count(pid: u32) -> Option<usize> {
    macos::read_fd_count(pid)
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub(crate) fn read_threads(_pid: u32) -> Option<usize> {
    None
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub(crate) fn read_fd_count(_pid: u32) -> Option<usize> {
    None
}

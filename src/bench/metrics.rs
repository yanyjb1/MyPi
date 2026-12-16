// Benchmark metrics, percentiles, cross-platform per-PID RSS/CPU sampling, and report formatting.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use unicode_width::UnicodeWidthStr;

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct LatencyStats {
    pub samples: usize,
    pub p80_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    pub over_200ms: usize,
}

impl LatencyStats {
    pub fn from_micros(mut values: Vec<u64>) -> Self {
        if values.is_empty() {
            return Self::default();
        }
        values.sort_unstable();
        let n = values.len();
        let at = |pct: f64| -> f64 {
            let idx = ((n as f64 - 1.0) * pct).round() as usize;
            values[idx.min(n - 1)] as f64 / 1000.0
        };
        let over_200ms = values.iter().filter(|&&us| us > 200_000).count();
        Self {
            samples: n,
            p80_ms: at(0.80),
            p99_ms: at(0.99),
            max_ms: values[n - 1] as f64 / 1000.0,
            over_200ms,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct ProcStats {
    pub samples: usize,
    pub rss_avg_mb: f64,
    pub rss_peak_mb: f64,
    pub cpu_avg_pct: f64,
    pub cpu_peak_pct: f64,
    pub cpu_total_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct StageReport {
    pub milestone: usize,
    pub sessions_active: usize,
    pub resume_first_frame: LatencyStats,
    pub scroll_frames: LatencyStats,
}

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct HostInfo {
    pub cpu_cores: usize,
    pub mem_gb: f64,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct BenchReport {
    pub mode: String,
    pub platform: String,
    pub host: HostInfo,
    pub cold_start_with_server_ms: f64,
    pub cold_start_warm_server_ms: f64,
    pub total_http_requests: u64,
    pub wall_secs: f64,
    pub server_proc: ProcStats,
    pub tui_proc: ProcStats,
    pub server_cpu_ms_per_req: f64,
    pub server_daily_cpu_pct: f64,
    pub tui_cpu_ms_per_req: f64,
    pub tui_scroll_60fps_cpu_pct: f64,
    pub server_idle_cpu_pct: f64,
    pub tui_idle_cpu_pct: f64,
    pub stages: Vec<StageReport>,
}

pub(crate) struct Sampler {
    stop: Arc<AtomicBool>,
    tui_pids: Arc<Mutex<Vec<u32>>>,
    handle: Option<std::thread::JoinHandle<(ProcStats, ProcStats)>>,
}

impl Sampler {
    pub fn start(server_pid: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let tui_pids = Arc::new(Mutex::new(Vec::new()));
        let flag = Arc::clone(&stop);
        let pids = Arc::clone(&tui_pids);
        let handle = std::thread::Builder::new()
            .name("bench-sampler".to_string())
            .spawn(move || sample_loop(flag, server_pid, pids))
            .ok();
        Self {
            stop,
            tui_pids,
            handle,
        }
    }

    pub fn register_tui(&self, pid: u32) {
        if let Ok(mut list) = self.tui_pids.lock()
            && !list.contains(&pid)
        {
            list.push(pid);
        }
    }

    pub fn unregister_tui(&self, pid: u32) {
        if let Ok(mut list) = self.tui_pids.lock() {
            list.retain(|&p| p != pid);
        }
    }

    pub fn finish(mut self) -> (ProcStats, ProcStats) {
        self.stop.store(true, Ordering::Release);
        self.handle
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_default()
    }
}

fn sample_loop(
    stop: Arc<AtomicBool>,
    server_pid: u32,
    tui_pids: Arc<Mutex<Vec<u32>>>,
) -> (ProcStats, ProcStats) {
    let mut s_rss = Vec::new();
    let mut s_cpu = Vec::new();
    let mut t_rss = Vec::new();
    let mut t_cpu = Vec::new();
    let start_s = read_cpu_ticks(server_pid);
    let mut prev_s = start_s;
    let mut prev_tui: HashMap<u32, (u64, Instant)> = HashMap::new();
    let mut prev_s_time = Instant::now();
    let mut t_cpu_total_ms = 0.0_f64;

    while !stop.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(200));
        let now = Instant::now();
        let dt_s = now.duration_since(prev_s_time).as_secs_f64().max(0.001);
        prev_s_time = now;

        if let Some(mb) = read_rss_mb(server_pid) {
            s_rss.push(mb);
        }
        let now_s = read_cpu_ticks(server_pid);
        if let (Some(a), Some(b)) = (prev_s, now_s) {
            s_cpu.push(((b.saturating_sub(a)) as f64 / ticks_per_sec() / dt_s) * 100.0);
        }
        prev_s = now_s;

        let active: Vec<u32> = tui_pids.lock().map(|v| v.clone()).unwrap_or_default();
        prev_tui.retain(|pid, _| active.contains(pid));
        for pid in active {
            if let Some(mb) = read_rss_mb(pid) {
                t_rss.push(mb);
            }
            if let Some(ticks) = read_cpu_ticks(pid) {
                if let Some((prev_ticks, prev_at)) = prev_tui.insert(pid, (ticks, now)) {
                    let delta = ticks.saturating_sub(prev_ticks) as f64;
                    let dt = now.duration_since(prev_at).as_secs_f64().max(0.001);
                    t_cpu_total_ms += (delta / ticks_per_sec()) * 1000.0;
                    t_cpu.push((delta / ticks_per_sec() / dt) * 100.0);
                }
            }
        }
    }

    let end_s = read_cpu_ticks(server_pid).or(prev_s);
    let s_cpu_total_ms = match (start_s, end_s) {
        (Some(a), Some(b)) => (b.saturating_sub(a) as f64 / ticks_per_sec()) * 1000.0,
        _ => 0.0,
    };
    (
        summarize_proc(&s_rss, &s_cpu, s_cpu_total_ms),
        summarize_proc(&t_rss, &t_cpu, t_cpu_total_ms),
    )
}

// Measure one process's cumulative CPU time in milliseconds.
pub(crate) fn process_cpu_ms(pid: u32) -> Option<f64> {
    let ticks = read_cpu_ticks(pid)?;
    Some((ticks as f64 / ticks_per_sec()) * 1000.0)
}

fn summarize_proc(rss: &[f64], cpu: &[f64], cpu_total_ms: f64) -> ProcStats {
    let avg = |v: &[f64]| {
        if v.is_empty() {
            0.0
        } else {
            v.iter().sum::<f64>() / v.len() as f64
        }
    };
    let peak = |v: &[f64]| v.iter().copied().fold(0.0_f64, f64::max);
    ProcStats {
        samples: rss.len().max(cpu.len()),
        rss_avg_mb: avg(rss),
        rss_peak_mb: peak(rss),
        cpu_avg_pct: avg(cpu),
        cpu_peak_pct: peak(cpu),
        cpu_total_ms,
    }
}

#[cfg(target_os = "linux")]
fn read_rss_mb(pid: u32) -> Option<f64> {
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

#[cfg(target_os = "linux")]
fn read_cpu_ticks(pid: u32) -> Option<u64> {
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
fn ticks_per_sec() -> f64 {
    100.0
}

#[cfg(target_os = "windows")]
mod win32 {
    use std::ffi::c_void;

    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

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

    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCounters {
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
        fn GetProcessTimes(
            handle: *mut c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn K32GetProcessMemoryInfo(
            handle: *mut c_void,
            counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    pub fn read_rss_mb(pid: u32) -> Option<f64> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle == 0 {
                return None;
            }
            let handle = handle as *mut c_void;
            let mut counters = ProcessMemoryCounters {
                cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
                ..Default::default()
            };
            let ok = K32GetProcessMemoryInfo(handle, &mut counters, counters.cb);
            CloseHandle(handle);
            (ok != 0).then(|| counters.working_set_size as f64 / (1024.0 * 1024.0))
        }
    }

    pub fn read_peak_rss_mb(pid: u32) -> Option<f64> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle == 0 {
                return None;
            }
            let handle = handle as *mut c_void;
            let mut counters = ProcessMemoryCounters {
                cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
                ..Default::default()
            };
            let ok = K32GetProcessMemoryInfo(handle, &mut counters, counters.cb);
            CloseHandle(handle);
            (ok != 0).then(|| counters.peak_working_set_size as f64 / (1024.0 * 1024.0))
        }
    }

    pub fn read_cpu_ms(pid: u32) -> Option<u64> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle == 0 {
                return None;
            }
            let handle = handle as *mut c_void;
            let (mut c, mut e, mut k, mut u) = (
                FileTime::default(),
                FileTime::default(),
                FileTime::default(),
                FileTime::default(),
            );
            let ok = GetProcessTimes(handle, &mut c, &mut e, &mut k, &mut u);
            CloseHandle(handle);
            (ok != 0).then(|| (k.as_u64() + u.as_u64()) / 10_000)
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
fn read_rss_mb(pid: u32) -> Option<f64> {
    win32::read_rss_mb(pid)
}

#[cfg(target_os = "windows")]
fn read_cpu_ticks(pid: u32) -> Option<u64> {
    win32::read_cpu_ms(pid)
}

#[cfg(target_os = "windows")]
fn ticks_per_sec() -> f64 {
    1000.0
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::c_void;

    const RUSAGE_INFO_V4: i32 = 4;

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

    pub fn read_cpu_ms(pid: u32) -> Option<u64> {
        let r = info(pid)?;
        let mut tb = MachTimebaseInfo::default();
        unsafe { mach_timebase_info(&mut tb) };
        let denom = tb.denom.max(1) as u128;
        let numer = tb.numer.max(1) as u128;
        let ns = ((r.ri_user_time as u128 + r.ri_system_time as u128) * numer) / denom;
        Some((ns / 1_000_000) as u64)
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
fn read_rss_mb(pid: u32) -> Option<f64> {
    macos::read_rss_mb(pid)
}

#[cfg(target_os = "macos")]
fn read_cpu_ticks(pid: u32) -> Option<u64> {
    macos::read_cpu_ms(pid)
}

#[cfg(target_os = "macos")]
fn ticks_per_sec() -> f64 {
    1000.0
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn read_rss_mb(_pid: u32) -> Option<f64> {
    None
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn read_cpu_ticks(_pid: u32) -> Option<u64> {
    None
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn ticks_per_sec() -> f64 {
    1000.0
}

#[cfg(target_os = "windows")]
pub(crate) fn read_peak_rss_mb(pid: u32) -> Option<f64> {
    win32::read_peak_rss_mb(pid)
}

#[cfg(target_os = "macos")]
pub(crate) fn read_peak_rss_mb(pid: u32) -> Option<f64> {
    macos::peak_rss_mb(pid)
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub(crate) fn read_peak_rss_mb(_pid: u32) -> Option<f64> {
    None
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn read_total_mem_gb() -> f64 {
    0.0
}

pub(crate) fn read_host_info() -> HostInfo {
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(0);
    let mem_gb = (read_total_mem_gb() * 10.0).round() / 10.0;
    HostInfo { cpu_cores, mem_gb }
}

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
            "- Total HTTP requests: {} (wall: {:.2} s)",
            r.total_http_requests, r.wall_secs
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
            "- Server CPU cost: {:.2} ms/req (est. daily @10s/req: {:.2}%)",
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
            "- TUI CPU cost: {:.2} ms/req (est. continuous 60fps scroll: {:.2}%)",
            r.tui_cpu_ms_per_req, r.tui_scroll_60fps_cpu_pct
        ),
    ]
}

const STAGE_HEADERS: [&str; 6] = [
    "Milestone",
    "Sessions",
    "Resume 1st p80/p99/max (ms)",
    ">200ms",
    "Scroll p80/p99/max (ms)",
    "Scroll Samples",
];

fn stage_cells(r: &BenchReport) -> Vec<Vec<String>> {
    r.stages
        .iter()
        .map(|st| {
            let rf = &st.resume_first_frame;
            let sc = &st.scroll_frames;
            vec![
                st.milestone.to_string(),
                st.sessions_active.to_string(),
                format!("{:.2} / {:.2} / {:.2}", rf.p80_ms, rf.p99_ms, rf.max_ms),
                rf.over_200ms.to_string(),
                format!("{:.2} / {:.2} / {:.2}", sc.p80_ms, sc.p99_ms, sc.max_ms),
                sc.samples.to_string(),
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

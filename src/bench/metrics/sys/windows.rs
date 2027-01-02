// Windows kernel32 probes for per-process commit memory, cycle-calibrated CPU, thread counts, and handle counts.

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
pub(crate) fn read_rss_mb(pid: u32) -> Option<f64> {
    let counters = read_memory_counters(pid)?;
    let bytes = if counters.private_usage > 0 {
        counters.private_usage
    } else {
        counters.working_set_size
    };
    Some(bytes as f64 / (1024.0 * 1024.0))
}

// Match `read_rss_mb` with peak commit charge, falling back to peak working set if unavailable.
pub(crate) fn read_peak_rss_mb(pid: u32) -> Option<f64> {
    let counters = read_memory_counters(pid)?;
    let bytes = if counters.peak_pagefile_usage > 0 {
        counters.peak_pagefile_usage
    } else {
        counters.peak_working_set_size
    };
    Some(bytes as f64 / (1024.0 * 1024.0))
}

pub(crate) fn read_fd_count(pid: u32) -> Option<usize> {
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

pub(crate) fn read_threads(pid: u32) -> Option<usize> {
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
pub(crate) fn read_cpu_ticks(pid: u32) -> Option<u64> {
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

pub(crate) fn ticks_per_sec() -> f64 {
    1_000_000.0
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

pub(super) fn read_thread_cpu_us() -> Option<u64> {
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

pub(super) fn read_total_mem_gb() -> f64 {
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

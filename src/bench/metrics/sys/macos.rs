// macOS libproc/Mach probes for per-process footprint, CPU time, thread counts, FD counts, and total memory.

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

pub(crate) fn read_rss_mb(pid: u32) -> Option<f64> {
    let r = info(pid)?;
    let bytes = if r.ri_phys_footprint > 0 {
        r.ri_phys_footprint
    } else {
        r.ri_resident_size
    };
    Some(to_mb(bytes))
}

pub(crate) fn read_peak_rss_mb(pid: u32) -> Option<f64> {
    let r = info(pid)?;
    Some(to_mb(r.ri_lifetime_max_phys_footprint))
}

pub(crate) fn read_cpu_ticks(pid: u32) -> Option<u64> {
    let r = info(pid)?;
    let mut tb = MachTimebaseInfo::default();
    unsafe { mach_timebase_info(&mut tb) };
    let denom = tb.denom.max(1) as u128;
    let numer = tb.numer.max(1) as u128;
    let ns = ((r.ri_user_time as u128 + r.ri_system_time as u128) * numer) / denom;
    Some((ns / 1_000) as u64)
}

pub(crate) fn ticks_per_sec() -> f64 {
    1_000_000.0
}

pub(crate) fn read_threads(pid: u32) -> Option<usize> {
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

pub(crate) fn read_fd_count(pid: u32) -> Option<usize> {
    let bytes =
        unsafe { proc_pidinfo(pid as i32, PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0) };
    (bytes >= 0).then_some(bytes as usize / PROC_FDINFO_SIZE)
}

pub(super) fn read_total_mem_gb() -> f64 {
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

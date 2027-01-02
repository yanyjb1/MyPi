// The heap's memory: the pages it keeps after they are freed and the per-thread pools it grows. Both are glibc's, so both are asked here.

#[cfg(all(target_os = "linux", target_env = "gnu"))]
use std::ffi::c_int;

// glibc's `mallopt` knobs for arena cap and fixed mmap threshold (disables dynamic threshold growth).
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const M_ARENA_MAX: c_int = -8;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const M_MMAP_THRESHOLD: c_int = -3;

#[cfg(all(target_os = "linux", target_env = "gnu"))]
unsafe extern "C" {
    // glibc: return the freed pages at the top of the heap to the system, keeping `pad` bytes of slack.
    fn malloc_trim(pad: usize) -> c_int;
    // glibc: set one heap parameter by its `M_*` name.
    fn mallopt(param: c_int, value: c_int) -> c_int;
}

// Cap the per-thread arenas once at start: a many-threaded process left with one pool per thread parks fragments out of reach of a trim, while too few arenas stall concurrent sessions.
pub fn tune() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        let arenas = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(2, 4));
        mallopt(M_ARENA_MAX, arenas as c_int);
        mallopt(M_MMAP_THRESHOLD, 128 * 1024);
    }
}

// Minimum gap between consecutive `malloc_trim(0)` calls so bursts cannot stall threads on repeated arena scans.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const TRIM_COOLDOWN_MS: u64 = 100;

// Hand the heap's idle pages back to the system, rate-limited so concurrent bursts do not thrash arenas and page faults.
pub fn reclaim() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        use std::sync::OnceLock;
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::time::Instant;

        static ORIGIN: OnceLock<Instant> = OnceLock::new();
        static LAST_TRIM_MS: AtomicU64 = AtomicU64::new(0);

        let origin = ORIGIN.get_or_init(Instant::now);
        let now_ms = origin.elapsed().as_millis() as u64;
        let last = LAST_TRIM_MS.load(Ordering::Relaxed);
        if last != 0 && now_ms.saturating_sub(last) < TRIM_COOLDOWN_MS {
            return;
        }
        if LAST_TRIM_MS
            .compare_exchange(last, now_ms.max(1), Ordering::AcqRel, Ordering::Relaxed)
            .is_err()
        {
            return;
        }
        unsafe {
            malloc_trim(0);
        }
    }
}

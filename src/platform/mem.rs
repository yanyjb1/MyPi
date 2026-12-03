// The heap's memory: the pages it keeps after they are freed and the per-thread pools it grows. Both are glibc's, so both are asked here.

#[cfg(all(target_os = "linux", target_env = "gnu"))]
use std::ffi::c_int;

// glibc's `mallopt` knob for how many per-thread arenas the heap may keep.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const M_ARENA_MAX: c_int = -8;

#[cfg(all(target_os = "linux", target_env = "gnu"))]
unsafe extern "C" {
    // glibc: return the freed pages at the top of the heap to the system, keeping `pad` bytes of slack.
    fn malloc_trim(pad: usize) -> c_int;
    // glibc: set one heap parameter by its `M_*` name.
    fn mallopt(param: c_int, value: c_int) -> c_int;
}

// Cap the per-thread arenas once at start: a many-threaded process left with one pool per thread parks fragments out of reach of a trim.
pub fn tune() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        mallopt(M_ARENA_MAX, 2);
    }
}

// Hand the heap's idle pages back to the system: the allocator keeps them on its own once threads free across each other, so the caller asks at the wide, low moments.
pub fn reclaim() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        malloc_trim(0);
    }
}

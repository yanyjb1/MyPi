// The process's own entropy: one counter stirred with the clock and the pid, for the ids a request carries.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

// The stream's whole state; zero means it has not been seeded yet.
static STATE: AtomicU64 = AtomicU64::new(0);

fn next() -> u64 {
    let mut state = STATE.load(Ordering::Relaxed);
    if state == 0 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos() as u64)
            .unwrap_or(0);
        state = nanos ^ u64::from(std::process::id()).rotate_left(32);
        if state == 0 {
            state = 0x2545_f491_4f6c_dd1d;
        }
    }
    state ^= state >> 12;
    state ^= state << 25;
    state ^= state >> 27;
    STATE.store(state, Ordering::Relaxed);
    state.wrapping_mul(0x2545_f491_4f6c_dd1d)
}

// 32 bits from the process generator, for non-cryptographic frame masks and handshake keys.
pub(crate) fn u32() -> u32 {
    next() as u32
}

// `n` lowercase hex digits: a uuid is 32 of them with its hyphens dropped.
pub fn hex(n: usize) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(n);
    while out.len() < n {
        let mut chunk = next();
        for _ in 0..16 {
            if out.len() == n {
                break;
            }
            out.push(char::from(DIGITS[(chunk & 0xf) as usize]));
            chunk >>= 4;
        }
    }
    out
}

// Standard hyphenated lowercase UUID v4 (`8-4-4-4-12`).
pub fn uuidv4() -> String {
    let a = next();
    let b = next();
    let hi = (a & 0xffff_ffff_ffff_0fff) | 0x0000_0000_0000_4000;
    let lo = (b & 0x3fff_ffff_ffff_ffff) | 0x8000_0000_0000_0000;
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        hi >> 32,
        (hi >> 16) & 0xffff,
        hi & 0xffff,
        lo >> 48,
        lo & 0xffff_ffff_ffff,
    )
}

// `n` decimal digits, leading zeros kept so the length is fixed.
pub fn digits(n: usize) -> String {
    let mut out = String::with_capacity(n);
    while out.len() < n {
        let mut chunk = next();
        for _ in 0..20 {
            if out.len() == n {
                break;
            }
            out.push(char::from(b'0' + (chunk % 10) as u8));
            chunk /= 10;
        }
    }
    out
}

//! mach_absolute_time helpers (CoreMIDI timestamps are host time).

use std::sync::OnceLock;

#[repr(C)]
struct MachTimebaseInfo {
    numer: u32,
    denom: u32,
}

extern "C" {
    fn mach_absolute_time() -> u64;
    fn mach_timebase_info(info: *mut MachTimebaseInfo) -> i32;
}

fn timebase() -> (u64, u64) {
    static TB: OnceLock<(u64, u64)> = OnceLock::new();
    *TB.get_or_init(|| {
        let mut i = MachTimebaseInfo { numer: 0, denom: 0 };
        unsafe { mach_timebase_info(&mut i) };
        if i.denom == 0 {
            (1, 1)
        } else {
            (i.numer as u64, i.denom as u64)
        }
    })
}

pub fn host_now() -> u64 {
    unsafe { mach_absolute_time() }
}

pub fn host_to_nanos(h: u64) -> u64 {
    let (n, d) = timebase();
    ((h as u128 * n as u128) / d as u128) as u64
}

pub fn nanos_to_host(ns: u64) -> u64 {
    let (n, d) = timebase();
    ((ns as u128 * d as u128) / n as u128) as u64
}

#[cfg(test)]
mod tests {
    #[test]
    fn roundtrip() {
        let ns = 1_234_567_890u64;
        let h = super::nanos_to_host(ns);
        assert!((super::host_to_nanos(h) as i64 - ns as i64).abs() < 100);
    }
}

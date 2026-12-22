//! `SOR_PERF_SLOW_MS`: host time of named parts of a game tick (the native
//! builders by system, the native passes), for the harness's slow-tick
//! line. Host-only: nothing here reads or writes game memory.

use std::sync::Mutex;
use std::time::{Duration, Instant};

static PARTS: Mutex<Vec<(&'static str, Duration, u32)>> = Mutex::new(Vec::new());

/// Whether parts are timed (`SOR_PERF_SLOW_MS` set).
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SOR_PERF_SLOW_MS").is_some())
}

/// Adds `d` to part `name`.
pub fn add(name: &'static str, d: Duration) {
    let mut v = PARTS.lock().unwrap_or_else(|e| e.into_inner());
    match v.iter_mut().find(|e| e.0 == name) {
        Some(e) => {
            e.1 += d;
            e.2 += 1;
        }
        None => v.push((name, d, 1)),
    }
}

/// Runs `f`, timed as part `name` when on.
pub fn time<T>(name: &'static str, f: impl FnOnce() -> T) -> T {
    if !on() {
        return f();
    }
    let t = Instant::now();
    let r = f();
    add(name, t.elapsed());
    r
}

/// The parts since the last call, slowest first, those of 0.5 ms or more:
/// ` name total ms (xN);` (empty when none).
pub fn take() -> String {
    let mut v = std::mem::take(&mut *PARTS.lock().unwrap_or_else(|e| e.into_inner()));
    v.sort_by(|a, b| b.1.cmp(&a.1));
    let mut out = String::new();
    for (name, d, n) in v.iter().filter(|e| e.1 >= Duration::from_micros(500)).take(8) {
        out += &format!(" {name} {:.1} (x{n});", d.as_secs_f64() * 1000.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_add_up_and_clear() {
        add("crowd", Duration::from_millis(3));
        add("crowd", Duration::from_millis(2));
        add("tiny", Duration::from_micros(10));
        let s = take();
        assert!(s.contains(" crowd 5.0 (x2);"), "{s}");
        assert!(!s.contains("tiny"), "{s}");
        assert!(take().is_empty());
    }
}
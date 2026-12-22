//! `SOR_PERF_SLOW_MS`: what the background threads did and when, on the
//! perf test's clock (the `t_s` of perf-frames.csv), so a late picture can
//! be matched to a controller scan, a sound device scan or a moment when
//! this process did not run at all. Prints nothing without it.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// When the perf test's clock started ([`start_clock`]).
static CLOCK: Mutex<Option<Instant>> = Mutex::new(None);
/// Work shorter than this is not worth a line.
const SHORT: Duration = Duration::from_millis(1);
/// The watcher's nap, and how late it must wake for a line.
const NAP: Duration = Duration::from_millis(2);
const LATE: Duration = Duration::from_millis(6);

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SOR_PERF_SLOW_MS").is_some())
}

/// The perf test starts recording frames now.
pub fn start_clock() {
    if !on() {
        return;
    }
    let first = CLOCK.lock().unwrap_or_else(|e| e.into_inner()).replace(Instant::now()).is_none();
    if first {
        // Wakes late when the process (or the machine) stands still.
        let _ = std::thread::Builder::new().name("stall watch".into()).spawn(|| loop {
            let t = Instant::now();
            std::thread::sleep(NAP);
            let took = t.elapsed();
            if took > NAP + LATE {
                line("a sleeping thread woke late", t, took);
            }
        });
    }
}

fn line(what: &str, start: Instant, took: Duration) {
    let clock = *CLOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(at) = clock.and_then(|c| start.checked_duration_since(c)) {
        eprintln!("background: {what} at {:.3} s took {:.1} ms", at.as_secs_f64(), took.as_secs_f64() * 1000.0);
    }
}

/// Does `f`, and says when and how long with `SOR_PERF_SLOW_MS`.
pub fn timed<R>(what: &str, f: impl FnOnce() -> R) -> R {
    if !on() {
        return f();
    }
    let t = Instant::now();
    let r = f();
    let took = t.elapsed();
    if took >= SHORT {
        line(what, t, took);
    }
    r
}

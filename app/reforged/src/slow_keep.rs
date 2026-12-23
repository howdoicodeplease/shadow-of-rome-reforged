//! The slowest game frames of normal play, kept for a bug report.
//!
//! `SOR_PERF_SLOW_MS=N` prints what each frame longer than N ms spent its
//! time on. Players do not start the game with it, so without it the same
//! watching runs with a limit of [`LIMIT_MS`] and the lines are kept here
//! instead of printed; a bug report writes the newest ones. `SOR_SLOW_KEEP=0`
//! turns it off.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// A frame longer than this is kept (a game frame is 16.7 ms).
const LIMIT_MS: u32 = 25;
/// Lines kept, and for how long they are of interest.
const LINES: usize = 60;
const AGE: Duration = Duration::from_secs(300);

/// Turns the watching on when nothing asked for it. Call before the first
/// thread starts.
pub(crate) fn init() {
    let off = std::env::var("SOR_SLOW_KEEP").is_ok_and(|v| v.trim() == "0");
    if !off && std::env::var_os("SOR_PERF_SLOW_MS").is_none() {
        std::env::set_var("SOR_SLOW_KEEP", "1");
        std::env::set_var("SOR_PERF_SLOW_MS", LIMIT_MS.to_string());
    }
}

/// Whether the lines are only kept, not printed.
pub(crate) fn quiet() -> bool {
    sor_native::slow_quiet()
}

/// The newest slow frames.
#[derive(Default)]
pub(crate) struct Kept(VecDeque<(Instant, String)>);

impl Kept {
    pub(crate) fn push(&mut self, now: Instant, line: String) {
        if self.0.len() == LINES {
            self.0.pop_front();
        }
        self.0.push_back((now, line));
    }

    /// For the bug report: the newest last, each with its age.
    pub(crate) fn lines(&self, now: Instant) -> Vec<String> {
        self.0
            .iter()
            .filter_map(|(t, l)| {
                let ago = now.saturating_duration_since(*t);
                (ago <= AGE).then(|| format!("{:.1} s ago: {l}", ago.as_secs_f64()))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_lines_are_kept_with_their_age() {
        let t0 = Instant::now();
        let mut k = Kept::default();
        for i in 0..LINES as u64 + 5 {
            k.push(t0 + Duration::from_secs(i), format!("frame {i}"));
        }
        let l = k.lines(t0 + Duration::from_secs(LINES as u64 + 5));
        assert_eq!(l.len(), LINES);
        assert_eq!(l[0], "60.0 s ago: frame 5");
        assert_eq!(l[LINES - 1], "1.0 s ago: frame 64");
        assert!(k.lines(t0 + AGE + Duration::from_secs(100)).is_empty());
    }
}

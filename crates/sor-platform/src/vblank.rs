//! The 60 Hz vertical-blank signal.
//!
//! On the PS2, `vsync_callback` (0x1e8f50) bumped a counter on every VBlank.
//! `main_loop` waited on it, and the movie / streaming thread was woken by it
//! too. In the port the frame loop calls [`VBlank::signal`] once per sim tick,
//! and other threads wait with [`VBlank::wait_after`].

use std::sync::{Condvar, Mutex};
use std::time::Duration;

#[derive(Debug, Default)]
pub struct VBlank {
    count: Mutex<u64>,
    cv: Condvar,
}

impl VBlank {
    pub fn new() -> Self {
        Self::default()
    }

    /// Raise one VBlank and wake every waiter. Returns the new count.
    pub fn signal(&self) -> u64 {
        let mut c = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *c += 1;
        let n = *c;
        drop(c);
        self.cv.notify_all();
        n
    }

    /// Current VBlank count.
    pub fn count(&self) -> u64 {
        *self.count.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Block until the count is above `seen`, or until `timeout` passes.
    /// Returns the latest count; it equals `seen` only on timeout.
    pub fn wait_after(&self, seen: u64, timeout: Duration) -> u64 {
        let guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        let (guard, _) = self
            .cv
            .wait_timeout_while(guard, timeout, |c| *c <= seen)
            .unwrap_or_else(|e| e.into_inner());
        *guard
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn waiter_sees_every_signal_count() {
        let vb = Arc::new(VBlank::new());
        let w = {
            let vb = Arc::clone(&vb);
            thread::spawn(move || {
                let mut seen = 0;
                while seen < 100 {
                    seen = vb.wait_after(seen, Duration::from_secs(5));
                }
                seen
            })
        };
        for _ in 0..100 {
            vb.signal();
        }
        assert_eq!(w.join().unwrap(), 100);
    }

    #[test]
    fn timeout_returns_unchanged() {
        let vb = VBlank::new();
        assert_eq!(vb.wait_after(0, Duration::from_millis(5)), 0);
    }
}

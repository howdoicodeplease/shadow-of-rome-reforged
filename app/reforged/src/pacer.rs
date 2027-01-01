//! Frame pacing: the frame-rate cap (`display.ini` `fps_cap`).
//!
//! The event loop asks [`Pacer::ready`] before each redraw. Far from the
//! next frame's time it gets a time to sleep until (the event loop's
//! `WaitUntil`, so input keeps flowing), close to it the pacer spins the
//! last stretch, since sleeping that close is not precise on every OS.
//! Frames are spaced from the previous frame's slot, not from when it was
//! drawn, so the average rate is exact; after a long stall (a load, the
//! window dragged) it starts again from now instead of rushing to catch up.

use std::time::{Duration, Instant};

/// The last stretch before a frame is spun instead of slept.
pub const SPIN: Duration = Duration::from_micros(1500);

#[derive(Debug, Default)]
pub struct Pacer {
    next: Option<Instant>,
    /// The cap `next` was worked out for (a new cap starts afresh).
    cap: u32,
}

impl Pacer {
    /// The time between frames at `cap` fps (`None`: no cap).
    pub fn period(cap: u32) -> Option<Duration> {
        (cap > 0).then(|| Duration::from_secs_f64(1.0 / f64::from(cap)))
    }

    /// `Ok` when a frame may be drawn now (after spinning up to [`SPIN`]);
    /// `Err(t)` to sleep until `t` first.
    pub fn ready(&mut self, cap: u32) -> Result<(), Instant> {
        let Some(_) = Self::period(cap) else {
            self.next = None;
            return Ok(());
        };
        if cap != self.cap {
            self.next = None;
            self.cap = cap;
        }
        let Some(next) = self.next else { return Ok(()) };
        let now = Instant::now();
        if now >= next {
            return Ok(());
        }
        if next - now > SPIN {
            return Err(next - SPIN);
        }
        while Instant::now() < next {
            std::thread::yield_now();
        }
        Ok(())
    }

    /// Whether a frame may be drawn now, without waiting for its time.
    pub fn due(&self, cap: u32) -> bool {
        Self::period(cap).is_none() || cap != self.cap || self.next.is_none_or(|next| Instant::now() >= next)
    }

    /// The first frame's time at `cap` that is not before `least`. `None`:
    /// no cap, or no frame yet.
    pub fn slot(&self, cap: u32, least: Instant) -> Option<Instant> {
        let p = Self::period(cap)?;
        let next = self.next.filter(|_| cap == self.cap)?;
        let k = least.saturating_duration_since(next).as_secs_f64() / p.as_secs_f64();
        Some(next + p.mul_f64(k.ceil()))
    }

    /// A frame was drawn at `now`: the next one is due one period after
    /// this one's slot, and never more than one period after `now`. Redraws
    /// that do not wait for their slot (the hidden ones of an area change)
    /// would otherwise each push it a period further: thousands of them at a
    /// 60 fps cap stood the game still for minutes.
    pub fn drawn(&mut self, cap: u32, now: Instant) {
        let Some(p) = Self::period(cap) else {
            self.next = None;
            return;
        };
        self.cap = cap;
        self.next = Some(match self.next {
            // On time, or less than a period late: keep the rhythm.
            Some(slot) if now < slot + p => (slot + p).min(now + p),
            // First frame or a stall: start from now.
            _ => now + p,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_cap_never_waits() {
        let mut p = Pacer::default();
        p.drawn(0, Instant::now());
        assert!(p.ready(0).is_ok());
        assert!(Pacer::period(0).is_none());
    }

    #[test]
    fn slots_keep_the_average_rate() {
        // Frames drawn a little late each time still land on the grid.
        let mut p = Pacer::default();
        let t0 = Instant::now();
        p.drawn(100, t0);
        let period = Duration::from_millis(10);
        let mut slot = t0 + period;
        for i in 0..50 {
            assert_eq!(p.next, Some(slot), "frame {i}");
            p.drawn(100, slot + Duration::from_micros(300));
            slot += period;
        }
    }

    #[test]
    fn slots_ahead() {
        let mut p = Pacer::default();
        let t0 = Instant::now();
        assert_eq!(p.slot(100, t0), None);
        p.drawn(100, t0);
        let ms = Duration::from_millis;
        assert_eq!(p.slot(100, t0), Some(t0 + ms(10)));
        assert_eq!(p.slot(100, t0 + ms(10)), Some(t0 + ms(10)));
        assert_eq!(p.slot(100, t0 + ms(11)), Some(t0 + ms(20)));
        assert_eq!(p.slot(0, t0), None);
    }

    #[test]
    fn stall_restarts_from_now() {
        let mut p = Pacer::default();
        let t0 = Instant::now();
        p.drawn(100, t0);
        let late = t0 + Duration::from_millis(500);
        p.drawn(100, late);
        assert_eq!(p.next, Some(late + Duration::from_millis(10)));
    }

    #[test]
    fn redraws_without_waiting_do_not_pile_up() {
        // An area change redraws thousands of times without waiting.
        let mut p = Pacer::default();
        let t0 = Instant::now();
        let mut now = t0;
        for _ in 0..7000 {
            p.drawn(60, now);
            now += Duration::from_micros(200);
        }
        let last = now - Duration::from_micros(200);
        assert_eq!(p.next, Some(last + Pacer::period(60).unwrap()));
    }

    #[test]
    fn far_from_the_slot_it_sleeps() {
        let mut p = Pacer::default();
        p.drawn(10, Instant::now());
        match p.ready(10) {
            Err(t) => assert!(t > Instant::now()),
            Ok(()) => panic!("100 ms early should sleep"),
        }
        // A spin: 1000 fps is always within SPIN.
        let mut q = Pacer::default();
        q.drawn(1000, Instant::now());
        assert!(q.ready(1000).is_ok());
    }

    #[test]
    fn due_never_waits() {
        let mut p = Pacer::default();
        assert!(p.due(0) && p.due(60));
        p.drawn(60, Instant::now());
        assert!(!p.due(60));
        assert!(p.due(0), "no cap");
        p.drawn(60, Instant::now() - Duration::from_millis(40));
        p.next = Some(Instant::now());
        assert!(p.due(60));
    }
}

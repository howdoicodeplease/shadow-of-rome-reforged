//! When the renderer's scale follows a new read-out size (`Renderer::refit`).
//!
//! A refit drops every frame buffer and makes the upscaler's feature again
//! (30-45 ms on the render thread). A size that shows up in play must last
//! `HOLD` presents first: a game that flips the size every frame must not
//! drop every buffer every frame. An area that reads out another size than
//! the one before (the cell) used to wait like that too, so its refit came
//! about 0.2 s after the load warm-up had let the game go. In the first
//! frames of an area the size is followed at once, one time per area: the
//! warm-up (`sor_native::warm`) then makes everything at the final size
//! behind the held picture.

/// Presents in a row a new size must last in play.
const HOLD: u32 = 30;
/// Real frames of a new area in which its size is followed at once.
const AREA_FRAMES: u64 = 4;

/// `SOR_READ_OUT_WAIT=1`: every new size waits (the old way).
fn always_wait() -> bool {
    static W: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *W.get_or_init(|| std::env::var("SOR_READ_OUT_WAIT").is_ok_and(|v| v.trim() == "1"))
}

/// A new read-out size and how many presents in a row it has been seen.
#[derive(Default)]
pub(crate) struct ReadOut {
    next: (u32, u32),
    count: u32,
    /// The area (`warm::area_changes`) whose size was followed at once.
    followed: u64,
}

impl ReadOut {
    /// A picture of `size` was presented while the scale fits `display`:
    /// whether the scale follows it now. `area` counts the area changes,
    /// `frames` the real frames drawn of the newest area.
    pub(crate) fn seen(&mut self, size: (u32, u32), display: (u32, u32), area: u64, frames: u64) -> bool {
        if size == display {
            self.count = 0;
            return false;
        }
        if size != self.next {
            self.next = size;
            self.count = 0;
        }
        self.count += 1;
        let new_area = (1..=AREA_FRAMES).contains(&frames) && self.followed != area && !always_wait();
        if new_area {
            self.followed = area;
        }
        let follow = new_area || self.count >= HOLD;
        if follow {
            self.count = 0;
        }
        follow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: (u32, u32) = (512, 448);
    const B: (u32, u32) = (512, 510);

    #[test]
    fn a_new_areas_size_is_followed_at_once() {
        let mut r = ReadOut::default();
        assert!(!r.seen(A, A, 1, 400));
        // The first frame may still read out the old size.
        assert!(!r.seen(A, A, 2, 1));
        assert!(r.seen(B, A, 2, 2));
        assert!(!r.seen(B, B, 2, 3));
        // The next area goes back.
        assert!(r.seen(A, B, 3, 1));
    }

    #[test]
    fn a_new_size_in_play_must_last() {
        let mut r = ReadOut::default();
        for i in 1..HOLD {
            assert!(!r.seen(B, A, 1, 400 + u64::from(i)));
        }
        assert!(r.seen(B, A, 1, 500));
    }

    /// Flipping every frame costs one refit per area, not one per frame.
    #[test]
    fn a_flipping_size_does_not_refit_every_frame() {
        let mut r = ReadOut::default();
        let (mut display, mut refits) = (A, 0);
        for i in 1..200u64 {
            let size = if i % 2 == 0 { B } else { A };
            if r.seen(size, display, 1, i) {
                display = size;
                refits += 1;
            }
        }
        assert_eq!(refits, 1);
    }
}

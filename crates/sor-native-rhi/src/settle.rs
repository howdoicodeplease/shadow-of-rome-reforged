//! Holds back making a feature bound to one picture size (a DLSS feature,
//! a Ray Reconstruction feature) until that size has lasted a few game
//! frames. Right after a load the first 3D frame is drawn at full
//! resolution and the next one at the upscaler's resolution, so the first
//! frame's features (hundreds of ms each: 971 ms for one RR feature on an
//! RTX 5080, Dec 21) were made, used once and thrown away. Until a size has
//! settled, the caller uses its stand-in (TAA, the path tracer's own
//! denoiser) for that frame.

/// Game frames in a row a size must be asked for before its feature is
/// made: `SOR_DLSS_STABLE_FRAMES` (default 2; 0 or 1 = make it at once,
/// the old way).
pub fn stable_frames() -> u64 {
    static N: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("SOR_DLSS_STABLE_FRAMES").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(2))
}

/// Sizes asked for lately, by game frame (see the module notes).
#[derive(Debug, Default)]
pub struct Settle<K> {
    /// (size, first game frame of its run, last game frame it was asked).
    seen: Vec<(K, u64, u64)>,
}

impl<K: PartialEq + Copy> Settle<K> {
    /// Game frame `tick` wants `k` and has no feature for it: whether to
    /// make it now (it has been wanted on `need` game frames in a row; a
    /// frame's in-between pictures count as that frame). A size asked for
    /// again after a gap of more than one game frame starts over.
    pub fn ready(&mut self, k: K, tick: u64, need: u64) -> bool {
        if need <= 1 {
            return true;
        }
        self.seen.retain(|e| tick <= e.2 + 2);
        match self.seen.iter_mut().find(|e| e.0 == k) {
            Some(e) => {
                e.2 = e.2.max(tick);
                e.2 + 1 >= e.1 + need
            }
            None => {
                self.seen.push((k, tick, tick));
                false
            }
        }
    }

    /// The feature for `k` was made (or exists): its count is no longer
    /// needed.
    pub fn made(&mut self, k: K) {
        self.seen.retain(|e| e.0 != k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_frame_sizes_never_settle() {
        let mut s = Settle::default();
        // Frame 10: the full-resolution first frame (and its in-betweens).
        assert!(!s.ready([3840, 4937], 10, 2));
        assert!(!s.ready([3840, 4937], 10, 2));
        // From frame 11 on: the upscaler's size.
        assert!(!s.ready([1920, 1080], 11, 2));
        assert!(s.ready([1920, 1080], 12, 2));
        s.made([1920, 1080]);
        // The full size again much later starts over.
        assert!(!s.ready([3840, 4937], 400, 2));
        // Two sizes asked for on the same frames both settle.
        assert!(!s.ready([1, 1], 500, 2) && !s.ready([2, 2], 500, 2));
        assert!(s.ready([1, 1], 501, 2) && s.ready([2, 2], 501, 2));
        // A gap of more than one frame starts over.
        assert!(!s.ready([3, 3], 600, 3));
        assert!(!s.ready([3, 3], 603, 3));
        assert!(!s.ready([3, 3], 604, 3));
        assert!(s.ready([3, 3], 605, 3));
        // 0 / 1 = at once.
        assert!(s.ready([9, 9], 1, 1) && s.ready([9, 9], 1, 0));
    }
}

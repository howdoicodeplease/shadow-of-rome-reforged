//! Player volume settings: one gain per kind of sound, set by the PC
//! settings menu and applied where the host mixes.
//!
//! These change only what reaches the speakers. Nothing the game can
//! observe (RPC replies, stream status, voice state, snapshots) depends on
//! them, so the sim stays bit-exact at any setting. At full volume (the
//! default) the mix is exactly the original one.

use std::sync::atomic::{AtomicU32, Ordering};

/// The kinds of sound with their own volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bus {
    /// Everything.
    Master = 0,
    /// Stream 0 of the game's BGM task: music.
    Music = 1,
    /// Sound effects (the Capcom sound driver: hits, steps, crowd).
    Sfx = 2,
    /// The other streams: speech (the BGM task plays voice on streams 1
    /// and 2) and arena ambience.
    Voice = 3,
    /// Movie sound (the stream player's ADPCM mode).
    Movie = 4,
}

const ONE: u32 = 0x3f80_0000; // 1.0f32
static GAINS: [AtomicU32; 5] = [
    AtomicU32::new(ONE),
    AtomicU32::new(ONE),
    AtomicU32::new(ONE),
    AtomicU32::new(ONE),
    AtomicU32::new(ONE),
];

/// Sets a bus's volume, 0.0 (silent) to 1.0 (as the game made it).
pub fn set_gain(bus: Bus, v: f32) {
    GAINS[bus as usize].store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

/// A bus's volume (master not included).
pub fn gain(bus: Bus) -> f32 {
    f32::from_bits(GAINS[bus as usize].load(Ordering::Relaxed))
}

/// Scales a sample; exact at 1.0.
#[inline]
pub fn scale(x: i32, g: f32) -> i32 {
    if g == 1.0 {
        x
    } else {
        (x as f32 * g) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_is_exact() {
        assert_eq!(scale(-12345, 1.0), -12345);
        assert_eq!(scale(1000, 0.5), 500);
        assert_eq!(scale(1000, 0.0), 0);
    }
}

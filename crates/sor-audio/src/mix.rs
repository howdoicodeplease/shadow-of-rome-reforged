//! Player volume settings: one gain per kind of sound, set by the PC
//! settings menu and applied where the host mixes.
//!
//! These change only what reaches the speakers. Nothing the game can
//! observe (RPC replies, stream status, voice state, snapshots) depends on
//! them, so the sim stays bit-exact at any setting. At full volume (the
//! default) the mix is exactly the original one.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::OnceLock;

use crate::AudioOut;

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

static BACKGROUND_MUTE: AtomicBool = AtomicBool::new(false);

/// Silences everything while the window is in the background or photo
/// mode is open (`reforged` extras); the game never sees it.
pub fn set_background_mute(on: bool) {
    BACKGROUND_MUTE.store(on, Ordering::Relaxed);
}

/// Master volume with the background mute.
pub fn master() -> f32 {
    if BACKGROUND_MUTE.load(Ordering::Relaxed) {
        0.0
    } else {
        gain(Bus::Master)
    }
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

/// Scales an f32 bus sample (the 3D path) to the integer mix's scale.
#[inline]
pub fn scale_f32(x: f32, g: f32) -> i32 {
    (x * g) as i32
}

// ---- the controller speaker ----

/// Where the arena crowd plays when the player turns the controller
/// speaker on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaker {
    /// Speakers only, as the game made it.
    Off = 0,
    /// The controller's speaker only.
    Pad = 1,
    /// Both.
    Both = 2,
}

impl Speaker {
    pub const ALL: [Speaker; 3] = [Speaker::Off, Speaker::Pad, Speaker::Both];
    fn from_u8(v: u8) -> Speaker {
        match v {
            1 => Speaker::Pad,
            2 => Speaker::Both,
            _ => Speaker::Off,
        }
    }
}

/// The sound driver's bank slot that holds the arena crowd (cheers, boos,
/// gasps). The game loads its sound banks into fixed slots; in the
/// arena, every sound `classAUDIENCE` asks for (`se_call` group 0x0c)
/// plays from slot 7 and nothing else does (headless arena run, Dec 13).
/// Outside the arena slot 7 holds other sounds, so the crowd route only
/// applies while the arena's crowd is running (see [`crowd_seen`]).
pub const CROWD_BANK: usize = 7;

static SPEAKER_MODE: AtomicU8 = AtomicU8::new(0);
static SPEAKER_GAIN: AtomicU32 = AtomicU32::new(ONE);
static SPEAKER_LIVE: AtomicBool = AtomicBool::new(false);
/// Sim ticks left in which the arena crowd counts as running.
static CROWD_TICKS: AtomicU32 = AtomicU32::new(0);
static SPEAKER_OUT: OnceLock<AudioOut> = OnceLock::new();

/// Sets the controller speaker route and its volume (0..1).
pub fn set_speaker(mode: Speaker, v: f32) {
    SPEAKER_MODE.store(mode as u8, Ordering::Relaxed);
    SPEAKER_GAIN.store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

pub fn speaker_mode() -> Speaker {
    Speaker::from_u8(SPEAKER_MODE.load(Ordering::Relaxed))
}

/// The controller's audio stream is open (a DualSense on USB) and plays
/// [`speaker_out`].
pub fn set_speaker_live(on: bool) {
    SPEAKER_LIVE.store(on, Ordering::Relaxed);
}

/// The frames for the controller speaker (48 kHz stereo).
pub fn speaker_out() -> AudioOut {
    SPEAKER_OUT.get_or_init(AudioOut::new).clone()
}

/// The arena crowd ran this frame (`classAUDIENCE::move`, called once a
/// frame only while a fight's crowd is up).
pub fn crowd_seen() {
    CROWD_TICKS.store(30, Ordering::Relaxed);
}

/// One sim tick passed. True while the crowd counts as running.
pub(crate) fn crowd_tick() -> bool {
    let n = CROWD_TICKS.load(Ordering::Relaxed);
    if n > 0 {
        CROWD_TICKS.store(n - 1, Ordering::Relaxed);
    }
    n > 0
}

/// Where crowd voices go now: None = the normal mix. Some((also in the
/// normal mix, speaker volume)).
pub(crate) fn speaker_route() -> Option<(bool, f32)> {
    if !SPEAKER_LIVE.load(Ordering::Relaxed) {
        return None;
    }
    let g = f32::from_bits(SPEAKER_GAIN.load(Ordering::Relaxed));
    match speaker_mode() {
        Speaker::Off => None,
        Speaker::Pad => Some((false, g)),
        Speaker::Both => Some((true, g)),
    }
}

pub(crate) fn speaker_live() -> bool {
    SPEAKER_LIVE.load(Ordering::Relaxed)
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

//! Ported Shadow of Rome game logic.
//!
//! Rules for everything in this crate:
//!
//! * One call to [`tick`] is one original game frame (one field, 1/60 s).
//!   The sim never sees real time or delta time: attack windows, hit-stun and
//!   AI timers are counted in ticks, exactly as in the original.
//! * No I/O, no threads, no host floats. Maths goes through `sor-ps2`.
//! * All state lives in [`World`]. No globals.
//! * Output is plain data ([`TickOutput`]) for the renderer and audio to read.
//!   Nothing outside this crate writes into the sim.
//!
//! STATUS: scaffold. The frame counter and input plumbing are real. Game
//! logic arrives function by function as it passes the oracle tests.

#![forbid(unsafe_code)]

pub mod calc;
pub mod gen;
pub mod guest;
mod hash;
pub mod port_sigs;
pub mod ports;
pub mod resume;
pub mod rt;
pub mod sdk;
pub mod vu0lib;

pub use hash::StateHasher;

/// Original simulation rate: the game updates once per field
/// (`main_loop` at 0x1e9eb0 waits on the VSync counter).
pub const TICK_HZ: u32 = 60;

/// Value of the video-mode flag (`DAT_00551402`) for 60 Hz mode. The 50 Hz
/// PAL mode (value 2) adds case-by-case timing patches that the port does
/// not use, so the port always runs with this value.
pub const VIDEO_MODE_60HZ: u8 = 1;

/// One pad as the game read it each frame (digital buttons plus analog
/// sticks). Field meanings will be filled in from the decomp's pad code.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PadState {
    /// Active-high button bits in the original pad library's layout.
    pub buttons: u16,
    /// Right X, right Y, left X, left Y; 0x80 is centred.
    pub sticks: [u8; 4],
}

impl PadState {
    pub const NEUTRAL: PadState = PadState {
        buttons: 0,
        sticks: [0x80; 4],
    };
}

/// Everything the sim consumes for one tick. Sized for two pads now; co-op
/// can grow this without touching single-player code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TickInput {
    pub pads: [PadState; 2],
}

impl Default for TickInput {
    fn default() -> Self {
        TickInput {
            pads: [PadState::NEUTRAL; 2],
        }
    }
}

/// Plain-data results of one tick.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TickOutput {
    /// Frame number this output belongs to.
    pub frame: u32,
}

/// Complete game state.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct World {
    /// Frames since boot; wraps like the original 32-bit counter would.
    pub frame: u32,
    /// `DAT_00551402`, fixed at [`VIDEO_MODE_60HZ`].
    pub video_mode: u8,
    /// Last input seen, kept for edge detection once pad logic is ported.
    pub last_input: TickInput,
}

impl Default for World {
    fn default() -> Self {
        World {
            frame: 0,
            video_mode: VIDEO_MODE_60HZ,
            last_input: TickInput::default(),
        }
    }
}

impl World {
    /// Hash of all state, compared tick by tick in replay tests.
    pub fn state_hash(&self) -> u64 {
        let mut h = StateHasher::new();
        h.u32(self.frame);
        h.u8(self.video_mode);
        for pad in &self.last_input.pads {
            h.u16(pad.buttons);
            h.bytes(&pad.sticks);
        }
        h.finish()
    }
}

/// Advance the game by exactly one original frame.
pub fn tick(world: &mut World, input: &TickInput) -> TickOutput {
    world.frame = world.frame.wrapping_add(1);
    world.last_input = *input;
    TickOutput { frame: world.frame }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_replay() {
        let inputs: Vec<TickInput> = (0..600u16)
            .map(|i| TickInput {
                pads: [
                    PadState {
                        buttons: i.wrapping_mul(2654),
                        sticks: [i as u8, 0x80, 0x80, 0x80],
                    },
                    PadState::NEUTRAL,
                ],
            })
            .collect();
        let run = || {
            let mut w = World::default();
            inputs
                .iter()
                .map(|inp| {
                    tick(&mut w, inp);
                    w.state_hash()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn starts_in_60hz_mode() {
        assert_eq!(World::default().video_mode, VIDEO_MODE_60HZ);
    }
}

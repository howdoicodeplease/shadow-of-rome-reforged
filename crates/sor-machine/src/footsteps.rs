//! Footsteps of every character, with the ground under the foot: a
//! read-only window on the game's own step dust call, for the PC ground
//! effects (dust only on loose ground, prints only in sand).
//!
//! When a foot lands, `classCHARACTER::snd_seq_call_main` asks the sound
//! attribute map what the ground is and calls `Set_foot_efc` (0x1ce450,
//! `(pos, sndatr_id, efc_type)`), which puts the game's own small dust
//! puff there (none on water, ids 5 and 6, or 255 = no attribute). The
//! ground ids are the ones `haptics` uses: 0 stone, 1 sand (arena), 2 dirt,
//! 13 gravel; see `pad::haptics::SURFACES` in the app.
//!
//! [`FootHook`] only reads (the position vector and the arguments); it
//! never writes guest memory or answers the call, so the game runs exactly
//! as without it.

use crate::hooks::{Call, CallHook, HookCx};

/// `Set_foot_efc(pos, sndatr_id, efc_type)`.
pub const SET_FOOT_EFC: u32 = 0x1ce450;

/// One foot landing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FootStep {
    /// Where (world, the game's units).
    pub pos: [f32; 3],
    /// Ground sound attribute id (`SNDATR_INFO::mId`), 255 = none.
    pub ground: u8,
    /// The game's foot effect type (0 walk, 1-3 by the character's state).
    pub kind: u8,
}

/// Where the steps go (called on the game thread, inside the call).
pub type Sink = Box<dyn FnMut(FootStep) + Send>;

pub struct FootHook {
    sink: Sink,
}

impl CallHook for FootHook {
    fn name(&self) -> &str {
        "footsteps"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![SET_FOOT_EFC]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0) as u32;
        let p = arg(0);
        // The position is often on the stack (above main RAM's first 32 MB).
        if p == 0 {
            return;
        }
        let g = cx.guest();
        let pos = [0u32, 4, 8].map(|o| f32::from_bits(g.read_u32(p + o)));
        if !pos.iter().all(|x| x.is_finite()) {
            return;
        }
        (self.sink)(FootStep { pos, ground: arg(1) as u8, kind: arg(2) as u8 });
    }
}

/// Installs the hook in `m`; every step goes to `sink`.
pub fn install(m: &mut crate::Machine, sink: Sink) {
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(FootHook { sink }));
}

//! Instant screen fades: the game's black fades and wipes (between
//! screens, menus, areas) finish at once instead of over 10-60 ticks.
//!
//! Every such fade runs through the one full-screen fade object,
//! `classFADE_TASK` at 0x503b40: `fade_out`/`fade_in` set its timer, and
//! each tick `task_move` (0x21e390) counts it down, draws the fade at the
//! matching strength and marks it finished at 0. With [`Handle`] on, a
//! black fade's timer is set to 0 before `task_move` runs, so the fade
//! finishes on its first tick (fully covered, or fully gone) and whatever
//! waited on it goes on at once. Coloured fades (flashes) are left alone.
//!
//! This changes the game's timing (screens move on sooner), so it is a
//! PC option; off (the default here) the game runs as on the PS2.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::hooks::{Call, CallHook, HookCx};

/// `classFADE_TASK::task_move`.
const TASK_MOVE: u32 = 0x21e390;
/// `classFADE_TASK::mFade_rgba`, `mFade_timer`.
const RGBA: u32 = 0xc;
const TIMER: u32 = 0x14;

/// Whether fades are instant; the host flips it.
#[derive(Clone, Default)]
pub struct Handle(Arc<AtomicBool>);

impl Handle {
    pub fn new(on: bool) -> Self {
        let h = Handle::default();
        h.set(on);
        h
    }
    pub fn set(&self, on: bool) {
        self.0.store(on, Ordering::Relaxed);
    }
    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Hooks the fade; the host turns it on and off through `shared`.
pub fn install(m: &mut crate::Machine, shared: Handle) {
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(Fades { shared, ran: 0 }));
}

struct Fades {
    shared: Handle,
    /// Ticks the current fade has run as the game has it.
    ran: u8,
}

/// Ticks a black fade runs as the game has it before it is cut short.
/// The game starts an area's fade-in a tick before it draws the area, and
/// that first drawn tick is not ready (cell to arena: every fighter's
/// additive shine pass at full, skin and blades burnt white); on the PS2
/// the fade hides it. Three ticks keep it ~90% covered; the fade ends on
/// the fourth (about 50 ms, not the game's 0.5 s).
/// `SOR_FADE_KEEP_TICKS=0`: the old way (cut on the first tick).
fn keep_ticks() -> u8 {
    static V: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_FADE_KEEP_TICKS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(3))
}

impl CallHook for Fades {
    fn name(&self) -> &str {
        "instant fades"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![TASK_MOVE]
    }

    // Online play: the count decides the tick a fade ends on, so a rewound
    // or joining game must carry it.
    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        w.u8(self.ran);
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        self.ran = r.u8()?;
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        Some(Box::new(self.ran))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(&ran) = state.downcast_ref::<u8>() {
            self.ran = ran;
        }
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if !self.shared.get() {
            return;
        }
        let Some(&this) = call.int.first() else { return };
        let this = this as u32;
        let g = cx.guest();
        // Black only: the colour's low 24 bits (r, g, b).
        if g.read_u32(this + RGBA) & 0x00ff_ffff != 0 {
            return;
        }
        if g.read_u16(this + TIMER) == 0 {
            self.ran = 0;
            return;
        }
        if self.ran < keep_ticks() {
            self.ran += 1;
            return;
        }
        g.write_u16(this + TIMER, 0);
        // Finished: the game stops moving the fade, so the next one may
        // start without a tick at 0 in between.
        self.ran = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fade_under_way_is_rewound_and_handed_over() {
        let host = Fades { shared: Handle::new(true), ran: 2 };
        let mut w = sor_platform::Writer::new();
        assert!(host.net_save(&mut w));
        let mut friend = Fades { shared: Handle::new(true), ran: 0 };
        friend.net_load(&mut sor_platform::Reader::new(&w.buf)).unwrap();
        assert_eq!(friend.ran, 2);
        let kept = friend.rewind_save().unwrap();
        friend.ran = 0;
        friend.rewind_load(&*kept);
        assert_eq!(friend.ran, 2);
    }
}

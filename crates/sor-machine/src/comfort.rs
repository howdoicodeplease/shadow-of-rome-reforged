//! Screen shake strength (F1 > Extras > Comfort): the game shakes the
//! whole picture with `classSCREEN_EFFECT::quake_on` (0x158cd0), which
//! takes the shake's size in x and y (`p1`, `p2`) and how long it lasts.
//! At 100% (the default) the hook does nothing, so the game runs exactly
//! as on the PS2. Lower sizes only move the picture less: the shake's
//! offsets feed the display position alone (`quake` 0x158bb0), nothing the
//! game logic reads.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use crate::hooks::{Call, CallHook, HookCx};

/// `classSCREEN_EFFECT::quake_on(this, dir, x, y, time)`.
const QUAKE_ON: u32 = 0x158cd0;

/// Shake strength in percent (100 = as the game).
#[derive(Clone)]
pub struct Handle(Arc<AtomicU32>);

impl Default for Handle {
    fn default() -> Self {
        Handle(Arc::new(AtomicU32::new(100)))
    }
}

impl Handle {
    pub fn set(&self, percent: u32) {
        self.0.store(percent.min(100), Ordering::Relaxed);
    }
    pub fn get(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }
}

/// Installs the hook; the host changes the strength through `shared`.
pub fn install(m: &mut crate::Machine, shared: Handle) {
    let set = m
        .hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(Shake { shared }));
}

/// A shake size scaled to `percent`.
pub fn scaled(size: u16, percent: u32) -> u16 {
    ((size as u32 * percent.min(100)) / 100) as u16
}

struct Shake {
    shared: Handle,
}

impl CallHook for Shake {
    fn name(&self) -> &str {
        "screen shake"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![QUAKE_ON]
    }

    fn before(&mut self, _cx: &mut HookCx<'_>, call: &mut Call) {
        let pct = self.shared.get();
        if pct >= 100 || call.int.len() < 4 {
            return;
        }
        for i in [2, 3] {
            call.int[i] = scaled(call.int[i] as u16, pct) as u64;
        }
    }

    fn after(&mut self, _cx: &mut HookCx<'_>, _call: &mut Call) {}
}

#[cfg(test)]
mod tests {
    #[test]
    fn scaling() {
        assert_eq!(super::scaled(0x800, 100), 0x800);
        assert_eq!(super::scaled(0x800, 50), 0x400);
        assert_eq!(super::scaled(0x800, 0), 0);
    }
}

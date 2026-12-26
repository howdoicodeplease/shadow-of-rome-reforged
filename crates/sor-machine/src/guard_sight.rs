//! Guard sight (F1 > Game > Story): how far and how wide the stealth
//! guards of Octavianus's missions see. The game tests a guard's view in
//! two places, both handed the reach and the half width by the guard's
//! AI: `classLOCKON_MAN::target_check_sight` 0x173c50 (does the guard
//! still see its target; reach in `$f12`, half width in a4) and
//! `classLOCKON_MAN::target_search_sight` 0x175590 (does it spot anyone;
//! reach in `$f12`, half width in a3). The hook scales both for guards
//! that follow the stealth rules (`mCtrl_attr` +0x714 bit 0x80), so arena
//! fights and other enemies are left alone. The "right next to it" rule
//! (closer than 250 units, a quarter turn either side) stays as the game
//! has it. Original (the default) changes nothing: the game runs bit for
//! bit as before. The mini map scales the cones it reads the same way
//! ([`scale`]), so they keep matching what the guards really see.
//!
//! While Octavianus wears a disguise ([`disguised`]) the guards see as in
//! the original: some of them first turn and look round when they see him
//! from afar, and that is the only chance to get behind them.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use crate::hooks::{Call, CallHook, HookCx};

const TARGET_CHECK_SIGHT: u32 = 0x0017_3c50;
const TARGET_SEARCH_SIGHT: u32 = 0x0017_5590;
/// `classEMNPC_CORE::mCtrl_attr`, bit 0x80: a stealth-rules guard.
const CTRL_ATTR: u32 = 0x714;

/// Whether the character work `who` is Octavianus in a disguise. A guard's
/// AI asks for the same two bytes (its parameter 218: the target's kind
/// +0x1 and +0x2) once it has spotted him: 0x10, 0x16 and 0x17 are the
/// alarm at once, 0x11 to 0x15 are weighed first (how far away, what he
/// does, what he carries).
pub fn disguised(who: u32, mut byte: impl FnMut(u32) -> u8) -> bool {
    who != 0 && who < 0x0200_0000 && byte(who + 1) == 0 && (0x11..=0x15).contains(&byte(who + 2))
}

/// How far and wide guards see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Original,
    Reduced,
    Short,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Original, Level::Reduced, Level::Short];

    /// (reach, half width) in percent of the game's.
    pub fn percent(self) -> (u32, u32) {
        match self {
            Level::Original => (100, 100),
            Level::Reduced => (75, 80),
            Level::Short => (50, 60),
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Original => "original",
            Level::Reduced => "reduced",
            Level::Short => "short",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Level::Original => "Original",
            Level::Reduced => "Reduced",
            Level::Short => "Short",
        }
    }
    pub fn parse(s: &str) -> Option<Level> {
        Level::ALL.into_iter().find(|l| l.as_str().eq_ignore_ascii_case(s.trim()))
    }
    fn from_u8(v: u8) -> Level {
        Level::ALL[(v as usize).min(2)]
    }
}

/// The level in force; F1 changes it at once.
#[derive(Clone, Default)]
pub struct Handle(Arc<AtomicU8>);

impl Handle {
    pub fn set(&self, l: Level) {
        self.0.store(l as u8, Ordering::Relaxed);
    }
    pub fn get(&self) -> Level {
        Level::from_u8(self.0.load(Ordering::Relaxed))
    }
}

/// The one the game and the mini map share.
pub fn global() -> &'static Handle {
    static H: std::sync::OnceLock<Handle> = std::sync::OnceLock::new();
    H.get_or_init(Handle::default)
}

/// A stealth guard's (reach, half width in 4096-a-turn units) as the hook
/// hands them to the game.
pub fn scale(l: Level, reach: f32, half: i32) -> (f32, i32) {
    let (r, a) = l.percent();
    if r == 100 && a == 100 {
        return (reach, half);
    }
    (reach * r as f32 / 100.0, half * a as i32 / 100)
}

/// How many sight tests the hook has scaled (logs and tests).
pub fn scaled_calls() -> u64 {
    SCALED.load(Ordering::Relaxed)
}
static SCALED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn install(m: &mut crate::Machine, shared: Handle) {
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(Sight { shared }));
}

struct Sight {
    shared: Handle,
}

impl CallHook for Sight {
    fn name(&self) -> &str {
        "guard sight"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![TARGET_CHECK_SIGHT, TARGET_SEARCH_SIGHT]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let l = self.shared.get();
        if l == Level::Original || call.float.is_empty() {
            return;
        }
        let ang = if call.addr == TARGET_CHECK_SIGHT { 4 } else { 3 };
        if call.int.len() <= ang {
            return;
        }
        let em = call.int[1] as u32;
        if em == 0 || em >= 0x0200_0000 || cx.guest().read_u32(em + CTRL_ATTR) & 0x80 == 0 {
            return;
        }
        let who = cx.guest().read_u32(crate::coop::PLAYER_SLOTS);
        if disguised(who, |a| cx.guest().read_u8(a)) {
            return;
        }
        let half = call.int[ang] as i16 as i32;
        let (r, a) = scale(l, f32::from_bits(call.float[0].to_bits()), half);
        call.float[0] = sor_ps2::Ps2F32::from_bits(r.to_bits());
        call.int[ang] = a as i16 as i64 as u64;
        SCALED.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_changes_nothing() {
        assert_eq!(scale(Level::Original, 2000.0, 384), (2000.0, 384));
        assert_eq!(scale(Level::Short, 2000.0, 384), (1000.0, 230));
        for l in Level::ALL {
            assert_eq!(Level::parse(l.as_str()), Some(l));
        }
    }

    #[test]
    fn a_disguise_is_told_from_the_plain_clothes() {
        let of = |kind: [u8; 2]| disguised(0x1000, |a| kind[(a - 0x1001) as usize]);
        assert!((0x11..=0x15).all(|k| of([0, k])));
        assert!([0x00, 0x10, 0x16, 0x17].iter().all(|&k| !of([0, k])));
        assert!(!of([1, 0x14]));
        assert!(!disguised(0, |_| 0x14));
    }
}

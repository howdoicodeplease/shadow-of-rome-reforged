//! Blood on skin (F1 > Display > "Blood on skin"): how hurt each fighter
//! is, per model instance, for the renderer's material shader (wet, dark
//! red patches that spread as life drops). Render side only: reads go
//! straight to RAM, never through the guest bus, so the game sees nothing
//! (RAM hashes identical on or off).
//!
//! Fighters: the player (`classPLAYER *` at 0x4e6e60) and the works on
//! `classWORK_MAN`'s two character lists (+4 enemies, +8 the arena's
//! gladiators and NPCs). Each is a `classCHARACTER`: `mLife_max` +0x380
//! and `mLife` +0x382 (i16; bodies stay on the list with life -1), its
//! `classMODEL` at +0x50 (the instance native model sets carry).

use std::sync::atomic::{AtomicU8, Ordering};

use crate::mem::{Ram, RAM_SIZE};

const PLAYER_PTR: u32 = 0x4e6e60;
const WORK_MAN: u32 = 0x4e69e0;
const LISTS: [u32; 2] = [WORK_MAN + 4, WORK_MAN + 8];
const LIFE_MAX: u32 = 0x380;
const LIFE: u32 = 0x382;
const MODEL: u32 = 0x50;

/// 0 = unset (read `SOR_SKIN_BLOOD`), 1 = off, 2 = on.
static ON: AtomicU8 = AtomicU8::new(0);

/// Turns the reader on or off (the renderer's setting).
pub fn set_enabled(on: bool) {
    ON.store(if on { 2 } else { 1 }, Ordering::Relaxed);
}

/// The reader is on: [`set_enabled`], else `SOR_SKIN_BLOOD` (not `0` or
/// `off`), else off.
pub fn enabled() -> bool {
    match ON.load(Ordering::Relaxed) {
        0 => {
            let on = std::env::var("SOR_SKIN_BLOOD").is_ok_and(|v| !matches!(v.trim(), "" | "0" | "off"));
            ON.store(if on { 2 } else { 1 }, Ordering::Relaxed);
            on
        }
        v => v == 2,
    }
}

fn phys(addr: u32, len: usize) -> Option<usize> {
    let a = (addr & 0x1fff_ffff) as usize;
    (a >= 0x1000 && a + len <= RAM_SIZE).then_some(a)
}

fn rd32(ram: &Ram, addr: u32) -> u32 {
    phys(addr, 4).map_or(0, |a| u32::from_le_bytes(ram.main[a..a + 4].try_into().unwrap()))
}

fn rd16(ram: &Ram, addr: u32) -> i16 {
    phys(addr, 2).map_or(0, |a| i16::from_le_bytes([ram.main[a], ram.main[a + 1]]))
}

/// How hurt a character is, 0 (unhurt) to 1 (dead or nearly).
pub fn hurt(life: i16, max: i16) -> f32 {
    if max <= 0 {
        return 0.0;
    }
    if life <= 0 {
        return 1.0;
    }
    (1.0 - f32::from(life) / f32::from(max)).clamp(0.0, 1.0)
}

/// (model instance, hurt) of every fighter with any damage.
pub fn read(ram: &Ram) -> Vec<(u32, f32)> {
    let mut chars = Vec::new();
    let pl = rd32(ram, PLAYER_PTR);
    if pl != 0 {
        chars.push(pl);
    }
    for head in LISTS {
        let mut p = rd32(ram, head);
        let mut guard = 0;
        while p != 0 && guard < 4096 {
            let w = rd32(ram, p + 4);
            if w != 0 && !chars.contains(&w) {
                chars.push(w);
            }
            p = rd32(ram, p);
            guard += 1;
        }
    }
    chars
        .into_iter()
        .filter_map(|c| {
            let h = hurt(rd16(ram, c + LIFE), rd16(ram, c + LIFE_MAX));
            (h > 0.0).then_some((c + MODEL, h))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hurt_from_life() {
        assert_eq!(hurt(100, 100), 0.0);
        assert_eq!(hurt(50, 100), 0.5);
        assert_eq!(hurt(-1, 100), 1.0);
        assert_eq!(hurt(0, 100), 1.0);
        assert_eq!(hurt(10, 0), 0.0);
        assert_eq!(hurt(300, 100), 0.0);
    }
}

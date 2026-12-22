//! Which areas can come next from where the game stands now, most likely
//! first, so the PC can read them ahead of an area change (the app's
//! `area_ahead`).
//!
//! Read only (host side): RAM is looked at directly, never through the
//! game's own reads. A wrong guess costs only some reading. The sources:
//!
//! - the area already asked for (the game is leaving),
//! - the area's live doors (`classACT_ATR`'s entries of kind 3),
//! - the jumps written in the areas' own code and in the event scripts
//!   ([`JUMPS`], read off the game's code and its event table),
//! - fights: where the result screen goes after one, and which fight comes
//!   next from a gladiator hub ([`BATTLES`], the game's result table).

use crate::Machine;

/// `Global` current area, then (+2) the next one.
const AREA_NO: usize = 0x004b_e2e8;
const NEXT_AREA: usize = 0x004b_e2ea;
const SCENE_NO: usize = 0x004b_e2e0;
/// `classACT_ATR`; its entry list at +0x3c.
const ACT_ATR: usize = 0x004e_8080;
const ACT_LIST: usize = ACT_ATR + 0x3c;
const ACT_STRIDE: usize = 0x80;
/// The result screen's exits: 10-byte rows `{i16 area, u8 door, u8 scene, ..}`.
const RESULTS: usize = 0x004a_f040;
const RESULT_ROW: usize = 10;
const RESULT_ROWS: usize = 39;

/// Areas that are not places to play (the title's own, menus).
fn real(area: u16) -> bool {
    (0x10..0xf00).contains(&area)
}

/// Jumps from an area by its own code or by an event script in it.
static JUMPS: &[(u16, &[u16])] = &[
    (0x10, &[0x11]),
    (0x11, &[0x10]),
    (0x14, &[0x81]),
    (0x15, &[0x101, 0x111, 0x70]),
    (0x1b, &[0xe4]),
    (0x1d, &[0x1e]),
    (0x25, &[0x1a]),
    (0x2d, &[0x2e]),
    (0x3a, &[0x3b]),
    (0x3b, &[0x3a]),
    (0x40, &[0x41, 0x45]),
    (0x41, &[0x42, 0x40]),
    (0x42, &[0x43, 0x41]),
    (0x43, &[0x42]),
    (0x44, &[0x4a, 0x40]),
    (0x4b, &[0xeb]),
    (0x4c, &[0xae]),
    (0x50, &[0xa0]),
    (0x52, &[0x53]),
    (0x60, &[0x61]),
    (0x61, &[0x60]),
    (0x6a, &[0x6b]),
    (0x6c, &[0x6d]),
    (0x70, &[0x20]),
    (0x7d, &[0x7e]),
    (0x80, &[0x61]),
    (0x82, &[0x61]),
    (0x8b, &[0x8c]),
    (0x93, &[0x94]),
    (0x9e, &[0x9f]),
    (0xac, &[0xa0]),
    (0xae, &[0x4c]),
    (0xb0, &[0xb7]),
    (0xc1, &[0xc2]),
    (0xc2, &[0xc4, 0xcd]),
    (0xc4, &[0xc2]),
    (0xc6, &[0xc7]),
    (0xc8, &[0xc9]),
    (0xcd, &[0xc2, 0xcf]),
    (0xcf, &[0xc5]),
    (0xda, &[0xad]),
    (0xe1, &[0xe2, 0xe3]),
    (0xe3, &[0xe1, 0xef]),
    (0xe4, &[0x1b]),
    (0xeb, &[0xec]),
    (0xec, &[0x4b]),
    (0x111, &[0x61]),
    (0x203, &[0x2f]),
];

/// Fights and their row in the result table ([`RESULTS`]), in story order.
static BATTLES: &[(u16, usize)] = &[
    (0x71, 0),
    (0x72, 1),
    (0x73, 2),
    (0x74, 3),
    (0x75, 4),
    (0x76, 5),
    (0x102, 7),
    (0x103, 8),
    (0x104, 9),
    (0x105, 10),
    (0x106, 11),
    (0x112, 19),
    (0x113, 20),
    (0x114, 21),
    (0x115, 22),
    (0x116, 23),
    (0x87, 25),
    (0x86, 26),
    (0x85, 27),
    (0x84, 28),
    (0x88, 29),
    (0x89, 30),
    (0xf0, 34),
    (0xf3, 35),
    (0xf4, 36),
    (0xf5, 37),
];

fn u8_at(ram: &[u8], a: usize) -> Option<u8> {
    ram.get(a).copied()
}

fn u16_at(ram: &[u8], a: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*ram.get(a)?, *ram.get(a + 1)?]))
}

fn u32_at(ram: &[u8], a: usize) -> Option<u32> {
    let b = ram.get(a..a + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// The area the game is in and its scene, or None while no game runs (the
/// title keeps an area number of its own).
pub fn here(m: &Machine) -> Option<(u16, u16)> {
    if !crate::transition::game_on(m) {
        return None;
    }
    let ram: &[u8] = &m.ram.main[..];
    let area = u16_at(ram, AREA_NO).filter(|&a| real(a))?;
    Some((area, u16_at(ram, SCENE_NO)?))
}

/// The areas likely to come next, most likely first, without the current
/// one; empty while no game runs.
pub fn next_areas(m: &Machine) -> Vec<u16> {
    let Some((area, scene)) = here(m) else { return Vec::new() };
    let ram: &[u8] = &m.ram.main[..];
    next_from(ram, area, scene, crate::transition::travel(m).in_area)
}

fn next_from(ram: &[u8], area: u16, scene: u16, in_area: bool) -> Vec<u16> {
    let mut out = Vec::new();
    let mut add = |a: u16| {
        if real(a) && a != area && !out.contains(&a) {
            out.push(a);
        }
    };
    // Leaving: the area asked for.
    if !in_area {
        if let Some(a) = u16_at(ram, NEXT_AREA) {
            add(a);
        }
    } else {
        // The doors: only while playing the area, when the list is its own.
        doors(ram).into_iter().for_each(&mut add);
    }
    if let Some((_, to)) = JUMPS.iter().find(|j| j.0 == area) {
        to.iter().copied().for_each(&mut add);
    }
    let result = |row: usize| Some((u16_at(ram, RESULTS + row * RESULT_ROW)?, u8_at(ram, RESULTS + row * RESULT_ROW + 3)?));
    if let Some((_, row)) = BATTLES.iter().find(|b| b.0 == area) {
        // A fight: its result leads here.
        if let Some((a, _)) = result(*row) {
            add(a);
        }
    } else {
        // A hub: the fight after the last one whose result led to this
        // scene of it, else the first whose result leads here.
        let led: Vec<(usize, u8)> = (0..RESULT_ROWS).filter_map(|r| result(r).filter(|x| x.0 == area).map(|x| (r, x.1))).collect();
        let from = led.iter().rev().find(|(_, s)| u16::from(*s) <= scene).map(|(r, _)| r + 1).or(led.first().map(|(r, _)| *r));
        if let Some(from) = from {
            BATTLES.iter().filter(|b| b.1 >= from).take(2).for_each(|b| add(b.0));
        }
    }
    out
}

/// The areas behind the live doors of the area being played.
fn doors(ram: &[u8]) -> Vec<u16> {
    let mut out = Vec::new();
    let Some(head) = u32_at(ram, ACT_LIST).map(|p| p as usize).filter(|&p| p >= 0x10_0000 && p + 4 < ram.len()) else { return out };
    let first = head + usize::from(ram[head + 1]);
    for i in 0..usize::from(ram[head + 3]) {
        let e = first + i * ACT_STRIDE;
        let (Some(kind), Some(sub), Some(to)) = (u8_at(ram, e), u8_at(ram, e + 1), u16_at(ram, e + 0xe)) else { break };
        let a = to & 0xfff;
        if kind == 3 && sub <= 7 && real(a) && !out.contains(&a) {
            out.push(a);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ram() -> Vec<u8> {
        let mut ram = vec![0u8; 32 << 20];
        for (row, area, scene) in [(0, 0x70u16, 6u8), (1, 0x78, 0), (2, 0x70, 9), (3, 0x20, 2), (4, 0x70, 12)] {
            let a = RESULTS + row * RESULT_ROW;
            ram[a..a + 2].copy_from_slice(&area.to_le_bytes());
            ram[a + 3] = scene;
        }
        ram
    }

    #[test]
    fn doors_come_first_then_jumps() {
        let mut ram = ram();
        let head = 0x100_0000usize;
        ram[ACT_LIST..ACT_LIST + 4].copy_from_slice(&(head as u32).to_le_bytes());
        ram[head + 1] = 0x10;
        ram[head + 3] = 4;
        for (i, (kind, to)) in [(3u8, 0x1045u16), (1, 0x33), (3, 0x0fff), (3, 0x41)].into_iter().enumerate() {
            let e = head + 0x10 + i * ACT_STRIDE;
            ram[e] = kind;
            ram[e + 0xe..e + 0x10].copy_from_slice(&to.to_le_bytes());
        }
        assert_eq!(next_from(&ram, 0x40, 0, true), vec![0x45, 0x41]);
        // Leaving: the area asked for, whatever the old list says.
        ram[NEXT_AREA..NEXT_AREA + 2].copy_from_slice(&0x41u16.to_le_bytes());
        assert_eq!(next_from(&ram, 0x40, 0, false), vec![0x41, 0x45]);
    }

    #[test]
    fn fights_and_hubs() {
        let ram = ram();
        assert_eq!(next_from(&ram, 0x71, 0, true), vec![0x70]);
        assert_eq!(next_from(&ram, 0x72, 0, true), vec![0x78]);
        // The hub before the first fight, after it, and later on.
        assert_eq!(next_from(&ram, 0x70, 2, true), vec![0x20, 0x71, 0x72]);
        assert_eq!(next_from(&ram, 0x70, 7, true), vec![0x20, 0x72, 0x73]);
        assert_eq!(next_from(&ram, 0x70, 9, true), vec![0x20, 0x74, 0x75]);
    }

    #[test]
    fn a_bad_list_gives_nothing() {
        let mut ram = ram();
        ram[ACT_LIST..ACT_LIST + 4].copy_from_slice(&0xffff_fff0u32.to_le_bytes());
        assert!(doors(&ram).is_empty());
        let end = (ram.len() - 8) as u32;
        ram[ACT_LIST..ACT_LIST + 4].copy_from_slice(&end.to_le_bytes());
        let l = ram.len();
        ram[l - 7] = 0x10;
        ram[l - 5] = 200;
        assert!(doors(&ram).is_empty());
    }
}

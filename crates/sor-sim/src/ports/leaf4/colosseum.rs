//! `c_colosseum`: `classCOLOSSEUM` accessors and arena control.

use sor_ps2::Ps2F32;

use super::{a32, ret, ret_u, VOID};
use crate::gen::GenPort;
use crate::guest::Guest;

/// `classCOLOSSEUM::rescue_battle_cage_flag_get` (0x36c370).
pub fn rescue_battle_cage_flag_get(g: &mut dyn Guest, this: u32) -> i32 {
    g.read_i8(this.wrapping_add(0x2c)) as i32
}

fn slot(this: u32, team: u32, off: u32) -> u32 {
    (team << 2).wrapping_add(this).wrapping_add(off)
}

/// `classCOLOSSEUM::team_battle_stone_area_get` (0x36c690).
pub fn team_battle_stone_area_get(g: &mut dyn Guest, this: u32, team: u32) -> u32 {
    g.read_u32(slot(this, team, 0x3c))
}

/// `classCOLOSSEUM::team_battle_stone_area_set` (0x36c6a0).
pub fn team_battle_stone_area_set(g: &mut dyn Guest, this: u32, team: u32, area: u32) {
    g.write_u32(slot(this, team, 0x3c), area);
}

/// `classCOLOSSEUM::team_battle_area_act_get` (0x36c6b0).
pub fn team_battle_area_act_get(g: &mut dyn Guest, this: u32, team: u32) -> u32 {
    g.read_u32(slot(this, team, 0x44))
}

/// `classCOLOSSEUM::team_battle_sub_free` (0x36c6f0): clears the team's
/// sub slot if it still holds `sub`.
pub fn team_battle_sub_free(g: &mut dyn Guest, this: u32, team: u32, sub: u32) {
    let p = slot(this, team, 0x34);
    if g.read_u32(p) == sub {
        g.write_u32(p, 0);
    }
}

/// `classCOLOSSEUM::team_battle_sub_set` (0x36c720).
pub fn team_battle_sub_set(g: &mut dyn Guest, this: u32, team: u32, sub: u32) {
    g.write_u32(slot(this, team, 0x34), sub);
}

/// `classCOLOSSEUM::end_demo_check` (0x36e150).
pub fn end_demo_check(g: &mut dyn Guest, this: u32) -> i32 {
    if g.read_u32(0x004e_a16c) & 4 != 0 {
        let b = g.read_u8(this.wrapping_add(0x24));
        if b & 0x80 != 0 {
            return (b & 0x7f) as i32;
        }
    }
    0
}

type R = (u64, Ps2F32);

pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x36c6a0,
        name: "team_battle_stone_area_set__14classCOLOSSEUMFiP25EMPLOT_INDICATE_AREA_WORK",
        run: |g, i, _| -> R {
            team_battle_stone_area_set(g, a32(i, 0), a32(i, 1), a32(i, 2));
            VOID
        },
    },
    GenPort {
        addr: 0x36c720,
        name: "team_battle_sub_set__14classCOLOSSEUMFiP14classCHARACTER",
        run: |g, i, _| -> R {
            team_battle_sub_set(g, a32(i, 0), a32(i, 1), a32(i, 2));
            VOID
        },
    },
    GenPort {
        addr: 0x36c370,
        name: "rescue_battle_cage_flag_get__14classCOLOSSEUMFv",
        run: |g, i, _| -> R { ret(rescue_battle_cage_flag_get(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x36c690,
        name: "team_battle_stone_area_get__14classCOLOSSEUMFi",
        run: |g, i, _| -> R { ret_u(team_battle_stone_area_get(g, a32(i, 0), a32(i, 1))) },
    },
    GenPort {
        addr: 0x36c6b0,
        name: "team_battle_area_act_get__14classCOLOSSEUMFi",
        run: |g, i, _| -> R { ret_u(team_battle_area_act_get(g, a32(i, 0), a32(i, 1))) },
    },
    GenPort {
        addr: 0x36c6f0,
        name: "team_battle_sub_free__14classCOLOSSEUMFiP14classCHARACTER",
        run: |g, i, _| -> R {
            team_battle_sub_free(g, a32(i, 0), a32(i, 1), a32(i, 2));
            VOID
        },
    },
    GenPort {
        addr: 0x36e150,
        name: "end_demo_check__14classCOLOSSEUMFv",
        run: |g, i, _| -> R { ret(end_demo_check(g, a32(i, 0))) },
    },
];

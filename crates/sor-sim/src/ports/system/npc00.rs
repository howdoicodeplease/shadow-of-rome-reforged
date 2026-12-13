//! Draft translations of `npc00` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `Npc00_move` at `0x219ce0` (100 bytes), from `npc00/219ce0_Npc00_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn npc00_move_219ce0(g: &mut dyn Guest, pNpc: u32) {
    let mut m = Mem::new(g);
    npc00_move_219ce0_body(&mut m, pNpc)
}

fn npc00_move_219ce0_body(m: &mut Mem<'_>, mut pNpc: u32) {
    let mut pvVar1: u32 = 0u32;
    pvVar1 = m.r_u32(pNpc.wrapping_add(0xa00));
    {
        let __t1: u32 = pvVar1;
        {
            let _ = m.call(0x237470, &[rt::sx(__t1)], &[]);
        }
    };
    let _ = {
        let __t2: u32 = pvVar1;
        let __t3: i32 = 2i32;
        (m.call(0x231510, &[rt::sx(__t2), __t3 as i64 as u64], &[]).0 as i32)
    };
    let _ = {
        let __t4: u32 = pvVar1;
        let __t5: i32 = 3i32;
        (m.call(0x231510, &[rt::sx(__t4), __t5 as i64 as u64], &[]).0 as i32)
    };
    {
        let __t6: u32 = pvVar1;
        {
            let _ = m.call(0x237430, &[rt::sx(__t6)], &[]);
        }
    };
    {
        let __t7: u32 = pNpc;
        {
            let _ = m.call(0x2560f0, &[rt::sx(__t7)], &[]);
        }
    };
    {
        let __a = pNpc.wrapping_add(0x514);
        let __v = m.r_u32(pvVar1.wrapping_add(0x69c));
        m.w_u32(__a, __v);
    }
    return;
}

pub(super) fn run_219ce0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        npc00_move_219ce0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

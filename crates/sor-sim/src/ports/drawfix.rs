//! Hand ports of game functions whose generated drafts are wrong, found while
//! getting the boot to draw.
//!
//! Each one is value-level Rust written from the original machine code; none
//! uses assembly. An entry is listed in [`PORTS`] only after `tools/port-check`
//! verified it against the original in 1,000 cases. Entries here win over the
//! generated draft at the same address.

use crate::gen::GenPort;
use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

/// Verified ports.
pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x21ec20,
        name: "entry__17classDISPLAY_LISTFPvPvUi",
        run: run_21ec20,
    },
    GenPort {
        addr: 0x12cd10,
        name: "analog_rad_dist_get",
        run: run_12cd10,
    },
];

/// `analog_rad_dist_get(pad, data, pad_no, lr, rad, dist, step)` at
/// `0x12cd10`: a tail call to `classPAD::analog_rad_dist_get` (0x12cad0)
/// with the third argument swapped for the pad's `PAD_INFO`
/// (`pad + 0x500 + 0x1fc * virtual[pad_no].Original_pad_no`). Every other
/// argument register, the float `step` included, passes through. The
/// generated draft passed only three arguments, so the player's stick
/// angle and distance were never written and the player could not move.
fn run_12cd10(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let arg = |i: usize| int.get(i).copied().unwrap_or(0);
    let pad = arg(0) as u32;
    let index = arg(2) as u32;
    let mut m = Mem::new(g);
    let no = m.r_u32(pad.wrapping_add(index.wrapping_mul(60)).wrapping_add(0xf24));
    let info = pad.wrapping_add(no.wrapping_mul(0x1fc)).wrapping_add(0x500);
    let args = [arg(0), arg(1), rt::sx(info), arg(3), arg(4), arg(5)];
    let step = float.first().copied().unwrap_or(Ps2F32::ZERO);
    m.call(0x12cad0, &args, &[step])
}

/// `classDISPLAY_LIST::entry(this, start, end, slot)` at `0x21ec20`.
///
/// Links the DMA chain `start..end` after the last chain entered in `slot`
/// (`Dma_ot_entry(last, start, end)`), then records `end` as the slot's new
/// tail at `this + 0x2a0 + slot * 4`. The generated draft passed only the
/// tail to `Dma_ot_entry`, which left every display-list chain unlinked.
fn run_21ec20(g: &mut dyn Guest, int: &[u64], _float: &[Ps2F32]) -> (u64, Ps2F32) {
    let arg = |i: usize| int.get(i).copied().unwrap_or(0);
    let this = arg(0) as u32;
    let (start, end, slot) = (arg(1), arg(2), arg(3) as u32);
    let tail = this.wrapping_add(slot.wrapping_shl(2)).wrapping_add(0x2a0);
    let mut m = Mem::new(g);
    let last = m.r_u32(tail);
    let _ = m.call(0x1e80c0, &[rt::sx(last), start, end], &[]);
    m.w_u32(tail, end as u32);
    (0, Ps2F32::ZERO)
}

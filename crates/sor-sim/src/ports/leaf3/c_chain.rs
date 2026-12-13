//! `c_chain`: `classCHAIN`, chain (rope/link) objects and their data.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classCHAIN::set_active(unsigned char, bool)` at 0x3278a0.
///
/// Sets or clears bit `index` of the 24-bit active mask held in bits
/// 8..31 of the first word.
pub fn chain_set_active(g: &mut dyn Guest, this: u32, index: u8, active: u8) {
    let s = index as u32 & 31;
    let w = g.read_u32(this);
    let high = ((w >> 8) & !(1u32 << s)) & 0xff_ffff;
    g.write_u32(this, (w & 0xff) | (high << 8));
    let w = g.read_u32(this);
    let high = ((w >> 8) | ((active as u32) << s)) & 0xff_ffff;
    g.write_u32(this, (w & 0xff) | (high << 8));
}

pub fn chain_set_active_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    chain_set_active(g, i[0] as u32, i[1] as u8, i[2] as u8);
    (0, Ps2F32::ZERO)
}

/// Replaces bit `bit` of the flag byte at +0 with `value & 1`.
fn set_flag_bit(g: &mut dyn Guest, this: u32, bit: u32, value: i32) {
    let b = g.read_u8(this);
    let v = (b & !(1u8 << bit)) | (((value as u8) & 1) << bit);
    g.write_u8(this, v);
}

/// `classCHAIN::set_state(CHAIN_STATE, int)` at 0x327920.
///
/// Sets one chain property: state 0, 2 and 3 are flag bits 2, 1 and 3 of
/// byte +0; states 1 and 4 are the halfwords at +4 and +6.
pub fn chain_set_state(g: &mut dyn Guest, this: u32, state: u8, value: i32) {
    match state {
        0 => set_flag_bit(g, this, 2, value),
        1 => g.write_u16(this.wrapping_add(4), value as u16),
        2 => set_flag_bit(g, this, 1, value),
        3 => set_flag_bit(g, this, 3, value),
        4 => g.write_u16(this.wrapping_add(6), value as u16),
        _ => {}
    }
}

pub fn chain_set_state_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    chain_set_state(g, i[0] as u32, i[1] as u8, i[2] as i32);
    (0, Ps2F32::ZERO)
}

/// `classCHAIN::get_work_size(CHAIN_HEAD*)` at 0x328020.
///
/// For a version-5 chain file, relocates its offsets into addresses once
/// (+0xc, the node table at +0x10 and each node's work table at +0x20),
/// marks it relocated (+5), and returns the work size 0x840; returns 0
/// for any other version.
pub fn chain_get_work_size(g: &mut dyn Guest, hdr: u32) -> u32 {
    if g.read_u16(hdr.wrapping_add(2)) != 5 {
        return 0;
    }
    if g.read_u8(hdr.wrapping_add(5)) == 0 {
        let c = g.read_u32(hdr.wrapping_add(12));
        g.write_u32(hdr.wrapping_add(12), hdr.wrapping_add(c));
        let mut i = 0u32;
        while i < g.read_u8(hdr.wrapping_add(4)) as u32 {
            let slot = hdr.wrapping_add(16).wrapping_add(i << 2);
            let off = g.read_u32(slot);
            g.write_u32(slot, hdr.wrapping_add(off));
            let mut j = 0u32;
            loop {
                let node = g.read_u32(slot);
                if j >= g.read_u8(node.wrapping_add(3)) as u32 {
                    break;
                }
                let w = node.wrapping_add(j << 2).wrapping_add(32);
                let off = g.read_u32(w);
                g.write_u32(w, hdr.wrapping_add(off));
                j += 1;
            }
            i += 1;
        }
        g.write_u8(hdr.wrapping_add(5), 1);
    }
    0x840
}

pub fn chain_get_work_size_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = chain_get_work_size(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

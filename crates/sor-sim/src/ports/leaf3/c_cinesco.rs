//! `c_cinesco`: cinemascope letterbox bars (`classCINESCO`).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classCINESCO::init()` at 0x2b2550.
///
/// Clears both flags and sets the bar range word to 0x7f000000.
pub fn cinesco_init(g: &mut dyn Guest, cs: u32) {
    g.write_u8(cs, 0);
    g.write_u8(cs.wrapping_add(1), 0);
    g.write_u32(cs.wrapping_add(4), 0x7f00_0000);
}

pub fn cinesco_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    cinesco_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// Guest address of the global screen-effect flag word that drives the bars
/// (bit 0x20000: bars wanted, bit 0x10000: bars active).
pub const CINESCO_FLAGS: u32 = 0x004e_a16c;

/// Bar slide length in frames.
const SLIDE_FRAMES: i16 = 64;

/// `classCINESCO::move_out()` at 0x2b22c0.
///
/// Slides the bars out. If bars are wanted again (0x20000): when still
/// active (0x10000) switch to state 1, else restart fully shown (counter 64,
/// state 2). Otherwise count down; at 0 the bars are gone: state 0 and the
/// active bit is cleared.
pub fn cinesco_move_out(g: &mut dyn Guest, cs: u32) {
    let f = g.read_u32(CINESCO_FLAGS);
    if f & 0x20000 != 0 {
        if f & 0x10000 != 0 {
            g.write_u8(cs, 1);
        } else {
            g.write_u16(cs.wrapping_add(2), SLIDE_FRAMES as u16);
            g.write_u8(cs, 2);
        }
        g.write_u8(cs.wrapping_add(1), 0);
        return;
    }
    let n = g.read_i16(cs.wrapping_add(2)).wrapping_sub(1);
    g.write_u16(cs.wrapping_add(2), n as u16);
    if g.read_i16(cs.wrapping_add(2)) > 0 {
        return;
    }
    g.write_u16(cs.wrapping_add(2), 0);
    g.write_u8(cs, 0);
    g.write_u8(cs.wrapping_add(1), 0);
    let f = g.read_u32(CINESCO_FLAGS);
    g.write_u32(CINESCO_FLAGS, f & 0xfffe_ffff);
}

pub fn cinesco_move_out_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    cinesco_move_out(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classCINESCO::move_in()` at 0x2b2360.
///
/// Slides the bars in. If bars are no longer wanted (0x20000 clear): when
/// still active go to state 3 (slide out), else reset to state 0 and clear
/// the active bit. Otherwise count up; at 64 the bars are fully in (state 2).
pub fn cinesco_move_in(g: &mut dyn Guest, cs: u32) {
    let f = g.read_u32(CINESCO_FLAGS);
    if f & 0x20000 == 0 {
        if f & 0x10000 != 0 {
            g.write_u8(cs, 3);
            g.write_u8(cs.wrapping_add(1), 0);
            return;
        }
        g.write_u16(cs.wrapping_add(2), 0);
        g.write_u8(cs, 0);
        g.write_u8(cs.wrapping_add(1), 0);
        let f = g.read_u32(CINESCO_FLAGS);
        g.write_u32(CINESCO_FLAGS, f & 0xfffe_ffff);
        return;
    }
    let n = g.read_i16(cs.wrapping_add(2)).wrapping_add(1);
    g.write_u16(cs.wrapping_add(2), n as u16);
    if g.read_i16(cs.wrapping_add(2)) < SLIDE_FRAMES {
        return;
    }
    g.write_u16(cs.wrapping_add(2), SLIDE_FRAMES as u16);
    g.write_u8(cs, 2);
    g.write_u8(cs.wrapping_add(1), 0);
}

pub fn cinesco_move_in_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    cinesco_move_in(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

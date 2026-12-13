//! `c_savedata`: `classSAVEDATA`, the save file image: career statistics and
//! the per-difficulty progress records copied to and from the live game
//! state.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Career counters: 138 words of `num:31, flag:1` at +0x1134.
const CAREER: u32 = 0x1134;
const CAREER_NUM: i32 = 138;
const NUM_MASK: u32 = 0x7fff_ffff;
const FLAG_MASK: u32 = 0x8000_0000;

/// Live game-state block (`0x4be338`): mode halves at +0/+2/+4, then the
/// progress record mirrored by the save's per-difficulty records.
const GAME: u32 = 0x4be338;
/// The player object pointer.
const PLAYER: u32 = 0x4e6e60;
/// Per-difficulty records of 136 bytes at +0xa90.
const RECORDS: u32 = 2704;
const RECORD_SIZE: u32 = 136;

/// Cap of career counter `idx`: most counters stop at 999999; play-time
/// style counters have their own limits.
fn career_cap(idx: i32) -> u32 {
    match idx {
        99 | 3 => 99_999_999,
        137 | 136 | 135 | 39 => 160_934_400,
        1 => 215_999_999,
        _ => 999_999,
    }
}

/// Adds `add` to the counter at `slot` (31-bit wrap, flag kept), clamps it
/// to `cap` and returns the result.
fn career_add(g: &mut dyn Guest, slot: u32, add: u32, cap: u32) -> i32 {
    let cur = g.read_u32(slot);
    let num = (cur & NUM_MASK).wrapping_add(add) & NUM_MASK;
    let v = (cur & FLAG_MASK) | num;
    g.write_u32(slot, v);
    if v & NUM_MASK >= cap {
        let cur = g.read_u32(slot);
        g.write_u32(slot, (cur & FLAG_MASK) | (cap & NUM_MASK));
    }
    (g.read_u32(slot) & NUM_MASK) as i32
}

/// `classSAVEDATA::gain_career(int, int)` at 0x2f1520.
///
/// Adds `value` to career counter `idx`, capped (see [`career_cap`]).
/// Returns the new count, or -1 when `idx` is out of range.
pub fn savedata_gain_career(g: &mut dyn Guest, sd: u32, idx: i32, value: i32) -> i32 {
    if idx >= CAREER_NUM {
        return -1;
    }
    let cap = career_cap(idx);
    let slot = sd.wrapping_add((idx as u32) << 2).wrapping_add(CAREER);
    career_add(g, slot, value as u32, cap)
}

pub fn savedata_gain_career_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = savedata_gain_career(g, i[0] as u32, i[1] as i32, i[2] as i32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classSAVEDATA::set_career(int, int)` at 0x2f1630.
///
/// Sets career counter `idx` to `value`: a lower value is stored directly, a
/// higher one is added as the difference (so the cap applies). A negative
/// `value` only reads the counter. Returns the count, or -1 when `idx` is
/// out of range.
pub fn savedata_set_career(g: &mut dyn Guest, sd: u32, idx: i32, value: i32) -> i32 {
    if idx >= CAREER_NUM {
        return -1;
    }
    let slot = sd.wrapping_add((idx as u32) << 2).wrapping_add(CAREER);
    if value < 0 {
        return (g.read_u32(slot) & NUM_MASK) as i32;
    }
    let cur = g.read_u32(slot);
    let num = cur & NUM_MASK;
    if num >= value as u32 {
        g.write_u32(slot, (cur & FLAG_MASK) | (value as u32 & NUM_MASK));
        return (g.read_u32(slot) & NUM_MASK) as i32;
    }
    let add = (value as u32).wrapping_sub(num);
    career_add(g, slot, add, career_cap(idx))
}

pub fn savedata_set_career_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = savedata_set_career(g, i[0] as u32, i[1] as i32, i[2] as i32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classSAVEDATA::get_career(int)` at 0x2f17c0: career counter `idx`, or -1
/// when out of range.
pub fn savedata_get_career(g: &mut dyn Guest, sd: u32, idx: i32) -> i32 {
    if idx >= CAREER_NUM {
        return -1;
    }
    let slot = sd.wrapping_add((idx as u32) << 2).wrapping_add(CAREER);
    (g.read_u32(slot) & NUM_MASK) as i32
}

pub fn savedata_get_career_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = savedata_get_career(g, i[0] as u32, i[1] as i32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// Record index for the current game mode (bits 4..7 of the first mode
/// half): modes 0 and 3 share record 0, mode 1 uses record 1, the rest 2.
fn mode_record(g: &mut dyn Guest) -> (u32, u32) {
    let mode = ((g.read_u16(GAME) >> 4) & 0xf) as u32;
    let rec = match mode {
        0 | 3 => 0,
        1 => 1,
        _ => 2,
    };
    (mode, rec)
}

/// `classSAVEDATA::Load_SaveData()` at 0x2f17f0.
///
/// Restores the live game state from the save: the mode halves, the
/// checkpoint fields, two bytes of the options block, and the progress
/// record of the current mode.
pub fn savedata_load_save_data(g: &mut dyn Guest, sd: u32) {
    for k in 0..3 {
        let v = g.read_u8(sd.wrapping_add(2664 + k));
        g.write_u16(GAME + 2 * k, v as u16);
    }
    let (_, rec) = mode_record(g);
    let r = sd.wrapping_add(rec * RECORD_SIZE);
    let v = g.read_u16(sd.wrapping_add(2668));
    g.write_u16(0x4be2e8, v);
    let v = g.read_u16(sd.wrapping_add(2668));
    g.write_u16(0x4be2ea, v);
    let v = g.read_u16(sd.wrapping_add(2670));
    g.write_u8(0x4be2f4, v as u8);
    let v = g.read_u16(sd.wrapping_add(2670));
    g.write_u8(0x4be2f5, v as u8);
    let v = g.read_u8(sd.wrapping_add(3257));
    g.write_u8(0x4be561, v);
    let v = g.read_u8(sd.wrapping_add(3261));
    g.write_u16(0x4be55a, if v == 255 { 0xffff } else { v as u16 });
    let r = r.wrapping_add(RECORDS);
    for j in 0..13 {
        let v = g.read_u16(r.wrapping_add(28 + 8 * j));
        g.write_u16(GAME + 28 + 8 * j, v);
        let v = g.read_u16(r.wrapping_add(34 + 8 * j));
        g.write_u16(GAME + 34 + 8 * j, v);
    }
    for k in 0..4 {
        let v = g.read_u16(r.wrapping_add(16 + 2 * k));
        g.write_u16(GAME + 16 + 2 * k, v);
    }
    for k in 0..4 {
        let v = g.read_u8(r.wrapping_add(24 + k));
        g.write_u8(GAME + 24 + k, v);
    }
}

pub fn savedata_load_save_data_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    savedata_load_save_data(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classSAVEDATA::Save_SaveData()` at 0x2f1a90.
///
/// Captures the live game state into the save: the player's position
/// (truncated to integers) and heading when a player exists, the mode
/// halves, the checkpoint fields, the progress record of the current mode
/// and that mode's two option bytes.
pub fn savedata_save_save_data(g: &mut dyn Guest, sd: u32) {
    let pl = g.read_u32(PLAYER);
    if pl != 0 {
        for k in 0..3 {
            let v = g.read_f32(pl.wrapping_add(144 + 4 * k)).to_i32();
            g.write_u16(sd.wrapping_add(2696 + 2 * k), v as u16);
        }
        let v = g.read_u16(pl.wrapping_add(178));
        g.write_u16(sd.wrapping_add(2702), v);
    }
    for k in 0..3 {
        let v = g.read_u16(GAME + 2 * k);
        g.write_u8(sd.wrapping_add(2664 + k), v as u8);
    }
    let v = g.read_u16(0x4be2e8);
    g.write_u16(sd.wrapping_add(2668), v);
    let v = g.read_u8(0x4be2f4);
    g.write_u16(sd.wrapping_add(2670), v as u16);
    let (_, rec) = mode_record(g);
    let r = sd.wrapping_add(rec * RECORD_SIZE);
    for k in 0..3 {
        let v = g.read_u16(GAME + 2 * k);
        g.write_u16(r.wrapping_add(RECORDS + 2 * k), v);
    }
    let v = g.read_u64(GAME + 8);
    g.write_u64(r.wrapping_add(2712), v);
    for k in 0..4 {
        let v = g.read_u16(GAME + 16 + 2 * k);
        g.write_u16(r.wrapping_add(2720 + 2 * k), v);
    }
    for k in 0..4 {
        let v = g.read_u8(GAME + 24 + k);
        g.write_u8(r.wrapping_add(2728 + k), v);
    }
    for k in 0..26 {
        let a = g.read_u16(GAME + 28 + 4 * k);
        let b = g.read_u16(GAME + 30 + 4 * k);
        g.write_u16(r.wrapping_add(RECORDS + 28 + 4 * k), a);
        g.write_u16(r.wrapping_add(RECORDS + 30 + 4 * k), b);
    }
    let (_, rec) = mode_record(g);
    let v = g.read_u8(0x4be560 + rec);
    g.write_u8(sd.wrapping_add(3256 + rec), v);
    let (_, rec) = mode_record(g);
    let v = g.read_u8(0x4be558 + 2 * rec);
    g.write_u8(sd.wrapping_add(3260 + rec), v);
}

pub fn savedata_save_save_data_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    savedata_save_save_data(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classSAVEDATA::pl_reset_sub()` at 0x2f1f10.
///
/// Resets the progress records of the three modes plus the spare fourth:
/// clears the 64-bit field at +0x10, sets the four halves at +0x18 to 2048
/// (record 0), 512 (record 1) or 1024 (others), and clears bytes +0x20..+0x23.
pub fn savedata_pl_reset_sub(g: &mut dyn Guest, sd: u32) {
    for t in 0..4u32 {
        let r = sd.wrapping_add(t * RECORD_SIZE);
        g.write_u64(r.wrapping_add(2712), 0);
        let v: u16 = match t {
            0 => 2048,
            1 => 512,
            _ => 1024,
        };
        for k in 0..4 {
            g.write_u16(r.wrapping_add(2720 + 2 * k), v);
        }
        for k in 0..4 {
            g.write_u8(r.wrapping_add(2728 + k), 0);
        }
    }
}

pub fn savedata_pl_reset_sub_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    savedata_pl_reset_sub(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

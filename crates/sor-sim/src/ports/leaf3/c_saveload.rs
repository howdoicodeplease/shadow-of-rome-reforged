//! `c_saveload`: memory-card save/load (`classSAVELOAD`).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classSAVELOAD::icon_adr_set(unsigned char*, int)` at 0x33f330.
///
/// Appends a save icon: stores its address in slot `[+0x4a]` of the table at
/// +0x30 and its size in the table at +0x3c, then bumps the count byte +0x4a.
pub fn saveload_icon_adr_set(g: &mut dyn Guest, sl: u32, ptr: u32, size: i32) {
    let n = g.read_u8(sl.wrapping_add(74)) as u32;
    g.write_u32((n << 2).wrapping_add(sl).wrapping_add(48), ptr);
    let n = g.read_u8(sl.wrapping_add(74)) as u32;
    g.write_u32((n << 2).wrapping_add(sl).wrapping_add(60), size as u32);
    let n = g.read_u8(sl.wrapping_add(74));
    g.write_u8(sl.wrapping_add(74), n.wrapping_add(1));
}

pub fn saveload_icon_adr_set_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    saveload_icon_adr_set(g, i[0] as u32, i[1] as u32, i[2] as i32);
    (0, Ps2F32::ZERO)
}

/// Guest address of the memory-card port table (116-byte entries: status
/// +0x0, result +0x8).
pub const MC_PORT_INFO: u32 = 0x004b_e7d8;

/// `classSAVELOAD::result_error_check()` at 0x33f360.
///
/// Checks the last memory-card result of the current port (+0x7). A port
/// whose status is not 2 counts as result -5 (no card). Result -1 (busy)
/// and non-negative results return 0. Other errors reset sub-steps 2..4,
/// set the error flag (+0xa), choose a message number (+0x14) and return
/// -1: 7 for unformatted/no-card while +0x12 is set, 1 for results below
/// -10, else by code (-2: 2 or 4 in mode 1, -3: 6 or 4, -4: 3, -5: 1, -6: 5).
pub fn saveload_result_error_check(g: &mut dyn Guest, sl: u32) -> i32 {
    let port = g.read_i8(sl.wrapping_add(7)) as i32 as u32;
    let entry = MC_PORT_INFO.wrapping_add(port.wrapping_mul(116));
    let status = g.read_i32(entry);
    let mut result = g.read_i32(entry.wrapping_add(8));
    if status != 2 {
        result = -5;
    }
    if result == -1 || result >= 0 {
        return 0;
    }
    g.write_u8(sl.wrapping_add(4), 0);
    g.write_u8(sl.wrapping_add(3), 0);
    g.write_u8(sl.wrapping_add(2), 0);
    g.write_u8(sl.wrapping_add(10), 1);
    let mess = sl.wrapping_add(20);
    if g.read_i16(sl.wrapping_add(18)) != 0 && (result < -10 || result == -5) {
        g.write_u16(mess, 7);
        return -1;
    }
    if result < -10 {
        g.write_u16(mess, 1);
        return -1;
    }
    let no = match result {
        -2 => Some(if g.read_u8(sl.wrapping_add(6)) == 1 {
            4
        } else {
            2
        }),
        -3 => Some(if g.read_u8(sl.wrapping_add(6)) == 1 {
            4
        } else {
            6
        }),
        -4 => Some(3),
        -5 => Some(1),
        -6 => Some(5),
        _ => None,
    };
    if let Some(no) = no {
        g.write_u16(mess, no);
    }
    -1
}

pub fn saveload_result_error_check_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = saveload_result_error_check(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// Flags an error on the save/load screen: clears sub-steps 2..4, sets the
/// error flag (+0xa) and message number `code` (+0x14).
fn saveload_set_error(g: &mut dyn Guest, sl: u32, code: u16) {
    g.write_u8(sl.wrapping_add(4), 0);
    g.write_u8(sl.wrapping_add(3), 0);
    g.write_u8(sl.wrapping_add(2), 0);
    g.write_u8(sl.wrapping_add(10), 1);
    g.write_u16(sl.wrapping_add(20), code);
}

/// `classSAVELOAD::boot_error_check()` at 0x344dd0.
///
/// Checks the boot-time card flags of both slots (+0xc, +0xd) in priority
/// order: bit 2 (message 4) or bit 1 (message 2) per slot, then bit 4
/// (message 6), then bit 3 (message 5), recording the slot in +0x7; finally
/// bit 0 on either slot gives message 1 without a slot. Returns 1 on the
/// first error found, else 0.
pub fn saveload_boot_error_check(g: &mut dyn Guest, sl: u32) -> i32 {
    for no in 0..2u8 {
        let f = g.read_u8(sl.wrapping_add(12 + no as u32));
        if f & 4 != 0 {
            g.write_u8(sl.wrapping_add(7), no);
            saveload_set_error(g, sl, 4);
            return 1;
        }
        if f & 2 != 0 {
            g.write_u8(sl.wrapping_add(7), no);
            saveload_set_error(g, sl, 2);
            return 1;
        }
    }
    for (bit, code) in [(0x10u8, 6u16), (8, 5)] {
        for no in 0..2u8 {
            if g.read_u8(sl.wrapping_add(12 + no as u32)) & bit != 0 {
                g.write_u8(sl.wrapping_add(7), no);
                saveload_set_error(g, sl, code);
                return 1;
            }
        }
    }
    for no in 0..2u32 {
        if g.read_u8(sl.wrapping_add(12 + no)) & 1 != 0 {
            saveload_set_error(g, sl, 1);
            return 1;
        }
    }
    0
}

pub fn saveload_boot_error_check_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = saveload_boot_error_check(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// Guest address of the live game configuration (`Configdata`).
pub const CONFIGDATA: u32 = 0x0055_1400;
/// Guest address of the live system record (play records, options).
pub const SYSTEM_RECORD: u32 = 0x0055_1a20;

/// Copies `n` words from `src` to `dst`, each loaded then stored.
fn copy_words(g: &mut dyn Guest, dst: u32, src: u32, n: u32) {
    for k in 0..n {
        let v = g.read_u32(src.wrapping_add(k * 4));
        g.write_u32(dst.wrapping_add(k * 4), v);
    }
}

/// Loads `N` consecutive words, then stores them (the original's grouped
/// `lwc1`/`swc1` float copies; bits move unchanged).
fn copy_group<const N: usize>(g: &mut dyn Guest, dst: u32, src: u32) {
    let mut v = [0u32; N];
    for (k, w) in v.iter_mut().enumerate() {
        *w = g.read_u32(src.wrapping_add(k as u32 * 4));
    }
    for (k, w) in v.iter().enumerate() {
        g.write_u32(dst.wrapping_add(k as u32 * 4), *w);
    }
}

/// `classSAVELOAD::decision_system_data()` at 0x33d080.
///
/// Adopts the loaded system data (+0x84): copies its config block over
/// `Configdata` and its record over the live system record, but keeps the
/// console-specific config bytes (version, region, frequency mode,
/// language, message type, cut limit: bytes 0, 1, 2, 4, 0xf, 0x10).
pub fn saveload_decision_system_data(g: &mut dyn Guest, sl: u32) {
    let keep = [0u32, 1, 2, 4, 15, 16];
    let mut kept = [0u8; 6];
    for (k, &off) in kept.iter_mut().zip(keep.iter()) {
        *k = g.read_u8(CONFIGDATA + off);
    }
    // Config: 20 bytes, a word, a float pair, then 192 word pairs.
    let cfg = sl.wrapping_add(0x84);
    for k in 0..20 {
        let b = g.read_u8(cfg.wrapping_add(k));
        g.write_u8(CONFIGDATA + k, b);
    }
    copy_words(g, CONFIGDATA + 0x14, cfg.wrapping_add(0x14), 1);
    copy_group::<2>(g, CONFIGDATA + 0x18, cfg.wrapping_add(0x18));
    for k in 0..192u32 {
        copy_group::<2>(g, CONFIGDATA + 0x20 + k * 8, cfg.wrapping_add(0x20 + k * 8));
    }
    // Record.
    let rec = sl.wrapping_add(0x6a4);
    copy_words(g, SYSTEM_RECORD, rec, 1);
    copy_group::<2>(g, SYSTEM_RECORD + 0x4, rec.wrapping_add(0x4));
    copy_words(g, SYSTEM_RECORD + 0xc, rec.wrapping_add(0xc), 6);
    copy_group::<3>(g, SYSTEM_RECORD + 0x24, rec.wrapping_add(0x24));
    copy_words(g, SYSTEM_RECORD + 0x30, rec.wrapping_add(0x30), 1);
    for k in 0..4u32 {
        copy_group::<4>(
            g,
            SYSTEM_RECORD + 0x34 + k * 16,
            rec.wrapping_add(0x34 + k * 16),
        );
    }
    copy_words(g, SYSTEM_RECORD + 0x74, rec.wrapping_add(0x74), 91);
    for (k, &off) in kept.iter().zip(keep.iter()) {
        g.write_u8(CONFIGDATA + off, *k);
    }
}

pub fn saveload_decision_system_data_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    saveload_decision_system_data(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// Guest address of the outgoing system save image (`SYSTEM_DATA`).
pub const SAVE_SYSTEM_DATA: u32 = 0x0055_b930;
/// Guest address of the per-stage clear-flag bytes OR-ed into the slot
/// flag (10 bytes, 48 apart).
pub const STAGE_SLOT_FLAGS: u32 = 0x0055_c160;
/// Bytes covered by the save image's checksums (`mSum` sits right after).
const SYSTEM_DATA_SUM_LEN: u32 = 0x81c;

/// `classSAVELOAD::create_system_data()` at 0x33d620.
///
/// Builds the system save image: copies `Configdata` and the live system
/// record into it, sets the slot flag byte (+0x801) from this object's
/// +0x885 OR-ed with the ten stage flag bytes and the slot number (+0x802)
/// from +0x8, then stores the byte sum (+0x81c) and word XOR (+0x820) of
/// the first 0x81c bytes.
pub fn saveload_create_system_data(g: &mut dyn Guest, sl: u32) {
    let sd = SAVE_SYSTEM_DATA;
    // Config: bytes in groups of six (loaded, then stored), the last two
    // bytes with the word at +0x14, the float pair, then 192 word pairs.
    for base in [0u32, 6, 12] {
        let mut b = [0u8; 6];
        for (k, v) in b.iter_mut().enumerate() {
            *v = g.read_u8(CONFIGDATA + base + k as u32);
        }
        for (k, v) in b.iter().enumerate() {
            g.write_u8(sd + base + k as u32, *v);
        }
    }
    let b18 = g.read_u8(CONFIGDATA + 18);
    let b19 = g.read_u8(CONFIGDATA + 19);
    let w = g.read_u32(CONFIGDATA + 0x14);
    g.write_u8(sd + 18, b18);
    g.write_u8(sd + 19, b19);
    g.write_u32(sd + 0x14, w);
    copy_group::<2>(g, sd + 0x18, CONFIGDATA + 0x18);
    for k in 0..192u32 {
        copy_group::<2>(g, sd + 0x20 + k * 8, CONFIGDATA + 0x20 + k * 8);
    }
    // Record.
    let rec = sd + 0x620;
    copy_words(g, rec, SYSTEM_RECORD, 1);
    copy_group::<2>(g, rec + 0x4, SYSTEM_RECORD + 0x4);
    copy_group::<6>(g, rec + 0xc, SYSTEM_RECORD + 0xc);
    copy_group::<3>(g, rec + 0x24, SYSTEM_RECORD + 0x24);
    copy_words(g, rec + 0x30, SYSTEM_RECORD + 0x30, 1);
    for k in 0..4u32 {
        copy_group::<4>(g, rec + 0x34 + k * 16, SYSTEM_RECORD + 0x34 + k * 16);
    }
    copy_words(g, rec + 0x74, SYSTEM_RECORD + 0x74, 91);
    // Slot flag and number.
    let f = g.read_u8(sl.wrapping_add(2181));
    g.write_u8(sd + 0x801, f);
    let mut f = g.read_u8(sd + 0x801);
    for k in 0..10u32 {
        f |= g.read_u8(STAGE_SLOT_FLAGS + k * 48);
    }
    g.write_u8(sd + 0x801, f);
    let slot = g.read_u8(sl.wrapping_add(8));
    g.write_u8(sd + 0x802, slot);
    // Checksums.
    let mut sum = 0u32;
    for k in 0..SYSTEM_DATA_SUM_LEN {
        sum = sum.wrapping_add(g.read_u8(sd + k) as u32);
    }
    g.write_u32(sd + 0x81c, sum);
    let mut x = 0u32;
    for k in 0..SYSTEM_DATA_SUM_LEN / 4 {
        x ^= g.read_u32(sd + k * 4);
    }
    g.write_u32(sd + 0x820, x);
}

pub fn saveload_create_system_data_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    saveload_create_system_data(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

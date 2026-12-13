//! Batch 4, part 0: `em22` battle thinking, `em43` checks, the `area0e1`
//! alert ladder and `classWATER_CTRL::update_mesh`.
//!
//! Not ported (they end in `jr $2` through a dispatch table):
//! 0x353d00, 0x353e20, 0x353e60, 0x353e80, 0x353ec0.

use sor_ps2::Ps2F32;

use super::{a32, ret, VOID};
use crate::gen::GenPort;
use crate::guest::Guest;

/// Shared random seed `DAT_004ec270` (`lui 0x4f; lw -0x3d90`).
const RAND_SEED: u32 = 0x004e_c270;

/// The inlined `RAND_STEP()`: rotate-left-by-one plus one, xor a constant;
/// stores the new seed and returns it.
fn rand_step(g: &mut dyn Guest) -> u32 {
    let s = g.read_u32(RAND_SEED);
    let x = (s << 1).wrapping_add(s >> 31).wrapping_add(1) ^ 0x873c_a9e5;
    g.write_u32(RAND_SEED, x);
    x
}

/// 200.0f (`lui 0x4348`).
const F_200: Ps2F32 = Ps2F32::from_bits(0x4348_0000);

// ---- c_efc1f ----

/// `Efc1f` (0x353ee0): empty effect callback.
pub fn efc1f(_g: &mut dyn Guest, _this: u32) {}

// ---- em22 ----

/// `em22_set_guard_type` (0x354410): switches the guard type between its
/// plain and weapon/status variants (1 <-> 49, 2 <-> 50) and mirrors it into
/// the guard flag.
pub fn em22_set_guard_type(g: &mut dyn Guest, this: u32) {
    let free = this.wrapping_add(0x9a0);
    let chr = g.read_u32(this.wrapping_add(0x514));
    let wep = if chr != 0 {
        g.read_u32(chr.wrapping_add(0x634))
    } else {
        0
    };
    let gt = g.read_u8(free.wrapping_add(0x20));
    match gt {
        50 => {
            let st = g.read_u64(chr.wrapping_add(0x20));
            if st & 0x8_0000_0000 == 0
                && g.read_u8(free.wrapping_add(0x36)) == 0
                && wep != 0
                && g.read_u64(wep.wrapping_add(0x18)) & 0x40_0400_0000 == 0
            {
                g.write_u8(free.wrapping_add(0x20), 2);
            }
        }
        2 => {
            if wep != 0 && g.read_u64(wep.wrapping_add(0x18)) & 0x40_0400_0000 != 0 {
                g.write_u8(free.wrapping_add(0x20), 50);
            }
            let chr = g.read_u32(this.wrapping_add(0x514));
            if g.read_u64(chr.wrapping_add(0x20)) & 0x8_0000_0000 != 0 {
                g.write_u8(free.wrapping_add(0x20), 50);
            }
        }
        49 => {
            if wep != 0 && g.read_u64(wep.wrapping_add(0x18)) & 0x0400_0000 == 0 {
                g.write_u8(free.wrapping_add(0x20), 1);
            }
        }
        1 if wep != 0
            && g.read_u64(wep.wrapping_add(0x18)) & 0x0400_0000 != 0
            && g.read_u32(this.wrapping_add(0x51c)) != 0 =>
        {
            g.write_u8(free.wrapping_add(0x20), 49);
        }
        _ => {}
    }
    let gt = g.read_u8(free.wrapping_add(0x20));
    g.write_u8(this.wrapping_add(0x4c9), gt);
}

/// `em22_no_action` (0x355ab0): always 1.
pub fn em22_no_action(_g: &mut dyn Guest, _this: u32) -> u8 {
    1
}

/// Increments a saturating byte counter (`slti < 0xff`).
fn inc_sat(g: &mut dyn Guest, a: u32) {
    let v = g.read_u8(a);
    if v < 0xff {
        g.write_u8(a, v + 1);
    }
}

/// `em22_guard_ck_sub` (0x35e520): ticks the guard counters from the
/// target's condition bits; 1 means no guard this frame.
pub fn em22_guard_ck_sub(g: &mut dyn Guest, this: u32) -> u8 {
    let free = this.wrapping_add(0x9a0);
    let t = g.read_u32(this.wrapping_add(0x514));
    if g.read_u64(t.wrapping_add(0x28)) & 0xc_0000_0000 == 0 {
        inc_sat(g, free.wrapping_add(0x3a));
    }
    let c = g.read_i8(free.wrapping_add(0x16));
    if c != 0 {
        g.write_u8(free.wrapping_add(0x16), c.wrapping_sub(1) as u8);
    }
    let t = g.read_u32(this.wrapping_add(0x514));
    if t == 0 || g.read_u8(free.wrapping_add(0x1e)) != 0 {
        return 1;
    }
    let cond = g.read_u64(t.wrapping_add(0x28));
    if cond & 0x0200_0000 != 0 {
        return 1;
    }
    if cond & 0x8000_0000 != 0 {
        g.write_u8(free.wrapping_add(0x16), 40);
        g.write_u8(free.wrapping_add(0x3a), 0);
    }
    let t = g.read_u32(this.wrapping_add(0x514));
    let cond = g.read_u64(t.wrapping_add(0x28));
    if cond & 0x4_0000_0000 != 0 {
        inc_sat(g, free.wrapping_add(0x2e));
    } else if cond & 0x4000_0000 == 0 {
        g.write_u8(free.wrapping_add(0x2e), 0);
    }
    0
}

/// Signed `x / 3` as MWCC emits it: high word of `x * 0x55555556` plus the
/// sign bit of `x`.
fn div3(x: i32) -> i32 {
    let hi = ((0x5555_5556i64 * x as i64) >> 32) as i32;
    hi.wrapping_add((x as u32 >> 31) as i32)
}

/// `em22_mode_chg_ck` (0x35e890): advances the mode byte 0 -> 1 below 2/3
/// life and 1 -> 2 below 1/3 life. Always 0.
pub fn em22_mode_chg_ck(g: &mut dyn Guest, this: u32) -> u8 {
    let mode = this.wrapping_add(0x73a);
    match g.read_u8(mode) {
        2 => {}
        1 => {
            let max = g.read_i16(this.wrapping_add(0x380)) as i32;
            let life = g.read_i16(this.wrapping_add(0x382)) as i32;
            if life < div3(max) {
                g.write_u8(mode, 2);
            }
        }
        0 if g.read_u8(this.wrapping_add(0x11)) != 0 => {
            let max = g.read_i16(this.wrapping_add(0x380)) as i32;
            let life = g.read_i16(this.wrapping_add(0x382)) as i32;
            if life < div3(max << 1) {
                g.write_u8(mode, 1);
            }
        }
        _ => {}
    }
    0
}

/// Inlined `em22_battle_mode_set`: enters battle state `no` and ticks the
/// two wait counters.
fn battle_mode_set(g: &mut dyn Guest, this: u32, no: u8) {
    g.write_u8(this.wrapping_add(0x16), no);
    g.write_u8(this.wrapping_add(0x17), 0);
    g.write_u8(this.wrapping_add(0x739), 0);
    g.write_u8(this.wrapping_add(0x4c9), 0);
    g.write_u8(this.wrapping_add(0x9cc), 0);
    g.write_u8(this.wrapping_add(0x9d5), 0);
    if g.read_i8(this.wrapping_add(0x4cd)) < 0 {
        g.write_u8(this.wrapping_add(0x4cd), 1);
    }
    for off in [0x9d8u32, 0x9d9] {
        let a = this.wrapping_add(off);
        let v = g.read_u8(a);
        if v != 0 {
            g.write_u8(a, v - 1);
        }
    }
}

/// `em22_battle_target_down` (0x35ea70): picks the next battle action
/// against a downed target (25 = finish it when close, behind and allowed;
/// otherwise wait/strafe actions chosen at random).
pub fn em22_battle_target_down(g: &mut dyn Guest, this: u32) {
    let t = g.read_u32(this.wrapping_add(0x514));
    let mut r = t != 0;
    if r && g.read_u64(t.wrapping_add(0x30)) & 8 == 0 {
        r = false;
    }
    if r {
        let tx = g.read_f32(t.wrapping_add(0x90));
        let x = g.read_f32(this.wrapping_add(0x90));
        let tz = g.read_f32(t.wrapping_add(0x98));
        let z = g.read_f32(this.wrapping_add(0x98));
        let dx = tx - x;
        let dz = tz - z;
        let dist = dz.mul_add(dz, dx * dx).sqrt();
        if !dist.ps2_le(F_200) {
            r = false;
        }
    }
    if r {
        let t = g.read_u32(this.wrapping_add(0x514));
        if g.read_i8(t.wrapping_add(0x665)) != 0
            || g.read_u64(t.wrapping_add(0x30)) & 0x1_0000_0000 == 0
        {
            r = false;
        }
    }
    if r {
        let t = g.read_u32(this.wrapping_add(0x514));
        let a = g.read_i16(this.wrapping_add(0xb2)) as i32;
        let b = g.read_i16(t.wrapping_add(0xb2)) as i32;
        let mut d = a.wrapping_sub(b);
        if d < 0 {
            d = d.wrapping_neg();
        }
        let mut dir = d as i16 as i32;
        if dir > 0x800 {
            dir = (0x1000 - dir) as i16 as i32;
        }
        let mut fd = g.read_i16(this.wrapping_add(0x9b2)) as i32;
        if fd < 0 {
            fd = -fd;
        }
        if fd < 400 && dir > 0x600 {
            match g.read_u8(this.wrapping_add(0x73a)) {
                0 => r = false,
                1 => {
                    let w = g.read_u32(this.wrapping_add(0x51c));
                    if w != 0 && g.read_u8(w.wrapping_add(2)) != 0xbc {
                        r = false;
                    }
                    if rand_step(g) % 100 < 50 {
                        r = false;
                    }
                }
                _ => {}
            }
        } else if matches!(g.read_u8(this.wrapping_add(0x73b)), 0 | 1) {
            r = false;
        }
    }
    let action: u8 = if r {
        25
    } else if g.read_u8(this.wrapping_add(0x9d8)) == 0 {
        let w = rand_step(g) % 3 + 2;
        g.write_u8(this.wrapping_add(0x9d8), w as u8);
        21
    } else if g.read_u8(this.wrapping_add(0x9d9)) == 0 {
        let a = if rand_step(g) % 100 < 50 { 38 } else { 39 };
        let w = (rand_step(g) & 3) + 3;
        g.write_u8(this.wrapping_add(0x9d9), w as u8);
        a
    } else if g.read_f32(this.wrapping_add(0x9ac)).ps2_lt(F_200) {
        if rand_step(g) % 100 < 60 {
            5
        } else {
            0
        }
    } else if rand_step(g) % 100 < 60 {
        0
    } else {
        9
    };
    battle_mode_set(g, this, action);
}

/// Byte `rand & 7` of an 8-entry battle state table.
fn table_pick(g: &mut dyn Guest, table: u32) -> u8 {
    let x = rand_step(g);
    g.read_u8(table.wrapping_add(x & 7))
}

/// Shared shape of the three `em22_battle_wepNN` thinks: enter the state
/// chosen by mode byte +0x9b4, then run the +0x9c6 re-think timer.
fn battle_wep(
    g: &mut dyn Guest,
    this: u32,
    mode0: u32,
    mode2: Option<u32>,
    timer: fn(&mut dyn Guest) -> u16,
) {
    match g.read_u8(this.wrapping_add(0x9b4)) {
        3 => battle_mode_set(g, this, 0),
        0 => {
            let no = table_pick(g, mode0);
            battle_mode_set(g, this, no);
        }
        1 => battle_mode_set(g, this, 1),
        2 => {
            let no = match mode2 {
                Some(t) => table_pick(g, t),
                None => 2,
            };
            battle_mode_set(g, this, no);
        }
        _ => {}
    }
    let tm = this.wrapping_add(0x9c6);
    let t = g.read_i16(tm);
    if t != 0 {
        g.write_u16(tm, t.wrapping_sub(1) as u16);
    } else if g.read_u8(this.wrapping_add(0x9b4)) != 0 {
        battle_mode_set(g, this, 20);
        let v = timer(g);
        g.write_u16(tm, v);
    }
}

/// `em22_battle_wep02` (0x35eec0): battle think with weapon set 2; state
/// table at 0x4b15f8, re-think timer `(rand + 3) & 1`.
pub fn em22_battle_wep02(g: &mut dyn Guest, this: u32) {
    battle_wep(g, this, 0x004b_15f8, None, |g| {
        (rand_step(g).wrapping_add(3) & 1) as u16
    });
}

/// `em22_battle_wep01` (0x35f150): battle think with weapon set 1; state
/// table at 0x4b15f0, re-think timer `rand % 3 + 3`.
pub fn em22_battle_wep01(g: &mut dyn Guest, this: u32) {
    battle_wep(g, this, 0x004b_15f0, None, |g| {
        (rand_step(g) % 3 + 3) as u16
    });
}

/// `em22_battle_wep00` (0x35f3f0): battle think with weapon set 0; state
/// tables at 0x4b15e0 (mode 0) and 0x4b15e8 (mode 2), re-think timer
/// `rand % 3 + 4`.
pub fn em22_battle_wep00(g: &mut dyn Guest, this: u32) {
    battle_wep(g, this, 0x004b_15e0, Some(0x004b_15e8), |g| {
        (rand_step(g) % 3 + 4) as u16
    });
}

/// `em22_move_emc` (0x35fcb0): empty.
pub fn em22_move_emc(_g: &mut dyn Guest, _this: u32) {}

/// `em22_emc_preset_func` (0x35fcc0): no presets; always 0.
pub fn em22_emc_preset_func(
    _g: &mut dyn Guest,
    _this: u32,
    _a: u32,
    _b: u32,
    _c: u32,
    _d: u32,
    _e: u32,
) -> i32 {
    0
}

// ---- area0e1 ----

/// `area0e1_alert_check` (0x3603c0): alert ladder 0 -> 1 -> 2; the 1 -> 2
/// step needs the enable byte at 0x552526, raises the global alert and
/// returns -1.
pub fn area0e1_alert_check(g: &mut dyn Guest, this: u32) -> i32 {
    let st = this.wrapping_add(1);
    let s = g.read_u8(st);
    match s {
        2 => 0,
        1 => {
            if g.read_u8(0x0055_2526) == 0 {
                return 0;
            }
            g.write_u8(st, s.wrapping_add(1));
            g.write_u8(0x004b_e2f8, 2);
            g.write_u8(0x004b_e2f9, 3);
            // Game flag word `DAT_004ea16c`.
            let f = g.read_u32(0x004e_a16c);
            g.write_u32(0x004e_a16c, f | 0x800);
            -1
        }
        0 => {
            g.write_u8(st, s.wrapping_add(1));
            0
        }
        _ => 0,
    }
}

// ---- c_water_ctrl ----

/// `classWATER_CTRL::update_mesh` (0x361340): rebuilds each water layer's
/// per-vertex colour (and layer 0's edge flags) from the control shapes.
pub fn update_mesh(g: &mut dyn Guest, _this: u32, pinfo: u32) {
    let pws = g.read_u32(pinfo);
    let one = Ps2F32::ONE;
    let half = Ps2F32::from_bits(0x3f00_0000);
    if g.read_i8(pws.wrapping_add(3)) == 0 {
        return;
    }
    let mut i: u32 = 0;
    loop {
        let pdst = g.read_u32(pws.wrapping_add(0x268).wrapping_add(i << 2));
        let pvert = g.read_u32(pws.wrapping_add(0x264));
        if pdst == 0 {
            return;
        }
        let mut xdiv = g.read_u16(pws.wrapping_add(0x28)) as u32;
        let base = g.read_u32(pws.wrapping_add(0x50).wrapping_add(i << 7));
        let max_x = g.read_f32(pws.wrapping_add(0xc));
        let min_x = g.read_f32(pws.wrapping_add(4));
        let rx = one / Ps2F32::from_i32(xdiv as i32);
        let zdiv = g.read_u16(pws.wrapping_add(0x2a)) as u32;
        let dx = max_x - min_x;
        let mut wz = g.read_f32(pws.wrapping_add(8));
        let max_z = g.read_f32(pws.wrapping_add(0x10));
        let ax = rx * dx;
        let rz = one / Ps2F32::from_i32(zdiv as i32);
        let wcx = half * (max_x + min_x);
        let az = rz * (max_z - wz);
        let wcz = half * (max_z + wz);
        if zdiv != 0 {
            let col = base & 0x00ff_ffff;
            let mut z: i32 = 0;
            loop {
                let mut wx = g.read_f32(pws.wrapping_add(4));
                if xdiv != 0 {
                    let mut x: i32 = 0;
                    loop {
                        let j = (x as u32).wrapping_add(z.wrapping_mul(xdiv as i32) as u32);
                        let dst = pdst.wrapping_add(j << 2);
                        g.write_u32(dst, col);
                        let flag = pvert.wrapping_add(j << 3).wrapping_add(6);
                        let left = (x == 0) as u16;
                        if i == 0 {
                            g.write_u16(flag, left);
                        }
                        let mut ps = pinfo;
                        for _ in 0..16 {
                            let t = g.read_u8(ps.wrapping_add(4));
                            let sh = ps.wrapping_add(4);
                            if t != 0 {
                                let sx = g.read_f32(sh.wrapping_add(4));
                                let sz = g.read_f32(sh.wrapping_add(8));
                                let cx = sx + wcx;
                                let cz = sz + wcz;
                                let enable = if t == 1 {
                                    let r = g.read_f32(sh.wrapping_add(0xc));
                                    let ddx = cx - wx;
                                    let ddz = cz - wz;
                                    let rr = r * r;
                                    ddz.mul_add(ddz, ddx * ddx).ps2_lt(rr)
                                } else {
                                    let w = g.read_f32(sh.wrapping_add(0x10));
                                    if wx.ps2_le(cx - w) || !wx.ps2_lt(cx + w) {
                                        false
                                    } else {
                                        let d = g.read_f32(sh.wrapping_add(0x14));
                                        !wz.ps2_le(cz - d) && wz.ps2_lt(cz + d)
                                    }
                                };
                                if enable {
                                    match g.read_u8(sh.wrapping_add(1)) {
                                        1 => g.write_u32(dst, col),
                                        0 => g.write_u32(dst, base),
                                        3 => {
                                            if i == 0 {
                                                g.write_u16(flag, 1);
                                            }
                                        }
                                        _ => {
                                            if i == 0 {
                                                g.write_u16(flag, left);
                                            }
                                        }
                                    }
                                }
                            }
                            ps = ps.wrapping_add(0x18);
                        }
                        xdiv = g.read_u16(pws.wrapping_add(0x28)) as u32;
                        x += 1;
                        wx = wx + ax;
                        if x >= xdiv as i32 {
                            break;
                        }
                    }
                }
                let zn = g.read_u16(pws.wrapping_add(0x2a)) as i32;
                z += 1;
                wz = wz + az;
                if z >= zn {
                    break;
                }
            }
        }
        let n = g.read_i8(pws.wrapping_add(3)) as i64 as u64;
        i += 1;
        if (i as u64) >= n {
            return;
        }
    }
}

// ---- em43 ----

/// `em43_parent_ck` (0x364230): first free slot bit (clear in the parent's
/// +0x19 byte) in the range for this sub type, or -1.
///
/// For sub types above 2 the original leaves the range uninitialised: the
/// start is the caller's `$a2` (`a2`) and the end the low byte of `this`.
pub fn em43_parent_ck(g: &mut dyn Guest, this: u32, a2: u32) -> i8 {
    let st = g.read_u8(this.wrapping_add(0x11));
    let parent = g.read_u32(this.wrapping_add(0x9b0));
    let (start, end) = match st {
        2 => (4, 5),
        1 => (3, 4),
        0 => (0, 3),
        _ => (a2, this),
    };
    if parent == 0 {
        return -1;
    }
    let mut i = start & 0xff;
    let end = end & 0xff;
    if i >= end {
        return -1;
    }
    let bits = g.read_u8(parent.wrapping_add(0x19)) as i32;
    loop {
        if (bits >> (i & 31)) & 1 == 0 {
            return i as u8 as i8;
        }
        i = (i + 1) & 0xff;
        if i >= end {
            return -1;
        }
    }
}

/// `em43_bow_supply_ck` (0x3688a0): ticks the attack-ban timer and, when the
/// parent allows a bow resupply, switches to routine 9 (returns 1).
pub fn em43_bow_supply_ck(g: &mut dyn Guest, this: u32) -> u8 {
    let free = this.wrapping_add(0x9a0);
    let t = g.read_i16(free.wrapping_add(0x38));
    let parent = g.read_u32(free.wrapping_add(0x10));
    if t != 0 {
        g.write_u16(free.wrapping_add(0x38), t.wrapping_sub(1) as u16);
    }
    if g.read_u8(free.wrapping_add(0x50)) & 4 == 0
        || g.read_u8(parent.wrapping_add(0x1a)) & 2 == 0
        || g.read_u32(this.wrapping_add(0x51c)) == 0
    {
        return 0;
    }
    let old = if g.read_u8(free.wrapping_add(0x46)) == 1 {
        g.read_u8(this.wrapping_add(0x16))
    } else {
        9
    };
    g.write_u8(free.wrapping_add(0x47), old);
    g.write_u8(free.wrapping_add(0x46), 1);
    g.write_u8(free.wrapping_add(0x45), 0);
    g.write_u8(this.wrapping_add(0x738), 9);
    g.write_u8(this.wrapping_add(0x739), 0);
    g.write_u8(this.wrapping_add(0x73a), 0);
    g.write_u8(this.wrapping_add(0x73b), 0);
    1
}

type R = (u64, Ps2F32);

pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x353ee0,
        name: "Efc1f__FP11classEFFECT",
        run: |g, i, _| -> R {
            efc1f(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x354410,
        name: "em22_set_guard_type__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em22_set_guard_type(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x355ab0,
        name: "em22_no_action__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(em22_no_action(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x35e520,
        name: "em22_guard_ck_sub__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(em22_guard_ck_sub(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x35e890,
        name: "em22_mode_chg_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(em22_mode_chg_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x35ea70,
        name: "em22_battle_target_down__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em22_battle_target_down(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x35eec0,
        name: "em22_battle_wep02__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em22_battle_wep02(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x35f150,
        name: "em22_battle_wep01__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em22_battle_wep01(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x35f3f0,
        name: "em22_battle_wep00__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em22_battle_wep00(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x35fcb0,
        name: "em22_move_emc__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em22_move_emc(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x35fcc0,
        name: "em22_emc_preset_func__FP16classEM_CTRLCODEiiiii",
        run: |g, i, _| -> R {
            ret(em22_emc_preset_func(
                g,
                a32(i, 0),
                a32(i, 1),
                a32(i, 2),
                a32(i, 3),
                a32(i, 4),
                a32(i, 5),
            ))
        },
    },
    GenPort {
        addr: 0x3603c0,
        name: "area0e1_alert_check__FP9classAREA",
        run: |g, i, _| -> R { ret(area0e1_alert_check(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x361340,
        name: "update_mesh__15classWATER_CTRLFP15WATER_CTRL_INFO",
        run: |g, i, _| -> R {
            update_mesh(g, a32(i, 0), a32(i, 1));
            VOID
        },
    },
    GenPort {
        addr: 0x364230,
        name: "em43_parent_ck__FP13classEMNPC_EX",
        // `$a2` is not an argument; the tester does not set it, and with
        // `this` 256-aligned the uninitialised range is empty anyway.
        run: |g, i, _| -> R { ret(em43_parent_ck(g, a32(i, 0), 0) as i32) },
    },
    GenPort {
        addr: 0x3688a0,
        name: "em43_bow_supply_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(em43_bow_supply_ck(g, a32(i, 0)) as i32) },
    },
];

/// Ported but not yet verified by port-check (see the batch report in
/// `leaf4.rs`). Not registered, so they do not count as ported.
pub const PENDING: &[GenPort] = &[];

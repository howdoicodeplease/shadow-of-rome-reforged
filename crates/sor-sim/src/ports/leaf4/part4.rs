//! Leaf batch 4, part 4: `classSHADOW` packet builders, small enemy/object
//! state setters, `classRESULT_TASK` bookkeeping and `area022_wear_check`.
//!
//! Not ported (they end in a jump through a register to something other than
//! `$ra`, i.e. a tail call through a function table): 0x3c8e60, 0x3c8ea0,
//! 0x3c8ec0, 0x3c8f00, 0x3c9130, 0x3c9170, 0x3c9190, 0x3c91d0, 0x3c9cd0,
//! 0x3d0e50, 0x3d1a30, 0x3d1a70, 0x3d1a90, 0x3d1ad0, 0x3d2060, 0x3d20a0,
//! 0x3d6990, 0x3d8130, 0x3d8850, 0x3dfdb0, 0x3dfdf0, 0x3dfe10, 0x3dfe50,
//! 0x3e01a0, 0x3e01e0, 0x3e0200, 0x3e0240, 0x3e05f0, 0x3e0630.

use sor_ps2::Ps2F32;

use super::{a32, ret, ret_u, VOID};
use crate::gen::GenPort;
use crate::guest::Guest;

/// `$gp` of SLES_529.50 (from `.reginfo`).
const GP: u32 = 0x004b_8a70;
/// `$gp-0x6b14`: current DMA tag of the packet being built (`DAT_004b1f5c`).
const DMA_TAG: u32 = GP.wrapping_sub(0x6b14);
/// `$gp-0x6b10`: current VIF code (`DAT_004b1f60`).
const VIF_TAG: u32 = GP.wrapping_sub(0x6b10);
/// `$gp-0x6b0c`: current GIF tag (`DAT_004b1f64`).
const GIF_TAG: u32 = GP.wrapping_sub(0x6b0c);
/// `$gp-0x6a8c`: em23's work pointer (`DAT_004b1fe4`).
const EM23_WORK: u32 = GP.wrapping_sub(0x6a8c);

/// Head of the object-model list (`DAT_004e69e8`).
const OBJ_LIST: u32 = 0x004e_69e8;

/// `(a - b) / 16` as `subu` then a round-toward-zero `sra 4`: a quadword
/// count between two packet pointers.
fn qw_diff(a: u32, b: u32) -> u32 {
    ((a.wrapping_sub(b) as i32) / 16) as u32
}

/// `lq` then `sq`: copy one quadword (both addresses forced to 16 bytes).
fn copy_qw(g: &mut dyn Guest, dst: u32, src: u32) {
    let v = g.read_u128(src & !15);
    g.write_u128(dst & !15, v);
}

// ---- c_shadow ----

/// `classSHADOW::packet_obj_draw` (0x3befa0): emits the DMA/VIF/GIF packet
/// that draws one model part as a shadow; returns the packet end.
pub fn packet_obj_draw(
    g: &mut dyn Guest,
    this: u32,
    p: u32,
    model: u32,
    parts_no: u32,
    vu_type: u32,
    fix_alpha: i32,
) -> u32 {
    // dma_open
    g.write_u32(p, 0x1000_0000);
    g.write_u32(p.wrapping_add(4), 0);
    g.write_u32(p.wrapping_add(8), 0);
    g.write_u32(p.wrapping_add(0xc), 0);
    let part = parts_no.wrapping_mul(3) << 7; // sizeof(MOD_PARTS_WORK) = 384
    g.write_u32(DMA_TAG, p);
    // vif_open
    g.write_u32(p.wrapping_add(0x10), 0);
    g.write_u32(p.wrapping_add(0x14), 0);
    g.write_u32(p.wrapping_add(0x18), 0x0100_0404);
    g.write_u32(VIF_TAG, p.wrapping_add(0x10));
    // gif_open
    let gif = p.wrapping_add(0x20);
    g.write_u64(gif, 0x1000_0000_0000_0000);
    g.write_u64(gif.wrapping_add(8), 0xe);
    g.write_u32(GIF_TAG, gif);
    let parts = g.read_u32(model.wrapping_add(0x7c));
    let mut q = p.wrapping_add(0x40);
    copy_qw(
        g,
        gif.wrapping_add(0x10),
        parts.wrapping_add(part).wrapping_add(0xc0),
    );

    // gif_close(q, 1)
    let tag = g.read_u32(GIF_TAG);
    let w = g.read_u32(tag.wrapping_add(4));
    let nreg = (w >> 28) & 0xf;
    let flg = (w >> 26) & 3;
    let nloop = match flg {
        1 => {
            let n = qw_diff(q, tag).wrapping_sub(1) << 1;
            // divu by zero leaves LO all ones.
            n.checked_div(nreg).unwrap_or(u32::MAX) & 0xffff
        }
        0 | 2 => qw_diff(q, tag).wrapping_sub(1) & 0xffff,
        // nloop is never assigned: $a0 (this) is used as is.
        _ => this,
    };
    g.write_u16(tag, ((nloop & 0xffff) | 0x8000) as u16);

    // vif_close(q)
    let vif = g.read_u32(VIF_TAG);
    let n = qw_diff(q, vif).wrapping_sub(1) | 0x5000_0000;
    g.write_u32(vif.wrapping_add(0xc), n);

    g.write_u32(q, 0x2000_0000);
    g.write_u32(q.wrapping_add(4), 0xffff_ffcf);
    g.write_u32(q.wrapping_add(8), 0x7001_03ee);
    let parts = g.read_u32(model.wrapping_add(0x7c));
    let a = g.read_u32(part.wrapping_add(parts).wrapping_add(0xe0));
    g.write_u32(q.wrapping_add(0xc), a);
    if fix_alpha != -1 {
        g.write_u32(q.wrapping_add(0xc), fix_alpha as u32);
    }

    // dma_close(q + 1)
    let dma = g.read_u32(DMA_TAG);
    let n = qw_diff(q.wrapping_add(0x10), dma).wrapping_sub(1);
    g.write_u16(dma, n as u16);

    let parts = g.read_u32(model.wrapping_add(0x7c));
    let data = parts.wrapping_add(part).wrapping_add(0xd0);
    g.write_u64(
        q.wrapping_add(0x10),
        ((data as u64 & 0x0fff_ffff) << 32) | 0x3000_0003,
    );
    g.write_u32(q.wrapping_add(0x18), 0x1000_0000);
    g.write_u32(q.wrapping_add(0x1c), 0);

    let vu = g.read_u32(model.wrapping_add(0x1a0));
    q = q.wrapping_add(0x20);
    let pv = g.read_u32(vu.wrapping_add(vu_type << 2));
    let v = g.read_u64(pv);
    g.write_u64(q, v);
    g.write_u64(q.wrapping_add(8), 0);

    let parts = g.read_u32(model.wrapping_add(0x7c));
    let tex = g.read_u8(0x004e_a14a) as u32;
    let pt = g.read_u32(
        (tex << 2)
            .wrapping_add(part.wrapping_add(parts))
            .wrapping_add(0x68),
    );
    let v = g.read_u64(pt);
    g.write_u64(q.wrapping_add(0x10), v);
    g.write_u64(q.wrapping_add(0x18), 0);
    q.wrapping_add(0x20)
}

/// One light matrix behind its DMA cnt tag and VIF unpack code.
fn light_block(g: &mut dyn Guest, p: u32, mat: u32, unpack: u32) -> u32 {
    g.write_u32(p, 0x1000_0000);
    g.write_u32(p.wrapping_add(4), 0);
    g.write_u32(p.wrapping_add(8), 0x0100_0404);
    g.write_u32(p.wrapping_add(0xc), unpack);
    g.write_u32(DMA_TAG, p);
    let mut p = p.wrapping_add(0x10);
    for row in 0..4u32 {
        copy_qw(g, p.wrapping_add(row * 0x10), mat.wrapping_add(row * 0x10));
    }
    let tag = g.read_u32(DMA_TAG);
    p = p.wrapping_add(0x40);
    let n = qw_diff(p, tag).wrapping_sub(1);
    let tag = g.read_u32(DMA_TAG);
    g.write_u16(tag, n as u16);
    p
}

/// `classSHADOW::packet_set_light` (0x3bf1c0): appends the light colour and
/// light vector matrices (each skipped when null); returns the packet end.
pub fn packet_set_light(g: &mut dyn Guest, _this: u32, p: u32, lc: u32, lv: u32) -> u32 {
    let mut p = p;
    if lc != 0 {
        p = light_block(g, p, lc, 0x6c04_03f8);
    }
    if lv != 0 {
        p = light_block(g, p, lv, 0x6c04_03fc);
    }
    p
}

/// `classSHADOW::entry` (0x3bf2d0): registers a model for shadow drawing of
/// the given type with that type's default parameters; returns its work
/// slot, or 0 if the model is null or excluded by its attributes.
pub fn shadow_entry(g: &mut dyn Guest, this: u32, ty: u32, model: u32, parent: u32) -> u32 {
    if model == 0 {
        return 0;
    }
    if g.read_u32(model) & 0x0040_0009 != 0 {
        return 0;
    }
    let n = g.read_u32(this.wrapping_add(0x2000));
    g.write_u32(this.wrapping_add(0x2000), n.wrapping_add(1));
    let w = this.wrapping_add(n << 6);
    g.write_u32(w.wrapping_add(4), model);
    g.write_u32(w.wrapping_add(8), parent);
    g.write_u32(w, ty);
    let at = |o: u32| w.wrapping_add(o);
    match ty {
        1 => {
            // SHADOW_MODEL_PANEL: light (-0.25, -1, -0.25), plane y = 1, d = -2700.
            g.write_u32(at(0x10), 0xbe80_0000);
            g.write_u32(at(0x14), 0xbf80_0000);
            g.write_u32(at(0x18), 0xbe80_0000);
            g.write_u32(at(0x20), 0);
            g.write_u32(at(0x24), 0x3f80_0000);
            g.write_u32(at(0x28), 0);
            g.write_u32(at(0x2c), 0xc528_c000);
            g.write_u32(at(0x30), 0x3f80_0000);
            g.write_u8(at(0x34), 0x60);
            g.write_u8(this.wrapping_add(0x200c), 1);
        }
        2 => {
            // SHADOW_MODEL_PLANNER: light (-0.25, -1, -0.25, 0), plane y = 1, d = -2.
            g.write_u32(at(0x10), 0xbe80_0000);
            g.write_u32(at(0x14), 0xbf80_0000);
            g.write_u32(at(0x18), 0xbe80_0000);
            g.write_u32(at(0x1c), 0);
            g.write_u32(at(0x20), 0);
            g.write_u32(at(0x24), 0x3f80_0000);
            g.write_u32(at(0x28), 0);
            g.write_u32(at(0x2c), 0xc000_0000);
            g.write_u16(at(0x30), 1);
            g.write_u8(at(0x32), 0);
            g.write_u8(at(0x33), 0x40);
            g.write_u8(this.wrapping_add(0x200d), 1);
        }
        3 | 4 => {
            // SHADOW_MODEL_PROJECTION: light at (1, -1, 1).
            g.write_u8(at(0x10), 1);
            g.write_u8(at(0x11), 1);
            g.write_u8(at(0x12), 0x80);
            g.write_u8(at(0x13), 1);
            g.write_u32(at(0x20), 0x3f80_0000);
            g.write_u32(at(0x24), 0xbf80_0000);
            g.write_u32(at(0x28), 0x3f80_0000);
            g.write_u8(this.wrapping_add(0x200e), 1);
        }
        6 => {
            // SHADOW_MODEL_REFLECT: height 0.
            g.write_u32(at(0x10), 0);
            g.write_u8(this.wrapping_add(0x200f), 1);
        }
        _ => {}
    }
    w
}

/// `classSHADOW::move` (0x3c1b80): clears the model count and entry flags.
pub fn shadow_move(g: &mut dyn Guest, this: u32) {
    g.write_u32(this.wrapping_add(0x2000), 0);
    for o in 0x200c..=0x200fu32 {
        g.write_u8(this.wrapping_add(o), 0);
    }
}

/// `calc_2n` (0x3c7190): smallest `k` with `n <= 2^k` for 2..=4096, 0 for
/// `n < 2` or `n > 4096`.
pub fn calc_2n(n: i32) -> u32 {
    if n < 2 {
        return 0;
    }
    for k in 1..=12u32 {
        if n < (1i32 << k) + 1 {
            return k;
        }
    }
    0
}

// ---- om36 / om4d / om52 / om55 / om56 / om5d / om6e / oma4 / ctrl29 / ctrl2f ----

/// Sets the four state bytes at +0x14..+0x17.
fn set_state(g: &mut dyn Guest, this: u32, s: [u8; 4]) {
    for (k, v) in s.iter().enumerate() {
        g.write_u8(this.wrapping_add(0x14 + k as u32), *v);
    }
}

/// `om36_die` (0x3c7390): switches the object to state 2 (dead).
pub fn om36_die(g: &mut dyn Guest, om: u32) {
    set_state(g, om, [2, 0, 0, 0]);
}

/// `om4d_die` (0x3c8790): switches the object to state 2 (dead).
pub fn om4d_die(g: &mut dyn Guest, om: u32) {
    set_state(g, om, [2, 0, 0, 0]);
}

/// `om52_die` (0x3cec10): switches the object to state 2 (dead).
pub fn om52_die(g: &mut dyn Guest, om: u32) {
    set_state(g, om, [2, 0, 0, 0]);
}

/// `om55_die` (0x3cf300): switches the object to state 2 (dead).
pub fn om55_die(g: &mut dyn Guest, om: u32) {
    set_state(g, om, [2, 0, 0, 0]);
}

/// `om56_die` (0x3cfcb0): switches the object to state 2 (dead).
pub fn om56_die(g: &mut dyn Guest, om: u32) {
    set_state(g, om, [2, 0, 0, 0]);
}

/// `oma4_die` (0x3d1190): switches the object to state 2, sub-state 1.
pub fn oma4_die(g: &mut dyn Guest, om: u32) {
    set_state(g, om, [2, 1, 0, 0]);
}

/// `om5d_die` (0x3d8a50): switches the object to state 2 (dead).
pub fn om5d_die(g: &mut dyn Guest, om: u32) {
    set_state(g, om, [2, 0, 0, 0]);
}

/// `om6e_die` (0x3e0650): switches the object to state 2 (dead).
pub fn om6e_die(g: &mut dyn Guest, om: u32) {
    set_state(g, om, [2, 0, 0, 0]);
}

/// `ctrl29_init` (0x3d2080): switches the controller to state 1.
pub fn ctrl29_init(g: &mut dyn Guest, ctrl: u32) {
    set_state(g, ctrl, [1, 0, 0, 0]);
}

/// `Ctrl29_quit_prog` (0x3d1ba0): does nothing.
pub fn ctrl29_quit_prog(_g: &mut dyn Guest, _ctrl: u32) {}

/// `ctrl2f_init` (0x3e0610): switches the controller to state 1.
pub fn ctrl2f_init(g: &mut dyn Guest, ctrl: u32) {
    set_state(g, ctrl, [1, 0, 0, 0]);
}

/// `ctrl2f_move_init` (0x3e05d0): moves the controller to sub-state 1.
pub fn ctrl2f_move_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(0x15), 1);
    g.write_u8(ctrl.wrapping_add(0x16), 0);
    g.write_u8(ctrl.wrapping_add(0x17), 0);
}

// ---- em0f ----

/// `Em0f_lever_rel_get` (0x3c7fb0): finds the active type-0x0f object
/// (a lever) whose id byte matches `obj`'s; 0 if none.
pub fn em0f_lever_rel_get(g: &mut dyn Guest, obj: u32) -> u32 {
    let mut node = g.read_u32(OBJ_LIST);
    while node != 0 {
        let q = g.read_u32(node.wrapping_add(4));
        if g.read_u8(q) & 8 == 0
            && g.read_u8(q.wrapping_add(2)) == 0x0f
            && g.read_u8(obj.wrapping_add(0x18)) == g.read_u8(q.wrapping_add(0x11))
        {
            return q;
        }
        node = g.read_u32(node);
    }
    0
}

/// `em0f_move` (0x3c83a0): if the enemy's event flag (bit `sub_type + 0x58`
/// of the flag table at 0x552230) is set, makes it vulnerable and sets
/// condition bit 0; otherwise makes it invincible (bit 29).
pub fn em0f_move(g: &mut dyn Guest, em: u32) {
    if g.read_u8(em.wrapping_add(0x10)) == 0 {
        return;
    }
    let idx = (g.read_u8(em.wrapping_add(0x11)) as u32).wrapping_add(0x58);
    let mask = 1u32 << (idx & 0x1f);
    let word = g.read_u32(0x0055_2230u32.wrapping_add((idx >> 5) << 2));
    let cond = em.wrapping_add(0x20);
    if word & mask != 0 {
        if g.read_i8(em.wrapping_add(0x4cd)) == -1 {
            g.write_u8(em.wrapping_add(0x4cd), 0);
        }
        let c = g.read_u64(cond);
        g.write_u64(cond, c | 1);
    } else {
        g.write_u8(em.wrapping_add(0x4cd), 0xff);
        let c = g.read_u64(cond);
        g.write_u64(cond, c | 0x2000_0000);
    }
}

// ---- em4c / em47 / em49 / emf8 ----

/// `em4c_emc_preset_func` (0x3c94b0): no preset; returns 0.
pub fn em4c_emc_preset_func(_g: &mut dyn Guest, _code: u32) -> i32 {
    0
}

/// `em4c_move` (0x3c99e0): sets the move flag and counts down the timer at
/// +0x9a0 while it is positive.
pub fn em4c_move(g: &mut dyn Guest, em: u32) {
    g.write_u8(em.wrapping_add(0x775), 1);
    let t = g.read_i16(em.wrapping_add(0x9a0));
    if t > 0 {
        g.write_u16(em.wrapping_add(0x9a0), (t as u16).wrapping_sub(1));
    }
}

/// `emf8_die` (0x3c9c40): sets condition bit 34.
pub fn emf8_die(g: &mut dyn Guest, em: u32) {
    let c = g.read_u64(em.wrapping_add(0x30));
    g.write_u64(em.wrapping_add(0x30), c | (4u64 << 32));
}

/// `emf8_damage_set` (0x3c9cc0): always accepts damage (returns 1).
pub fn emf8_damage_set(_g: &mut dyn Guest, _em: u32, _dmg: i32) -> i32 {
    1
}

/// `em49_emc_preset_func` (0x3cb8e0): no preset; returns 0.
pub fn em49_emc_preset_func(_g: &mut dyn Guest, _code: u32) -> i32 {
    0
}

/// `em49_move` (0x3cbdc0): sets the move flag.
pub fn em49_move(g: &mut dyn Guest, em: u32) {
    g.write_u8(em.wrapping_add(0x775), 1);
}

/// `em49_play_mot` (0x3cbdd0): does nothing.
pub fn em49_play_mot(_g: &mut dyn Guest, _em: u32, _mot: i32) {}

/// `em47_emc_preset_func` (0x3d0830): no preset; returns 0.
pub fn em47_emc_preset_func(_g: &mut dyn Guest, _code: u32) -> i32 {
    0
}

/// `em47_move00` (0x3d0e70): does nothing.
pub fn em47_move00(_g: &mut dyn Guest, _em: u32) {}

// ---- om53 ----

/// Hit attribute for a character state: 1 idle, 2 team 2, 3 other team.
fn hit_attr(g: &mut dyn Guest, ch: u32, state: u8, free: u32) {
    match state {
        1 | 2 => {
            let v = if g.read_u8(ch.wrapping_add(0x450)) == 2 {
                2
            } else {
                3
            };
            g.write_u8(free.wrapping_add(0xd), v);
        }
        0 => g.write_u8(free.wrapping_add(0xd), 1),
        _ => {}
    }
}

/// `om53_hit_attr_get` (0x3ca990): once, takes the hit attribute from the
/// holding character (or its rider when state 4).
pub fn om53_hit_attr_get(g: &mut dyn Guest, om: u32) {
    if g.read_u8(om.wrapping_add(0x78d)) != 0 {
        return;
    }
    let free = om.wrapping_add(0x780);
    let ch = g.read_u32(om.wrapping_add(0x478));
    let state = g.read_u8(ch.wrapping_add(1));
    if state == 4 {
        let ride = g.read_u32(ch.wrapping_add(0x388));
        if ride == 0 {
            return;
        }
        let state = g.read_u8(ride.wrapping_add(1));
        hit_attr(g, ride, state, free);
    } else {
        hit_attr(g, ch, state, free);
    }
}

// ---- em23 ----

/// `em23_angry_check` (0x3d46a0): finds the type-0x23 enemy, remembers its
/// work area and returns its angry flag; 0 if absent.
pub fn em23_angry_check(g: &mut dyn Guest) -> u8 {
    let mut node = g.read_u32(OBJ_LIST);
    while node != 0 {
        let q = g.read_u32(node.wrapping_add(4));
        if g.read_u8(q.wrapping_add(2)) == 0x23 {
            g.write_u32(EM23_WORK, q.wrapping_add(0x9a0));
            let w = g.read_u32(EM23_WORK);
            return g.read_u8(w.wrapping_add(0x24));
        }
        node = g.read_u32(node);
    }
    0
}

// ---- c_recovered (classPAPER) ----

/// Common tail of `prev_paper`/`next_paper`: page reset and slide positions.
fn paper_tail(g: &mut dyn Guest, this: u32, page: u32, top: u32) {
    if g.read_u8(this.wrapping_add(0x2d)) == 0 {
        g.write_u8(this.wrapping_add(0x30), page as u8);
        g.write_u16(this.wrapping_add(0x2a), top as u16);
    }
    g.write_u16(this.wrapping_add(0x28), 0x1e);
    let i = g.read_u8(this.wrapping_add(0x2d)) as u32;
    g.write_u32(
        this.wrapping_add(8),
        ((i * 5) << 16).wrapping_add(0x00f5_0000),
    );
    let i = g.read_u8(this.wrapping_add(0x2d)) as u32;
    g.write_u32(
        this.wrapping_add(0xc),
        ((i * 5) << 16).wrapping_add(0x00fa_0000),
    );
    g.write_u32(this.wrapping_add(0x18), 0);
    g.write_u32(this.wrapping_add(0x1c), 0);
    g.write_u8(this.wrapping_add(0x2c), 0);
}

/// `classPAPER::prev_paper` (0x3dad60): steps to the next sheet index,
/// wrapping to 0 after `num - 1`.
pub fn prev_paper(g: &mut dyn Guest, this: u32, page: u32, num: u32, top: u32) {
    let last = ((num & 0xff) as i32).wrapping_sub(1);
    let cur = g.read_u8(this.wrapping_add(0x2d));
    g.write_u8(this.wrapping_add(0x2e), cur);
    let cur = g.read_u8(this.wrapping_add(0x2d));
    if cur as i32 == last {
        g.write_u8(this.wrapping_add(0x2d), 0);
        g.write_u8(this.wrapping_add(0x2f), 1);
    } else {
        g.write_u8(this.wrapping_add(0x2d), cur.wrapping_add(1));
        g.write_u8(this.wrapping_add(0x2f), 0);
    }
    paper_tail(g, this, page, top);
}

/// `classPAPER::next_paper` (0x3dae10): steps to the previous sheet index,
/// wrapping from 0 to `num - 1`.
pub fn next_paper(g: &mut dyn Guest, this: u32, page: u32, num: u32, top: u32) {
    let cur = g.read_u8(this.wrapping_add(0x2d));
    g.write_u8(this.wrapping_add(0x2e), cur);
    let cur = g.read_u8(this.wrapping_add(0x2d));
    if cur == 0 {
        g.write_u8(this.wrapping_add(0x2d), (num as u8).wrapping_sub(1));
        g.write_u8(this.wrapping_add(0x2f), 1);
    } else {
        g.write_u8(this.wrapping_add(0x2d), cur.wrapping_sub(1));
        g.write_u8(this.wrapping_add(0x2f), 0);
    }
    paper_tail(g, this, page, top);
}

// ---- c_result_task ----

/// Mini-game kind being scored (`DAT_004be318`).
const MG_KIND: u32 = 0x004b_e318;

/// Kinds 1 and 3 (higher is better; an empty record takes any non-zero
/// result). `signed` selects `slt` (kind 3) over `sltu` (kind 1).
fn hiscore_higher(g: &mut dyn Guest, rec: u32, now: u32, signed: bool) -> u32 {
    let r = g.read_u32(rec);
    let v = if r == 0 && g.read_u32(now) != 0 {
        g.read_u32(now)
    } else {
        let v = g.read_u32(now);
        let better = if signed {
            (r as i32) < (v as i32)
        } else {
            r < v
        };
        if !better {
            return 0;
        }
        v
    };
    g.write_u32(rec, v);
    1
}

/// Kinds 2 and 4 (lower is better; an empty record takes any result).
fn hiscore_lower(g: &mut dyn Guest, rec: u32, now: u32) -> u32 {
    let r = g.read_i32(rec);
    if r != 0 && g.read_i32(now) >= r {
        return 0;
    }
    let v = g.read_u32(now);
    g.write_u32(rec, v);
    1
}

/// `classRESULT_TASK::minigame_hiscore_check` (0x3daec0): stores this run's
/// mini-game result if it beats the saved record; returns 1 on a new record.
pub fn minigame_hiscore_check(g: &mut dyn Guest, _this: u32) -> u32 {
    match g.read_u8(MG_KIND) {
        5 => {
            // Higher primary (+0x3c) wins; on a tie, lower secondary (+0x40).
            let r2 = g.read_i32(0x0055_1a40);
            if r2 != 0 {
                let n1 = g.read_i32(0x004b_e330);
                let r1 = g.read_i32(0x0055_1a3c);
                if r1 >= n1 {
                    if r1 != n1 {
                        return 0;
                    }
                    if g.read_i32(0x004b_e334) >= r2 {
                        return 0;
                    }
                }
            }
            let n1 = g.read_u32(0x004b_e330);
            let n2 = g.read_u32(0x004b_e334);
            g.write_u32(0x0055_1a3c, n1);
            g.write_u32(0x0055_1a40, n2);
            1
        }
        4 => hiscore_lower(g, 0x0055_1a38, 0x004b_e324),
        2 => hiscore_lower(g, 0x0055_1a30, 0x004b_e328),
        3 => hiscore_higher(g, 0x0055_1a34, 0x004b_e32c, true),
        1 => hiscore_higher(g, 0x0055_1a2c, 0x004b_e31c, false),
        _ => 0,
    }
}

/// `classRESULT_TASK::cup_view` (0x3dc9e0): three-step cup display: start
/// (if a cup was won), slide the cup in by 8 per frame down to 256, finish.
pub fn cup_view(g: &mut dyn Guest, this: u32) {
    let step = this.wrapping_add(3);
    let mode = this.wrapping_add(2);
    let pos = this.wrapping_add(0xb8);
    let s = g.read_u8(step);
    if s == 2 {
        let m = g.read_u8(mode);
        g.write_u8(mode, m.wrapping_add(1));
        g.write_u8(step, 0);
        return;
    }
    if s == 0 {
        g.write_u8(this.wrapping_add(0x12f), 1);
        if g.read_i8(0x0055_2656) == 0 {
            let m = g.read_u8(mode);
            g.write_u8(mode, m.wrapping_add(1));
            g.write_u8(step, 0);
            return;
        }
        g.write_u32(pos, 0x200);
        let f = g.read_u8(this.wrapping_add(0x12e));
        g.write_u8(this.wrapping_add(0x12e), f | 4);
        let s = g.read_u8(step);
        g.write_u8(step, s.wrapping_add(1));
    } else if s != 1 {
        return;
    }
    let v = g.read_u32(pos);
    g.write_u32(pos, v.wrapping_add(0xffff_fff8));
    let v = g.read_i32(pos);
    if v < 0x101 {
        g.write_u32(pos, 0x100);
        let s = g.read_u8(step);
        g.write_u8(step, s.wrapping_add(1));
    }
}

/// `classRESULT_TASK::move_init` (0x3dd360): end-of-battle bookkeeping:
/// marks the stage's salvo flag, resets the players' item slots, copies the
/// stage results and updates the career record's flag, rank and score.
pub fn move_init(g: &mut dyn Guest, this: u32) {
    const GW: u32 = 0x004b_e200; // GAME_WORK
    const STAGE: u32 = 0x004a_f044; // STAGE_TBL[], 10 bytes each
    g.write_u8(this.wrapping_add(1), 1);
    g.write_u16(this.wrapping_add(0xa), 0);
    g.write_u16(this.wrapping_add(8), 0);
    let st = g.read_u8(GW + 0xfe) as u32;
    let salvo = g.read_i16(STAGE + st * 10) as i32;
    if salvo >= 0 && g.read_u32(this.wrapping_add(0xc8)) & 0x40 == 0 {
        let bit = 1u32 << (salvo & 0x1f);
        let a = 0x0055_1418 + ((salvo as u32 >> 5) << 2);
        let w = g.read_u32(a);
        g.write_u32(a, w | bit);
    }
    if g.read_u32(this.wrapping_add(0xc8)) & 0x80 == 0 {
        for i in 0..4u32 {
            let pl = GW + i * 0x88;
            for j in 0..13u32 {
                let it = pl + j * 8;
                g.write_u16(it + 0x154, 0xffff);
                g.write_u16(it + 0x156, 0);
                g.write_u16(it + 0x15a, 0xffff);
            }
            let grp = ((g.read_u16(pl + 0x138) as u32) >> 4) & 0xf;
            let kind = if grp == 0 || grp == 3 {
                0
            } else if grp == 1 {
                1
            } else {
                2
            };
            if kind == 1 {
                let id = g.read_u16(GW + 0x35a);
                g.write_u16(pl + 0x1b4, id);
                g.write_u16(pl + 0x1b6, 0);
                g.write_u16(pl + 0x1ba, 0xffff);
            }
        }
        g.write_u8(GW + 0xfc, 0);
    }
    let st = g.read_u8(GW + 0xfe) as u32;
    let m2e8 = g.read_u16(GW + 0xe8);
    let pl_no = g.read_u8(GW + 0x104) as u32;
    let rec = (pl_no * 3) << 7; // sizeof(CAREER) = 384
    let m2 = g.read_u16(STAGE + 2 + st * 10);
    g.write_u8(GW + 0x10b, m2 as u8);
    g.write_u16(GW + 0x108, m2e8);
    g.write_u8(GW + 0x10a, 0);
    let battle = st * 8;
    g.write_u8(battle + 0x0055_1425 + rec, 1);
    let rank = g.read_i8(0x0055_2656) as i32;
    if (0..5).contains(&rank) {
        let a = battle + 0x0055_1424 + rec;
        if (g.read_u8(a) as i32) < rank {
            g.write_u8(a, rank as u8);
        }
    }
    let a = battle + 0x0055_1420 + rec;
    let score = g.read_i32(0x0055_2660);
    if g.read_i32(a) < score {
        g.write_u32(a, score as u32);
    }
}

// ---- c_ctrl ----

/// `ctrl2d00_move_main` (0x3dfce0): when the game mode byte at 0x53e30f is 2
/// and the halfword at 0x53e326 is 1, sets the flag byte at 0x4e74a5.
pub fn ctrl2d00_move_main(g: &mut dyn Guest, _ctrl: u32) {
    if g.read_u8(0x0053_e30f) == 2 && g.read_u16(0x0053_e326) == 1 {
        g.write_u8(0x004e_74a5, 1);
    }
}

// ---- area022 ----

/// `area022_wear_check` (0x3e0b30): message number for the player's outfit,
/// from the count of worn pieces `num`, the current room and the head item.
pub fn area022_wear_check(g: &mut dyn Guest, num: i8) -> i16 {
    let pl = g.read_u32(0x004e_6e60);
    let head = g.read_u8(0x004b_e3b4);
    let scene: u8 = match num {
        ..=4 => 0,
        5..=9 => 1,
        10..=19 => 2,
        20..=29 => 3,
        _ => 4,
    };
    // Per head item 118 / 119 / 120 / other.
    let pick = |t: [i16; 4]| match head {
        0x76 => t[0],
        0x77 => t[1],
        0x78 => t[2],
        _ => t[3],
    };
    match g.read_u8(pl.wrapping_add(2)) {
        0x10 => match scene {
            0 => pick([1, 0, 0, 0]),
            1 => pick([3, 4, 2, 2]),
            2 => pick([6, 7, 5, 5]),
            3 => pick([12, 13, 14, 11]),
            _ => pick([20, 21, 22, 19]),
        },
        0x16 => match scene {
            2 => pick([9, 10, 8, 8]),
            3 => pick([16, 17, 18, 15]),
            4 => pick([24, 25, 26, 23]),
            _ => 0,
        },
        0x17 if scene == 4 => 27,
        _ => 0,
    }
}

type R = (u64, Ps2F32);

pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x3bf1c0,
        name: "packet_set_light__11classSHADOWFP5QWORDPA4_A4_fPA4_A4_f",
        run: |g, i, _| -> R {
            ret_u(packet_set_light(
                g,
                a32(i, 0),
                a32(i, 1),
                a32(i, 2),
                a32(i, 3),
            ))
        },
    },
    GenPort {
        addr: 0x3bf2d0,
        name: "entry__11classSHADOWFUiP10classMODELP10classMODEL",
        run: |g, i, _| -> R { ret_u(shadow_entry(g, a32(i, 0), a32(i, 1), a32(i, 2), a32(i, 3))) },
    },
    GenPort {
        addr: 0x3c1b80,
        name: "move__11classSHADOWFv",
        run: |g, i, _| -> R {
            shadow_move(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3c7190,
        name: "calc_2n__Fi",
        run: |_, i, _| -> R { ret_u(calc_2n(a32(i, 0) as i32)) },
    },
    GenPort {
        addr: 0x3c7390,
        name: "om36_die__FP7classOM",
        run: |g, i, _| -> R {
            om36_die(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3c8790,
        name: "om4d_die__FP7classOM",
        run: |g, i, _| -> R {
            om4d_die(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3c7fb0,
        name: "Em0f_lever_rel_get__FP14classOBJ_MODEL",
        run: |g, i, _| -> R { ret_u(em0f_lever_rel_get(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3c83a0,
        name: "em0f_move__FP15classEMNPC_CORE",
        run: |g, i, _| -> R {
            em0f_move(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3c94b0,
        name: "em4c_emc_preset_func__FP16classEM_CTRLCODEiiiii",
        run: |g, i, _| -> R { ret(em4c_emc_preset_func(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3c99e0,
        name: "em4c_move__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em4c_move(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3c9c40,
        name: "emf8_die__FP15classEMNPC_CORE",
        run: |g, i, _| -> R {
            emf8_die(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3c9cc0,
        name: "emf8_damage_set__FP15classEMNPC_COREi",
        run: |g, i, _| -> R { ret(emf8_damage_set(g, a32(i, 0), a32(i, 1) as i32)) },
    },
    GenPort {
        addr: 0x3ca990,
        name: "om53_hit_attr_get__FP7classOM",
        run: |g, i, _| -> R {
            om53_hit_attr_get(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3cb8e0,
        name: "em49_emc_preset_func__FP16classEM_CTRLCODEiiiii",
        run: |g, i, _| -> R { ret(em49_emc_preset_func(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3cbdc0,
        name: "em49_move__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em49_move(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3cbdd0,
        name: "em49_play_mot__FP13classEMNPC_EXi",
        run: |g, i, _| -> R {
            em49_play_mot(g, a32(i, 0), a32(i, 1) as i32);
            VOID
        },
    },
    GenPort {
        addr: 0x3cec10,
        name: "om52_die__FP7classOM",
        run: |g, i, _| -> R {
            om52_die(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3cf300,
        name: "om55_die__FP7classOM",
        run: |g, i, _| -> R {
            om55_die(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3cfcb0,
        name: "om56_die__FP7classOM",
        run: |g, i, _| -> R {
            om56_die(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3d0830,
        name: "em47_emc_preset_func__FP16classEM_CTRLCODEiiiii",
        run: |g, i, _| -> R { ret(em47_emc_preset_func(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3d0e70,
        name: "em47_move00__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em47_move00(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3d1190,
        name: "oma4_die__FP7classOM",
        run: |g, i, _| -> R {
            oma4_die(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3d1ba0,
        name: "Ctrl29_quit_prog__FP9classCTRL",
        run: |g, i, _| -> R {
            ctrl29_quit_prog(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3d2080,
        name: "ctrl29_init__FP9classCTRL",
        run: |g, i, _| -> R {
            ctrl29_init(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3d46a0,
        name: "em23_angry_check__Fv",
        run: |g, _, _| -> R { ret(em23_angry_check(g) as i32) },
    },
    GenPort {
        addr: 0x3d8a50,
        name: "om5d_die__FP7classOM",
        run: |g, i, _| -> R {
            om5d_die(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3dad60,
        name: "prev_paper__10classPAPERFUcUcUs",
        run: |g, i, _| -> R {
            prev_paper(g, a32(i, 0), a32(i, 1), a32(i, 2), a32(i, 3));
            VOID
        },
    },
    GenPort {
        addr: 0x3dae10,
        name: "next_paper__10classPAPERFUcUcUs",
        run: |g, i, _| -> R {
            next_paper(g, a32(i, 0), a32(i, 1), a32(i, 2), a32(i, 3));
            VOID
        },
    },
    GenPort {
        addr: 0x3daec0,
        name: "minigame_hiscore_check__16classRESULT_TASKFv",
        run: |g, i, _| -> R { ret_u(minigame_hiscore_check(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3dc9e0,
        name: "cup_view__16classRESULT_TASKFv",
        run: |g, i, _| -> R {
            cup_view(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3dd360,
        name: "move_init__16classRESULT_TASKFv",
        run: |g, i, _| -> R {
            move_init(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3dfce0,
        name: "ctrl2d00_move_main__FP9classCTRL",
        run: |g, i, _| -> R {
            ctrl2d00_move_main(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3e05d0,
        name: "ctrl2f_move_init__FP9classCTRL",
        run: |g, i, _| -> R {
            ctrl2f_move_init(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3e0610,
        name: "ctrl2f_init__FP9classCTRL",
        run: |g, i, _| -> R {
            ctrl2f_init(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3e0650,
        name: "om6e_die__FP7classOM",
        run: |g, i, _| -> R {
            om6e_die(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3e0b30,
        name: "area022_wear_check__FSc",
        run: |g, i, _| -> R { ret(area022_wear_check(g, a32(i, 0) as i8) as i32) },
    },
];

/// Ported but not yet verified by port-check (see the batch report in
/// `leaf4.rs`). Not registered, so they do not count as ported.
pub const PENDING: &[GenPort] = &[GenPort {
    addr: 0x3befa0,
    name: "packet_obj_draw__11classSHADOWFP5QWORDP15classMODEL_BASEUiUii",
    run: |g, i, _| -> R {
        ret_u(packet_obj_draw(
            g,
            a32(i, 0),
            a32(i, 1),
            a32(i, 2),
            a32(i, 3),
            a32(i, 4),
            a32(i, 5) as i32,
        ))
    },
}];

//! The water-surface program 0x40c4d0 (docs/vu1/special.md §2): a height
//! grid drawn as triangle strips, with seven surface types that differ in
//! colour and texture coordinates (frame-copy refraction, planar
//! reflection, tiled textures, a debug wireframe).
//!
//! The ST qword's w word is never written by types 1-5 (and type 6 writes
//! ST from a register whose w is never set), so it carries old register
//! contents; they are kept here as VU state.

use crate::mem::VuMem;
use crate::programs::{
    chain, clip_bits, ftoi, gif_qwords, kick_mem, lanes, Call, Native, VuState, V4,
};
use sor_ps2::Ps2F32;

const VERTEX_MAT: u32 = 964;
const TEX_SCALE: u32 = 968;
const TEX_OFFSET: u32 = 969;
const PARAM: u32 = 0x3ca;
const TYPE7_TAG: u32 = 973;
const TEX_MAT: u32 = 974;
const W_FIRST: [usize; 4] = [3, 0, 1, 2];

#[derive(Default)]
pub(crate) struct Water {
    kind: u32,
    /// `Ws∘vertex_mat` and `Wc∘vertex_mat`.
    c: [V4; 4],
    d: [V4; 4],
    scale: V4,
    offset: V4,
    /// VF25.w and VF14.w as the program leaves them.
    vf25w: u32,
    vf14w: u32,
}

fn compose(w: &[V4; 4], mv: &[V4; 4]) -> [V4; 4] {
    mv.map(|col| chain(w, col, [0, 1, 2, 3]))
}

impl Native for Water {
    fn call(&mut self, mem: &mut VuMem, st: &mut VuState, call: Call, kicks: &mut Vec<Vec<u8>>) {
        let one = Ps2F32::ONE;
        let zero = Ps2F32::ZERO;
        if call.entry.is_some() {
            let mv = mem.mat(VERTEX_MAT);
            self.c = compose(&mem.mat(0x3f4), &mv);
            self.d = compose(&mem.mat(0x3f0), &mv);
            self.scale = mem.f(TEX_SCALE);
            self.offset = mem.f(TEX_OFFSET);
            self.kind = match mem.lane(PARAM, 0) & 0xffff {
                k @ 1..=7 => k,
                _ => 1,
            };
            return;
        }
        let kind = self.kind;
        let (ds, ls) = (self.scale[3], self.offset[3]);
        let kz = mem.f(PARAM)[3];
        let tm = mem.mat(TEX_MAT);
        let top = call.top;
        let tag = mem.q(top);
        let n = tag[0] & 0x7fff;
        let out = top + 241;
        let mut otag = tag;
        if kind == 7 {
            let t7 = mem.q(TYPE7_TAG);
            otag[1..].copy_from_slice(&t7[1..]);
        }
        mem.set_q(out, otag);
        let per = if kind == 7 { 2 } else { 3 };
        let (c255, c128) = (Ps2F32::from_f32_bits(255.0), Ps2F32::from_f32_bits(128.0));
        for i in 0..n {
            let iq = top + 1 + 3 * i;
            let q0 = mem.q(iq);
            let q1 = mem.q(iq + 1);
            let dq = mem.f(iq + 2);
            let gx = Ps2F32::from_i32(q0[0] as i32);
            let gz = Ps2F32::from_i32(q0[2] as i32);
            let hraw = Ps2F32::from_bits(q0[1]);
            let h = hraw.max(self.scale[2]).min(self.offset[2]);
            let edge = q0[3] & 0xffff;
            let g = [gx, h, gz, one];
            let s = chain(&self.c, g, W_FIRST);
            let k = chain(&self.d, g, W_FIRST);
            let q = one / s[3];
            let sq = [s[0] * q, s[1] * q, s[2] * q];
            st.clip = ((st.clip << 6) | clip_bits(k)) & 0xff_ffff;
            let mask = if kind == 7 { 0xfff } else { 0x3ffff };
            let any = u32::from(st.clip & mask != 0);
            let w = (0u32.wrapping_sub(any).wrapping_sub(edge)) & 0xffff;
            let o = out + 1 + per * i;
            let xyz = [ftoi(sq[0], 4), ftoi(sq[1], 4), ftoi(sq[2], 4)];
            if kind == 7 {
                mem.set_q(o, q1);
                mem.set_q(o + 1, [xyz[0], xyz[1], xyz[2], w]);
                continue;
            }
            let c = q1.map(|x| Ps2F32::from_i32(x as i32));
            let scaled = |f: Ps2F32| lanes(|l| dq[l] * f);
            // Colour: rgb += slope terms, alpha per type, clamp, FTOI0.
            let rgb_lit = |c: V4, l: V4| {
                let mut v = c;
                for x in v.iter_mut().take(3) {
                    *x = *x + l[0];
                }
                for x in v.iter_mut().take(3) {
                    *x = *x + l[1];
                }
                v
            };
            let rgba = match kind {
                3 => q1,
                _ => {
                    let l = scaled(ls);
                    let mut v = rgb_lit(c, l);
                    let kd = scaled(kz);
                    match kind {
                        // SUBx.w from VF00: its w lane is 1.0.
                        2 | 6 => v[3] = (one - kd[0]) + kd[1],
                        4 => v[3] = (c[3] + kd[0]) + kd[1],
                        _ => {}
                    }
                    let (lo, hi) = match kind {
                        1 => (zero, c128),
                        5 => (one, c255),
                        _ => (zero, c255),
                    };
                    v.map(|x| ftoi(x.max(lo).min(hi), 0))
                }
            };
            let stq = match kind {
                1 | 2 | 4 => {
                    let dd = scaled(ds);
                    let p = [s[0] + dd[0], s[1] + dd[1]];
                    let v = [p[0] * q, p[1] * q];
                    let t = [0, 1].map(|l| self.offset[l].mul_add(one, v[l] * self.scale[l]));
                    [t[0].to_bits(), t[1].to_bits(), one.to_bits(), self.vf25w]
                }
                3 => {
                    let dsx = zero + ds;
                    let half = zero + Ps2F32::from_f32_bits(0.5);
                    let t = [0, 1].map(|l| half.mul_add(one, dq[l] * dsx));
                    [t[0].to_bits(), t[1].to_bits(), one.to_bits(), self.vf25w]
                }
                5 => {
                    let u = chain(&tm, g, W_FIRST);
                    let dd = scaled(ds);
                    let uv = [u[0] + dd[0], u[1] + dd[1], zero + one];
                    let t = uv.map(|x| x * q);
                    [t[0].to_bits(), t[1].to_bits(), t[2].to_bits(), self.vf25w]
                }
                _ => {
                    // Type 6: the texture transform takes the unclamped height.
                    let u = chain(&tm, [gx, hraw, gz, one], W_FIRST);
                    self.vf25w = u[3].to_bits();
                    let dd = scaled(ds);
                    let uv = [u[0] + dd[0], u[1] + dd[1], zero + one];
                    let t = uv.map(|x| x * q);
                    [t[0].to_bits(), t[1].to_bits(), t[2].to_bits(), self.vf14w]
                }
            };
            mem.set_q(o, stq);
            mem.set_q(o + 1, rgba);
            mem.set_q(o + 2, [xyz[0], xyz[1], xyz[2], w]);
        }
        // XGKICK sends what the tag describes; type 7's tag comes from Q[973],
        // so its NREG (2 in the game) sets the length, not the loop above.
        kick_mem(mem, out, gif_qwords(mem.q(out)), kicks);
    }
}

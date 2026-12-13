//! The particle program 0x40c500 (docs/vu1/special.md §3): camera-facing
//! sprites (modes 0 and 1) and rotated quads (modes 2 and 3), modes 1 and 3
//! with a depth offset. Output qwords the microcode leaves unwritten keep
//! whatever the buffer held, as on the console.

use crate::mem::VuMem;
use crate::programs::{chain, clip_bits, ftoi, kick_mem, lanes, Call, Native, VuState, V4};
use sor_ps2::Ps2F32;

const TABLE_HEAD: u32 = 35;
const BILLBOARD: u32 = 1000;
const WC: u32 = 0x3f0;
const WS: u32 = 0x3f4;
/// `ws` chain orders: w first and x first.
const W_FIRST: [usize; 4] = [3, 0, 1, 2];
const X_FIRST: [usize; 4] = [0, 1, 2, 3];

#[derive(Default)]
pub(crate) struct Particles {
    mode: u32,
    ws: [V4; 4],
    wc: [V4; 4],
    /// Mode 0/1 corner directions `-(R+U)` and `R+U` (init).
    corners: [V4; 2],
}

/// `ACC = b0*d.x; ACC += b1*d.y; r = ACC + b2*d.z` (all lanes).
fn rot3(b: &[V4; 4], d: V4) -> V4 {
    let acc = lanes(|l| b[0][l] * d[0]);
    let acc = lanes(|l| b[1][l].mul_add(d[1], acc[l]));
    lanes(|l| b[2][l].mul_add(d[2], acc[l]))
}

/// Corner `dir*size + p` (MULAw, then MADDw by 1), xyz. The transforms
/// take w as 1 (`VF00w`), so w is set to 1 here.
fn corner(dir: V4, size: Ps2F32, p: V4) -> V4 {
    let one = Ps2F32::ONE;
    let xyz = |l: usize| p[l].mul_add(one, dir[l] * size);
    [xyz(0), xyz(1), xyz(2), one]
}

/// The depth-offset value of modes 1 and 3: `ACC.zw` of the x-first screen
/// chain without its w term, plus `p * (F0, F1)`, plus `Ws3.zw`.
fn depth_offset(ws: &[V4; 4], c: V4, head: V4) -> (Ps2F32, Ps2F32) {
    let one = Ps2F32::ONE;
    let mut acc = lanes(|l| ws[0][l] * c[0]);
    acc = lanes(|l| ws[1][l].mul_add(c[1], acc[l]));
    acc = lanes(|l| ws[2][l].mul_add(c[2], acc[l]));
    let p = head[1];
    let z = [2, 3].map(|l| {
        let a = head[l].mul_add(p, acc[l]);
        ws[3][l].mul_add(one, a)
    });
    (z[0], z[1])
}

impl Native for Particles {
    fn call(&mut self, mem: &mut VuMem, st: &mut VuState, call: Call, kicks: &mut Vec<Vec<u8>>) {
        let one = Ps2F32::ONE;
        let zero = Ps2F32::ZERO;
        if call.entry.is_some() {
            let b = mem.mat(BILLBOARD);
            let m1 = zero - one;
            self.corners = [
                rot3(&b, [m1, m1, zero, one]),
                rot3(&b, [one, one, zero, one]),
            ];
            self.ws = mem.mat(WS);
            self.wc = mem.mat(WC);
            self.mode = mem.lane(TABLE_HEAD, 0);
            return;
        }
        let mode = match self.mode {
            1..=3 => self.mode,
            _ => 0,
        };
        let (ws, wc) = (self.ws, self.wc);
        let top = call.top;
        let tag = mem.q(top);
        let n = tag[0] & 0x7fff;
        let out = top + 121;
        mem.set_q(out, tag);
        // Modes 1/3 read the head per batch; ITOF0 converts only mParam.
        let mut head = mem.f(TABLE_HEAD);
        head[1] = Ps2F32::from_i32(mem.lane(TABLE_HEAD, 1) as i32);
        let b = mem.mat(BILLBOARD);
        let per = if mode >= 2 { 9 } else { 5 };
        for i in 0..n {
            let iq = top + 1 + 3 * i;
            let p = mem.f(iq);
            let p1 = mem.q(iq + 1);
            let rgba = mem.q(iq + 2);
            let t = mem.q(p1[3] & 0xffff);
            let o = out + 1 + per * i;
            mem.set_q(o, rgba);
            if mode < 2 {
                let a = corner(self.corners[0], p[3], p);
                let bb = corner(self.corners[1], p[3], p);
                let sa = chain(&ws, a, if mode == 1 { X_FIRST } else { W_FIRST });
                let sb = chain(&ws, bb, W_FIRST);
                let ka = chain(&wc, a, X_FIRST);
                let kb = chain(&wc, bb, X_FIRST);
                let q = one / sa[3];
                let mut va = lanes(|l| sa[l] * q);
                let mut vb = lanes(|l| sb[l] * q);
                if mode == 1 {
                    let (z, w) = depth_offset(&ws, a, head);
                    let q2 = one / w;
                    va[2] = z * q2;
                    vb[2] = z * q2;
                }
                st.clip = ((st.clip << 12) | (clip_bits(ka) << 6) | clip_bits(kb)) & 0xff_ffff;
                let adc = (u32::from(st.clip & 0xfff != 0) as u16).wrapping_neg() as u32;
                mem.set_lane(o + 1, 0, t[0]);
                mem.set_lane(o + 1, 1, t[1]);
                mem.set_lane(o + 3, 0, t[2] & 0xffff);
                mem.set_lane(o + 3, 1, t[3] & 0xffff);
                if mode == 1 {
                    mem.set_lane(o + 2, 3, adc);
                }
                mem.set_lane(o + 4, 3, adc);
                for (l, (a, b)) in va.iter().zip(&vb).take(3).enumerate() {
                    mem.set_lane(o + 2, l, ftoi(*a, 4));
                    mem.set_lane(o + 4, l, ftoi(*b, 4));
                }
            } else {
                let size = p[3] * Ps2F32::from_bits(0x3fb5_04f3);
                let itof15 =
                    |x: u32| Ps2F32::from_i32(x as i32) * Ps2F32::from_bits((127 - 15) << 23);
                let d1 = [itof15(p1[0]), itof15(p1[1]), zero, one];
                let d0 = [zero + d1[1], zero - d1[0], zero, one];
                // VF01.x = 0 - 1.
                let m1 = zero - one;
                let d2 = lanes(|l| d1[l] * m1);
                let d3 = lanes(|l| d0[l] * m1);
                let c = [d0, d1, d2, d3].map(|d| corner(rot3(&b, d), size, p));
                let s0 = chain(&ws, c[0], if mode == 3 { X_FIRST } else { W_FIRST });
                let s = [
                    s0,
                    chain(&ws, c[1], W_FIRST),
                    chain(&ws, c[2], W_FIRST),
                    chain(&ws, c[3], W_FIRST),
                ];
                let k = c.map(|ck| chain(&wc, ck, W_FIRST));
                let q = one / s0[3];
                let mut v = s.map(|sk| lanes(|l| sk[l] * q));
                if mode == 3 {
                    let (z, w) = depth_offset(&ws, c[0], head);
                    let q2 = one / w;
                    for vk in &mut v {
                        vk[2] = z * q2;
                    }
                }
                let flags = k.iter().fold(0, |f, kk| (f << 6) | clip_bits(*kk));
                st.clip = flags & 0xff_ffff;
                let adc = (u32::from(st.clip != 0) as u16).wrapping_neg() as u32;
                mem.set_lane(o + 1, 0, t[0]);
                mem.set_lane(o + 1, 1, t[1]);
                mem.set_lane(o + 5, 0, t[0]);
                mem.set_lane(o + 3, 1, t[1]);
                mem.set_lane(o + 3, 0, t[2] & 0xffff);
                mem.set_lane(o + 5, 1, t[3] & 0xffff);
                mem.set_lane(o + 7, 0, t[2] & 0xffff);
                mem.set_lane(o + 7, 1, t[3] & 0xffff);
                for (j, vk) in v.iter().enumerate() {
                    let a = o + 2 + 2 * j as u32;
                    mem.set_lane(a, 3, if j < 2 { 0x8000 } else { adc });
                    for (l, x) in vk.iter().take(3).enumerate() {
                        mem.set_lane(a, l, ftoi(*x, 4));
                    }
                }
            }
        }
        kick_mem(mem, out, 1 + per * n, kicks);
    }
}

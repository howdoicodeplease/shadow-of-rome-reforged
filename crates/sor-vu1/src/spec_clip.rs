//! model[13], 0x40c350: model[12]'s two-pass specular (lit pass plus
//! light-map pass, one kick) with the full six-plane clipper
//! (docs/vu1/clipping.md, model-effects.md). Used instead of model[12] for
//! parts whose sphere straddles the view volume.
//!
//! The clipper is the shared one, with a fourth record qword for the
//! light-map coordinates. A clipped piece is sent as both passes at once:
//! the two A+D blocks with PRIM + 1 (strip to fan) and the fan tags from
//! VU 0x106 and 0x101, the second with its NLOOP|EOP sign-extended (MFIR).

use crate::clip::{clip_records, itof0, itof12q, trivially_out};
use crate::effects::{blend, env_uv, gif_len};
use crate::mem::VuMem;
use crate::programs::{chain, clip_bits, ftoi, kick_mem, lanes, madd_s, mul_s, Call, Native};
use crate::programs::{VuState, V4};
use sor_ps2::Ps2F32;

const NULL_TAG: u32 = 0x100;
const FAN_TAG2: u32 = 0x101;
const VMAT: u32 = 0x102;
const FAN_TAG1: u32 = 0x106;
const FAN_OUT: u32 = 0x107;
const LC_SPILL: u32 = 0x1aa;
const ENV_A: u32 = 0x1ae;
const ENV_B: u32 = 0x1b5;
const CONST_RGBA: u32 = 0x3e7;
const R_MAT: u32 = 0x3e8;
const H_VEC: u32 = 0x3eb;
const RATE: u32 = 0x3ec;
const HDR1: u32 = 0x3ef;
const WC: u32 = 0x3f0;
const WS: u32 = 0x3f4;
const LV: u32 = 0x3fc;
const XYZ: [usize; 4] = [0, 1, 2, 3];

/// `MFIR`: a 16-bit integer register into a 32-bit lane, sign-extended.
fn mfir(v: u32) -> u32 {
    v as u16 as i16 as i32 as u32
}

#[derive(Default)]
pub(crate) struct SpecClip {
    init: bool,
    /// The next batch is the first after `MSCAL`.
    first: bool,
    alpha: u32,
    adc: u32,
    rate: Ps2F32,
    /// Clip-space history (VF05-07) and light-map history (VF09-11).
    k: [V4; 3],
    env: [V4; 3],
    /// The previous batch's last two input vertices and output ends.
    carry: [[u32; 4]; 8],
    p1_end: u32,
    p2_end: u32,
}

impl SpecClip {
    fn emit(&self, mem: &mut VuMem, poly: &[[V4; 4]], kicks: &mut Vec<Vec<u8>>) {
        let one = Ps2F32::ONE;
        kick_mem(mem, NULL_TAG, gif_len(mem, NULL_TAG), kicks);
        kick_mem(mem, NULL_TAG, gif_len(mem, NULL_TAG), kicks);
        let count = poly.len() as u32;
        let fog = mem.lane(HDR1, 3);
        let alpha = mfir(mem.lane(0x3ee, 2));
        let block = |mem: &mut VuMem, src: u32, dst: u32| {
            for k in 0..7 {
                mem.set_q(dst + k, mem.q(src + k));
            }
            let prim = mem.lane(src + 6, 0);
            mem.set_lane(dst + 6, 0, mfir((prim & 0xffff) + 1));
        };
        block(mem, ENV_A, FAN_OUT);
        let mut t1 = mem.q(FAN_TAG1);
        t1[0] = mfir(count);
        mem.set_q(FAN_OUT + 7, t1);
        let p1 = FAN_OUT + 8;
        let b2 = p1 + 3 * count;
        block(mem, ENV_B, b2);
        let mut t2 = mem.q(FAN_TAG2);
        t2[0] = mfir(count + 0x8000);
        mem.set_q(b2 + 7, t2);
        let p2 = b2 + 8;
        let v = mem.mat(VMAT);
        for (i, [k, col, st, env]) in poly.iter().enumerate() {
            let s = chain(&v, *k, XYZ);
            let q = one / s[3];
            let xyz = [ftoi(s[0] * q, 4), ftoi(s[1] * q, 4), ftoi(s[2] * q, 4), fog];
            let c = [ftoi(col[0], 0), ftoi(col[1], 0), ftoi(col[2], 0), alpha];
            let stq = |t: V4| [t[0] * q, t[1] * q, one * q].map(Ps2F32::to_bits);
            let [a, b, c2] = stq(*st);
            let [d, e, f] = stq(*env);
            let o1 = p1 + 3 * i as u32;
            let o2 = p2 + 3 * i as u32;
            mem.set_q(o1, [a, b, c2, 0]);
            mem.set_q(o1 + 1, c);
            mem.set_q(o1 + 2, xyz);
            mem.set_q(o2, [d, e, f, 0]);
            mem.set_q(o2 + 1, mem.q(CONST_RGBA));
            mem.set_q(o2 + 2, xyz);
        }
        kick_mem(mem, FAN_OUT, gif_len(mem, FAN_OUT), kicks);
    }
}

impl Native for SpecClip {
    fn call(&mut self, mem: &mut VuMem, st: &mut VuState, call: Call, kicks: &mut Vec<Vec<u8>>) {
        let one = Ps2F32::ONE;
        let zero = Ps2F32::ZERO;
        if call.entry.is_some() {
            let it = call.itop;
            let b = mem.f(it + 1);
            let base4 = [b[0], b[1], b[2], Ps2F32::from_f32_bits(128.0)];
            let lc = mem.mat(it + 10);
            for (c, col) in lc.iter().enumerate() {
                let v = lanes(|l| col[l] * base4[l]);
                mem.set_q(LC_SPILL + c as u32, v.map(Ps2F32::to_bits));
            }
            self.alpha = mfir(mem.lane(it, 2));
            self.adc = (mem.lane(it + 1, 3) | 0x8000) & 0xffff;
            self.rate = mem.f(RATE)[3];
            self.init = true;
            self.first = true;
            return;
        }
        if !self.init {
            return;
        }
        let first = std::mem::replace(&mut self.first, false);
        let top = call.top;
        let tag = mem.q(top);
        let x = tag[0] & 0xffff;
        let n = x & 0x7fff;
        let out = top + 1 + 4 * n;
        let extra = if first { 0 } else { 6 };
        if !first {
            for (k, q) in self.carry.iter().enumerate() {
                mem.set_q(top - 7 + k as u32, *q);
            }
            for k in 0..6 {
                mem.set_q(out + 8 + k, mem.q(self.p1_end - 6 + k));
            }
        }
        for k in 0..7 {
            mem.set_q(out + k, mem.q(ENV_A + k));
        }
        let mut t1 = tag;
        t1[0] = mfir(if first { n } else { n + 2 });
        mem.set_q(out + 7, t1);
        let mut p1 = out + 8 + extra;
        let out2 = out + 8 + 3 * n + extra;
        if !first {
            for k in 0..6 {
                mem.set_q(out2 + 8 + k, mem.q(self.p2_end - 6 + k));
            }
        }
        for k in 0..7 {
            mem.set_q(out2 + k, mem.q(ENV_B + k));
        }
        let mut t2 = tag;
        if !first {
            t2[0] = mfir(x + 2);
        }
        mem.set_q(out2 + 7, t2);
        let mut p2 = out2 + 8 + extra;
        let clamp = [255.0f32, 255.0, 255.0].map(Ps2F32::from_f32_bits);
        let fog_full = mem.lane(HDR1, 3);
        for i in 0..n {
            let iq = top + 1 + 4 * i;
            let pq = mem.q(iq);
            let nq = mem.q(iq + 1);
            let uv = mem.q(iq + 2);
            let hv = mem.q(iq + 3);
            let f = Ps2F32::from_bits;
            let m = blend(mem, pq, nq, hv);
            let nw = madd_s(
                madd_s(mul_s(m[0], f(nq[0])), m[1], f(nq[1])),
                m[2],
                f(nq[2]),
            );
            let pw = chain(&m, [f(pq[0]), f(pq[1]), f(pq[2]), one], XYZ);
            let pw1 = [pw[0], pw[1], pw[2], one];
            let d = chain(&mem.mat(LV), [nw[0], nw[1], nw[2], one], XYZ);
            let d = lanes(|l| d[l].max(zero));
            let sc = chain(&mem.mat(WS), pw1, XYZ);
            let q = one / sc[3];
            let c = chain(&mem.mat(LC_SPILL), d, [3, 0, 1, 2]);
            let col = [0, 1, 2].map(|l| ftoi(c[l].min(clamp[l]), 0));
            let e = env_uv(mem.mat(R_MAT), mem.f(H_VEC), nw, self.rate);
            let env = [e[0], e[1], one, zero];
            let k = chain(&mem.mat(WC), pw1, XYZ);
            self.k = [self.k[1], self.k[2], k];
            self.env = [self.env[1], self.env[2], env];
            for kk in self.k {
                st.clip = ((st.clip << 6) | clip_bits(kk)) & 0xff_ffff;
            }
            let u = itof12q(uv);
            let sta = [u[0] * q, u[1] * q, one * q, zero * q];
            let stb = lanes(|l| env[l] * q);
            let xyz = [
                ftoi(sc[0] * q, 4),
                ftoi(sc[1] * q, 4),
                ftoi(sc[2] * q, 4),
                fog_full,
            ];
            mem.set_q(p2 + 1, mem.q(CONST_RGBA));
            mem.set_q(p1, sta.map(Ps2F32::to_bits));
            mem.set_q(p2, stb.map(Ps2F32::to_bits));
            mem.set_q(p1 + 1, [col[0], col[1], col[2], self.alpha]);
            mem.set_q(p1 + 2, xyz);
            mem.set_q(p2 + 2, xyz);
            let vi05 = (hv[2] & 0x10) + u32::from(st.clip & 0x3ffff != 0);
            if vi05 != 0 {
                if vi05 & 0x11 == 1 && !trivially_out(st.clip) {
                    let rec = |j: usize, colq: u32, uvq: u32| {
                        [
                            self.k[j],
                            itof0(mem.q(colq)),
                            itof12q(mem.q(uvq)),
                            self.env[j],
                        ]
                    };
                    let tri = [
                        rec(0, p1 - 5, iq - 6),
                        rec(1, p1 - 2, iq - 2),
                        rec(2, p1 + 1, iq + 2),
                    ];
                    let poly = clip_records(tri);
                    if !poly.is_empty() {
                        self.emit(mem, &poly, kicks);
                    }
                }
                mem.set_lane(p1 + 2, 3, self.adc);
                mem.set_lane(p2 + 2, 3, self.adc);
            }
            p1 += 3;
            p2 += 3;
        }
        let end = top + 1 + 4 * n;
        for (k, q) in self.carry.iter_mut().enumerate() {
            *q = mem.q(end - 8 + k as u32);
        }
        self.p1_end = p1;
        self.p2_end = p2;
        kick_mem(mem, out, gif_len(mem, out), kicks);
    }
}

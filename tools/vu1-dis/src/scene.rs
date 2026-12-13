//! Synthetic scenes for running the game's VU1 programs, and reference
//! implementations of the formulas in `docs/vu1/` to compare against.
//!
//! Nothing here contains game data: the programs come from the user's ELF at
//! run time, and every input is generated from a fixed-seed PRNG.

use crate::elf::Image;
use crate::sim::{Kick, SimError, Vu1};
use crate::vif::Vif;
use crate::Program;
use sor_ps2::Ps2F32;

/// ITOP and the two batch buffers set up by the per-frame packet (ELF
/// 0x14d7dc-0x14d810: BASE 0x1c6, OFFSET 0x114, ITOP 0x3ee).
pub const ITOP: u16 = 0x3ee;
pub const TOPS: [u16; 2] = [0x1c6, 0x1c6 + 0x114];

/// Small deterministic PRNG (xorshift64*).
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    /// Uniform in [lo, hi), snapped to a value with a short mantissa noise.
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        let u = (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32;
        lo + (hi - lo) * u
    }
    pub fn below(&mut self, n: u32) -> u32 {
        (self.next_u64() % u64::from(n)) as u32
    }
}

/// A VU1 with the program's code loaded and its packet's constant UNPACKs
/// (only plain V4-32/S-32 without mask are supported) applied.
pub fn load(p: &Program) -> Vu1 {
    let mut v = Vu1::new(p.code.clone());
    v.itop = ITOP;
    v.top = TOPS[0];
    for c in &p.codes {
        if let Vif::Unpack(u) = &c.vif {
            if u.format == "V4-32" && !u.masked && !u.flg {
                for (k, q) in u.data.chunks(4).enumerate() {
                    let mut w = [0u32; 4];
                    w[..q.len()].copy_from_slice(q);
                    v.set_u(u.addr + k as u32, w);
                }
            }
        }
    }
    v
}

pub fn program(img: &Image, tag: u32) -> Result<Program, String> {
    crate::programs(img)?
        .into_iter()
        .find(|p| p.tag == tag)
        .ok_or_else(|| format!("no program at tag {tag:#x}"))
}

fn ps(x: f32) -> Ps2F32 {
    Ps2F32::from_f32_bits(x)
}

fn pf(bits: u32) -> Ps2F32 {
    Ps2F32::from_bits(bits)
}

/// 4x4 matrix as four VU qwords (columns).
pub type Mat = [[f32; 4]; 4];

/// Header shared by the model and stage programs (ITOP-relative).
#[derive(Debug, Clone)]
pub struct Header {
    pub alpha: u32,
    pub fog_scale: f32,
    pub base: [f32; 3],
    pub fog_word: u32,
    pub wc: Mat,
    pub ws: Mat,
    pub lc: Mat,
    pub lv: Mat,
}

impl Header {
    pub fn random(r: &mut Rng) -> Header {
        // Ws: a perspective-like map whose w stays in [4, 8] for |p| <= 2.
        let mut ws = [[0f32; 4]; 4];
        for (c, col) in ws.iter_mut().enumerate() {
            for (k, e) in col.iter_mut().enumerate() {
                *e = r.range(-0.3, 0.3);
                if c == k {
                    *e += [300.0, -220.0, 1.0e5, 0.0][k];
                }
            }
        }
        ws[3] = [
            2048.0 + r.range(-5.0, 5.0),
            2048.0 + r.range(-5.0, 5.0),
            3.0e5,
            6.0,
        ];
        ws[2][3] = r.range(0.2, 0.5);
        // Wc: near identity, so roughly |p| <= 1 is inside; some vertices go out.
        let mut wc = [[0f32; 4]; 4];
        for (c, col) in wc.iter_mut().enumerate() {
            for (k, e) in col.iter_mut().enumerate() {
                *e = r.range(-0.05, 0.05) + if c == k { 1.0 } else { 0.0 };
            }
        }
        wc[3] = [0.0, 0.0, 0.0, 1.2];
        let mut lc = [[0f32; 4]; 4];
        let mut lv = [[0f32; 4]; 4];
        for c in 0..4 {
            for k in 0..4 {
                lc[c][k] = r.range(0.0, 1.2);
                lv[c][k] = r.range(-1.0, 1.0);
            }
        }
        Header {
            alpha: 0x80 | r.below(0x7f),
            fog_scale: r.range(0.5, 2.0),
            base: [128.0, r.range(100.0, 140.0), r.range(100.0, 140.0)],
            fog_word: 0xff0,
            wc,
            ws,
            lc,
            lv,
        }
    }

    pub fn write(&self, v: &mut Vu1) {
        let b = u32::from(ITOP);
        v.set_u(b, [0, 0, self.alpha, self.fog_scale.to_bits()]);
        v.set_u(
            b + 1,
            [
                self.base[0].to_bits(),
                self.base[1].to_bits(),
                self.base[2].to_bits(),
                self.fog_word,
            ],
        );
        for (k, m) in [self.wc, self.ws, self.lc, self.lv].iter().enumerate() {
            for (c, col) in m.iter().enumerate() {
                v.set_f(b + 2 + 4 * k as u32 + c as u32, *col);
            }
        }
    }
}

fn giftag(n: u32) -> [u32; 4] {
    // NLOOP=n, EOP, PACKED, NREG=3, REGS = ST(2), RGBAQ(1), XYZF2(4)
    [n | 0x8000, 3 << 28, 0x412, 0]
}

// ---------------------------------------------------------------- model --

/// One model vertex in the `classMODEL::tag_make` layout (model-base.md §2.3).
#[derive(Debug, Clone, Copy)]
pub struct MVert {
    pub p: [f32; 3],
    pub idx_a: u32,
    pub n: [f32; 3],
    pub idx_b: u32,
    pub uv: [u16; 2],
    pub h: u16,
}

pub struct ModelScene {
    pub header: Header,
    pub joints: Vec<Mat>,
    pub batches: Vec<Vec<MVert>>,
}

impl ModelScene {
    pub fn random(seed: u64, batches: usize, per_batch: usize) -> ModelScene {
        let mut r = Rng::new(seed);
        let header = Header::random(&mut r);
        let joints: Vec<Mat> = (0..6)
            .map(|_| {
                let mut m = [[0f32; 4]; 4];
                for (c, col) in m.iter_mut().enumerate() {
                    for (k, e) in col.iter_mut().enumerate() {
                        *e = r.range(-0.2, 0.2) + if c == k { 1.0 } else { 0.0 };
                    }
                }
                m[3] = [
                    r.range(-0.3, 0.3),
                    r.range(-0.3, 0.3),
                    r.range(-0.3, 0.3),
                    1.0,
                ];
                m
            })
            .collect();
        let batches = (0..batches)
            .map(|_| {
                (0..per_batch)
                    .map(|_| {
                        let wa = r.below(32);
                        let wb = 31 - wa;
                        let flags = r.below(4) << 10; // bit 10 parity, bit 11 no-kick
                        MVert {
                            p: [r.range(-1.3, 1.3), r.range(-1.3, 1.3), r.range(-1.3, 1.3)],
                            idx_a: 4 * r.below(6),
                            n: [r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0)],
                            idx_b: if r.below(3) == 0 {
                                0
                            } else {
                                4 * (1 + r.below(5))
                            },
                            uv: [r.below(0x10000) as u16, r.below(0x10000) as u16],
                            h: (wa | (wb << 5) | flags | (r.below(2) << 15)) as u16,
                        }
                    })
                    .collect()
            })
            .collect();
        ModelScene {
            header,
            joints,
            batches,
        }
    }

    pub fn write_batch(&self, v: &mut Vu1, top: u16, b: usize) {
        let top = u32::from(top);
        let verts = &self.batches[b];
        v.set_u(top, giftag(verts.len() as u32));
        for (k, vt) in verts.iter().enumerate() {
            let q = top + 1 + 4 * k as u32;
            v.set_u(
                q,
                [
                    vt.p[0].to_bits(),
                    vt.p[1].to_bits(),
                    vt.p[2].to_bits(),
                    vt.idx_a,
                ],
            );
            v.set_u(
                q + 1,
                [
                    vt.n[0].to_bits(),
                    vt.n[1].to_bits(),
                    vt.n[2].to_bits(),
                    vt.idx_b,
                ],
            );
            v.set_u(q + 2, [u32::from(vt.uv[0]), u32::from(vt.uv[1]), 0, 0]);
            let h = u32::from(vt.h);
            v.set_u(
                q + 3,
                [
                    (h & 31) << 3,
                    ((h >> 5) & 31) << 3,
                    ((h >> 10) & 31) << 3,
                    (h >> 15) << 7,
                ],
            );
        }
    }

    /// Runs the program over all batches; returns the kicks.
    pub fn run(&self, v: &mut Vu1) -> Result<(), SimError> {
        self.header.write(v);
        for (j, m) in self.joints.iter().enumerate() {
            for (c, col) in m.iter().enumerate() {
                v.set_f(4 * j as u32 + c as u32, *col);
            }
        }
        v.run(Some(0), 100_000)?;
        for b in 0..self.batches.len() {
            let top = TOPS[b & 1];
            v.top = top;
            self.write_batch(v, top, b);
            v.run(None, 100_000)?;
        }
        Ok(())
    }
}

type V4 = [Ps2F32; 4];

fn v4(a: [f32; 4]) -> V4 {
    a.map(ps)
}

fn lanes(f: impl Fn(usize) -> Ps2F32) -> V4 {
    [f(0), f(1), f(2), f(3)]
}

fn mul_s(a: V4, s: Ps2F32) -> V4 {
    lanes(|l| a[l] * s)
}

fn madd_s(acc: V4, a: V4, s: Ps2F32) -> V4 {
    lanes(|l| a[l].mul_add(s, acc[l]))
}

/// `ACC = m[o0]*s[o0]; ACC += m[o1]*s[o1]; ...; r = ACC + m[o3]*s[o3]` with
/// the column order `order`.
fn chain(m: &[V4; 4], s: [Ps2F32; 4], order: [usize; 4]) -> V4 {
    let mut acc = mul_s(m[order[0]], s[order[0]]);
    for &c in &order[1..] {
        acc = madd_s(acc, m[c], s[c]);
    }
    acc
}

fn mat(m: &Mat) -> [V4; 4] {
    [v4(m[0]), v4(m[1]), v4(m[2]), v4(m[3])]
}

fn ftoi(x: Ps2F32, n: i32) -> u32 {
    (x * Ps2F32::from_bits(((127 + n) as u32) << 23)).to_i32() as u32
}

fn itof12(v: u32) -> Ps2F32 {
    Ps2F32::from_i32(v as i32) * Ps2F32::from_bits((127 - 12) << 23)
}

fn clip_bits(k: V4) -> u32 {
    let w = k[3].abs();
    let mut b = 0;
    for (i, x) in k.iter().take(3).enumerate() {
        if w.ps2_lt(*x) {
            b |= 1 << (2 * i);
        }
        if x.ps2_lt(-w) {
            b |= 1 << (2 * i + 1);
        }
    }
    b
}

/// Expected output of 0x40c280 (model[0]) per model-base.md §3.4, as the
/// GIF packets of each batch: one Vec of (ST, RGBAQ, XYZF2) per batch.
pub fn ref_model0(s: &ModelScene) -> Vec<Vec<[[u32; 4]; 3]>> {
    let h = &s.header;
    // The program builds this as `MULi.w VF31, VF00, I` (1.0 * I), which the
    // hardware-exact multiplier can round 1 ulp low, so do the same here.
    let w_scale = Ps2F32::ONE * pf(0x3b84_2108);
    let base4 = [ps(h.base[0]), ps(h.base[1]), ps(h.base[2]), ps(128.0)];
    let lc: [V4; 4] = mat(&h.lc).map(|c| lanes(|l| c[l] * base4[l]));
    let lv = mat(&h.lv);
    let ws = mat(&h.ws);
    let wc = mat(&h.wc);
    let joints: Vec<[V4; 4]> = s.joints.iter().map(mat).collect();
    let one = Ps2F32::ONE;
    let mut clip = 0u32;
    let clamp = [ps(255.0), ps(255.0), ps(255.0), ps(128.0)];
    let mut out = Vec::new();
    for batch in &s.batches {
        let mut b = Vec::new();
        for vt in batch {
            let ma = joints[(vt.idx_a / 4) as usize];
            let hx = (u32::from(vt.h) & 31) << 3;
            let hy = ((u32::from(vt.h) >> 5) & 31) << 3;
            let wx = Ps2F32::from_i32(hx as i32) * w_scale;
            let wy = Ps2F32::from_i32(hy as i32) * w_scale;
            let m: [V4; 4] = if vt.idx_b == 0 {
                ma
            } else {
                let mb = joints[(vt.idx_b / 4) as usize];
                [0, 1, 2, 3].map(|c| madd_s(mul_s(ma[c], wx), mb[c], wy))
            };
            let n = [ps(vt.n[0]), ps(vt.n[1]), ps(vt.n[2]), one];
            let nw = madd_s(madd_s(mul_s(m[0], n[0]), m[1], n[1]), m[2], n[2]);
            let p = [ps(vt.p[0]), ps(vt.p[1]), ps(vt.p[2]), one];
            let pw = chain(&m, p, [0, 1, 2, 3]);
            let pw1 = [pw[0], pw[1], pw[2], one];
            let nw1 = [nw[0], nw[1], nw[2], one];
            let d = chain(&lv, nw1, [0, 1, 2, 3]);
            let d = lanes(|l| d[l].max(Ps2F32::ZERO));
            let sc = chain(&ws, pw1, [0, 1, 2, 3]);
            let c = chain(&lc, d, [3, 0, 1, 2]);
            let c = lanes(|l| c[l].min(clamp[l]));
            let k = chain(&wc, pw1, [0, 1, 2, 3]);
            let q = one / sc[3];
            let st = [
                itof12(u32::from(vt.uv[0])) * q,
                itof12(u32::from(vt.uv[1])) * q,
                one * q,
                Ps2F32::ZERO * q,
            ];
            clip = ((clip << 6) | clip_bits(k)) & 0xff_ffff;
            let reject = clip & 0x3ffff != 0;
            let nokick = vt.h & (1 << 11) != 0;
            let fw = if reject || nokick {
                0x8000 | h.fog_word
            } else {
                h.fog_word
            };
            b.push([
                st.map(Ps2F32::to_bits),
                [ftoi(c[0], 0), ftoi(c[1], 0), ftoi(c[2], 0), h.alpha],
                [
                    ftoi(sc[0] * q, 4),
                    ftoi(sc[1] * q, 4),
                    ftoi(sc[2] * q, 4),
                    fw,
                ],
            ]);
        }
        out.push(b);
    }
    out
}

/// The per-vertex qwords of the kicks (GIF tag stripped), batch by batch.
pub fn kicked_vertices(kicks: &[Kick]) -> Vec<Vec<[[u32; 4]; 3]>> {
    kicks
        .iter()
        .map(|k| {
            k.blocks
                .iter()
                .flat_map(|b| b.data.chunks(3).map(|c| [c[0], c[1], c[2]]))
                .collect()
        })
        .collect()
}

// ---------------------------------------------------------------- stage --

/// One stage vertex in the `classSCR::tag_make` layout (stage.md §2.4).
#[derive(Debug, Clone, Copy)]
pub struct SVert {
    pub p: [f32; 3],
    pub n: [f32; 3],
    pub uv: [u16; 2],
    pub rgbf: [u8; 4],
}

pub struct StageScene {
    pub header: Header,
    pub batches: Vec<Vec<SVert>>,
}

impl StageScene {
    pub fn random(seed: u64, batches: usize, per_batch: usize) -> StageScene {
        let mut r = Rng::new(seed);
        let mut header = Header::random(&mut r);
        // Point lights: Lc rows = colour (0..1) and radius; Lv = positions
        // (rows x, y, z of the 4 lights) and falloff k^2.
        for k in 0..4 {
            header.lv[3][k] = r.range(0.05, 0.8);
        }
        let batches = (0..batches)
            .map(|_| {
                (0..per_batch)
                    .map(|_| SVert {
                        p: [r.range(-1.3, 1.3), r.range(-1.3, 1.3), r.range(-1.3, 1.3)],
                        n: [r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0)],
                        uv: [r.below(0x10000) as u16, r.below(0x10000) as u16],
                        rgbf: [
                            r.below(256) as u8,
                            r.below(256) as u8,
                            r.below(256) as u8,
                            r.below(4) as u8,
                        ],
                    })
                    .collect()
            })
            .collect();
        StageScene { header, batches }
    }

    pub fn write_batch(&self, v: &mut Vu1, top: u16, b: usize) {
        let top = u32::from(top);
        let verts = &self.batches[b];
        v.set_u(top, giftag(verts.len() as u32));
        for (k, vt) in verts.iter().enumerate() {
            let q = top + 1 + 4 * k as u32;
            v.set_u(
                q,
                [vt.p[0].to_bits(), vt.p[1].to_bits(), vt.p[2].to_bits(), 0],
            );
            v.set_u(
                q + 1,
                [vt.n[0].to_bits(), vt.n[1].to_bits(), vt.n[2].to_bits(), 0],
            );
            v.set_u(q + 2, [u32::from(vt.uv[0]), u32::from(vt.uv[1]), 0, 0]);
            v.set_u(q + 3, vt.rgbf.map(u32::from));
        }
    }

    pub fn run(&self, v: &mut Vu1) -> Result<(), SimError> {
        self.header.write(v);
        v.run(Some(0), 100_000)?;
        for b in 0..self.batches.len() {
            let top = TOPS[b & 1];
            v.top = top;
            self.write_batch(v, top, b);
            v.run(None, 100_000)?;
        }
        Ok(())
    }
}

/// Expected output of 0x40c3d0 (stage[0]) and, with `lit`, 0x40c420
/// (stage[2]) per stage.md §3.3 and §5.3.
pub fn ref_stage(s: &StageScene, lit: bool) -> Vec<Vec<[[u32; 4]; 3]>> {
    let h = &s.header;
    let one = Ps2F32::ONE;
    let ws = mat(&h.ws);
    let wc = mat(&h.wc);
    let base4 = [ps(h.base[0]), ps(h.base[1]), ps(h.base[2]), pf(h.fog_word)];
    let lc: [V4; 4] = mat(&h.lc).map(|c| lanes(|l| c[l] * base4[l]));
    let lv = mat(&h.lv);
    let fs = ps(h.fog_scale);
    let mut clip = 0u32;
    let mut out = Vec::new();
    for batch in &s.batches {
        let mut b = Vec::new();
        for vt in batch {
            let p = [ps(vt.p[0]), ps(vt.p[1]), ps(vt.p[2]), one];
            let sc = chain(&ws, p, [3, 0, 1, 2]);
            let k = chain(&wc, p, [0, 1, 2, 3]);
            let q = one / sc[3];
            let sw = fs * sc[2];
            let v = [sc[0] * q, sc[1] * q, sc[2] * q, (sw * q).min(ps(255.0))];
            let st = [
                itof12(u32::from(vt.uv[0])) * q,
                itof12(u32::from(vt.uv[1])) * q,
                one * q,
                Ps2F32::ZERO * q,
            ];
            let rgb = if lit {
                let c = vt.rgbf.map(|x| Ps2F32::from_i32(i32::from(x)));
                let d = [0, 1, 2].map(|r| lanes(|l| lv[r][l] - p[r]));
                let d2 = lanes(|l| {
                    let a = d[0][l] * d[0][l];
                    let a = d[1][l].mul_add(d[1][l], a);
                    d[2][l].mul_add(d[2][l], a)
                });
                let t = lanes(|l| one - d2[l] * lv[3][l]);
                let a = lanes(|l| t[l].max(Ps2F32::ZERO));
                let mut acc = lanes(|l| c[l] * one);
                for (j, &aj) in a.iter().enumerate() {
                    acc = madd_s(acc, lc[j], aj);
                }
                let col = lanes(|l| acc[l].max(Ps2F32::ZERO).min(ps(255.0)));
                [ftoi(col[0], 0), ftoi(col[1], 0), ftoi(col[2], 0)]
            } else {
                [vt.rgbf[0], vt.rgbf[1], vt.rgbf[2]].map(u32::from)
            };
            clip = ((clip << 6) | clip_bits(k)) & 0xff_ffff;
            let reject = clip & 0x3ffff != 0;
            let fog = ftoi(v[3], 4);
            let fw = if reject || vt.rgbf[3] & 2 != 0 {
                (fog & 0xffff) | 0x8000
            } else {
                fog
            };
            b.push([
                st.map(Ps2F32::to_bits),
                [rgb[0], rgb[1], rgb[2], h.alpha],
                [ftoi(v[0], 4), ftoi(v[1], 4), ftoi(v[2], 4), fw],
            ]);
        }
        out.push(b);
    }
    out
}

// ------------------------------------------------------------- survey --

/// Which synthetic input layout a program takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Model,
    Stage,
    /// `classWATER_SURFACE` grid (special.md §2).
    Water,
    /// `classPARTICLE` sprites (special.md §3).
    Particle,
    /// Unreferenced program with no known input layout.
    Other,
    /// No code (stubs, MSCAL-only).
    Empty,
}

pub fn layout_of(p: &Program) -> Layout {
    if p.code.is_empty() {
        Layout::Empty
    } else if p.users.iter().any(|u| u.starts_with("model[")) {
        Layout::Model
    } else if p
        .users
        .iter()
        .any(|u| u.starts_with("stage[") || u.contains("SCRBLOOD"))
    {
        Layout::Stage
    } else if p.users.iter().any(|u| u.contains("WATER")) {
        Layout::Water
    } else if p.users.iter().any(|u| u.contains("PARTICLE")) {
        Layout::Particle
    } else {
        Layout::Other
    }
}

fn write_mat(v: &mut Vu1, addr: u32, m: &Mat) {
    for (c, col) in m.iter().enumerate() {
        v.set_f(addr + c as u32, *col);
    }
}

/// Water smoke run (no reference): `kind` 1..=7 selects the branch.
pub fn run_water(v: &mut Vu1, seed: u64, kind: u32) -> Result<(), SimError> {
    let mut r = Rng::new(seed);
    let h = Header::random(&mut r);
    write_mat(v, 0x3f0, &h.wc);
    write_mat(v, 0x3f4, &h.ws);
    let cell = [r.range(0.05, 0.2), r.range(0.05, 0.2)];
    write_mat(
        v,
        0x3c4,
        &[
            [cell[0], 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, cell[1], 0.0],
            [-1.0, 0.0, -1.0, 1.0],
        ],
    );
    v.set_f(0x3c8, [1.0 / 512.0, 1.0 / 512.0, -0.5, r.range(0.0, 20.0)]);
    v.set_f(0x3c9, [-3.5, -3.8, 0.5, r.range(0.0, 4.0)]);
    v.set_u(
        0x3ca,
        [
            kind,
            r.range(0.0, 1.0).to_bits(),
            r.range(0.0, 1.0).to_bits(),
            r.range(0.0, 2.0).to_bits(),
        ],
    );
    v.set_u(0x3cd, giftag(40));
    write_mat(v, 0x3ce, &h.lc);
    v.run(Some(0), 100_000)?;
    for b in 0..3u32 {
        let top = [0u32, 482][(b & 1) as usize];
        v.top = top as u16;
        v.set_u(top, giftag(40));
        for i in 0..41u32 {
            let q = top + 1 + 3 * i;
            let (col, row) = (i / 2 + 4 * b, i & 1);
            v.set_u(
                q,
                [
                    col,
                    r.range(-0.6, 0.6).to_bits(),
                    row + b,
                    u32::from(col == 0),
                ],
            );
            v.set_u(
                q + 1,
                [r.below(256), r.below(256), r.below(256), r.below(256)],
            );
            v.set_u(
                q + 2,
                [
                    r.range(-1.0, 1.0).to_bits(),
                    r.range(-1.0, 1.0).to_bits(),
                    0,
                    0,
                ],
            );
        }
        v.run(None, 100_000)?;
    }
    Ok(())
}

/// Particle smoke run (no reference): `mode` 0..=3.
pub fn run_particle(v: &mut Vu1, seed: u64, mode: u32) -> Result<(), SimError> {
    let mut r = Rng::new(seed);
    let h = Header::random(&mut r);
    write_mat(v, 0x3f0, &h.wc);
    write_mat(v, 0x3f4, &h.ws);
    for e in 0..35u32 {
        let u0 = r.below(4000);
        let v0 = r.below(4000);
        v.set_u(e, [u0, v0, u0 + r.below(500), v0 + r.below(500)]);
    }
    v.set_u(
        35,
        [
            mode,
            r.below(64),
            r.range(0.5, 2.0).to_bits(),
            r.range(0.0, 2.0).to_bits(),
        ],
    );
    v.set_f(1000, [1.0, 0.0, 0.0, 0.0]);
    v.set_f(1001, [0.0, 1.0, 0.0, 0.0]);
    v.set_f(1002, [0.0, 0.0, 1.0, 0.0]);
    v.set_f(1003, [0.0, 0.0, 0.0, 1.0]);
    v.run(Some(0), 100_000)?;
    for b in 0..3u32 {
        let top = [36u32, 518][(b & 1) as usize];
        v.top = top as u16;
        let n = 32;
        v.set_u(
            top,
            [n | 0x8000, if mode >= 2 { 9 << 28 } else { 5 << 28 }, 0, 0],
        );
        for i in 0..n {
            let q = top + 1 + 3 * i;
            v.set_f(
                q,
                [
                    r.range(-1.3, 1.3),
                    r.range(-1.3, 1.3),
                    r.range(-1.3, 1.3),
                    r.range(0.01, 0.3),
                ],
            );
            let a = r.range(0.0, std::f32::consts::TAU);
            v.set_u(
                q + 1,
                [
                    (a.cos() * 32767.0) as i32 as u32,
                    (a.sin() * 32767.0) as i32 as u32,
                    0,
                    r.below(35),
                ],
            );
            v.set_u(
                q + 2,
                [r.below(256), r.below(256), r.below(256), r.below(128)],
            );
        }
        v.run(None, 100_000)?;
    }
    Ok(())
}

/// Runs a program over `seeds` random scenes with the given latencies.
/// Returns the VU state of every run (kicks, hazards, coverage).
pub fn drive(p: &Program, seeds: u64, lat: crate::sim::Latency) -> Result<Vec<Vu1>, SimError> {
    let mut out = Vec::new();
    for seed in 1..=seeds {
        let mut v = load(p);
        v.lat = lat;
        match layout_of(p) {
            Layout::Model => ModelScene::random(seed, 3, 24).run(&mut v)?,
            Layout::Stage => StageScene::random(seed, 3, 20).run(&mut v)?,
            Layout::Water => run_water(&mut v, seed, 1 + (seed as u32 % 7))?,
            Layout::Particle => run_particle(&mut v, seed, seed as u32 % 4)?,
            Layout::Other | Layout::Empty => return Ok(out),
        }
        out.push(v);
    }
    Ok(out)
}

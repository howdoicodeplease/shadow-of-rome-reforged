//! `calc.cpp`: VU0 projection helpers (retail inline asm from the decomp's
//! `include/vu0.h`, `Vu0RotTransPersClip` and `Vu0RotTransPersClipZofs`).
//!
//! The ports run the macro-mode VU0 sequence lane by lane with the same
//! `sor-ps2` operations as the oracle: ACC chains (`vmula`/`vmadda`/`vmadd`),
//! `vdiv` into Q, `vclipw` judgements, `vftoi4`/`vftoi0`.
//!
//! VU0 register state: the retail code stores the whole `vf12` quadword
//! but never writes its w lane, so `v0[3]` receives whatever an earlier
//! VU0 routine left there. The ports store 0. The game's GS packers
//! overwrite that word, but if a later port finds it read back, the sim
//! will need a persistent VU0 register file.

use sor_ps2::Ps2F32;

use super::abi::{a, r32};
use crate::gen::GenPort;
use crate::guest::Guest;

type V4 = [Ps2F32; 4];

/// Screen (perspective) matrix rows (`DAT_004d3930`).
const PERS: u32 = 0x004d_3930;
/// World-clip matrix rows (`DAT_004d38b0`).
const WORLD_CLIP: u32 = 0x004d_38b0;
/// Z-offset matrix (`DAT_004d3a70`); only row 2 is loaded.
const ZOFS_MAT: u32 = 0x004d_3a70;

/// `lqc2`: a quadword load, address forced to 16-byte alignment.
fn lqc2(g: &mut dyn Guest, addr: u32) -> V4 {
    let q = g.read_u128(addr & !15);
    std::array::from_fn(|i| Ps2F32::from_bits((q >> (32 * i)) as u32))
}

/// `sqc2` of four raw lanes.
fn sqc2(g: &mut dyn Guest, addr: u32, v: [u32; 4]) {
    let q = v
        .iter()
        .enumerate()
        .fold(0u128, |acc, (i, x)| acc | (*x as u128) << (32 * i));
    g.write_u128(addr & !15, q);
}

/// `m * (v.xyz, 1)` with the retail chain `vmulax ACC` / `vmadday ACC` /
/// `vmaddaz ACC` / `vmaddw fd, row3, vf0w`. Returns (result, ACC).
fn transform(rows: &[V4; 4], v: V4) -> (V4, V4) {
    let mut acc = [Ps2F32::ZERO; 4];
    for i in 0..4 {
        acc[i] = rows[0][i] * v[0];
        acc[i] = rows[1][i].mul_add(v[1], acc[i]);
        acc[i] = rows[2][i].mul_add(v[2], acc[i]);
    }
    let out = std::array::from_fn(|i| rows[3][i].mul_add(Ps2F32::ONE, acc[i]));
    (out, acc)
}

/// [`transform`] where only the result counts.
fn point(rows: &[V4; 4], v: V4) -> V4 {
    sor_ps2::matrix::apply(rows, [v[0], v[1], v[2], Ps2F32::ONE])
}

fn rows(g: &mut dyn Guest, base: u32) -> [V4; 4] {
    std::array::from_fn(|r| lqc2(g, base.wrapping_add(16 * r as u32)))
}

/// `vclipw.xyz fs, fs.w`: the six judgement bits of this clip.
fn clipw(v: V4) -> u32 {
    let lim = v[3].abs();
    let mut flags = 0u32;
    for (i, &x) in v.iter().take(3).enumerate() {
        if lim.ps2_lt(x) {
            flags |= 1 << (2 * i);
        }
        if x.ps2_lt(-lim) {
            flags |= 2 << (2 * i);
        }
    }
    flags
}

/// `vftoi4` / `vftoi0` lane conversion.
fn ftoi(x: Ps2F32, scale: f32) -> u32 {
    (x * Ps2F32::from_f32_bits(scale)).to_i32() as u32
}

/// `Vu0_rot_trans_pers_NClip` (0x132d50): projects `v1` to an int4 GS
/// vertex in `v0`, stores 1/w to `divw` when it is set, and returns 1 when
/// the point is inside the world-clip volume.
pub fn vu0_rot_trans_pers_nclip(g: &mut dyn Guest, v0: u32, v1: u32, divw: u32) -> u32 {
    let vf9 = lqc2(g, v1);
    let pers = rows(g, PERS);
    let _vf31 = lqc2(g, 0x0049_8b10);
    let vf11 = point(&pers, vf9);
    let clipm = rows(g, WORLD_CLIP);
    let q = Ps2F32::ONE / vf11[3];
    let vf10 = point(&clipm, vf9);
    let vf11: V4 = std::array::from_fn(|i| vf11[i] * q);
    let flags = clipw(vf10);
    if divw != 0 {
        g.write_u32(divw, q.to_bits());
    }
    let out = [
        ftoi(vf11[0], 16.0),
        ftoi(vf11[1], 16.0),
        ftoi(vf11[2], 1.0),
        0,
    ];
    sqc2(g, v0, out);
    u32::from(flags & 0x3f == 0)
}

/// `Vu0_rot_trans_pers_NClip_Zofs` (0x132c60): like
/// [`vu0_rot_trans_pers_nclip`] with the world-clip matrix passed in and a
/// depth offset `zofs` (integer, through row 2 of `DAT_004d3a70`) applied
/// to z; z is clamped to `DAT_00498b20.z` and a negative stored z also
/// counts as clipped.
///
/// Retail quirk kept: the second `vdiv` (1/w of the offset depth) only runs
/// when `divw` is set; otherwise z is scaled by the first Q.
pub fn vu0_rot_trans_pers_nclip_zofs(
    g: &mut dyn Guest,
    v0: u32,
    v1: u32,
    mt_wc: u32,
    divw: u32,
    zofs: u32,
) -> u32 {
    let vf9 = lqc2(g, v1);
    let pers = rows(g, PERS);
    let vf31 = lqc2(g, 0x0049_8b20);
    let (vf11, mut acc) = transform(&pers, vf9);
    // prot3w + qmtc2 + vitof0: only lane z (= zofs) is used.
    let vf13z = Ps2F32::from_i32(zofs as i32) * Ps2F32::ONE;
    let mut vf14 = lqc2(g, ZOFS_MAT.wrapping_add(32));
    let m0 = lqc2(g, mt_wc);
    let mut q = Ps2F32::ONE / vf11[3];
    for i in 2..4 {
        acc[i] = vf14[i].mul_add(vf13z, acc[i]);
    }
    for i in 2..4 {
        vf14[i] = pers[3][i].mul_add(Ps2F32::ONE, acc[i]);
    }
    let m1 = lqc2(g, mt_wc.wrapping_add(16));
    let m2 = lqc2(g, mt_wc.wrapping_add(32));
    let m3 = lqc2(g, mt_wc.wrapping_add(48));
    let mut vf11: V4 = std::array::from_fn(|i| vf11[i] * q);
    let q_bits = q.to_bits();
    if divw != 0 {
        q = Ps2F32::ONE / vf14[3];
        g.write_u32(divw, q_bits);
    }
    let vf10 = point(&[m0, m1, m2, m3], vf9);
    vf11[2] = vf14[2] * q;
    let flags = clipw(vf10);
    vf11[2] = vf11[2].min(vf31[2]);
    let out = [
        ftoi(vf11[0], 16.0),
        ftoi(vf11[1], 16.0),
        ftoi(vf11[2], 1.0),
        0,
    ];
    sqc2(g, v0, out);
    let mut result = flags;
    if (g.read_u32(v0.wrapping_add(8)) as i32) < 0 {
        result |= 0x20;
    }
    u32::from(result & 0x3f == 0)
}

pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x132c60,
        name: "Vu0_rot_trans_pers_NClip_Zofs__FPiPfPA4_fPfi",
        run: |g, i, _: &[Ps2F32]| {
            r32(vu0_rot_trans_pers_nclip_zofs(
                g,
                a(i, 0),
                a(i, 1),
                a(i, 2),
                a(i, 3),
                a(i, 4),
            ))
        },
    },
    GenPort {
        addr: 0x132d50,
        name: "Vu0_rot_trans_pers_NClip__FPiPfPf",
        run: |g, i, _: &[Ps2F32]| r32(vu0_rot_trans_pers_nclip(g, a(i, 0), a(i, 1), a(i, 2))),
    },
];

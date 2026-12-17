//! Hand ports of the last unverified game functions: ones whose decomp
//! source is a stub with the wrong arguments, or whose draft trips over
//! something the translator cannot express.
//!
//! Each one is value-level Rust written from the original machine code and
//! the decomp, not a copy of the PS2 stack frame. An entry is listed in
//! [`PORTS`] only after `tools/port-check` verified it against the original.
//! Entries here win over the generated draft at the same address.

// Bodies copied from drafts keep the translator's style.
#![allow(
    non_snake_case,
    unused_assignments,
    unused_mut,
    unused_parens,
    unused_variables,
    unused_braces,
    unused_labels,
    clippy::all
)]

use crate::gen::{off, GenPort};
use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

/// Verified ports.
pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x29bb50,
        name: "Ctrl01_route_location_calc__FP10classMODELP10classMODELii",
        run: run_29bb50,
    },
    GenPort {
        addr: 0x316ad0,
        name: "indicate_area_act_atr_get__15classENEMY_PLOTFP25EMPLOT_INDICATE_AREA_WORKii",
        run: run_316ad0,
    },
    GenPort {
        addr: 0x1b4f60,
        name: "weapon_throw_spd_calc2__14classCHARACTERFPfPffffffPfPi",
        run: run_1b4f60,
    },
    GenPort {
        addr: 0x216150,
        name: "button_disp__12classMESSAGEFUsUsUiUiUiUc",
        run: run_216150,
    },
    GenPort {
        addr: 0x36c210,
        name: "area081_prog__FP9classAREAi",
        run: run_36c210,
    },
    GenPort {
        addr: 0x29fcc0,
        name: "_CPK_fast_decompress_data__FPvPvUiUi",
        run: run_29fcc0,
    },
];

fn arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `Ctrl01_route_location_calc(main, sub, main_lap, sub_lap)` at
/// `0x29bb50`: returns `Ctrl01_route_location_calc_main(&main->pos,
/// main->dir, &sub->pos, main_lap, sub_lap)` (`pos` at +0x40, `dir` the
/// short at +0x62). The decomp declared it `void`, so its callers (enemy
/// approach code) read a stale `$v0`.
fn run_29bb50(g: &mut dyn Guest, int: &[u64], _float: &[Ps2F32]) -> (u64, Ps2F32) {
    let (main, sub) = (arg(int, 0) as u32, arg(int, 1) as u32);
    let mut m = Mem::new(g);
    let dir = m.r_i16(main.wrapping_add(0x62));
    m.call(
        0x29b960,
        &[
            rt::sx(main.wrapping_add(0x40)),
            dir as i64 as u64,
            rt::sx(sub.wrapping_add(0x40)),
            arg(int, 2),
            arg(int, 3),
        ],
        &[],
    )
}

/// `classENEMY_PLOT::indicate_area_act_atr_get(work, a, b)` at `0x316ad0`:
/// returns `classACT_ATR::act_atr_check(&act_atr /* 0x4e8080 */, &work->area, (u8)a, (u8)b,
/// work->no, 2)`, the attribute parameters `Human_task_move` reads. The
/// decomp declared it `void`, so the pointer was lost.
fn run_316ad0(g: &mut dyn Guest, int: &[u64], _float: &[Ps2F32]) -> (u64, Ps2F32) {
    let work = arg(int, 1) as u32;
    let mut m = Mem::new(g);
    let no = m.r_i16(work.wrapping_add(6));
    m.call(
        0x1d7cd0,
        &[
            rt::sx(0x4e8080),
            rt::sx(work.wrapping_add(0x10)),
            arg(int, 2) & 0xff,
            arg(int, 3) & 0xff,
            no as i64 as u64,
            2,
        ],
        &[],
    )
}

/// `classCHARACTER::weapon_throw_spd_calc2` at `0x1b4f60`: the draft with
/// the discriminant `spd^2 - 4 (g/2) dist` evaluated as the retail code does
/// (two plain products, then a subtraction). The translator fused it into
/// `msub.s`, which rounds differently.
fn run_1b4f60(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let f = |i: usize| float.get(i).copied().unwrap_or(Ps2F32::ZERO);
    let r = weapon_throw_spd_calc2(
        &mut Mem::with_args(g, int, float),
        arg(int, 0) as u32,
        arg(int, 1) as u32,
        arg(int, 2) as u32,
        f(0),
        f(1),
        f(2),
        f(3),
        f(4),
        arg(int, 3) as u32,
        arg(int, 4) as u32,
    );
    (0, r)
}

#[allow(
    non_snake_case,
    unused_assignments,
    unused_mut,
    unused_parens,
    unused_variables,
    clippy::all
)]
fn weapon_throw_spd_calc2(
    m: &mut Mem<'_>,
    this: u32,
    mut pos0: u32,
    mut pos1: u32,
    mut spd_xz: Ps2F32,
    mut grav_y: Ps2F32,
    mut grav_z: Ps2F32,
    mut dist_min: Ps2F32,
    mut dist_max: Ps2F32,
    mut pDist: u32,
    mut pTime: u32,
) -> Ps2F32 {
    let mut t: Ps2F32 = Ps2F32::ZERO;
    let mut dist: Ps2F32 = Ps2F32::ZERO;
    let mut dd: Ps2F32 = Ps2F32::ZERO;
    grav_z = (grav_z * Ps2F32::from_bits(0xbf800000)/* -1.0 */);
    grav_y = (grav_y * Ps2F32::from_bits(0xbf800000)/* -1.0 */);
    dist = ((m.r_f32(pos1.wrapping_add(8)) - m.r_f32(pos0.wrapping_add(8))).mul_add(
        (m.r_f32(pos1.wrapping_add(8)) - m.r_f32(pos0.wrapping_add(8))),
        ((m.r_f32(pos1) - m.r_f32(pos0)) * (m.r_f32(pos1) - m.r_f32(pos0))),
    ))
    .sqrt();
    if dist.ps2_lt(dist_min) {
        dist = dist_min;
    } else {
        if !(dist.ps2_le(dist_max)) {
            dist = dist_max;
        }
    }
    if grav_z.ps2_eq(Ps2F32::from_bits(0x00000000) /* 0.0 */) {
        t = (dist / spd_xz);
    } else {
        // Retail: div.s q = g / 2; mul.s 4 * q; mul.s (4q) * dist;
        // mul.s spd * spd; sub.s. No msub, and (4q) is the left operand.
        let four_q = Ps2F32::from_bits(0x40800000) /* 4.0 */
            * (grav_y / Ps2F32::from_bits(0x40000000)/* 2.0 */);
        dd = (spd_xz * spd_xz) - (four_q * dist);
        if dd.ps2_lt(Ps2F32::from_bits(0x00000000) /* 0.0 */) {
            t = ((-spd_xz) / grav_z);
        } else {
            t = {
                let __d = {
                    let __x = {
                        let __y = {
                            let __t1: u64 = {
                                let __f = dd;
                                m.fptodp(__f)
                            };
                            m.call(0x11f810, &[__t1], &[]).0
                        };
                        let __x = {
                            let __f = (-spd_xz);
                            m.fptodp(__f)
                        };
                        m.dp_add(__x, __y)
                    };
                    let __y = {
                        let __f = grav_y;
                        m.fptodp(__f)
                    };
                    m.dp_div(__x, __y)
                };
                m.dptofp(__d)
            };
        }
    }
    if ((pDist as u32) != 0u32) {
        m.w_f32(pDist, dist);
    }
    if ((pTime as u32) != 0u32) {
        m.w_i32(pTime, (t.to_i32() as i32));
    }
    return (((m.r_f32(pos1.wrapping_add(4)) - m.r_f32(pos0.wrapping_add(4)))
        - ((t * (grav_y * t)) / Ps2F32::from_bits(0x40000000)/* 2.0 */))
        / t);
}

/// `classMESSAGE::button_disp` at `0x216150`: the draft, except that the
/// sprite number for a pad flag with none of the listed buttons is what the
/// original leaves in `$a1` (the C reads an uninitialised local), not 0.
#[allow(
    non_snake_case,
    unused_assignments,
    unused_mut,
    unused_parens,
    unused_variables,
    unused_braces,
    unused_labels,
    clippy::all
)]
#[allow(
    non_snake_case,
    unused_assignments,
    unused_mut,
    unused_parens,
    unused_variables,
    unused_braces,
    unused_labels,
    clippy::all
)]
fn button_disp_216150_body(
    m: &mut Mem<'_>,
    this: u32,
    mut x: u16,
    mut y: u16,
    mut z: u32,
    mut pad_flag: u32,
    mut disp_flag: u32,
    mut alpha: u8,
    a1_raw: u32,
) {
    let mut mx: i16 = 0i16;
    let mut my: i16 = 0i16;
    // `no` is never set when no listed button bit is on; retail then
    // passes what `$a1` still holds: `x` as the caller passed it.
    let mut no: u32 = a1_raw;
    let mut rgba: u32 = 0u32;
    if !(pad_flag != 0) {
        return;
    }
    mx = (x as i16);
    my = (y as i16);
    if (disp_flag != 0) {
        mx = ((mx as i32).wrapping_add(
            (((m.r_i16(this.wrapping_add(0x4f4e /* classMESSAGE::mWin_ofs_x */)) as i32)
                .wrapping_add(
                    (m.r_i16(this.wrapping_add(off!(classMESSAGE, mCenter_ofs_x))) as i32),
                ) as i16) as i32),
        ) as i16);
        my = ((my as i32).wrapping_add(
            (((m.r_i16(this.wrapping_add(0x4f50 /* classMESSAGE::mWin_ofs_y */)) as i32)
                .wrapping_add(
                    (m.r_i16(this.wrapping_add(off!(classMESSAGE, mCenter_ofs_y))) as i32),
                ) as i16) as i32),
        ) as i16);
    }
    rgba = 0x808080u32;
    rgba = (rgba | ((alpha as i32).wrapping_shl(24u32) as u32));
    if ((pad_flag & 0x2000u32) != 0) {
        no = 2u32;
    } else {
        if ((pad_flag & 0x8000u32) != 0) {
            no = 3u32;
        } else {
            if ((pad_flag & 0x1000u32) != 0) {
                no = 4u32;
            } else {
                if ((pad_flag & 0x4000u32) != 0) {
                    no = 5u32;
                } else {
                    if ((pad_flag & 8u32) != 0) {
                        no = 9u32;
                    }
                }
            }
        }
    }
    let _ = {
        let __t1: u32 = m.r_u32(this /* classMESSAGE::mpSpr */);
        let __t2: u32 = no;
        let __t3: u32 = 68u32;
        let __t4: i32 = (mx as i32).wrapping_add(14i32);
        let __t5: i32 = (my as i32).wrapping_add(14i32);
        let __t6: i32 = (z as i32);
        let __t7: i32 = 4i32;
        let __t8: u32 = rgba;
        let __t9: i32 = 0x100i32;
        let __t10: i32 = 0x100i32;
        let __t11: u16 = 0u16;
        (m.call(
            0x334c00,
            &[
                rt::sx(__t1),
                rt::sx(__t2),
                rt::sx(__t3),
                __t4 as i64 as u64,
                __t5 as i64 as u64,
                __t6 as i64 as u64,
                __t7 as i64 as u64,
                rt::sx(__t8),
                __t9 as i64 as u64,
                __t10 as i64 as u64,
                __t11 as u64,
            ],
            &[],
        )
        .0 as i32)
    };
}

fn run_216150(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        button_disp_216150_body(
            &mut Mem::with_args(g, int, float),
            arg(int, 0) as u32,
            arg(int, 1) as u16,
            arg(int, 2) as u16,
            arg(int, 3) as u32,
            arg(int, 4) as u32,
            arg(int, 5) as u32,
            arg(int, 6) as u8,
            arg(int, 1) as u32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `area081_prog(area, rno)` at `0x36c210`: the draft, with `rno` passed on to
/// `area081_main(area, rno)` as retail does (the decomp declared `area081_main`
/// with one parameter).
#[allow(
    non_snake_case,
    unused_assignments,
    unused_mut,
    unused_parens,
    unused_variables,
    unused_braces,
    unused_labels,
    clippy::all
)]
#[allow(
    non_snake_case,
    unused_assignments,
    unused_mut,
    unused_parens,
    unused_variables,
    unused_braces,
    unused_labels,
    clippy::all
)]
fn area081_prog_36c210_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    if (rno == 0i32) {
        {
            let __t1: u32 = pArea;
            let __t2: i32 = rno;
            {
                let _ = m.call(0x36bbe0, &[rt::sx(__t1), __t2 as i64 as u64], &[]);
            }
        };
        let _ = {
            let __t3: u32 = 0x551c00u32;
            let __t4: u8 = area081_prog_36c210__pl_item_lv(m);
            let __t5: u32 = 24u32;
            let __t6: u8 = 1u8;
            (m.call(
                0x219da0,
                &[rt::sx(__t3), __t4 as u64, rt::sx(__t5), __t6 as u64],
                &[],
            )
            .0 as u8)
        };
        let _ = {
            let __t7: u32 = 0x551c00u32;
            let __t8: u8 = area081_prog_36c210__pl_item_lv(m);
            let __t9: u32 = 27u32;
            let __t10: u8 = 3u8;
            (m.call(
                0x219da0,
                &[rt::sx(__t7), __t8 as u64, rt::sx(__t9), __t10 as u64],
                &[],
            )
            .0 as u8)
        };
        let _ = {
            let __t11: u32 = 0x551c00u32;
            let __t12: u8 = area081_prog_36c210__pl_item_lv(m);
            let __t13: u32 = 28u32;
            let __t14: u8 = 1u8;
            (m.call(
                0x219da0,
                &[rt::sx(__t11), __t12 as u64, rt::sx(__t13), __t14 as u64],
                &[],
            )
            .0 as u8)
        };
    } else {
        {
            let __t15: u32 = pArea;
            {
                // area081_main(pArea, rno): the decomp declares one argument,
                // but retail passes `rno` on in `$a1`.
                let _ = m.call(0x36ba70, &[rt::sx(__t15), rno as i64 as u64], &[]);
            }
        };
    }
}

fn area081_prog_36c210__pl_item_lv(m: &mut Mem<'_>) -> u8 {
    return ((if area081_prog_36c210__pl_kind_is_main(m) {
        0i32
    } else {
        (if (((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 1i32) {
            1i32
        } else {
            2i32
        })
    }) as u8);
}

fn area081_prog_36c210__pl_kind_is_main(m: &mut Mem<'_>) -> bool {
    return ((((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 0i32)
        || (((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 3i32));
}

fn run_36c210(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area081_prog_36c210_body(
            &mut Mem::with_args(g, int, float),
            arg(int, 0) as u32,
            arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `_CPK_fast_decompress_data(src, dst, size, init)` at `0x29fcc0`: the LZSS
/// decoder for every CPK0 resource. The draft, except that `BS_open`,
/// `BS_get_byte` and `BS_close` are real calls to their retail functions
/// (0x29fc80, 0x29fc90, 0x29fcb0): the file is built with `-inline off`, so
/// the original calls them rather than inlining them.
#[allow(
    non_snake_case,
    unused_assignments,
    unused_mut,
    unused_parens,
    unused_variables,
    unused_braces,
    unused_labels,
    clippy::all
)]
#[allow(
    non_snake_case,
    unused_assignments,
    unused_mut,
    unused_parens,
    unused_variables,
    unused_braces,
    unused_labels,
    clippy::all
)]
fn cpk_fast_decompress_data_29fcc0_body(
    m: &mut Mem<'_>,
    mut pSrc: u32,
    mut pDst: u32,
    mut size: u32,
    mut init: u32,
) -> u32 {
    let mut dest: u32 = 0u32;
    let mut shifted: u32 = 0u32;
    dest = pDst;
    let _ = {
        let __t1: u32 = pSrc;
        // BS_open: a real call; this file is built with inlining off.
        (m.call(0x29fc80, &[rt::sx(__t1)], &[]).0 as i32)
    };
    if (init != 0) {
        m.w_i32(0x4b1d24u32, 0i32);
        'l0: loop {
            m.step();
            if !(m.r_i32(0x4b1d24u32) < 0xfeei32) {
                break;
            }
            {
                let __a = 0x53d030u32.wrapping_add((m.r_i32(0x4b1d24u32) as u32));
                let __v = 0i8;
                m.w_i8(__a, __v);
            }
            {
                let __a = 0x4b1d24u32;
                let __v = (m.r_i32(0x4b1d24u32)).wrapping_add(1i32);
                m.w_i32(__a, __v);
            }
        }
        m.w_u32(0x4b1d38u32, 0u32);
        m.w_i32(0x4b1d30u32, 0xfeei32);
        m.w_i32(0x4b1d3cu32, 0i32);
    }
    'l0: loop {
        m.step();
        if !(size != 0) {
            break 'l0;
        }
        's1: {
            match m.r_i32(0x4b1d3cu32) {
                0i32 => {
                    shifted = (m.r_u32(0x4b1d38u32)).wrapping_shr(1u32);
                    m.w_u32(0x4b1d38u32, shifted);
                    if !((shifted & 0x100u32) != 0) {
                        {
                            let __a = 0x4b1d34u32;
                            let __v = (m.call(0x29fc90, &[], &[]).0 as u8 as i32);
                            m.w_i32(__a, __v);
                        }
                        size = size.wrapping_sub(1u32);
                        {
                            let __a = 0x4b1d38u32;
                            let __v = ((m.r_i32(0x4b1d34u32) | 0xff00i32) as u32);
                            m.w_u32(__a, __v);
                        }
                    }
                    m.w_i32(0x4b1d3cu32, 1i32);
                }
                1i32 => {
                    if ((m.r_u32(0x4b1d38u32) & 1u32) != 0) {
                        {
                            let __a = 0x4b1d34u32;
                            let __v = (m.call(0x29fc90, &[], &[]).0 as u8 as i32);
                            m.w_i32(__a, __v);
                        }
                        size = size.wrapping_sub(1u32);
                        {
                            let __a = {
                                let __t2: u32 = dest;
                                dest = dest.wrapping_add(1);
                                __t2
                            };
                            let __v = (m.r_i32(0x4b1d34u32) as i8);
                            m.w_i8(__a, __v);
                        }
                        {
                            let __a = 0x53d030u32.wrapping_add((m.r_i32(0x4b1d30u32) as u32));
                            let __v = (m.r_i32(0x4b1d34u32) as i8);
                            m.w_i8(__a, __v);
                        }
                        {
                            let __a = 0x4b1d30u32;
                            let __v = (m.r_i32(0x4b1d30u32)).wrapping_add(1i32);
                            m.w_i32(__a, __v);
                        }
                        {
                            let __a = 0x4b1d30u32;
                            let __v = (m.r_i32(0x4b1d30u32) & 0xfffi32);
                            m.w_i32(__a, __v);
                        }
                        m.w_i32(0x4b1d3cu32, 0i32);
                    } else {
                        {
                            let __a = 0x4b1d24u32;
                            let __v = (m.call(0x29fc90, &[], &[]).0 as u8 as i32);
                            m.w_i32(__a, __v);
                        }
                        size = size.wrapping_sub(1u32);
                        m.w_i32(0x4b1d3cu32, 2i32);
                    }
                }
                2i32 => {
                    {
                        let __a = 0x4b1d28u32;
                        let __v = (m.call(0x29fc90, &[], &[]).0 as u8 as i32);
                        m.w_i32(__a, __v);
                    }
                    size = size.wrapping_sub(1u32);
                    {
                        let __a = 0x4b1d24u32;
                        let __v = (m.r_i32(0x4b1d24u32)
                            | (m.r_i32(0x4b1d28u32) & 240i32).wrapping_shl(4u32));
                        m.w_i32(__a, __v);
                    }
                    {
                        let __a = 0x4b1d28u32;
                        let __v = (m.r_i32(0x4b1d28u32) & 15i32).wrapping_add(2i32);
                        m.w_i32(__a, __v);
                    }
                    m.w_i32(0x4b1d2cu32, 0i32);
                    'l2: loop {
                        m.step();
                        if !(m.r_i32(0x4b1d2cu32) <= m.r_i32(0x4b1d28u32)) {
                            break;
                        }
                        {
                            let __a = 0x4b1d34u32;
                            let __v = (({
                                let __a = 0x53d030u32.wrapping_add(
                                    (((m.r_i32(0x4b1d24u32)).wrapping_add(m.r_i32(0x4b1d2cu32))
                                        & 0xfffi32) as u32),
                                );
                                m.r_i8(__a)
                            } as u8) as i32);
                            m.w_i32(__a, __v);
                        }
                        {
                            let __a = {
                                let __t3: u32 = dest;
                                dest = dest.wrapping_add(1);
                                __t3
                            };
                            let __v = (m.r_i32(0x4b1d34u32) as i8);
                            m.w_i8(__a, __v);
                        }
                        {
                            let __a = 0x53d030u32.wrapping_add((m.r_i32(0x4b1d30u32) as u32));
                            let __v = (m.r_i32(0x4b1d34u32) as i8);
                            m.w_i8(__a, __v);
                        }
                        {
                            let __a = 0x4b1d30u32;
                            let __v = (m.r_i32(0x4b1d30u32)).wrapping_add(1i32);
                            m.w_i32(__a, __v);
                        }
                        {
                            let __a = 0x4b1d30u32;
                            let __v = (m.r_i32(0x4b1d30u32) & 0xfffi32);
                            m.w_i32(__a, __v);
                        }
                        {
                            let __a = 0x4b1d2cu32;
                            let __v = (m.r_i32(0x4b1d2cu32)).wrapping_add(1i32);
                            m.w_i32(__a, __v);
                        }
                    }
                    m.w_i32(0x4b1d3cu32, 0i32);
                }
                _ => {}
            }
        }
    }
    let _ = m.call(0x29fcb0, &[], &[]); // BS_close
    return ((dest.wrapping_sub(pDst) as i32 / 1) as u32);
}

fn run_29fcc0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        let m = &mut Mem::with_args(g, int, float);
        let (src, dst, size, init) = (arg(int, 0) as u32, arg(int, 1) as u32, arg(int, 2) as u32, arg(int, 3) as u32);
        if let Some(n) = lzss_fast::decode(m, src, dst, size, init) {
            return (rt::sx(n), Ps2F32::ZERO);
        }
    }
    (
        rt::sx(cpk_fast_decompress_data_29fcc0_body(
            &mut Mem::with_args(g, int, float),
            arg(int, 0) as u32,
            arg(int, 1) as u32,
            arg(int, 2) as u32,
            arg(int, 3) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// Whether the host-speed decoder below is used (the PC setting "Fast
/// decompression"; on by default). Off runs the original byte-by-byte port.
/// Both leave identical RAM; only loading time differs.
pub static FAST_LZSS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Host-speed `_CPK_fast_decompress_data` (0x29fcc0).
///
/// Loading screens spent ~95% of their CPU here: the port above makes a
/// guest call for every source byte and ~10 global loads/stores per output
/// byte. This decoder runs the same state machine on host locals and writes
/// the same bytes to the same places (output, the 4 KiB ring at 0x53d030,
/// the globals at 0x4b1d1c..0x4b1d3c, the BS read pointer), so RAM after the
/// call is identical. Memory is touched 16 bytes at a time, with a store at
/// least every few loads, so the scheduler's spin detection (200,000 loads
/// with no store) cannot fire where the original would not. It declines
/// (the port above runs instead) when the output could overlap the source,
/// the ring or the globals, or anything is outside plain main RAM, and when
/// [`FAST_LZSS`] is off or `SOR_LZSS_SLOW` is set (for A/B checks).
mod lzss_fast {
    use crate::rt::Mem;

    const RING: u32 = 0x53d030;
    const RING_LEN: usize = 0x1000;
    const BS_START: u32 = 0x4b1d1c;
    const BS_PTR: u32 = 0x4b1d20;
    const G24: u32 = 0x4b1d24;
    const G28: u32 = 0x4b1d28;
    const G2C: u32 = 0x4b1d2c;
    const G30: u32 = 0x4b1d30;
    const G34: u32 = 0x4b1d34;
    const G38: u32 = 0x4b1d38;
    const G3C: u32 = 0x4b1d3c;
    const GLOBALS: (u64, u64) = (0x4b1d1c, 0x4b1d40);
    /// Plain kuseg main RAM (32 MiB).
    const RAM_END: u64 = 0x0200_0000;

    fn overlaps(a: (u64, u64), b: (u64, u64)) -> bool {
        a.0 < b.1 && b.0 < a.1
    }

    fn enabled() -> bool {
        use std::sync::OnceLock;
        static ENV_SLOW: OnceLock<bool> = OnceLock::new();
        super::FAST_LZSS.load(std::sync::atomic::Ordering::Relaxed)
            && !*ENV_SLOW.get_or_init(|| std::env::var_os("SOR_LZSS_SLOW").is_some())
    }

    /// Reads bytes in aligned 16-byte loads.
    struct Reader {
        line: u32,
        data: [u8; 16],
    }
    impl Reader {
        fn byte(&mut self, m: &mut Mem<'_>, a: u32) -> u8 {
            let line = a & !15;
            if line != self.line {
                self.line = line;
                self.data = m.r_u128(line).to_le_bytes();
            }
            self.data[(a & 15) as usize]
        }
    }

    /// Writes bytes in order; whole aligned 16-byte lines go out as one store.
    struct Writer {
        at: u32,
        pend: [u8; 16],
        n: usize,
    }
    impl Writer {
        fn push(&mut self, m: &mut Mem<'_>, b: u8) {
            if self.n == 0 && self.at & 15 != 0 {
                m.w_u8(self.at, b);
                self.at = self.at.wrapping_add(1);
                return;
            }
            self.pend[self.n] = b;
            self.n += 1;
            if self.n == 16 {
                m.w_u128(self.at, u128::from_le_bytes(self.pend));
                self.at = self.at.wrapping_add(16);
                self.n = 0;
            }
        }
        fn finish(&mut self, m: &mut Mem<'_>) {
            for i in 0..self.n {
                m.w_u8(self.at.wrapping_add(i as u32), self.pend[i]);
            }
            self.at = self.at.wrapping_add(self.n as u32);
            self.n = 0;
        }
    }

    pub(super) fn decode(m: &mut Mem<'_>, src: u32, dst: u32, size: u32, init: u32) -> Option<u32> {
        if !enabled() {
            return None;
        }
        // Each pair of source bytes yields at most 18 output bytes.
        let out_max = u64::from(size) * 9 + 32;
        let s = (u64::from(src), u64::from(src) + u64::from(size) + 16);
        let d = (u64::from(dst), u64::from(dst) + out_max);
        if s.1 > RAM_END || d.1 > RAM_END {
            return None;
        }
        if overlaps(d, s)
            || overlaps(d, (u64::from(RING), u64::from(RING) + RING_LEN as u64))
            || overlaps(d, GLOBALS)
            || overlaps(s, GLOBALS)
        {
            return None;
        }
        // BS_open.
        m.w_u32(BS_START, src);
        m.w_u32(BS_PTR, src);
        let mut ring = [0u8; RING_LEN];
        for i in (0..RING_LEN).step_by(16) {
            ring[i..i + 16].copy_from_slice(&m.r_u128(RING + i as u32).to_le_bytes());
        }
        let (mut g24, mut g28, mut g2c, mut g30, mut g34, mut g38, mut g3c);
        if init != 0 {
            ring[..0xfee].fill(0);
            g24 = 0xfee_i32;
            g38 = 0u32;
            g30 = 0xfee_i32;
            g3c = 0i32;
        } else {
            g24 = m.r_i32(G24);
            g38 = m.r_u32(G38);
            g30 = m.r_i32(G30);
            g3c = m.r_i32(G3C);
        }
        g28 = m.r_i32(G28);
        g2c = m.r_i32(G2C);
        g34 = m.r_i32(G34);
        let mut rd = Reader { line: u32::MAX, data: [0; 16] };
        let mut wr = Writer { at: dst, pend: [0; 16], n: 0 };
        let mut pos = src;
        let mut left = size;
        let mut get = |m: &mut Mem<'_>, pos: &mut u32| {
            let b = rd.byte(m, *pos);
            *pos = pos.wrapping_add(1);
            b
        };
        while left != 0 {
            match g3c {
                0 => {
                    g38 >>= 1;
                    if g38 & 0x100 == 0 {
                        g34 = i32::from(get(m, &mut pos));
                        left -= 1;
                        g38 = (g34 | 0xff00) as u32;
                    }
                    g3c = 1;
                }
                1 => {
                    if g38 & 1 != 0 {
                        g34 = i32::from(get(m, &mut pos));
                        left -= 1;
                        wr.push(m, g34 as u8);
                        ring[g30 as usize & 0xfff] = g34 as u8;
                        g30 = (g30 + 1) & 0xfff;
                        g3c = 0;
                    } else {
                        g24 = i32::from(get(m, &mut pos));
                        left -= 1;
                        g3c = 2;
                    }
                }
                2 => {
                    g28 = i32::from(get(m, &mut pos));
                    left -= 1;
                    g24 |= (g28 & 240) << 4;
                    g28 = (g28 & 15) + 2;
                    g2c = 0;
                    while g2c <= g28 {
                        g34 = i32::from(ring[(g24.wrapping_add(g2c) & 0xfff) as usize]);
                        wr.push(m, g34 as u8);
                        ring[g30 as usize & 0xfff] = g34 as u8;
                        g30 = (g30 + 1) & 0xfff;
                        g2c += 1;
                    }
                    g3c = 0;
                }
                // The original spins on an unknown state until `size` is
                // used up, which it never is: leave that to the port.
                _ => return None,
            }
        }
        wr.finish(m);
        for i in (0..RING_LEN).step_by(16) {
            let mut b = [0u8; 16];
            b.copy_from_slice(&ring[i..i + 16]);
            m.w_u128(RING + i as u32, u128::from_le_bytes(b));
        }
        m.w_i32(G24, g24);
        m.w_i32(G28, g28);
        m.w_i32(G2C, g2c);
        m.w_i32(G30, g30);
        m.w_i32(G34, g34);
        m.w_u32(G38, g38);
        m.w_i32(G3C, g3c);
        m.w_u32(BS_PTR, pos);
        Some(wr.at.wrapping_sub(dst))
    }
}

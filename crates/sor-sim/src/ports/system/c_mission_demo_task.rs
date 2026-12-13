//! Draft translations of `c_mission_demo_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classMISSION_DEMO_TASK::chain_to_game` at `0x2ec4b0` (384 bytes), from `c_mission_demo_task/2ec4b0_chain_to_game.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn chain_to_game_2ec4b0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    chain_to_game_2ec4b0_body(&mut m, this)
}

fn chain_to_game_2ec4b0_body(m: &mut Mem<'_>, this: u32) {
    let mut pList: u32 = 0u32;
    let mut i: i32 = 0i32;
    's0: {
        let __entry: usize =
            match (m.r_u8(this.wrapping_add(2 /* classMISSION_DEMO_TASK::mRno2 */)) as i32) {
                0i32 => 0,
                1i32 => 1,
                _ => 2,
            };
        if __entry <= 0 {
            'l1: while (({
                pList = m.r_u32(this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */));
                let __t1: u32 = pList;
                __t1
            } as u32)
                != 0u32)
            {
                m.step();
                {
                    let __t2: u32 = this;
                    let __t3: u32 = pList;
                    chain_to_game_2ec4b0__mission_demo_task_image_del(m, __t2, __t3)
                };
            }
            m.w_u8(
                this.wrapping_add(2 /* classMISSION_DEMO_TASK::mRno2 */),
                1u8,
            );
            let _ = {
                let __t4: u32 = 0x503b40u32;
                let __t5: u16 = 30u16;
                let __t6: u32 = 0u32;
                let __t7: u32 = 0u32;
                let __t8: u8 = 255u8;
                let __t9: u32 = 0xfffffdu32;
                (m.call(
                    0x21e780,
                    &[
                        rt::sx(__t4),
                        __t5 as u64,
                        rt::sx(__t6),
                        rt::sx(__t7),
                        __t8 as u64,
                        rt::sx(__t9),
                    ],
                    &[],
                )
                .0 as i32)
            };
        }
        if __entry <= 1 {
            if ({
                let __t10: u32 = 0x503b40u32;
                (m.call(0x21e8e0, &[rt::sx(__t10)], &[]).0 as i32)
            } == 0i32)
            {
                m.w_u8(this /* classMISSION_DEMO_TASK::mRno0 */, 0u8);
                m.w_u8(
                    this.wrapping_add(1 /* classMISSION_DEMO_TASK::mRno1 */),
                    0u8,
                );
                m.w_u8(
                    this.wrapping_add(2 /* classMISSION_DEMO_TASK::mRno2 */),
                    0u8,
                );
                m.w_u8(
                    this.wrapping_add(3 /* classMISSION_DEMO_TASK::mRno3 */),
                    0u8,
                );
                m.w_i16(
                    this.wrapping_add(0xe /* classMISSION_DEMO_TASK::mTimer */),
                    0i16,
                );
                i = 0i32;
                'l1: loop {
                    m.step();
                    if !(i < 5i32) {
                        break;
                    }
                    m.w_i32(0x4ea184u32.wrapping_add((i as u32).wrapping_mul(4)), 0i32);
                    m.w_i32(0x4ea170u32.wrapping_add((i as u32).wrapping_mul(4)), 0i32);
                    i = i.wrapping_add(1i32);
                }
                {
                    let __t11: u32 = 0x4bd720u32;
                    let __t12: u32 = 0x144150u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t11), rt::sx(__t12)], &[]);
                    }
                };
            } else {
                {
                    let __t13: u32 = this;
                    {
                        let _ = m.call(0x2ec3f0, &[rt::sx(__t13)], &[]);
                    }
                };
            }
            break 's0;
        }
    }
}

fn chain_to_game_2ec4b0__mission_demo_task_image_del(m: &mut Mem<'_>, this: u32, mut pList: u32) {
    let mut p: u32 = 0u32;
    p = m.r_u32(this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */));
    'l0: loop {
        m.step();
        if !(p != 0) {
            break;
        }
        if ((p as u32) == (pList as u32)) {
            if (m.r_u32(pList.wrapping_add(0x28 /* classMISSION_DEMO_IMAGE::mpBack */)) != 0) {
                {
                    let __a = (m
                        .r_u32(pList.wrapping_add(0x28 /* classMISSION_DEMO_IMAGE::mpBack */)))
                    .wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext));
                    let __v = m.r_u32(pList.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext)));
                    m.w_u32(__a, __v);
                }
            } else {
                {
                    let __a = this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */);
                    let __v = m.r_u32(pList.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext)));
                    m.w_u32(__a, __v);
                }
            }
            if (m.r_u32(pList.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext))) != 0) {
                {
                    let __a = (m.r_u32(pList.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext))))
                        .wrapping_add(0x28 /* classMISSION_DEMO_IMAGE::mpBack */);
                    let __v =
                        m.r_u32(pList.wrapping_add(0x28 /* classMISSION_DEMO_IMAGE::mpBack */));
                    m.w_u32(__a, __v);
                }
            }
            break 'l0;
        }
        p = m.r_u32(p.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext)));
    }
    {
        let __t1: u32 = 0x4bd6c0u32;
        let __t2: u32 = pList;
        {
            let _ = m.call(0x12c5c0, &[rt::sx(__t1), rt::sx(__t2)], &[]);
        }
    };
}

pub(super) fn run_2ec4b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        chain_to_game_2ec4b0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classMISSION_DEMO_IMAGE, mpNext) == 0x2c);
};

/// `classMISSION_DEMO_TASK::move_main` at `0x2ec630` (2916 bytes), from `c_mission_demo_task/2ec630_move_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_main_2ec630(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_main_2ec630_body(&mut m, this)
}

fn move_main_2ec630_body(m: &mut Mem<'_>, this: u32) {
    let mut pList: u32 = 0u32;
    let mut pNext: u32 = 0u32;
    let mut pad: u32 = 0u32;
    pad = move_main_2ec630__pad_get(m);
    if !((m.r_u32(0x4ea170u32) & 0x800000u32) != 0) {
        if ((m.r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */)) as i32) < 16i32) {
            's0: {
                match ((m.r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */)) as i32)
                    & 15i32)
                {
                    0i32 => {
                        {
                            let __t1: u32 = this;
                            let __t2: u8 = 0u8;
                            move_main_2ec630__mission_demo_task_image_set(m, __t1, __t2)
                        };
                        {
                            let __a = this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */);
                            let __v = (((m
                                .r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */))
                                as i32)
                                & 240i32)
                                .wrapping_add(16i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    _ => {}
                }
            }
        } else {
            if ((m.r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */)) as i32) < 32i32) {
                's0: {
                    let __entry: usize = match ((m
                        .r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */))
                        as i32)
                        & 15i32)
                    {
                        0i32 => 0,
                        1i32 => 1,
                        _ => 2,
                    };
                    if __entry <= 0 {
                        {
                            let __t3: u32 = this;
                            let __t4: u8 = 1u8;
                            move_main_2ec630__mission_demo_task_image_set(m, __t3, __t4)
                        };
                        {
                            let __t5 = this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */);
                            {
                                let __a = __t5;
                                let __v = ((m.r_u8(__t5) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                    if __entry <= 1 {
                        if !({
                            let __t6: u32 = this;
                            move_main_2ec630__mission_demo_task_image_end_check(m, __t6)
                        } != 0)
                        {
                            break 's0;
                        }
                        {
                            let __t7: u32 = this;
                            let __t8: u8 = 9u8;
                            move_main_2ec630__mission_demo_task_image_set(m, __t7, __t8)
                        };
                        {
                            let __t9: u32 = this;
                            let __t10: u8 = 2u8;
                            move_main_2ec630__mission_demo_task_image_set(m, __t9, __t10)
                        };
                        {
                            let __a = this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */);
                            let __v = (((m
                                .r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */))
                                as i32)
                                & 240i32)
                                .wrapping_add(16i32) as u8);
                            m.w_u8(__a, __v);
                        }
                        break 's0;
                    }
                }
            } else {
                if ((m.r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */)) as i32)
                    < 48i32)
                {
                    's0: {
                        match ((m.r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */))
                            as i32)
                            & 15i32)
                        {
                            0i32 => {
                                if !({
                                    let __t11: u32 = this;
                                    move_main_2ec630__mission_demo_task_image_end_check(m, __t11)
                                } != 0)
                                {
                                    break 's0;
                                }
                                {
                                    let __a = this
                                        .wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */);
                                    let __v =
                                        (((m.r_u8(this.wrapping_add(
                                            8, /* classMISSION_DEMO_TASK::mCut */
                                        )) as i32)
                                            & 240i32)
                                            .wrapping_add(16i32)
                                            as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            _ => {}
                        }
                    }
                } else {
                    if ((m.r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */)) as i32)
                        < 64i32)
                    {
                        's0: {
                            match ((m.r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */))
                                as i32)
                                & 15i32)
                            {
                                0i32 => {
                                    let _ = {
                                        let __t12: u32 = 0x4f0830u32;
                                        let __t15: i16 = ({
                                            let __t13 = this.wrapping_add(off!(
                                                classMISSION_DEMO_TASK,
                                                mMess_no
                                            ));
                                            let __t14: u16 = m.r_u16(__t13);
                                            {
                                                let __a = __t13;
                                                let __v = ((m.r_u16(__t13) as i32)
                                                    .wrapping_add(1i32)
                                                    as u16);
                                                m.w_u16(__a, __v);
                                            }
                                            __t14
                                        }
                                            as i16);
                                        let __t16: u8 = 255u8;
                                        let __t17: u32 = 0u32;
                                        (m.call(
                                            0x218a80,
                                            &[
                                                rt::sx(__t12),
                                                __t15 as i64 as u64,
                                                __t16 as u64,
                                                rt::sx(__t17),
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                    {
                                        let __t18 = this.wrapping_add(
                                            8, /* classMISSION_DEMO_TASK::mCut */
                                        );
                                        {
                                            let __a = __t18;
                                            let __v =
                                                ((m.r_u8(__t18) as i32).wrapping_add(1i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                                1i32 => {
                                    if (m.r_i16(0x4f5742u32) != 0) {
                                        break 's0;
                                    }
                                    {
                                        let __t19: u32 = this;
                                        let __t20: u8 = 3u8;
                                        move_main_2ec630__mission_demo_task_image_set(
                                            m, __t19, __t20,
                                        )
                                    };
                                    {
                                        let __t21: u32 = this;
                                        let __t22: u8 = 4u8;
                                        move_main_2ec630__mission_demo_task_image_set(
                                            m, __t21, __t22,
                                        )
                                    };
                                    {
                                        let __t23: u32 = this;
                                        let __t24: u8 = 5u8;
                                        move_main_2ec630__mission_demo_task_image_set(
                                            m, __t23, __t24,
                                        )
                                    };
                                    m.w_i16(
                                        this.wrapping_add(
                                            0xe, /* classMISSION_DEMO_TASK::mTimer */
                                        ),
                                        64i16,
                                    );
                                    {
                                        let __a = this.wrapping_add(
                                            8, /* classMISSION_DEMO_TASK::mCut */
                                        );
                                        let __v = (((m.r_u8(this.wrapping_add(
                                            8, /* classMISSION_DEMO_TASK::mCut */
                                        ))
                                            as i32)
                                            & 240i32)
                                            .wrapping_add(16i32)
                                            as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                _ => {}
                            }
                        }
                    } else {
                        if ((m.r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */))
                            as i32)
                            < 80i32)
                        {
                            's0: {
                                match ((m.r_u8(
                                    this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */),
                                ) as i32)
                                    & 15i32)
                                {
                                    0i32 => {
                                        if (({
                                            let __t25 = this.wrapping_add(
                                                0xe, /* classMISSION_DEMO_TASK::mTimer */
                                            );
                                            {
                                                let __a = __t25;
                                                let __v = ((m.r_i16(__t25) as i32)
                                                    .wrapping_sub(1i32)
                                                    as i16);
                                                m.w_i16(__a, __v);
                                            }
                                            let __t26: i16 = m.r_i16(__t25);
                                            __t26
                                        } as i32)
                                            == 0i32)
                                        {
                                            {
                                                let __t27 = this.wrapping_add(
                                                    8, /* classMISSION_DEMO_TASK::mCut */
                                                );
                                                {
                                                    let __a = __t27;
                                                    let __v = ((m.r_u8(__t27) as i32)
                                                        .wrapping_add(1i32)
                                                        as u8);
                                                    m.w_u8(__a, __v);
                                                }
                                            }
                                        }
                                    }
                                    1i32 => {
                                        if !({
                                            let __t28: u32 = this;
                                            move_main_2ec630__mission_demo_task_image_end_check(
                                                m, __t28,
                                            )
                                        } != 0)
                                        {
                                            break 's0;
                                        }
                                        {
                                            let __a = this.wrapping_add(
                                                8, /* classMISSION_DEMO_TASK::mCut */
                                            );
                                            let __v = (((m.r_u8(this.wrapping_add(
                                                8, /* classMISSION_DEMO_TASK::mCut */
                                            ))
                                                as i32)
                                                & 240i32)
                                                .wrapping_add(16i32)
                                                as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        } else {
                            if ((m.r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */))
                                as i32)
                                < 96i32)
                            {
                                's0: {
                                    match ((m.r_u8(
                                        this.wrapping_add(
                                            8, /* classMISSION_DEMO_TASK::mCut */
                                        ),
                                    ) as i32)
                                        & 15i32)
                                    {
                                        0i32 => {
                                            let _ = {
                                                let __t29: u32 = 0x4f0830u32;
                                                let __t32: i16 = ({
                                                    let __t30 = this.wrapping_add(off!(
                                                        classMISSION_DEMO_TASK,
                                                        mMess_no
                                                    ));
                                                    let __t31: u16 = m.r_u16(__t30);
                                                    {
                                                        let __a = __t30;
                                                        let __v = ((m.r_u16(__t30) as i32)
                                                            .wrapping_add(1i32)
                                                            as u16);
                                                        m.w_u16(__a, __v);
                                                    }
                                                    __t31
                                                }
                                                    as i16);
                                                let __t33: u8 = 255u8;
                                                let __t34: u32 = 0u32;
                                                (m.call(
                                                    0x218a80,
                                                    &[
                                                        rt::sx(__t29),
                                                        __t32 as i64 as u64,
                                                        __t33 as u64,
                                                        rt::sx(__t34),
                                                    ],
                                                    &[],
                                                )
                                                .0
                                                    as i32)
                                            };
                                            {
                                                let __t35 = this.wrapping_add(
                                                    8, /* classMISSION_DEMO_TASK::mCut */
                                                );
                                                {
                                                    let __a = __t35;
                                                    let __v = ((m.r_u8(__t35) as i32)
                                                        .wrapping_add(1i32)
                                                        as u8);
                                                    m.w_u8(__a, __v);
                                                }
                                            }
                                        }
                                        1i32 => {
                                            if (m.r_i16(0x4f5742u32) != 0) {
                                                break 's0;
                                            }
                                            {
                                                let __t36: u32 = this;
                                                let __t37: u8 = 6u8;
                                                move_main_2ec630__mission_demo_task_image_set(
                                                    m, __t36, __t37,
                                                )
                                            };
                                            {
                                                let __t38: u32 = this;
                                                let __t39: u8 = 7u8;
                                                move_main_2ec630__mission_demo_task_image_set(
                                                    m, __t38, __t39,
                                                )
                                            };
                                            {
                                                let __a = this.wrapping_add(
                                                    8, /* classMISSION_DEMO_TASK::mCut */
                                                );
                                                let __v = (((m.r_u8(this.wrapping_add(
                                                    8, /* classMISSION_DEMO_TASK::mCut */
                                                ))
                                                    as i32)
                                                    & 240i32)
                                                    .wrapping_add(16i32)
                                                    as u8);
                                                m.w_u8(__a, __v);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            } else {
                                if ((m.r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */))
                                    as i32)
                                    < 112i32)
                                {
                                    's0: {
                                        match ((m.r_u8(this.wrapping_add(
                                            8, /* classMISSION_DEMO_TASK::mCut */
                                        )) as i32)
                                            & 15i32)
                                        {
                                            0i32 => {
                                                if !({
                                                    let __t40: u32 = this;
                                                    move_main_2ec630__mission_demo_task_image_end_check(m, __t40)
                                                } != 0)
                                                {
                                                    break 's0;
                                                }
                                                {
                                                    let __a = this.wrapping_add(
                                                        8, /* classMISSION_DEMO_TASK::mCut */
                                                    );
                                                    let __v = (((m.r_u8(this.wrapping_add(
                                                        8, /* classMISSION_DEMO_TASK::mCut */
                                                    ))
                                                        as i32)
                                                        & 240i32)
                                                        .wrapping_add(16i32)
                                                        as u8);
                                                    m.w_u8(__a, __v);
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                } else {
                                    if ((m.r_u8(
                                        this.wrapping_add(
                                            8, /* classMISSION_DEMO_TASK::mCut */
                                        ),
                                    ) as i32)
                                        < 128i32)
                                    {
                                        's0: {
                                            match ((m.r_u8(this.wrapping_add(
                                                8, /* classMISSION_DEMO_TASK::mCut */
                                            ))
                                                as i32)
                                                & 15i32)
                                            {
                                                0i32 => {
                                                    let _ = {
                                                        let __t41: u32 = 0x4f0830u32;
                                                        let __t44: i16 = ({
                                                            let __t42 = this.wrapping_add(off!(
                                                                classMISSION_DEMO_TASK,
                                                                mMess_no
                                                            ));
                                                            let __t43: u16 = m.r_u16(__t42);
                                                            {
                                                                let __a = __t42;
                                                                let __v = ((m.r_u16(__t42) as i32)
                                                                    .wrapping_add(1i32)
                                                                    as u16);
                                                                m.w_u16(__a, __v);
                                                            }
                                                            __t43
                                                        }
                                                            as i16);
                                                        let __t45: u8 = 255u8;
                                                        let __t46: u32 = 0u32;
                                                        (m.call(
                                                            0x218a80,
                                                            &[
                                                                rt::sx(__t41),
                                                                __t44 as i64 as u64,
                                                                __t45 as u64,
                                                                rt::sx(__t46),
                                                            ],
                                                            &[],
                                                        )
                                                        .0
                                                            as i32)
                                                    };
                                                    {
                                                        let __t47 = this.wrapping_add(
                                                            8, /* classMISSION_DEMO_TASK::mCut */
                                                        );
                                                        {
                                                            let __a = __t47;
                                                            let __v = ((m.r_u8(__t47) as i32)
                                                                .wrapping_add(1i32)
                                                                as u8);
                                                            m.w_u8(__a, __v);
                                                        }
                                                    }
                                                }
                                                1i32 => {
                                                    if (m.r_i16(0x4f5742u32) != 0) {
                                                        break 's0;
                                                    }
                                                    let _ = {
                                                        let __t48: u32 = 0x503b40u32;
                                                        let __t49: u16 = 30u16;
                                                        let __t50: u32 = 0u32;
                                                        let __t51: u32 = 0u32;
                                                        let __t52: u8 = 255u8;
                                                        let __t53: u32 = 0xfffffdu32;
                                                        (m.call(
                                                            0x21e780,
                                                            &[
                                                                rt::sx(__t48),
                                                                __t49 as u64,
                                                                rt::sx(__t50),
                                                                rt::sx(__t51),
                                                                __t52 as u64,
                                                                rt::sx(__t53),
                                                            ],
                                                            &[],
                                                        )
                                                        .0
                                                            as i32)
                                                    };
                                                    {
                                                        let __t54 = this.wrapping_add(
                                                            8, /* classMISSION_DEMO_TASK::mCut */
                                                        );
                                                        {
                                                            let __a = __t54;
                                                            let __v = ((m.r_u8(__t54) as i32)
                                                                .wrapping_add(1i32)
                                                                as u8);
                                                            m.w_u8(__a, __v);
                                                        }
                                                    }
                                                }
                                                2i32 => {
                                                    if ({
                                                        let __t55: u32 = 0x503b40u32;
                                                        (m.call(0x21e8e0, &[rt::sx(__t55)], &[]).0
                                                            as i32)
                                                    } != 0)
                                                    {
                                                        break 's0;
                                                    }
                                                    {
                                                        let __t56: u32 = this;
                                                        let __t57: u8 = 8u8;
                                                        move_main_2ec630__mission_demo_task_image_set(m, __t56, __t57)
                                                    };
                                                    {
                                                        let __a = this.wrapping_add(
                                                            8, /* classMISSION_DEMO_TASK::mCut */
                                                        );
                                                        let __v = (((m.r_u8(this.wrapping_add(
                                                            8, /* classMISSION_DEMO_TASK::mCut */
                                                        ))
                                                            as i32)
                                                            & 240i32)
                                                            .wrapping_add(16i32)
                                                            as u8);
                                                        m.w_u8(__a, __v);
                                                    }
                                                    let _ = {
                                                        let __t58: u32 = 0x503b40u32;
                                                        let __t59: u16 = 10u16;
                                                        let __t60: u32 = 0u32;
                                                        let __t61: u32 = 0u32;
                                                        let __t62: u8 = 255u8;
                                                        let __t63: u32 = 0xfffffdu32;
                                                        (m.call(
                                                            0x21e680,
                                                            &[
                                                                rt::sx(__t58),
                                                                __t59 as u64,
                                                                rt::sx(__t60),
                                                                rt::sx(__t61),
                                                                __t62 as u64,
                                                                rt::sx(__t63),
                                                            ],
                                                            &[],
                                                        )
                                                        .0
                                                            as i32)
                                                    };
                                                }
                                                _ => {}
                                            }
                                        }
                                    } else {
                                        if ((m.r_u8(this.wrapping_add(
                                            8, /* classMISSION_DEMO_TASK::mCut */
                                        )) as i32)
                                            < 144i32)
                                        {
                                            's0: {
                                                match ((m.r_u8(this.wrapping_add(
                                                    8, /* classMISSION_DEMO_TASK::mCut */
                                                ))
                                                    as i32)
                                                    & 15i32)
                                                {
                                                    0i32 => {
                                                        if !({
                                                            let __t64: u32 = this;
                                                            move_main_2ec630__mission_demo_task_image_end_check(m, __t64)
                                                        } != 0)
                                                        {
                                                            break 's0;
                                                        }
                                                        {
                                                            let __t65 = this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */);
                                                            {
                                                                let __a = __t65;
                                                                let __v = ((m.r_u8(__t65) as i32)
                                                                    .wrapping_add(1i32)
                                                                    as u8);
                                                                m.w_u8(__a, __v);
                                                            }
                                                        }
                                                    }
                                                    1i32 => {
                                                        let _ = {
                                                            let __t66: u32 = 0x4f0830u32;
                                                            let __t69: i16 = ({
                                                                let __t67 =
                                                                    this.wrapping_add(off!(
                                                                        classMISSION_DEMO_TASK,
                                                                        mMess_no
                                                                    ));
                                                                let __t68: u16 = m.r_u16(__t67);
                                                                {
                                                                    let __a = __t67;
                                                                    let __v = ((m.r_u16(__t67)
                                                                        as i32)
                                                                        .wrapping_add(1i32)
                                                                        as u16);
                                                                    m.w_u16(__a, __v);
                                                                }
                                                                __t68
                                                            }
                                                                as i16);
                                                            let __t70: u8 = 255u8;
                                                            let __t71: u32 = 0u32;
                                                            (m.call(
                                                                0x218a80,
                                                                &[
                                                                    rt::sx(__t66),
                                                                    __t69 as i64 as u64,
                                                                    __t70 as u64,
                                                                    rt::sx(__t71),
                                                                ],
                                                                &[],
                                                            )
                                                            .0
                                                                as i32)
                                                        };
                                                        {
                                                            let __t72 = this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */);
                                                            {
                                                                let __a = __t72;
                                                                let __v = ((m.r_u8(__t72) as i32)
                                                                    .wrapping_add(1i32)
                                                                    as u8);
                                                                m.w_u8(__a, __v);
                                                            }
                                                        }
                                                    }
                                                    2i32 => {
                                                        if (m.r_i16(0x4f5742u32) != 0) {
                                                            break 's0;
                                                        }
                                                        {
                                                            let __t73 = this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */);
                                                            {
                                                                let __a = __t73;
                                                                let __v = ((m.r_u8(__t73) as i32)
                                                                    .wrapping_add(1i32)
                                                                    as u8);
                                                                m.w_u8(__a, __v);
                                                            }
                                                        }
                                                    }
                                                    3i32 => {
                                                        if !({
                                                            let __t74: u32 = this;
                                                            move_main_2ec630__mission_demo_task_image_end_check(m, __t74)
                                                        } != 0)
                                                        {
                                                            break 's0;
                                                        }
                                                        {
                                                            let __t75: u32 = 0x4000400u32;
                                                            let __t76: u32 = (this as u32);
                                                            let __t77: u32 = 0x0u32;
                                                            let __t78: u32 = 0u32;
                                                            let __t79: i8 = 0i8;
                                                            let __t80: u8 = 0u8;
                                                            {
                                                                let _ = m.call(
                                                                    0x22ba60,
                                                                    &[
                                                                        rt::sx(__t75),
                                                                        rt::sx(__t76),
                                                                        rt::sx(__t77),
                                                                        rt::sx(__t78),
                                                                        __t79 as i64 as u64,
                                                                        __t80 as u64,
                                                                    ],
                                                                    &[],
                                                                );
                                                            }
                                                        };
                                                        m.w_u8(this.wrapping_add(1 /* classMISSION_DEMO_TASK::mRno1 */), 2u8);
                                                        m.w_u8(this.wrapping_add(2 /* classMISSION_DEMO_TASK::mRno2 */), 0u8);
                                                    }
                                                    _ => {}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if ((pad & 8u32) != 0) {
            m.w_u8(
                this.wrapping_add(1 /* classMISSION_DEMO_TASK::mRno1 */),
                2u8,
            );
            m.w_u8(
                this.wrapping_add(2 /* classMISSION_DEMO_TASK::mRno2 */),
                0u8,
            );
        }
        pList = m.r_u32(this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */));
        {
            let __a = this.wrapping_add(0xa /* classMISSION_DEMO_TASK::mCut_old */);
            let __v = m.r_u8(this.wrapping_add(9 /* classMISSION_DEMO_TASK::mCut_trg */));
            m.w_u8(__a, __v);
        }
        m.w_u8(
            this.wrapping_add(9 /* classMISSION_DEMO_TASK::mCut_trg */),
            0u8,
        );
        'l0: while (pList != 0) {
            m.step();
            {
                let __t81: u32 = pList;
                let __t82: u8 = m.r_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::mCut */));
                {
                    let _ = m.call(0x2ec240, &[rt::sx(__t81), __t82 as u64], &[]);
                }
            };
            pNext = m.r_u32(pList.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext)));
            if ((m.r_u8(pList.wrapping_add(2 /* classMISSION_DEMO_IMAGE::mStatus */)) as i32)
                == 255i32)
            {
                {
                    let __t83: u32 = this;
                    let __t84: u32 = pList;
                    move_main_2ec630__mission_demo_task_image_del(m, __t83, __t84)
                };
            }
            pList = pNext;
        }
    }
    {
        let __t85: u32 = this;
        {
            let _ = m.call(0x2ec3f0, &[rt::sx(__t85)], &[]);
        }
    };
    {
        let __t86: u32 = 0x547280u32;
        {
            let _ = m.call(0x2e5460, &[rt::sx(__t86)], &[]);
        }
    };
}

fn move_main_2ec630__mission_demo_task_image_set(m: &mut Mem<'_>, this: u32, mut type_: u8) {
    let mut p: u32 = 0u32;
    if (({
        p = {
            let __t1: u32 = 0x4bd6c0u32;
            let __t2: u32 = 48u32;
            let __t3: i32 = 16i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        let __t4: u32 = p;
        __t4
    } as u32)
        != 0u32)
    {
        {
            let __t5: u32 = p;
            let __t6: u32 = 0x465ed0u32.wrapping_add((type_ as u32).wrapping_mul(0x18));
            {
                let _ = m.call(0x2ec320, &[rt::sx(__t5), rt::sx(__t6)], &[]);
            }
        };
        m.w_u8(p /* classMISSION_DEMO_IMAGE::mType */, type_);
        if ((m.r_u32(this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */)) as u32) == 0u32) {
            m.w_u32(
                this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */),
                p,
            );
            m.w_u32(
                p.wrapping_add(0x28 /* classMISSION_DEMO_IMAGE::mpBack */),
                0x0u32,
            );
            m.w_u32(
                p.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext)),
                0x0u32,
            );
        } else {
            {
                let __a = p.wrapping_add(0x28 /* classMISSION_DEMO_IMAGE::mpBack */);
                let __v = {
                    let __a = (m
                        .r_u32(this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */)))
                    .wrapping_add(0x28 /* classMISSION_DEMO_IMAGE::mpBack */);
                    m.r_u32(__a)
                };
                m.w_u32(__a, __v);
            }
            {
                let __a = p.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext));
                let __v = m.r_u32(this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */));
                m.w_u32(__a, __v);
            }
            {
                let __a = (m.r_u32(this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */)))
                    .wrapping_add(0x28 /* classMISSION_DEMO_IMAGE::mpBack */);
                let __v = p;
                m.w_u32(__a, __v);
            }
            m.w_u32(
                this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */),
                p,
            );
        }
    }
}

fn move_main_2ec630__mission_demo_task_image_end_check(m: &mut Mem<'_>, this: u32) -> i32 {
    let mut p: u32 = 0u32;
    p = m.r_u32(this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */));
    'l0: loop {
        m.step();
        if !(p != 0) {
            break;
        }
        if ((m.r_u8(p.wrapping_add(2 /* classMISSION_DEMO_IMAGE::mStatus */)) as i32) == 0i32) {
            return 0i32;
        }
        p = m.r_u32(p.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext)));
    }
    return 1i32;
}

fn move_main_2ec630__mission_demo_task_image_del(m: &mut Mem<'_>, this: u32, mut pList: u32) {
    let mut p: u32 = 0u32;
    p = m.r_u32(this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */));
    'l0: loop {
        m.step();
        if !(p != 0) {
            break;
        }
        if ((p as u32) == (pList as u32)) {
            if (m.r_u32(pList.wrapping_add(0x28 /* classMISSION_DEMO_IMAGE::mpBack */)) != 0) {
                {
                    let __a = (m
                        .r_u32(pList.wrapping_add(0x28 /* classMISSION_DEMO_IMAGE::mpBack */)))
                    .wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext));
                    let __v = m.r_u32(pList.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext)));
                    m.w_u32(__a, __v);
                }
            } else {
                {
                    let __a = this.wrapping_add(0x10 /* classMISSION_DEMO_TASK::mpTop */);
                    let __v = m.r_u32(pList.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext)));
                    m.w_u32(__a, __v);
                }
            }
            if (m.r_u32(pList.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext))) != 0) {
                {
                    let __a = (m.r_u32(pList.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext))))
                        .wrapping_add(0x28 /* classMISSION_DEMO_IMAGE::mpBack */);
                    let __v =
                        m.r_u32(pList.wrapping_add(0x28 /* classMISSION_DEMO_IMAGE::mpBack */));
                    m.w_u32(__a, __v);
                }
            }
            break 'l0;
        }
        p = m.r_u32(p.wrapping_add(off!(classMISSION_DEMO_IMAGE, mpNext)));
    }
    {
        let __t1: u32 = 0x4bd6c0u32;
        let __t2: u32 = pList;
        {
            let _ = m.call(0x12c5c0, &[rt::sx(__t1), rt::sx(__t2)], &[]);
        }
    };
}

fn move_main_2ec630__pad_get(m: &mut Mem<'_>) -> u32 {
    return m.r_u32(0x4bd2f4u32);
}

pub(super) fn run_2ec630(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_main_2ec630_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classMISSION_DEMO_IMAGE, mpNext) == 0x2c);
    assert!(core::mem::offset_of!(sor_types::classMISSION_DEMO_TASK, mMess_no) == 0xc);
};

/// `classMISSION_DEMO_TASK::main_loop` at `0x2ed1a0` (536 bytes), from `c_mission_demo_task/2ed1a0_main_loop.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_loop_2ed1a0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    main_loop_2ed1a0_body(&mut m, this)
}

fn main_loop_2ed1a0_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0xc);
    let mut i: i32 = 0i32;
    's0: {
        match (m.r_u8(this /* classMISSION_DEMO_TASK::mMode */) as i32) {
            0i32 => {
                {
                    {
                        let (__d, __s) = ((fp + 0), 0x465fc0u32);
                        m.copy(__d, __s, 0xc);
                    }
                    {
                        let __t1: u32 = 0x547280u32;
                        {
                            let _ = m.call(0x2e6390, &[rt::sx(__t1)], &[]);
                        }
                    };
                    {
                        let __t2: u32 = this;
                        let __t3: u32 = this.wrapping_add(0x18);
                        {
                            let _ = m.call(0x1d72c0, &[rt::sx(__t2), rt::sx(__t3)], &[]);
                        }
                    };
                    m.w_u8(0x4ea14bu32, 0u8);
                    m.w_u8(this /* classMISSION_DEMO_TASK::mMode */, 1u8);
                    let _ = {
                        let __t4: u32 = 0x4f0830u32;
                        let __t5: u8 = 1u8;
                        let __t6: u32 = 3u32;
                        (m.call(0x219580, &[rt::sx(__t4), __t5 as u64, rt::sx(__t6)], &[])
                            .0 as i32)
                    };
                    {
                        let __t7: u32 = 0x4bf9c0u32;
                        let __t8: u8 = 1u8;
                        {
                            let _ = m.call(0x13c830, &[rt::sx(__t7), __t8 as u64], &[]);
                        }
                    };
                    {
                        let __t9: u32 = 0x4ecd50u32;
                        let __t10: u8 = 3u8;
                        {
                            let _ = m.call(0x12feb0, &[rt::sx(__t9), __t10 as u64], &[]);
                        }
                    };
                    {
                        let __t11: u32 = 0x4ecd50u32;
                        let __t12: u8 = 3u8;
                        {
                            let _ = m.call(0x12ffa0, &[rt::sx(__t11), __t12 as u64], &[]);
                        }
                    };
                    {
                        let __t13: u32 = 0x4bf9c0u32;
                        let __t14: u8 = 1u8;
                        let __t15: u8 = (m.r_i8(0x4be2ffu32) as u8);
                        {
                            let _ =
                                m.call(0x13c030, &[rt::sx(__t13), __t14 as u64, __t15 as u64], &[]);
                        }
                    };
                    {
                        let __a = this.wrapping_add(0x14 /* classMISSION_DEMO_TASK::m14 */);
                        let __v = {
                            let __t16: u32 = 0x4ecd50u32;
                            let __t17: u8 = 3u8;
                            let __t18: u32 =
                                (((m.r_i32((fp + 0) /* MDEMO_TBL::m0 */)).wrapping_shl(8u32))
                                    .wrapping_add(16i32) as u32);
                            (m.call(0x12f0a0, &[rt::sx(__t16), __t17 as u64, rt::sx(__t18)], &[])
                                .0 as u32)
                        };
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t19: u32 = 0x504cc0u32;
                        let __t20: i32 = 4i32;
                        {
                            let _ = m.call(0x22cf90, &[rt::sx(__t19), __t20 as i64 as u64], &[]);
                        }
                    };
                    let _ = {
                        let __t21: u32 = 0x503b40u32;
                        let __t22: u16 = 60u16;
                        let __t23: u32 = 0u32;
                        let __t24: u32 = 0u32;
                        let __t25: u8 = 255u8;
                        let __t26: u32 = 0xfffffdu32;
                        (m.call(
                            0x21e680,
                            &[
                                rt::sx(__t21),
                                __t22 as u64,
                                rt::sx(__t23),
                                rt::sx(__t24),
                                __t25 as u64,
                                rt::sx(__t26),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    break 's0;
                }
            }
            1i32 => {
                's1: {
                    let __entry: usize = match (m
                        .r_u8(this.wrapping_add(1 /* classMISSION_DEMO_TASK::mStep */))
                        as i32)
                    {
                        0i32 => 0,
                        1i32 => 1,
                        2i32 => 2,
                        _ => 3,
                    };
                    if __entry <= 0 {
                        m.w_u8(
                            this.wrapping_add(1 /* classMISSION_DEMO_TASK::mStep */),
                            1u8,
                        );
                        m.w_i16(
                            this.wrapping_add(0xe /* classMISSION_DEMO_TASK::me */),
                            0i16,
                        );
                        {
                            let __a = this.wrapping_add(0xc /* classMISSION_DEMO_TASK::mc */);
                            let __v = ((m.r_i8(0x4be2ffu32) as i32).wrapping_mul(4i32) as i16);
                            m.w_i16(__a, __v);
                        }
                        m.w_u8(this.wrapping_add(8 /* classMISSION_DEMO_TASK::m8 */), 0u8);
                    }
                    if __entry <= 1 {
                        {
                            let __t27: u32 = this;
                            {
                                let _ = m.call(0x2ec630, &[rt::sx(__t27)], &[]);
                            }
                        };
                        break 's1;
                    }
                    if __entry <= 2 {
                        {
                            let __t28: u32 = this;
                            {
                                let _ = m.call(0x2ec4b0, &[rt::sx(__t28)], &[]);
                            }
                        };
                        break 's1;
                    }
                }
            }
            _ => {
                m.w_u8(this /* classMISSION_DEMO_TASK::mMode */, 0u8);
                m.w_u8(
                    this.wrapping_add(1 /* classMISSION_DEMO_TASK::mStep */),
                    0u8,
                );
                m.w_u8(
                    this.wrapping_add(2 /* classMISSION_DEMO_TASK::mRno2 */),
                    0u8,
                );
                m.w_u8(
                    this.wrapping_add(3 /* classMISSION_DEMO_TASK::mRno3 */),
                    0u8,
                );
                i = 0i32;
                'l1: loop {
                    m.step();
                    if !(i < 5i32) {
                        break;
                    }
                    m.w_u32(0x4ea184u32.wrapping_add((i as u32).wrapping_mul(4)), 0u32);
                    m.w_u32(0x4ea170u32.wrapping_add((i as u32).wrapping_mul(4)), 0u32);
                    i = i.wrapping_add(1i32);
                }
                {
                    let __t29: u32 = 0x4bd720u32;
                    let __t30: u32 = 0x144150u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t29), rt::sx(__t30)], &[]);
                    }
                };
            }
        }
    }
    m.leave(fp);
}

pub(super) fn run_2ed1a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        main_loop_2ed1a0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Mission_demo_task_main` at `0x2ed3c0` (76 bytes), from `c_mission_demo_task/2ed3c0_Mission_demo_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn mission_demo_task_main_2ed3c0(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    mission_demo_task_main_2ed3c0_body(&mut m)
}

fn mission_demo_task_main_2ed3c0_body(m: &mut Mem<'_>) {
    m.w_u8(0x550120u32, 0u8);
    m.w_u8(0x550120u32.wrapping_add(1), 0u8);
    m.w_u8(0x550120u32.wrapping_add(2), 0u8);
    m.w_u8(0x550120u32.wrapping_add(3), 0u8);
    'l0: while true {
        m.step();
        {
            let __t1: u32 = 0x550120u32;
            {
                let _ = m.call(0x2ed1a0, &[rt::sx(__t1)], &[]);
            }
        };
        {
            let __t2: u32 = 0x4bd720u32;
            let __t3: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t2), __t3 as u64], &[]);
            }
        };
    }
}

pub(super) fn run_2ed3c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        mission_demo_task_main_2ed3c0_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `mission_demo_task_main_2ed3c0_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_2ed3c0_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_2ed3c0_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_2ed3c0_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
{
            let __t1: u32 = 0x550120u32;
            {
                let _ = m.call(0x2ed1a0, &[rt::sx(__t1)], &[]);
            }
        };
{
            let __t2: u32 = 0x4bd720u32;
            let __t3: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t2), __t3 as u64], &[]);
            }
        };
}
}
}
// ---- end of resume variants ----

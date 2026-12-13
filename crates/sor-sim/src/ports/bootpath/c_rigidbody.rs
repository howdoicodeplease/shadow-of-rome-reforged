//! `c_rigidbody` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `classRIGIDBODY::move` at `0x32dec0` (868 bytes), from `c_rigidbody/32dec0_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_32dec0(g: &mut dyn Guest, this: u32, dt: Ps2F32) {
    let mut m = Mem::new(g);
    move_32dec0_body(&mut m, this, dt)
}

fn move_32dec0_body(m: &mut Mem<'_>, this: u32, mut dt: Ps2F32) {
    let fp = m.enter(0xa0);
    let mut speed: Ps2F32 = Ps2F32::ZERO;
    {
        let __a = this.wrapping_add(0x100 /* classRIGIDBODY::mImpulse_old */);
        let __v = m.r_u32(this.wrapping_add(off!(classRIGIDBODY, mImpulse)));
        m.w_u32(__a, __v);
    }
    m.w_f32(this.wrapping_add(off!(classRIGIDBODY, mImpulse)), Ps2F32::from_bits(0x00000000) /* 0.0 */);
    {
        let __t1: u32 = this.wrapping_add(0x70 /* classRIGIDBODY::mVel */);
        let __t2: u32 = this.wrapping_add(0x70 /* classRIGIDBODY::mVel */);
        let __t3: Ps2F32 = Ps2F32::from_bits(0x3f7e353f) /* 0.993 */;
        {
        let _ = m.call(0x103268, &[rt::sx(__t1), rt::sx(__t2)], &[__t3]);
    }
    };
    {
        let __t4: u32 = this.wrapping_add(0x90 /* classRIGIDBODY::mMom */);
        let __t5: u32 = this.wrapping_add(0x90 /* classRIGIDBODY::mMom */);
        let __t6: Ps2F32 = Ps2F32::from_bits(0x3f7e353f) /* 0.993 */;
        {
        let _ = m.call(0x103268, &[rt::sx(__t4), rt::sx(__t5)], &[__t6]);
    }
    };
    if ((m.r_u16(0x4be2e8u32) as i32) == 147i32) {
        speed = {
            let __t7: u32 = this.wrapping_add(off!(classRIGIDBODY, mForce));
            m.call(0x132c10, &[rt::sx(__t7)], &[]).1
        };
        if !(speed.ps2_le(Ps2F32::from_bits(0x4d3ebc20) /* 200000000.0 */)) {
            {
                let __t8: u32 = this.wrapping_add(off!(classRIGIDBODY, mForce));
                let __t9: u32 = this.wrapping_add(off!(classRIGIDBODY, mForce));
                let __t10: Ps2F32 = (Ps2F32::from_bits(0x4d3ebc20) /* 200000000.0 */ / speed);
                {
                let _ = m.call(0x103268, &[rt::sx(__t8), rt::sx(__t9)], &[__t10]);
            }
            };
        }
        speed = {
            let __t11: u32 = this.wrapping_add(off!(classRIGIDBODY, mTorque));
            m.call(0x132c10, &[rt::sx(__t11)], &[]).1
        };
        if !(speed.ps2_le(Ps2F32::from_bits(0x4cef9020) /* 125600000.0 */)) {
            {
                let __t12: u32 = this.wrapping_add(off!(classRIGIDBODY, mTorque));
                let __t13: u32 = this.wrapping_add(off!(classRIGIDBODY, mTorque));
                let __t14: Ps2F32 = (Ps2F32::from_bits(0x4cef9020) /* 125600000.0 */ / speed);
                {
                let _ = m.call(0x103268, &[rt::sx(__t12), rt::sx(__t13)], &[__t14]);
            }
            };
        }
    }
    {
        let __t15: u32 = this;
        let __t16: Ps2F32 = dt;
        {
        let _ = m.call(0x32e230, &[rt::sx(__t15)], &[__t16]);
    }
    };
    if ((m.r_u16(0x4be2e8u32) as i32) == 147i32) {
        speed = {
            let __t17: u32 = this.wrapping_add(0x70 /* classRIGIDBODY::mVel */);
            m.call(0x132c10, &[rt::sx(__t17)], &[]).1
        };
        if !(speed.ps2_le(Ps2F32::from_bits(0x40c00000) /* 6.0 */)) {
            {
                let __t18: u32 = this.wrapping_add(0x70 /* classRIGIDBODY::mVel */);
                let __t19: u32 = this.wrapping_add(0x70 /* classRIGIDBODY::mVel */);
                let __t20: Ps2F32 = (Ps2F32::from_bits(0x40c00000) /* 6.0 */ / speed);
                {
                let _ = m.call(0x103268, &[rt::sx(__t18), rt::sx(__t19)], &[__t20]);
            }
            };
        }
        speed = {
            let __t21: u32 = this.wrapping_add(0x90 /* classRIGIDBODY::mMom */);
            m.call(0x132c10, &[rt::sx(__t21)], &[]).1
        };
        if !(speed.ps2_le(Ps2F32::from_bits(0x40c00000) /* 6.0 */)) {
            {
                let __t22: u32 = this.wrapping_add(0x90 /* classRIGIDBODY::mMom */);
                let __t23: u32 = this.wrapping_add(0x90 /* classRIGIDBODY::mMom */);
                let __t24: Ps2F32 = (Ps2F32::from_bits(0x40c00000) /* 6.0 */ / speed);
                {
                let _ = m.call(0x103268, &[rt::sx(__t22), rt::sx(__t23)], &[__t24]);
            }
            };
        }
        speed = {
            let __t25: u32 = this.wrapping_add(0x80 /* classRIGIDBODY::mOmega */);
            m.call(0x132c10, &[rt::sx(__t25)], &[]).1
        };
        if !(speed.ps2_le(Ps2F32::from_bits(0x40c00000) /* 6.0 */)) {
            {
                let __t26: u32 = this.wrapping_add(0x80 /* classRIGIDBODY::mOmega */);
                let __t27: u32 = this.wrapping_add(0x80 /* classRIGIDBODY::mOmega */);
                let __t28: Ps2F32 = (Ps2F32::from_bits(0x40c00000) /* 6.0 */ / speed);
                {
                let _ = m.call(0x103268, &[rt::sx(__t26), rt::sx(__t27)], &[__t28]);
            }
            };
        }
    }
    {
        let __t29: u32 = (fp + 0);
        let __t30: u32 = this.wrapping_add(0x70 /* classRIGIDBODY::mVel */);
        let __t31: Ps2F32 = dt;
        {
        let _ = m.call(0x103268, &[rt::sx(__t29), rt::sx(__t30)], &[__t31]);
    }
    };
    {
        let __t32: u32 = (fp + 0);
        let __t33: u32 = (fp + 0);
        let __t34: u32 = this.wrapping_add(off!(classRIGIDBODY, mPos));
        {
        let _ = m.call(0x103220, &[rt::sx(__t32), rt::sx(__t33), rt::sx(__t34)], &[]);
    }
    };
    {
        let __t35: u32 = (fp + 0x50);
        let __t36: u32 = this.wrapping_add(0x80 /* classRIGIDBODY::mOmega */);
        let __t37: Ps2F32 = dt;
        {
        let _ = m.call(0x103268, &[rt::sx(__t35), rt::sx(__t36)], &[__t37]);
    }
    };
    {
        for __i in 0..64u32 {
            m.w_u8((fp + 0x60) + __i, 0);
        }
        m.w_f32((((fp + 0x60) + 0) + 0), Ps2F32::from_bits(0x00000000) /* 0.0 */);
        {
            let __a = (fp + 0x60).wrapping_add(4);
            let __v = m.r_u32((fp + 0x50).wrapping_add(8));
            m.w_u32(__a, __v);
        }
        {
            let __a = (fp + 0x60).wrapping_add(0x10);
            let __v = (-(m.r_f32((fp + 0x50).wrapping_add(8))));
            m.w_f32(__a, __v);
        }
        {
            let __a = (fp + 0x60).wrapping_add(8);
            let __v = (-(m.r_f32((fp + 0x50).wrapping_add(4))));
            m.w_f32(__a, __v);
        }
        {
            let __a = ((fp + 0x60).wrapping_add(0x10)).wrapping_add(8);
            let __v = m.r_u32((fp + 0x50));
            m.w_u32(__a, __v);
        }
        {
            let __a = (fp + 0x60).wrapping_add(0x20);
            let __v = m.r_u32((fp + 0x50).wrapping_add(4));
            m.w_u32(__a, __v);
        }
        {
            let __a = ((fp + 0x60).wrapping_add(0x20)).wrapping_add(4);
            let __v = (-(m.r_f32((fp + 0x50))));
            m.w_f32(__a, __v);
        }
        {
            let __t38: u32 = (fp + 0x10);
            let __t39: u32 = (fp + 0x60);
            let __t40: u32 = this.wrapping_add(0x30 /* classRIGIDBODY::mRot */);
            {
            let _ = m.call(0x103030, &[rt::sx(__t38), rt::sx(__t39), rt::sx(__t40)], &[]);
        }
        };
    }
    {
        let __t41: u32 = (fp + 0x10);
        let __t42: u32 = (fp + 0x10);
        let __t43: u32 = this.wrapping_add(0x30 /* classRIGIDBODY::mRot */);
        {
        let _ = m.call(0x103220, &[rt::sx(__t41), rt::sx(__t42), rt::sx(__t43)], &[]);
    }
    };
    {
        let __t44: u32 = (fp + 0x10).wrapping_add(0x10);
        let __t45: u32 = (fp + 0x10).wrapping_add(0x10);
        let __t46: u32 = (this.wrapping_add(0x30 /* classRIGIDBODY::mRot */)).wrapping_add(0x10);
        {
        let _ = m.call(0x103220, &[rt::sx(__t44), rt::sx(__t45), rt::sx(__t46)], &[]);
    }
    };
    {
        let __t47: u32 = (fp + 0x10).wrapping_add(0x20);
        let __t48: u32 = (fp + 0x10).wrapping_add(0x20);
        let __t49: u32 = (this.wrapping_add(0x30 /* classRIGIDBODY::mRot */)).wrapping_add(0x20);
        {
        let _ = m.call(0x103220, &[rt::sx(__t47), rt::sx(__t48), rt::sx(__t49)], &[]);
    }
    };
    {
        let __t50: u32 = (fp + 0x10).wrapping_add(0x20);
        let __t51: u32 = (fp + 0x10).wrapping_add(0x20);
        {
        let _ = m.call(0x1030c0, &[rt::sx(__t50), rt::sx(__t51)], &[]);
    }
    };
    {
        let __t52: u32 = (fp + 0x10);
        let __t53: u32 = (fp + 0x10).wrapping_add(0x10);
        let __t54: u32 = (fp + 0x10).wrapping_add(0x20);
        {
        let _ = m.call(0x103078, &[rt::sx(__t52), rt::sx(__t53), rt::sx(__t54)], &[]);
    }
    };
    {
        let __t55: u32 = (fp + 0x10);
        let __t56: u32 = (fp + 0x10);
        {
        let _ = m.call(0x1030c0, &[rt::sx(__t55), rt::sx(__t56)], &[]);
    }
    };
    {
        let __t57: u32 = (fp + 0x10).wrapping_add(0x10);
        let __t58: u32 = (fp + 0x10).wrapping_add(0x20);
        let __t59: u32 = (fp + 0x10);
        {
        let _ = m.call(0x103078, &[rt::sx(__t57), rt::sx(__t58), rt::sx(__t59)], &[]);
    }
    };
    {
        let __t60: u32 = this.wrapping_add(off!(classRIGIDBODY, mPos));
        let __t61: u32 = (fp + 0);
        move_32dec0__scevu0copyvector(m, __t60, __t61)
    };
    m.w_f32((this.wrapping_add(off!(classRIGIDBODY, mPos))).wrapping_add(0xc), Ps2F32::from_bits(0x3f800000) /* 1.0 */);
    {
        let __t62: u32 = this.wrapping_add(0x30 /* classRIGIDBODY::mRot */);
        let __t63: u32 = (fp + 0x10);
        move_32dec0__scevu0copymatrix(m, __t62, __t63)
    };
    {
        let __t64: u32 = this.wrapping_add(0xc0 /* classRIGIDBODY::mAxis */);
        let __t65: u32 = (fp + 0x10);
        move_32dec0__scevu0copyvector(m, __t64, __t65)
    };
    {
        let __t66: u32 = (this.wrapping_add(0xc0 /* classRIGIDBODY::mAxis */)).wrapping_add(0x10);
        let __t67: u32 = (fp + 0x10).wrapping_add(0x10);
        move_32dec0__scevu0copyvector(m, __t66, __t67)
    };
    {
        let __t68: u32 = (this.wrapping_add(0xc0 /* classRIGIDBODY::mAxis */)).wrapping_add(0x20);
        let __t69: u32 = (fp + 0x10).wrapping_add(0x20);
        move_32dec0__scevu0copyvector(m, __t68, __t69)
    };
    {
        let __t70: u32 = (this.wrapping_add(0xc0 /* classRIGIDBODY::mAxis */)).wrapping_add(0x30);
        let __t71: u32 = this.wrapping_add(off!(classRIGIDBODY, mPos));
        move_32dec0__scevu0copyvector(m, __t70, __t71)
    };
    m.leave(fp);
}

/// `sceVu0CopyVector`: retail inline assembly, ported in `vu0lib`.
fn move_32dec0__scevu0copyvector(m: &mut Mem<'_>, p0: u32, p1: u32) {
    crate::vu0lib::vu0_copy_vector(m, p0, p1)
}

/// `sceVu0CopyMatrix`: retail inline assembly, ported in `vu0lib`.
fn move_32dec0__scevu0copymatrix(m: &mut Mem<'_>, p0: u32, p1: u32) {
    crate::vu0lib::vu0_copy_matrix(m, p0, p1)
}

pub(super) fn run_32dec0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_32dec0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, float.get(0).copied().unwrap_or(Ps2F32::ZERO));
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classRIGIDBODY, mForce) == 0xa0);
    assert!(core::mem::offset_of!(sor_types::classRIGIDBODY, mImpulse) == 0x104);
    assert!(core::mem::offset_of!(sor_types::classRIGIDBODY, mPos) == 0x20);
    assert!(core::mem::offset_of!(sor_types::classRIGIDBODY, mTorque) == 0xb0);
};


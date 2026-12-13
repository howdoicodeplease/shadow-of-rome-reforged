//! `c_physics`: rigid-body/joint physics attached to a model.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Size of one `PHYSICS_JNT` record.
const JNT_SIZE: u32 = 0xa0;
/// Size of one `classRIGIDBODY` record.
const RIGID_SIZE: u32 = 0x110;

/// `PHYSICS_get_total_vertex_num(classMODEL*, unsigned int jnt_no)` at
/// 0x32c0e0.
///
/// Scans the model's parts (count u16 at +0x68, parts array at +0x78 with
/// 0x50-byte records, groups array at +0x7c with 0x180-byte records). For
/// the first physics part (flag 0x80 at part +0x28) whose first mesh is
/// bound to joint `jnt_no` (top six bits of the mesh's first byte), returns
/// that mesh's vertex count (u16); else 0.
pub fn physics_get_total_vertex_num(g: &mut dyn Guest, model: u32, jnt_no: u64) -> u32 {
    let count = u32::from(g.read_u16(model.wrapping_add(0x68)));
    if count == 0 {
        return 0;
    }
    let mut group = g.read_u32(model.wrapping_add(0x7c));
    let mut part = g.read_u32(model.wrapping_add(0x78));
    let mut n = 0u32;
    loop {
        if g.read_u8(part.wrapping_add(0x28)) & 0x80 != 0 {
            let tbl = g.read_u32(group.wrapping_add(0x14));
            let mesh = g.read_u32(tbl);
            let src = g.read_u32(mesh.wrapping_add(0x10));
            let jnt = u64::from(g.read_u8(src) >> 2);
            if jnt == jnt_no {
                return u32::from(g.read_u16(mesh));
            }
        }
        n += 1;
        group = group.wrapping_add(0x180);
        part = part.wrapping_add(0x50);
        if n >= count {
            return 0;
        }
    }
}

pub fn physics_get_total_vertex_num_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = physics_get_total_vertex_num(g, i[0] as u32, i[1]);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classPHYSICS::get_hit_power(unsigned int)` at 0x32c2a0.
///
/// Returns `mImpulse_max` (+0x100) of rigid body `no` in `mpRigid` (+0x10).
pub fn physics_get_hit_power(g: &mut dyn Guest, this: u32, no: u32) -> Ps2F32 {
    let rigid = g.read_u32(this.wrapping_add(0x10));
    let p = rigid.wrapping_add(no.wrapping_mul(RIGID_SIZE));
    g.read_f32(p.wrapping_add(0x100))
}

pub fn physics_get_hit_power_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = physics_get_hit_power(g, i[0] as u32, i[1] as u32);
    (0, r)
}

/// `classPHYSICS::get_hit_pos(unsigned int, float*)` at 0x32c2c0.
///
/// If joint `no` (in `mpJnt` at +0xc) registered a hit (u16 at +0x92), copies
/// its hit position (quadword at +0x80) to `hit_pos` and returns the low byte
/// of its hit power (+0x7c); else returns 0.
pub fn physics_get_hit_pos(g: &mut dyn Guest, this: u32, no: u32, hit_pos: u32) -> u32 {
    let jnt = g.read_u32(this.wrapping_add(0xc));
    let p = jnt.wrapping_add(no.wrapping_mul(JNT_SIZE));
    if g.read_u16(p.wrapping_add(0x92)) == 0 {
        return 0;
    }
    let v = g.read_u128(p.wrapping_add(0x80) & !0xf);
    g.write_u128(hit_pos & !0xf, v);
    g.read_u32(p.wrapping_add(0x7c)) & 0xff
}

pub fn physics_get_hit_pos_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = physics_get_hit_pos(g, i[0] as u32, i[1] as u32, i[2] as u32);
    (u64::from(r), Ps2F32::ZERO)
}

/// `classPHYSICS::physics_jnt_disable(unsigned int)` at 0x32c310.
///
/// Switches joint `no` off: clears `active` (+0x0), `hit_count` (+0x7c),
/// `hit_status` (+0x90) and `hit_trg` (+0x92).
pub fn physics_jnt_disable(g: &mut dyn Guest, this: u32, no: u32) {
    let jnt = g.read_u32(this.wrapping_add(0xc));
    let p = jnt.wrapping_add(no.wrapping_mul(JNT_SIZE));
    g.write_u8(p, 0);
    g.write_u32(p.wrapping_add(0x7c), 0);
    g.write_u16(p.wrapping_add(0x90), 0);
    g.write_u16(p.wrapping_add(0x92), 0);
}

pub fn physics_jnt_disable_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    physics_jnt_disable(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}

/// `classPHYSICS::draw()` at 0x32c700. Does nothing in retail.
pub fn physics_draw(_g: &mut dyn Guest, _this: u32) {}

pub fn physics_draw_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    physics_draw(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

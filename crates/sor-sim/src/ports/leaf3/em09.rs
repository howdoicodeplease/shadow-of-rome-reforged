//! `em09`: enemy 0x09, a guard with an alert level.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Global "alert cancelled" flag tested by `Em09_alert_off_check`.
const ALERT_OFF: u32 = 0x4e_7cff;

/// `Em09_alert_off_check(classEMNPC_EX*)` at 0x300180.
///
/// When the global alert-off flag is set, clears the guard's suspicion
/// level (+0x75f) and timer (+0x7c2) and returns 1; otherwise returns 0.
pub fn em09_alert_off_check(g: &mut dyn Guest, em: u32) -> i32 {
    if g.read_i8(ALERT_OFF) != 0 {
        g.write_u8(em.wrapping_add(1887), 0);
        g.write_u16(em.wrapping_add(1986), 0);
        1
    } else {
        0
    }
}

pub fn em09_alert_off_check_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = em09_alert_off_check(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `em09_move(classEMNPC_EX*)` at 0x303d00.
///
/// Unless `mCondition2` bit 7 (+0x30) is set, mirrors whether the word at
/// +0x51c is non-zero into the byte at +0x48e.
pub fn em09_move(g: &mut dyn Guest, em: u32) {
    if g.read_u64(em.wrapping_add(48)) & 0x80 == 0 {
        let v = g.read_u32(em.wrapping_add(1308)) != 0;
        g.write_u8(em.wrapping_add(1166), v as u8);
    }
}

pub fn em09_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em09_move(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

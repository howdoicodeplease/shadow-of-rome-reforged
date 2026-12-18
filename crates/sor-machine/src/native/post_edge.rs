//! Guest-side values for the native edge detect 2, depth of field 3,
//! anti-flicker 6 and edge antialias 10 (`PostDraw::extra`; the passes are
//! in `sor-render` `post_edge.rs`, which says what each value means).
//!
//! Everything here is worked out the way the game does it, with the PS2's
//! float rules where the game uses floats, so the native passes get the
//! same numbers the effect's own packet holds.

use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

/// The effects that take values from [`extra`], a bit per `SCREFC_ID_*`.
pub const IDS: u32 = (1 << 2) | (1 << 3) | (1 << 6) | (1 << 10);

/// `SYS_VIDEO::mode` (0x551400 + 2): 2 is the 512x256 display buffer the
/// anti-flicker pass reads back squeezed to 224 lines.
const VIDEO_MODE: u32 = 0x0055_1402;
/// The matrix `screfc_z_to_zbuf` projects depths with.
const Z_MATRIX: u32 = 0x004d_3a70;

/// `PostDraw::extra` for effect `id` (`this`: the `classSCREFC`, `wk`:
/// the effect's work), read after `apply_effect`. The first value is always
/// the video mode.
pub fn extra(g: &mut dyn Guest, _this: u32, wk: u32, id: u8) -> Vec<u32> {
    let mut out = vec![u32::from(g.read_u8(VIDEO_MODE))];
    match id {
        // SCREFC_EDGE_DETECT: the weight d[i] its first CLUT gives frame
        // alpha i (`make_clut` 0x2b9470, then (i * id) >> 7).
        2 => {
            let ids: Vec<u32> = (0..10).map(|k| u32::from(g.read_u8(wk + 0x20 + k))).chain([0]).collect();
            out.extend((0..256u32).map(|i| (i * ids[object_slot(i)]) >> 7));
        }
        // SCREFC_DEPTH_OF_FIELD: power, then per step the two depths
        // (`screfc_z_to_zbuf` of start + az * (2i + 1) and start + az * 2i).
        3 => {
            let start = Ps2F32::from_bits(g.read_u32(wk + 0x10));
            let end = Ps2F32::from_bits(g.read_u32(wk + 0x14));
            let power = g.read_u32(wk + 0x18);
            out.push(power.min(64));
            if power != 0 {
                let m: Vec<Ps2F32> = (0..16).map(|k| Ps2F32::from_bits(g.read_u32(Z_MATRIX + 4 * k))).collect();
                let az = (end - start) / sor_sim::rt::f32_from_u32(power.wrapping_mul(2).wrapping_sub(1));
                for i in 0..power.min(64) {
                    let z1 = start + az * sor_sim::rt::f32_from_u32(i * 2 + 1);
                    let z2 = start + az * sor_sim::rt::f32_from_u32(i * 2);
                    out.push(z_to_zbuf(&m, z1));
                    out.push(z_to_zbuf(&m, z2));
                }
            }
        }
        // SCREFC_EDGE_ANTIALIASE: the alpha CLUT of its mask pass
        // (`make_clut` 0x2b9390 over level/level_t, folded by sign).
        10 => {
            let level: Vec<u8> = (0..16).map(|k| g.read_u8(wk + 0x20 + k)).collect();
            let level_t: Vec<u8> = (0..16).map(|k| g.read_u8(wk + 0x30 + k)).collect();
            let num = g.read_u32(wk + 0x40);
            out.extend(fold(&level_table(&level, &level_t, num)));
        }
        _ => {}
    }
    out
}

/// The edge antialias mask CLUT: entry i is the level at twice |i| with i
/// read as a signed byte. Entry 128 reads one past the table (stack the
/// game left at 0 in every trace).
fn fold(table: &[u32]) -> Vec<u32> {
    (0..256u32)
        .map(|i| {
            let v = if i & 0x80 != 0 { (i ^ 255) + 1 } else { i };
            table.get((v * 2) as usize).copied().unwrap_or(0)
        })
        .collect()
}

/// Which of the ten `object_id` bytes `make_clut` (0x2b9470) puts in entry
/// `i`: 0..=128 slot 6, 129..=187 slot 9, 188..=246 slot 8, 248..=255 slots
/// 0..7. Entry 247 is never written (10: taken as 0).
fn object_slot(i: u32) -> usize {
    match i {
        0..=128 => 6,
        129..=187 => 9,
        188..=246 => 8,
        248..=255 => (i - 248) as usize,
        _ => 10,
    }
}

/// `screfc_z_to_zbuf`: (0, 0, z, 1) through the matrix (as
/// `sceVu0ApplyMatrix`), z / w, negative to 0, to an integer.
fn z_to_zbuf(m: &[Ps2F32], z: Ps2F32) -> u32 {
    let lane = |i: usize| {
        let acc = m[i] * Ps2F32::ZERO;
        let acc = m[4 + i].mul_add(Ps2F32::ZERO, acc);
        let acc = m[8 + i].mul_add(z, acc);
        m[12 + i].mul_add(Ps2F32::from_bits(0x3f80_0000), acc)
    };
    let mut d = lane(2) / lane(3);
    if d.ps2_lt(Ps2F32::ZERO) {
        d = Ps2F32::ZERO;
    }
    sor_sim::rt::u32_from_f32(d)
}

/// `make_clut` (0x2b9390): 256 levels interpolated between the `num` keys
/// `level` at indices `level_t`; past the last key 0. Fewer than 2 keys
/// leave the table as it was (the game's stack, taken as 0).
fn level_table(level: &[u8], level_t: &[u8], num: u32) -> Vec<u32> {
    let mut out = vec![0u32; 256];
    if num < 2 {
        return out;
    }
    let num = num.min(16) as usize;
    let mut j = 0usize;
    for (i, o) in out.iter_mut().enumerate() {
        let i = i as i32;
        while j < num && i32::from(level_t[j]) < i {
            j += 1;
        }
        if j >= num {
            break;
        }
        let prev = j.saturating_sub(1);
        let (kp, kj) = (i32::from(level_t[prev]), i32::from(level_t[j]));
        let rate = if i == kp {
            0
        } else {
            let (a, b) = ((i - kp) << 7, kj - kp);
            if b == 0 {
                if a >= 0 {
                    -1
                } else {
                    1
                }
            } else {
                a.wrapping_div(b)
            }
        };
        let (ap, aj) = (u32::from(level[prev]), u32::from(level[j]));
        let d = aj.wrapping_sub(ap) as i32;
        *o = ap.wrapping_add((rate.wrapping_mul(d) >> 7) as u32) & 0xff;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_ramp_matches_the_game() {
        // Cell: level = [0, 0xff], level_t = [0, 0xff]; the game's folded
        // CLUT has 1 at 1, 3 at 2, 0xfd at 127 and 129, 0 at 128.
        let (mut l, mut t) = ([0u8; 16], [0u8; 16]);
        l[1] = 0xff;
        t[1] = 0xff;
        let f = fold(&level_table(&l, &t, 2));
        assert_eq!((f[0], f[1], f[2], f[127], f[128], f[129]), (0, 1, 3, 0xfd, 0, 0xfd));
    }

    #[test]
    fn object_slots() {
        assert_eq!((object_slot(0), object_slot(128), object_slot(129), object_slot(200), object_slot(255)), (6, 6, 9, 8, 7));
    }
}

/// Testing (`SOR_TEST_SCREFC`, read by scene-test): rewrites effect
/// parameters just before the game applies them, so variants no test scene
/// has (edge detect type 1, a sliding anti-flicker, edge antialias type 0)
/// can be checked GS against native. `ID:OFF=VALUE[,OFF=VALUE..][;ID:..]`,
/// offsets into the effect's work, 32-bit values (hex with 0x). `ID:on`
/// switches on an effect the stage has loaded but off (`mOn`, set before
/// each `classSCREFC::move`): star glare and after image are never on in
/// the retail stages. `ID@N:..` edits only the Nth time effect ID is
/// applied (from 1), once, so an effect can be started (`1@60:0=20,..`
/// turns the base effect into a cross fade); offset 0 then sets the id
/// byte alone. Both runs of a scene get the same edit, so their RAM stays
/// equal.
pub fn install_test_patch(m: &mut crate::Machine) -> Result<bool, String> {
    let Ok(spec) = std::env::var("SOR_TEST_SCREFC") else {
        return Ok(false);
    };
    let num = |t: &str| -> Result<u32, String> {
        let t = t.trim();
        let r = if let Some(h) = t.strip_prefix("0x") { u32::from_str_radix(h, 16) } else { t.parse() };
        r.map_err(|_| format!("SOR_TEST_SCREFC: `{t}` is not a number"))
    };
    let mut edits = Vec::new();
    for part in spec.split(';').filter(|p| !p.trim().is_empty()) {
        let (id, rest) = part.split_once(':').ok_or("SOR_TEST_SCREFC: ID:OFF=VALUE")?;
        let (id, at) = match id.split_once('@') {
            Some((i, n)) => (num(i)? as u8, num(n)?),
            None => (num(id)? as u8, 0),
        };
        for kv in rest.split(',') {
            if kv.trim() == "on" {
                edits.push((id, 0, SWITCH_ON, 1));
                continue;
            }
            let (k, v) = kv.split_once('=').ok_or("SOR_TEST_SCREFC: OFF=VALUE")?;
            edits.push((id, at, num(k)?, num(v)?));
        }
    }
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(TestPatch { edits, calls: [0; 256] }));
    Ok(true)
}

struct TestPatch {
    /// (id, nth call or 0 = every call, offset, value)
    edits: Vec<(u8, u32, u32, u32)>,
    calls: [u32; 256],
}

/// An edit that is `ID:on`, not an offset.
const SWITCH_ON: u32 = u32::MAX;
/// `classSCREFC::move`; `SCREFC_EFFECT` size and `mOn`.
const SCREFC_MOVE: u32 = 0x2e5460;
const EFFECT_SIZE: u32 = 0x200;
const EFFECT_ON: u32 = 3;

impl crate::hooks::CallHook for TestPatch {
    fn name(&self) -> &str {
        "SOR_TEST_SCREFC"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![0x2e4960, SCREFC_MOVE]
    }

    fn before(&mut self, cx: &mut crate::hooks::HookCx<'_>, call: &mut crate::hooks::Call) {
        if call.addr == SCREFC_MOVE {
            let this = call.int.first().copied().unwrap_or(0) as u32;
            if this == 0 {
                return;
            }
            let g = cx.guest();
            for i in 0..16 {
                let work = this + i * EFFECT_SIZE;
                let id = g.read_u8(work);
                if id != 0 && self.edits.iter().any(|&(eid, _, off, _)| eid == id && off == SWITCH_ON) {
                    g.write_u8(work + EFFECT_ON, 1);
                }
            }
            return;
        }
        let wk = call.int.get(1).copied().unwrap_or(0) as u32;
        if wk == 0 {
            return;
        }
        let g = cx.guest();
        let id = g.read_u8(wk);
        self.calls[id as usize] += 1;
        let n = self.calls[id as usize];
        for &(eid, at, off, v) in &self.edits {
            if eid != id || off == SWITCH_ON {
                continue;
            }
            if at == 0 {
                g.write_u32(wk + off, v);
            } else if at == n {
                if off == 0 {
                    g.write_u8(wk, v as u8);
                } else {
                    g.write_u32(wk + off, v);
                }
            }
        }
    }
}

//! 3D audio capture: a read-only window on the game's own positional
//! sound maths, for `sor_audio::spatial`.
//!
//! The game computes an effect's volume and pan in
//! `classSNDDRV::vol_calculator` (0x228750). Its arguments carry the sound
//! position (`snd_pos`, a `[f32; 4]`), the listener/camera pointers
//! (`classSNDDRV + 0x3160/+0x3164/+0x3168`) and the voice channel
//! (`pVm` = `this + 0x2390 + vch * 0x40`). The hook turns that into a
//! direction in camera space and pushes it to the audio crate's host-only
//! queue. It never writes guest memory, never changes an argument and never
//! answers a call, so the sim runs exactly as without it.
//!
//! `sdt_extraction` (0x227210) is the pass that builds one batch of play
//! packets. Each pass increments the generation the records carry, so the
//! sound driver can tell a position from the request being played now from
//! one left over on a reused voice.
//!
//! The hook itself costs nothing with 3D audio off: it returns before
//! reading anything when `sor_audio::spatial` is in `Off`.

use sor_audio::spatial;

use crate::hooks::{Call, CallHook, HookCx};

/// `classSNDDRV::vol_calculator(this, snd_pos, pVm, vol_mode, Pattern, flg, par)`.
pub const VOL_CALCULATOR: u32 = 0x0022_8750;
/// `classSNDDRV::sdt_extraction(this)`: one batch of play packets.
pub const SDT_EXTRACTION: u32 = 0x0022_7210;

/// `classSNDDRV::Vch_status` (48 voice channels, 0x40 bytes each).
const VCH_STATUS: u32 = 0x2390;
/// `classSNDDRV::mpLis_pos` / `mpLis_pos2` / `mpLis_pos3`.
const MP_LIS_POS: u32 = 0x3160;
const MP_LIS_POS2: u32 = 0x3164;
const MP_LIS_POS3: u32 = 0x3168;
/// `classCAMERA::mUp_vec` from the camera at `mpLis_pos3`.
const CAMERA_UP: u32 = 0x40;
/// End of main RAM (anything above is not a readable pointer).
const RAM_END: u32 = 0x0200_0000;

pub struct Sound3dHook;

impl CallHook for Sound3dHook {
    fn name(&self) -> &str {
        "3d audio"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![VOL_CALCULATOR, SDT_EXTRACTION]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if !spatial::enabled() {
            return;
        }
        if call.addr == SDT_EXTRACTION {
            spatial::begin_extraction();
            return;
        }
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0) as u32;
        let this = arg(0);
        let snd_pos = arg(1);
        let pvm = arg(2);
        let vol_mode = arg(3);
        let flg = call.int.get(5).copied().unwrap_or(0) as u8;
        // Only the positional branch: no fixed-volume calls, no zero
        // position, and not a request flagged as non-positional.
        if vol_mode == 1 || snd_pos == 0 || flg & 1 != 0 || this == 0 {
            return;
        }
        let base = this.wrapping_add(VCH_STATUS);
        if pvm < base {
            return;
        }
        let d = pvm - base;
        if d % 0x40 != 0 {
            return;
        }
        let vch = (d / 0x40) as usize;
        if vch >= sor_audio::spu::VOICES {
            return;
        }
        let g = cx.guest();
        let lp = g.read_u32(this.wrapping_add(MP_LIS_POS));
        let tp = g.read_u32(this.wrapping_add(MP_LIS_POS2));
        let cp = g.read_u32(this.wrapping_add(MP_LIS_POS3));
        let (Some(listener), Some(target), Some(cam)) = (vec3(g, lp), vec3(g, tp), vec3(g, cp)) else {
            return;
        };
        let up = vec3(g, cp.wrapping_add(CAMERA_UP)).unwrap_or([0.0, 1.0, 0.0]);
        let Some(pos) = vec3(g, snd_pos) else { return };
        let Some(mut fwd) = normalize(sub(target, cam)) else { return };
        // In VR the head supplies pitch: the eyes keep only the camera's
        // heading (unless they follow its pitch), so the ears do too.
        if spatial::head().is_some_and(|(_, follow_pitch)| !follow_pitch) {
            if let Some(level) = normalize(sub(fwd, scale(up, dot(fwd, up)))) {
                fwd = level;
            }
        }
        // Screen-right in the game's right-handed world (camera looks along
        // +Z, so +X is the character's left).
        let Some(right) = normalize(cross(fwd, up)) else { return };
        let Some(up) = normalize(cross(right, fwd)) else { return };
        let rel = sub(pos, listener);
        let dir = [dot(rel, right), dot(rel, up), dot(rel, fwd)];
        let Some(dir) = normalize(dir) else { return };
        spatial::record(vch, dir);
    }
}

/// Installs the read-only hook. With `SOR_AUDIO3D` off (the default) it
/// does nothing.
pub fn install(m: &mut crate::Machine) {
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(Sound3dHook));
}

fn in_ram(a: u32) -> bool {
    a >= 0x1000 && a < RAM_END
}

/// Reads a `[f32; 3]` at `addr`. The values are raw floats the game wrote;
/// read their bits rather than going through the PS2 FPU model.
fn vec3(g: &mut dyn sor_sim::guest::Guest, addr: u32) -> Option<[f32; 3]> {
    if !in_ram(addr) || addr >= RAM_END - 16 {
        return None;
    }
    Some([
        f32::from_bits(g.read_u32(addr)),
        f32::from_bits(g.read_u32(addr + 4)),
        f32::from_bits(g.read_u32(addr + 8)),
    ])
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(v: [f32; 3]) -> Option<[f32; 3]> {
    let n = dot(v, v).sqrt();
    if n.is_finite() && n > 1e-6 {
        Some([v[0] / n, v[1] / n, v[2] / n])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vectors() {
        let f = normalize([0.0, 0.0, 2.0]).unwrap();
        assert_eq!(f, [0.0, 0.0, 1.0]);
        let r = normalize(cross(f, [0.0, 1.0, 0.0])).unwrap();
        assert_eq!(r, [-1.0, 0.0, 0.0]); // +Z forward: screen-right is -X
        let u = normalize(cross(r, f)).unwrap();
        assert_eq!(u, [0.0, 1.0, 0.0]);
    }
}

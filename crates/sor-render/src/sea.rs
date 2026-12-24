//! The harbour's sea with the game's haze off.
//!
//! The sea is a flat sheet with one small dark texture, repeated to the
//! horizon. The game never shows it bare: its haze lightens the sheet more
//! and more with distance. Without the haze the sea was black, with the
//! texture's repeats as lines all the way to the horizon. Here the sheet
//! alone takes that colour, as the fog a level part can have; the air, the
//! ships and the shore stay clear.

use sor_native::items::{Camera, Material};

/// The sheet's texture (the game's own, not a pack's).
const TEXTURE: u64 = 0x7171_83ae_081b_d603;

/// What the haze turns it into, and how far away it is still 60% itself
/// (read off the original picture; the colour a little darker, as the hills
/// behind have no haze either).
const COLOR: [u8; 3] = [76, 71, 56];
const NEAR: f32 = 3100.0;
const AT_NEAR: f32 = 0.6;

/// Fogs group `m` of a level part when it is the sea: `id` is its texture.
pub(crate) fn fog(m: &mut Material, id: Option<u64>, camera: &mut Camera) {
    if id != Some(TEXTURE) {
        return;
    }
    let Some(fs) = scale(&camera.ws) else { return };
    m.fog = Some(COLOR);
    // Below 0: not held to 255 at the corners (stage.wgsl). The sheet's
    // triangles are far larger than the distance the fog changes over.
    camera.fog_scale = -fs;
}

/// The fog scale that leaves `AT_NEAR` of the colour at `NEAR`. Depth is
/// `a + b / distance`, and `a` is next to nothing.
fn scale(ws: &[[f32; 4]; 4]) -> Option<f32> {
    let row = |r: usize| [ws[0][r], ws[1][r], ws[2][r], ws[3][r]];
    let (z, w) = (row(2), row(3));
    let dot = |p: [f32; 4], q: [f32; 4]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let ww = dot(w, w);
    let a = dot(z, w) / ww;
    // In the matrix's own units of `w`.
    let b = z[3] - a * w[3];
    let depth = a + b / (NEAR * ww.sqrt());
    let fs = AT_NEAR * 255.0 / depth;
    (fs.is_finite() && fs > 0.0).then_some(fs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sea_keeps_its_share_at_the_set_distance() {
        // Looking down +z from 500 behind: w = z + 500, depth = 1e6 / w.
        let ws = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0e6, 500.0]];
        let fs = scale(&ws).unwrap();
        let left = |w: f32| fs * 1.0e6 / w / 255.0;
        assert!((left(NEAR) - AT_NEAR).abs() < 1e-4);
        assert!(left(10.0 * NEAR) < 0.07);
    }
}

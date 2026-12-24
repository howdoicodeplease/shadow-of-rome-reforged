//! Wide pictures: what the game culls before drawing follows the shown view.
//!
//! The game decides whether a model, a stage part or a blood decal is worth
//! drawing by testing its bounding sphere against four frustum planes, kept
//! as a matrix at `0x4d3ab0` (`Vu0ViewClipFlag`), built for the PS2's 4:3
//! view. A wide picture (or a wider field of view) shows more than that, so
//! characters vanished near the sides of the screen.
//!
//! The same matrix also decides game logic: where enemies may enter unseen
//! (`classENEMY_MAN::append_pos_get`), AI on-screen checks, sequences. So it
//! is never changed for good. Only while the game runs one of its drawing
//! functions ([`DRAW_CALLS`]) the matrix holds planes for the shown view,
//! built from the game's own perspective matrix (`0x4d3930`); the original
//! bytes are put back as the call returns. Everything else the game does
//! sees exactly what it wrote. With a 4:3 picture and the game's field of
//! view nothing is touched.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use sor_sim::guest::Guest;

use crate::hooks::{Call, CallHook, HookCx};

/// `Vu0ViewClipFlag`'s plane matrix: rows x, y, z, 1; one plane per lane.
const CLIP_PLANES: u32 = 0x004d_3ab0;
/// The game's world-to-screen perspective matrix (same layout).
const PERS: u32 = 0x004d_3930;

/// Drawing functions that cull with [`CLIP_PLANES`] and do nothing else
/// with it: `classMODEL::draw_entry_main` (models), `parts_tag_link`
/// (whether a part needs the clipping microcode), `classSCR::entry`
/// (stage parts) and `classSCRBLOOD::draw` (blood on the floor).
pub const DRAW_CALLS: [u32; 4] = [0x0015_1f20, 0x0014_ec60, 0x0022_3e30, 0x0038_4880];

/// GS coordinates of the picture's centre and half size (512 x 224 from
/// 0x700, 0x790).
const CX: f32 = 2048.0;
const CY: f32 = 2048.0;
const HALF_W: f32 = 256.0;
const HALF_H: f32 = 112.0;
/// A little room past the edges, as the game's own planes have.
const MARGIN: f32 = 1.1;

/// The shown view over the game's: how much wider and taller (1, 1 = the
/// game's 4:3). Shared with the front end, which sets it when the picture
/// changes shape.
#[derive(Debug, Clone, Default)]
pub struct Handle(Arc<[AtomicU32; 3]>);

impl Handle {
    pub fn new() -> Self {
        Handle(Arc::new([
            AtomicU32::new(1f32.to_bits()),
            AtomicU32::new(1f32.to_bits()),
            AtomicU32::new(0),
        ]))
    }
    /// `wide`: the shown width over the game's (aspect over 4:3, times the
    /// field of view); `tall`: the same for the height (the field of view).
    pub fn set(&self, wide: f32, tall: f32) {
        let ok = |v: f32| {
            if v.is_finite() {
                v.clamp(1.0, 4.0)
            } else {
                1.0
            }
        };
        self.0[0].store(ok(wide).to_bits(), Ordering::Relaxed);
        self.0[1].store(ok(tall).to_bits(), Ordering::Relaxed);
    }
    /// Split screen: every view sees a different part of the level, so
    /// nothing is left out by the game's view (`true`), or back to the
    /// view's planes (`false`).
    pub fn set_all(&self, all: bool) {
        self.0[2].store(all as u32, Ordering::Relaxed);
    }
    pub fn all(&self) -> bool {
        self.0[2].load(Ordering::Relaxed) != 0
    }
    pub fn get(&self) -> (f32, f32) {
        (
            f32::from_bits(self.0[0].load(Ordering::Relaxed)),
            f32::from_bits(self.0[1].load(Ordering::Relaxed)),
        )
    }
}

pub fn install(m: &mut crate::Machine, shared: Handle) {
    let set = m
        .hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(WideCull {
        shared,
        saved: Vec::new(),
        calls: 0,
    }));
}

struct WideCull {
    shared: Handle,
    /// The game's planes, one entry per hooked call in progress (`None`
    /// when that call ran with them untouched).
    saved: Vec<Option<[u128; 4]>>,
    calls: u64,
}

fn trace() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var_os("SOR_WIDE_CULL_TRACE").is_some())
}

fn read_mat(g: &mut dyn Guest, a: u32) -> [[f32; 4]; 4] {
    let mut r = [[0f32; 4]; 4];
    for (i, row) in r.iter_mut().enumerate() {
        let q = g.read_u128(a + 16 * i as u32);
        for (j, v) in row.iter_mut().enumerate() {
            *v = f32::from_bits((q >> (32 * j)) as u32);
        }
    }
    r
}

/// Frustum planes for a view `wide` x `tall` times the game's, from its
/// perspective matrix `p` (rows x, y, z, 1; columns screen x, y, z, w).
/// Per lane, `n . p + d` is how far a point lies outside that plane, the
/// form the game's own planes have. `None` if the matrix is unusable.
pub fn wide_planes(p: [[f32; 4]; 4], wide: f32, tall: f32) -> Option<[[f32; 4]; 4]> {
    let col = |c: usize| [p[0][c], p[1][c], p[2][c], p[3][c]];
    let (sx, sy, sw) = (col(0), col(1), col(3));
    let x0 = CX - HALF_W * wide * MARGIN;
    let x1 = CX + HALF_W * wide * MARGIN;
    let y0 = CY - HALF_H * tall * MARGIN;
    let y1 = CY + HALF_H * tall * MARGIN;
    // Outside when screen x > x1 (x - x1 w > 0), x < x0, y > y1, y < y0.
    let lanes = [
        std::array::from_fn::<f32, 4, _>(|i| sx[i] - x1 * sw[i]),
        std::array::from_fn::<f32, 4, _>(|i| x0 * sw[i] - sx[i]),
        std::array::from_fn::<f32, 4, _>(|i| sy[i] - y1 * sw[i]),
        std::array::from_fn::<f32, 4, _>(|i| y0 * sw[i] - sy[i]),
    ];
    let mut out = [[0f32; 4]; 4];
    for (l, v) in lanes.iter().enumerate() {
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if !(n.is_finite() && n > 1e-12) {
            return None;
        }
        for r in 0..4 {
            out[r][l] = v[r] / n;
        }
    }
    Some(out)
}

impl CallHook for WideCull {
    fn name(&self) -> &str {
        "wide culling"
    }

    fn addrs(&self) -> Vec<u32> {
        DRAW_CALLS.to_vec()
    }

    /// A trial draws what the next step will: the same people in view.
    fn trial(&self) -> bool {
        true
    }

    fn trial_end(&mut self) {
        // (Given up inside a draw call: its planes are undone already.)
        self.saved.clear();
    }

    /// All it goes by is the shared view.
    fn beside(&self) -> Option<Box<dyn CallHook>> {
        Some(Box::new(WideCull { shared: self.shared.clone(), saved: Vec::new(), calls: 0 }))
    }

    fn before(&mut self, cx: &mut HookCx<'_>, _call: &mut Call) {
        if self.shared.all() {
            // Planes nothing is outside of (normal 0, distance far inside).
            let g = cx.guest();
            let orig: [u128; 4] = std::array::from_fn(|i| g.read_u128(CLIP_PLANES + 16 * i as u32));
            for i in 0..4u32 {
                let q = if i == 3 { (0..4).fold(0u128, |q, j| q | ((-1.0e9f32).to_bits() as u128) << (32 * j)) } else { 0 };
                g.write_u128(CLIP_PLANES + 16 * i, q);
            }
            self.saved.push(Some(orig));
            return;
        }
        let (wide, tall) = self.shared.get();
        if wide <= 1.0001 && tall <= 1.0001 {
            self.saved.push(None);
            return;
        }
        let g = cx.guest();
        let planes = wide_planes(read_mat(g, PERS), wide, tall);
        let Some(planes) = planes else {
            self.saved.push(None);
            return;
        };
        let orig: [u128; 4] = std::array::from_fn(|i| g.read_u128(CLIP_PLANES + 16 * i as u32));
        if trace() {
            self.calls += 1;
            if self.calls % 4000 == 1 {
                eprintln!("wide cull: game planes  {:?}", read_mat(g, CLIP_PLANES));
                eprintln!(
                    "wide cull: 4:3 rebuilt  {:?}",
                    wide_planes(read_mat(g, PERS), 1.0, 1.0)
                );
                eprintln!("wide cull: shown view   {planes:?}");
            }
        }
        for (i, row) in planes.iter().enumerate() {
            let q = row
                .iter()
                .enumerate()
                .fold(0u128, |q, (j, v)| q | (v.to_bits() as u128) << (32 * j));
            g.write_u128(CLIP_PLANES + 16 * i as u32, q);
        }
        self.saved.push(Some(orig));
    }

    fn after(&mut self, cx: &mut HookCx<'_>, _call: &mut Call) {
        if let Some(Some(orig)) = self.saved.pop() {
            let g = cx.guest();
            for (i, q) in orig.iter().enumerate() {
                g.write_u128(CLIP_PLANES + 16 * i as u32, *q);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera at the origin looking down +z, the picture 512 x 224
    /// around (2048, 2048) for a 4:3 view whose half width is z * 0.5.
    fn pers() -> [[f32; 4]; 4] {
        // screen x = 2048 + 512 * x / z, y = 2048 + 224 * y / z * (4/3 / (512/224))...
        // kept simple: x_s = (512 x + 2048 z) / z, y_s = (512 y + 2048 z) / z.
        [
            [512.0, 0.0, 0.0, 0.0],
            [0.0, 512.0, 0.0, 0.0],
            [2048.0, 2048.0, 0.0, 1.0],
            [0.0, 0.0, 0.0, 0.0],
        ]
    }

    fn outside(pl: &[[f32; 4]; 4], p: [f32; 3], r: f32) -> bool {
        (0..4).any(|l| pl[0][l] * p[0] + pl[1][l] * p[1] + pl[2][l] * p[2] + pl[3][l] > r)
    }

    #[test]
    fn wider_view_keeps_what_the_sides_show() {
        let p = pers();
        let narrow = wide_planes(p, 1.0, 1.0).unwrap();
        let wide = wide_planes(p, 4.0 / 3.0, 1.0).unwrap();
        // At z = 100 the 4:3 picture reaches x = 50 (256 / 512 * 100);
        // 16:9 reaches 66.7.
        assert!(!outside(&narrow, [40.0, 0.0, 100.0], 1.0));
        assert!(outside(&narrow, [62.0, 0.0, 100.0], 1.0));
        assert!(!outside(&wide, [62.0, 0.0, 100.0], 1.0));
        assert!(!outside(&wide, [-62.0, 0.0, 100.0], 1.0));
        assert!(outside(&wide, [80.0, 0.0, 100.0], 1.0));
        // Behind the camera: out.
        assert!(outside(&wide, [0.0, 0.0, -100.0], 1.0));
        // Height unchanged without a wider field of view.
        assert!(outside(&wide, [0.0, 30.0, 100.0], 1.0));
    }
}

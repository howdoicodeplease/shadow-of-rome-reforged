//! Which lights reach where, for the path tracer in a relit area
//! ([`super::relight`]): the area's box is cut into cells, and each lists
//! every light whose range touches it. A lamp gives nothing at all past its
//! range, so a list leaves out no light, a whole level can have its lamps on
//! at once, and a pixel still weighs only the few around it.

use super::{RtLight, RtLightKind};

/// Cells along x, y and z (`PT_GRID` in `pt_light.wgsl`).
pub const CELLS: [usize; 3] = [16, 4, 16];
/// Lights a cell holds: three to a float, two light records.
pub const HELD: usize = 48;
/// Floats per cell.
const WORDS: usize = 16;
/// Lists are kept while no light has moved further than this along an axis
/// (flames sway); they hold as much more as that takes.
const SWAY: f32 = 15.0;
const SLACK: f32 = SWAY * 1.7321;

/// What a list asks of a light: where it is, how far it reaches, and the way
/// a window faces (it lights nothing behind it; zero for lamps).
type Reach = ([f32; 3], f32, [f32; 3]);

/// The lists of the lights last given, made again when one moves.
#[derive(Default)]
pub struct LightGrid {
    key: Vec<Reach>,
    area: ([f32; 3], [f32; 3]),
    words: Vec<f32>,
}

impl LightGrid {
    /// The cells for `lights` (as the tracer numbers them) in the box
    /// `lo`-`hi`, [`WORDS`] floats each, or `None` when a cell would not hold
    /// them all: then every pixel weighs every light.
    pub fn cells(&mut self, lights: &[&RtLight], lo: [f32; 3], hi: [f32; 3]) -> Option<&[f32]> {
        if lights.len() > 256 || !(0..3).all(|k| hi[k] > lo[k]) {
            return None;
        }
        // The sun reaches everywhere, a window everything in front of it.
        let key = lights.iter().map(|l| match l.kind {
            RtLightKind::Point { position, range, .. } => (position, range, [0.0; 3]),
            RtLightKind::Window { position, facing, .. } => (position, f32::INFINITY, facing),
            RtLightKind::Directional { .. } => ([0.0; 3], f32::INFINITY, [0.0; 3]),
        });
        let near = |a: &Reach, b: &Reach| a.1 == b.1 && a.2 == b.2 && (0..3).all(|k| (a.0[k] - b.0[k]).abs() < SWAY);
        if self.area != (lo, hi) || self.key.len() != lights.len() || !self.key.iter().zip(key.clone()).all(|(a, b)| near(a, &b)) {
            self.key = key.collect();
            self.area = (lo, hi);
            self.words = build(&self.key, lo, hi).unwrap_or_default();
        }
        (!self.words.is_empty()).then_some(&self.words[..])
    }
}

/// Light 0 has a ray of its own at every pixel, so 0 can end a list.
fn build(lights: &[Reach], lo: [f32; 3], hi: [f32; 3]) -> Option<Vec<f32>> {
    let mut out = vec![0.0; CELLS[0] * CELLS[1] * CELLS[2] * WORDS];
    for (c, words) in out.chunks_exact_mut(WORDS).enumerate() {
        let at = [c % CELLS[0], c / CELLS[0] % CELLS[1], c / (CELLS[0] * CELLS[1])];
        // How far the light is from the cell; the outer cells go on for ever.
        let gap = |p: &[f32; 3], k: usize| {
            let size = (hi[k] - lo[k]) / CELLS[k] as f32;
            let from = lo[k] + at[k] as f32 * size;
            let below = if at[k] == 0 { 0.0 } else { from - p[k] };
            let above = if at[k] + 1 == CELLS[k] { 0.0 } else { p[k] - from - size };
            below.max(above).max(0.0)
        };
        // Whether any of the cell is in front of a window (a lamp: always).
        let ahead = |p: &[f32; 3], face: &[f32; 3]| {
            if *face == [0.0; 3] {
                return true;
            }
            let most: f32 = (0..3)
                .map(|k| {
                    let size = (hi[k] - lo[k]) / CELLS[k] as f32;
                    let from = if at[k] == 0 { f32::NEG_INFINITY } else { lo[k] + at[k] as f32 * size };
                    let to = if at[k] + 1 == CELLS[k] { f32::INFINITY } else { lo[k] + (at[k] + 1) as f32 * size };
                    if face[k] == 0.0 { 0.0 } else { ((from - p[k]) * face[k]).max((to - p[k]) * face[k]) }
                })
                .sum();
            // (A window may sway by what `near` allows before new lists.)
            most > -SLACK
        };
        let mut n = 0;
        for (i, (p, range, face)) in lights.iter().enumerate().skip(1) {
            if (0..3).map(|k| gap(p, k).powi(2)).sum::<f32>().sqrt() < range + SLACK && ahead(p, face) {
                if n == HELD {
                    return None;
                }
                words[n / 3] += (i << (8 * (n % 3))) as f32;
                n += 1;
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lamp(position: [f32; 3], range: f32) -> RtLight {
        RtLight { kind: RtLightKind::Point { position, range, radius: 8.0 }, color: [1.0; 3] }
    }

    /// A cell's list, read as the shader does.
    fn list(words: &[f32], p: [f32; 3], lo: [f32; 3], hi: [f32; 3]) -> Vec<usize> {
        let at: [usize; 3] = std::array::from_fn(|k| (((p[k] - lo[k]) / (hi[k] - lo[k]) * CELLS[k] as f32).floor().clamp(0.0, CELLS[k] as f32 - 1.0)) as usize);
        let c = (at[0] + CELLS[0] * (at[1] + CELLS[1] * at[2])) * WORDS;
        (0..HELD).map(|n| (words[c + n / 3] as u32 >> (8 * (n % 3)) & 255) as usize).take_while(|&i| i != 0).collect()
    }

    #[test]
    fn every_light_is_listed_where_it_reaches() {
        let (lo, hi) = ([-4000.0, -100.0, -6000.0], [5000.0, 900.0, 3000.0]);
        let mut rnd = 7u32;
        let mut r = || {
            rnd = rnd.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (rnd >> 8) as f32 / (1 << 24) as f32
        };
        let mut place = |more: f32| -> [f32; 3] { std::array::from_fn(|k| lo[k] - more + r() * (hi[k] - lo[k] + 2.0 * more)) };
        let lights: Vec<RtLight> = (0..250).map(|i| lamp(place(0.0), 300.0 + 3.0 * i as f32)).collect();
        let refs: Vec<&RtLight> = lights.iter().collect();
        let mut grid = LightGrid::default();
        let words = grid.cells(&refs, lo, hi).unwrap().to_vec();
        let mut listed = 0;
        for _ in 0..4000 {
            // Outside the box too.
            let p = place(500.0);
            let l = list(&words, p, lo, hi);
            listed += l.len();
            for (i, w) in lights.iter().enumerate().skip(1) {
                let RtLightKind::Point { position, range, .. } = w.kind else { unreachable!() };
                let d = (0..3).map(|k| (position[k] - p[k]).powi(2)).sum::<f32>().sqrt();
                assert!(d >= range || l.contains(&i), "light {i} at {p:?}");
            }
        }
        assert!(listed / 4000 < 30, "{}", listed / 4000);
    }

    #[test]
    fn a_window_is_listed_only_where_it_shines() {
        let (lo, hi) = ([-800.0, 0.0, -800.0], [800.0, 400.0, 800.0]);
        for turn in 0..16 {
            let a = turn as f32 * std::f32::consts::TAU / 16.0;
            let facing = [a.sin(), 0.0, a.cos()];
            let position = [100.0, 200.0, -50.0];
            let w = RtLight { kind: RtLightKind::Window { position, facing, radius: 40.0 }, color: [1.0; 3] };
            let lights = [lamp([0.0; 3], 1.0), w];
            let mut grid = LightGrid::default();
            let words = grid.cells(&lights.iter().collect::<Vec<_>>(), lo, hi).unwrap().to_vec();
            let (mut with, mut without) = (0, 0);
            for i in 0..40 {
                for j in 0..40 {
                    // Outside the box too.
                    let p = [-1000.0 + 50.0 * i as f32, 150.0, -1000.0 + 50.0 * j as f32];
                    let front = (0..3).map(|k| (p[k] - position[k]) * facing[k]).sum::<f32>();
                    let has = list(&words, p, lo, hi).contains(&1);
                    assert!(has || front <= 0.0, "{p:?} turn {turn}");
                    if has { with += 1 } else { without += 1 }
                }
            }
            assert!(without > 300 && with > 800, "{with} {without}");
        }
    }

    /// Every place's own lamps and windows fit, so no pixel there weighs all.
    #[test]
    fn every_place_has_a_grid() {
        let mut full = Vec::new();
        for a in (0..0x200).filter_map(crate::rt::relight::find) {
            let lights = a.lights(None, &[], |_| (1.0, [0.0; 3]));
            if lights.len() > 2 && LightGrid::default().cells(&lights.iter().collect::<Vec<_>>(), a.lo, a.hi).is_none() {
                full.push(format!("{:x}: {} lights", a.area, lights.len()));
            }
        }
        assert!(full.is_empty(), "{full:?}");
    }

    #[test]
    fn a_crowded_cell_gives_no_grid() {
        let lights = vec![lamp([0.0; 3], 100.0); HELD + 2];
        let mut grid = LightGrid::default();
        assert!(grid.cells(&lights.iter().collect::<Vec<_>>(), [-1.0; 3], [1.0; 3]).is_none());
        assert!(grid.cells(&lights[1..].iter().collect::<Vec<_>>(), [-1.0; 3], [1.0; 3]).is_some());
    }
}

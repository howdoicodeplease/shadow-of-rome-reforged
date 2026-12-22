//! The ground of the place an arena is made in, seen from above: where a
//! fighter can stand and how high the floor is there, worked out from the
//! game's own collision ([`crate::minimap::level`]).
//!
//! The collision holds the stands, roofs and the ground under the arena
//! too. Only what can be walked to counts: the floor is followed outwards
//! from spots known to be good (the players' own start, the places the
//! game's files put things), up small steps, down drops, never through a
//! wall.

use crate::minimap::Tri;

/// Cell size, game units (a fighter is about 60 across).
const CELL: f32 = 20.0;
/// Highest step up, and deepest drop, the floor is followed over.
const STEP: f32 = 45.0;
const DROP: f32 = 420.0;
/// Walls count from this far above the floor to a man's height.
const WALL: (f32, f32) = (50.0, 150.0);
/// Cells along a side at most.
const MAX_SIDE: usize = 1200;
/// Around the seeds, the area looked at.
const REACH: f32 = 9000.0;

#[derive(Debug, Clone, Default)]
pub struct Ground {
    /// World x, z of cell (0, 0)'s corner.
    pub x0: f32,
    pub z0: f32,
    pub w: usize,
    pub h: usize,
    /// Floor height by cell, NAN: nowhere to stand.
    floor: Vec<f32>,
}

impl Ground {
    pub const CELL: f32 = CELL;

    pub fn is_empty(&self) -> bool {
        self.floor.is_empty()
    }

    /// Height of the floor at a point, if a fighter can stand there.
    pub fn at(&self, x: f32, z: f32) -> Option<f32> {
        let (i, j) = ((x - self.x0) / CELL, (z - self.z0) / CELL);
        if !(i >= 0.0 && j >= 0.0) || i >= self.w as f32 || j >= self.h as f32 {
            return None;
        }
        self.cell(i as usize, j as usize)
    }

    pub fn cell(&self, i: usize, j: usize) -> Option<f32> {
        (i < self.w && j < self.h).then(|| self.floor[j * self.w + i]).filter(|v| !v.is_nan())
    }

    /// The good spot nearest to a point (up to `far` away).
    pub fn near(&self, x: f32, z: f32, far: f32) -> Option<[f32; 3]> {
        if let Some(y) = self.at(x, z) {
            return Some([x, y, z]);
        }
        let n = (far / CELL).ceil() as i32;
        let (ci, cj) = (((x - self.x0) / CELL).floor() as i32, ((z - self.z0) / CELL).floor() as i32);
        let mut best: Option<(i32, [f32; 3])> = None;
        for dj in -n..=n {
            for di in -n..=n {
                let d = di * di + dj * dj;
                let (i, j) = (ci + di, cj + dj);
                if d > n * n || i < 0 || j < 0 || best.is_some_and(|b| b.0 <= d) {
                    continue;
                }
                if let Some(y) = self.cell(i as usize, j as usize) {
                    best = Some((d, [self.x0 + (i as f32 + 0.5) * CELL, y, self.z0 + (j as f32 + 0.5) * CELL]));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// The cells that can be walked to and back from (x, z), by cell.
    pub fn joined(&self, x: f32, z: f32) -> Vec<bool> {
        let mut on = vec![false; self.floor.len()];
        let Some(p) = self.near(x, z, 100.0) else { return on };
        let c = ((p[2] - self.z0) / CELL) as usize * self.w + ((p[0] - self.x0) / CELL) as usize;
        let mut todo = vec![c];
        on[c] = true;
        while let Some(c) = todo.pop() {
            let (i, j) = (c % self.w, c / self.w);
            for (i, j) in [(i.wrapping_sub(1), j), (i + 1, j), (i, j.wrapping_sub(1)), (i, j + 1)] {
                if self.cell(i, j).is_some_and(|y| (y - self.floor[c]).abs() <= STEP) && !on[j * self.w + i] {
                    on[j * self.w + i] = true;
                    todo.push(j * self.w + i);
                }
            }
        }
        on
    }

    /// Follows the floor from `seeds` (x, y, z).
    pub fn build(tris: &[Tri], seeds: &[[f32; 3]]) -> Ground {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for t in tris {
            for v in &t.v {
                for (k, a) in [v[0], v[2]].into_iter().enumerate() {
                    lo[k] = lo[k].min(a);
                    hi[k] = hi[k].max(a);
                }
            }
        }
        if seeds.is_empty() || tris.is_empty() {
            return Ground::default();
        }
        for k in 0..2 {
            let at = |s: &[f32; 3]| s[2 * k];
            lo[k] = lo[k].max(seeds.iter().map(at).fold(f32::MAX, f32::min) - REACH);
            hi[k] = hi[k].min(seeds.iter().map(at).fold(f32::MIN, f32::max) + REACH);
            if !(hi[k] > lo[k]) {
                return Ground::default();
            }
        }
        let side = |k: usize| (((hi[k] - lo[k]) / CELL).ceil() as usize + 1).min(MAX_SIDE);
        let (w, h) = (side(0), side(1));
        // Every floor height in each cell, and every stretch of wall.
        let mut floors: Vec<Vec<f32>> = vec![Vec::new(); w * h];
        let mut walls: Vec<Vec<(f32, f32)>> = vec![Vec::new(); w * h];
        for t in tris {
            let v = t.v;
            let bx = |k: usize, f: fn(f32, f32) -> f32| f(f(v[0][k], v[1][k]), v[2][k]);
            let (ax, az) = (bx(0, f32::min) - lo[0], bx(2, f32::min) - lo[1]);
            let (zx, zz) = (bx(0, f32::max) - lo[0], bx(2, f32::max) - lo[1]);
            if zx < 0.0 || zz < 0.0 {
                continue;
            }
            let (i0, i1) = ((ax.max(0.0) / CELL) as usize, ((zx / CELL) as usize).min(w - 1));
            let (j0, j1) = ((az.max(0.0) / CELL) as usize, ((zz / CELL) as usize).min(h - 1));
            if t.n[1] > 0.5 {
                let e = |a: [f32; 3], b: [f32; 3], x: f32, z: f32| (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0]);
                let area = e(v[0], v[1], v[2][0], v[2][2]);
                if area.abs() < 1e-3 {
                    continue;
                }
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let (x, z) = (lo[0] + (i as f32 + 0.5) * CELL, lo[1] + (j as f32 + 0.5) * CELL);
                        let b = [e(v[1], v[2], x, z) / area, e(v[2], v[0], x, z) / area, e(v[0], v[1], x, z) / area];
                        if b.iter().all(|b| *b >= -0.001) {
                            floors[j * w + i].push(b[0] * v[0][1] + b[1] * v[1][1] + b[2] * v[2][1]);
                        }
                    }
                }
            } else if t.n[1] > -0.5 {
                // A wall: every cell its edges and its middle run through.
                let (y0, y1) = (bx(1, f32::min), bx(1, f32::max));
                let mut mark = |x: f32, z: f32| {
                    let (i, j) = ((x - lo[0]) / CELL, (z - lo[1]) / CELL);
                    if i >= 0.0 && j >= 0.0 && (i as usize) < w && (j as usize) < h {
                        let c = &mut walls[j as usize * w + i as usize];
                        if c.last() != Some(&(y0, y1)) {
                            c.push((y0, y1));
                        }
                    }
                };
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    let d = [v[b][0] - v[a][0], v[b][2] - v[a][2]];
                    let n = (d[0].hypot(d[1]) / (CELL * 0.5)).ceil().clamp(1.0, 4000.0);
                    for k in 0..=n as u32 {
                        mark(v[a][0] + d[0] * k as f32 / n, v[a][2] + d[1] * k as f32 / n);
                    }
                }
            }
        }
        let open = |c: usize, y: f32| !walls[c].iter().any(|&(a, b)| a < y + WALL.1 && b > y + WALL.0);
        let mut floor = vec![f32::NAN; w * h];
        let mut todo = std::collections::VecDeque::new();
        for s in seeds {
            let (i, j) = ((s[0] - lo[0]) / CELL, (s[2] - lo[1]) / CELL);
            if !(i >= 0.0 && j >= 0.0) || i as usize >= w || j as usize >= h {
                continue;
            }
            let c = j as usize * w + i as usize;
            // The floor under the spot.
            let y = floors[c].iter().copied().filter(|y| *y <= s[1] + STEP && *y > s[1] - 200.0).fold(f32::NAN, f32::max);
            if floor[c].is_nan() && !y.is_nan() {
                floor[c] = y;
                todo.push_back(c);
            }
        }
        while let Some(c) = todo.pop_front() {
            let y = floor[c];
            let (i, j) = (c % w, c / w);
            let mut go = |i: usize, j: usize| {
                let n = j * w + i;
                if !floor[n].is_nan() || !open(n, y) {
                    return;
                }
                let ny = floors[n].iter().copied().filter(|v| *v <= y + STEP && *v >= y - DROP).fold(f32::NAN, f32::max);
                if !ny.is_nan() && open(n, ny) {
                    floor[n] = ny;
                    todo.push_back(n);
                }
            };
            if i > 0 {
                go(i - 1, j);
            }
            if i + 1 < w {
                go(i + 1, j);
            }
            if j > 0 {
                go(i, j - 1);
            }
            if j + 1 < h {
                go(i, j + 1);
            }
        }
        // Cut to what was found.
        let (mut a, mut b) = ([usize::MAX; 2], [0usize; 2]);
        for (c, _) in floor.iter().enumerate().filter(|(_, y)| !y.is_nan()) {
            for (k, v) in [c % w, c / w].into_iter().enumerate() {
                a[k] = a[k].min(v);
                b[k] = b[k].max(v);
            }
        }
        if a[0] > b[0] || a[1] > b[1] {
            return Ground::default();
        }
        let (nw, nh) = (b[0] - a[0] + 1, b[1] - a[1] + 1);
        let cut = (0..nh).flat_map(|j| floor[(a[1] + j) * w + a[0]..][..nw].to_vec()).collect();
        Ground { x0: lo[0] + a[0] as f32 * CELL, z0: lo[1] + a[1] as f32 * CELL, w: nw, h: nh, floor: cut }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], n: [f32; 3]) -> [Tri; 2] {
        [Tri { v: [a, b, c], n }, Tri { v: [a, c, d], n }]
    }

    fn slab(x: (f32, f32), z: (f32, f32), y: f32) -> [Tri; 2] {
        quad([x.0, y, z.0], [x.1, y, z.0], [x.1, y, z.1], [x.0, y, z.1], [0.0, 1.0, 0.0])
    }

    #[test]
    fn follows_the_floor_not_the_walls() {
        let mut t = Vec::new();
        t.extend(slab((0.0, 1000.0), (0.0, 1000.0), 0.0));
        // A wall across at x = 500, and the stands far above everything.
        t.extend(quad([500.0, 0.0, 0.0], [500.0, 300.0, 0.0], [500.0, 300.0, 1000.0], [500.0, 0.0, 1000.0], [1.0, 0.0, 0.0]));
        t.extend(slab((0.0, 1000.0), (0.0, 1000.0), 900.0));
        let g = Ground::build(&t, &[[100.0, 5.0, 100.0]]);
        assert_eq!(g.at(300.0, 700.0), Some(0.0));
        assert_eq!(g.at(800.0, 700.0), None);
        // Seen from the other side too, both halves are open.
        let g = Ground::build(&t, &[[100.0, 5.0, 100.0], [900.0, 5.0, 100.0]]);
        assert_eq!(g.at(800.0, 700.0), Some(0.0));
        // But not to each other.
        let on = g.joined(100.0, 100.0);
        assert!(on[5 * g.w + 5] && !on[5 * g.w + 44]);
        let p = g.near(505.0, 500.0, 100.0).unwrap();
        assert!((p[0] - 500.0).abs() < 60.0 && p[1] == 0.0);
        assert_eq!(g.near(5000.0, 500.0, 100.0), None);
    }

    #[test]
    fn steps_up_and_drops_down() {
        let mut t = Vec::new();
        t.extend(slab((0.0, 300.0), (0.0, 300.0), 0.0));
        t.extend(slab((300.0, 600.0), (0.0, 300.0), 30.0));
        t.extend(slab((600.0, 900.0), (0.0, 300.0), 200.0));
        t.extend(slab((0.0, 300.0), (300.0, 600.0), -300.0));
        let g = Ground::build(&t, &[[100.0, 0.0, 100.0]]);
        assert_eq!((g.at(450.0, 100.0), g.at(750.0, 100.0), g.at(100.0, 450.0)), (Some(30.0), None, Some(-300.0)));
        assert!(Ground::build(&t, &[]).is_empty() && Ground::build(&[], &[[0.0; 3]]).is_empty());
    }

    /// `SOR_GROUND_RAM=a.bin,b.bin cargo test -p sor-machine ground_pictures
    /// -- --ignored`: each dump's ground as a grey picture beside it.
    #[test]
    #[ignore]
    fn ground_pictures() {
        for f in std::env::var("SOR_GROUND_RAM").unwrap_or_default().split(',').filter(|s| !s.is_empty()) {
            let ram = std::fs::read(f).unwrap();
            let t0 = std::time::Instant::now();
            let tris = crate::minimap::level(&ram);
            let mut from = seeds(&ram);
            // From the player's start alone.
            if std::env::var_os("SOR_GROUND_START").is_some() {
                from.truncate(1);
            }
            let g = Ground::build(&tris, &from);
            if let Some(v) = crate::minimap::read_ram(&ram) {
                println!("{}", crate::minimap::describe(&v).lines().next().unwrap_or(""));
            }
            let ms = t0.elapsed().as_millis();
            let ys: Vec<f32> = g.floor.iter().copied().filter(|v| !v.is_nan()).collect();
            let (a, b) = ys.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
            println!("{f}: {} tris, {}x{} at {:.0},{:.0}, {} cells, height {a:.0}..{b:.0}, {ms} ms", tris.len(), g.w, g.h, g.x0, g.z0, ys.len());
            let mut o = format!("P5\n{} {}\n255\n", g.w, g.h).into_bytes();
            o.extend(g.floor.iter().map(|v| if v.is_nan() { 0 } else { (60.0 + 190.0 * (v - a) / (b - a).max(1.0)) as u8 }));
            std::fs::write(format!("{f}.pgm"), o).unwrap();
        }
    }
}

/// Spots known to be good in the area in `ram`: where player 1 stands and
/// where the area's own files put fighters and weapons.
pub fn seeds(ram: &[u8]) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    let r32 = |a: u32| ram.get(a as usize..a as usize + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().expect("4")));
    let p = r32(crate::minimap::PLAYER);
    if p != 0 {
        out.push([0, 4, 8].map(|o| f32::from_bits(r32(p + 0x90 + o))));
    }
    out.extend(crate::arena_catalog::spots_in(ram));
    out
}

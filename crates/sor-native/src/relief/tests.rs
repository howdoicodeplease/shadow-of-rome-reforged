use super::*;

const K: f32 = 4096.0;

/// A quad as one strip (corners a, b, c, d in Z order), facing the side
/// from which a -> b -> c runs clockwise when `parity` is set.
fn quad(m: &mut StageMesh, p: [V3; 4], uv: [[f32; 2]; 4], parity: bool) {
    for i in 0..4 {
        let f = if i < 2 { 2 } else { ((i == 3) != parity) as u8 };
        m.vertices.push(StageVertex { pos: p[i], uv: uv[i].map(|v| (v * K) as u16), rgbf: [128, 128, 128, f] });
    }
}

/// A floor and a wall that meet in a corner, 300 units across.
fn room() -> StageMesh {
    let s = 300.0;
    let uv = [[0.0, 0.0], [1.5, 0.0], [0.0, 1.5], [1.5, 1.5]];
    let mut m = StageMesh::default();
    quad(&mut m, [[0.0, 0.0, 0.0], [s, 0.0, 0.0], [0.0, 0.0, s], [s, 0.0, s]], uv, false);
    quad(&mut m, [[0.0, s, 0.0], [s, s, 0.0], [0.0, 0.0, 0.0], [s, 0.0, 0.0]], uv, false);
    m.groups = vec![8];
    m
}

fn bricks() -> Arc<Relief> {
    let h: Vec<u8> = (0..128 * 128).map(|i| if (i % 128) % 32 < 3 || (i / 128) % 16 < 3 { 40 } else { 200 }).collect();
    Arc::new(Relief::from_height(128, 128, &h))
}

fn triangles(m: &StageMesh) -> Vec<[V3; 3]> {
    stage_strip(m).iter().map(|&(_, i)| [i - 2, i - 1, i].map(|k| m.vertices[k as usize].pos)).collect()
}

/// Sides only one triangle has.
fn open_sides(t: &[[V3; 3]]) -> Vec<(V3, V3)> {
    let bits = |p: V3| p.map(|v| (v + 0.0).to_bits());
    let mut n: HashMap<([u32; 3], [u32; 3]), (u32, (V3, V3))> = HashMap::new();
    for t in t {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let key = if bits(a) < bits(b) { (bits(a), bits(b)) } else { (bits(b), bits(a)) };
            n.entry(key).or_insert((0, (a, b))).0 += 1;
        }
    }
    n.into_values().filter(|v| v.0 != 2).map(|v| v.1).collect()
}

#[test]
fn joints_are_deep_and_a_dark_brick_is_not() {
    let n = 256usize;
    let h: Vec<u8> = (0..n * n)
        .map(|i| {
            let (x, y) = (i % n, i / n);
            if x % 64 < 4 || y % 32 < 4 {
                30
            } else if (x / 64 + y / 32) % 3 == 0 {
                90 // a dark brick
            } else {
                200
            }
        })
        .collect();
    let r = Relief::from_height(256, 256, &h);
    let at = |x: usize, y: usize| r.sample([(x as f32 + 0.5) / 256.0, (y as f32 + 0.5) / 256.0]);
    assert!(at(65, 18) > 0.6, "joint {}", at(65, 18));
    assert!(at(96, 18) < 0.15, "bright brick {}", at(96, 18));
    assert!(at(32, 18) < 0.35, "dark brick {}", at(32, 18));
}

#[test]
fn even_texture_gives_no_relief() {
    let r = Relief::from_height(64, 64, &[130; 64 * 64]);
    assert!(r.depth.iter().all(|&d| d == 0.0));
}

#[test]
fn no_gaps_and_edges_stay_put() {
    let mesh = room();
    let opt = Options { chunk: 130.0, ..Default::default() };
    let t = Topology::new(&mesh, vec![Some(bricks())], &[], &opt).unwrap();
    assert!(t.pieces.len() > 4);
    for lod in &LODS {
        let mut all = Vec::new();
        for i in 0..t.pieces.len() {
            all.extend(triangles(&t.rebuild(i, lod, false).mesh));
        }
        // Every open side lies on the room's own outline.
        for (a, b) in open_sides(&all) {
            let outline = |p: V3| p[0] == 0.0 || p[0] == 300.0 || p[1] == 300.0 || p[2] == 300.0;
            assert!(outline(a) && outline(b), "gap at {a:?} {b:?}");
        }
        assert!(all.iter().flatten().all(|p| p[0] >= 0.0 && p[0] <= 300.0));
    }
}

#[test]
fn relief_only_goes_in_and_not_too_far() {
    let mesh = room();
    let opt = Options::default();
    let t = Topology::new(&mesh, vec![Some(bricks())], &[], &opt).unwrap();
    let mut deep = 0.0f32;
    for i in 0..t.pieces.len() {
        let b = t.chunk(i, &LODS[0]);
        assert_eq!(b.normals.len(), b.mesh.vertices.len());
        for p in b.mesh.vertices.iter().map(|v| v.pos) {
            // The room is y > 0, z > 0: nothing comes into it.
            assert!(p[1] <= 1e-3 || p[2] <= 1e-3, "{p:?}");
            deep = deep.max(-p[2]);
        }
    }
    assert!(deep > opt.wall * 0.4 && deep < opt.wall * 1.6 + 2.0, "{deep}");
}

#[test]
fn normals_and_strip_facing_agree() {
    let mesh = room();
    let t = Topology::new(&mesh, vec![Some(bricks())], &[], &Options::default()).unwrap();
    for i in 0..t.pieces.len() {
        let b = t.chunk(i, &LODS[0]);
        let mut agree = 0;
        let strip = stage_strip(&b.mesh);
        for &(_, i) in &strip {
            let v = [i - 2, i - 1, i].map(|k| b.mesh.vertices[k as usize]);
            let m = cross(sub(v[1].pos, v[0].pos), sub(v[2].pos, v[0].pos));
            let n = mul(m, if v[2].rgbf[3] & 1 != 0 { 1.0 } else { -1.0 });
            agree += (dot(n, b.normals[i as usize]) >= 0.0) as usize;
        }
        // (Skirts face either way.)
        assert!(agree as f32 > strip.len() as f32 * 0.93, "{agree} of {}", strip.len());
    }
}

#[test]
fn a_corner_on_another_side_is_joined() {
    // One long floor side against two short ones.
    let uv = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
    let mut m = StageMesh::default();
    quad(&mut m, [[0.0, 0.0, 0.0], [200.0, 0.0, 0.0], [0.0, 0.0, 200.0], [200.0, 0.0, 200.0]], uv, false);
    for k in 0..2 {
        let x = 100.0 * k as f32;
        quad(&mut m, [[x, 0.0, 200.0], [x + 100.0, 0.0, 200.0], [x, 0.0, 400.0], [x + 100.0, 0.0, 400.0]], uv, false);
    }
    m.groups = vec![12];
    let t = Topology::new(&m, vec![Some(bricks())], &[], &Options::default()).unwrap();
    let mut all = Vec::new();
    for i in 0..t.pieces.len() {
        all.extend(triangles(&t.rebuild(i, &LODS[0], false).mesh));
    }
    for (a, b) in open_sides(&all) {
        let outline = |p: V3| p[0] == 0.0 || p[0] == 200.0 || p[2] == 0.0 || p[2] == 400.0;
        assert!(outline(a) && outline(b), "gap at {a:?} {b:?}");
    }
    // The seam between them has relief too.
    assert!(all.iter().flatten().any(|p| p[2] == 200.0 && p[1] < -0.3));
}

#[test]
fn detail_drops_with_distance_and_does_not_flip() {
    assert_eq!(pick_lod(0.0, None), 0);
    assert_eq!(pick_lod(1000.0, None), 1);
    assert_eq!(pick_lod(2000.0, None), 2);
    assert_eq!(pick_lod(5000.0, None), 3);
    let edge = LODS[1].from + 10.0;
    assert_eq!(pick_lod(edge, Some(0)), 0);
    assert_eq!(pick_lod(edge, Some(1)), 1);
    assert_eq!(pick_lod(edge * 1.3, Some(0)), 1);
    assert_eq!(pick_lod(10.0, Some(2)), 0);
}

/// Another part's ceiling ends on the wall: the wall stays up along it.
#[test]
fn a_face_stays_up_where_another_part_ends_on_it() {
    let y = 141.0;
    let mut ceiling = StageMesh::default();
    quad(&mut ceiling, [[0.0, y, 0.0], [300.0, y, 0.0], [0.0, y, 90.0], [300.0, y, 90.0]], [[0.0; 2]; 4], true);
    ceiling.groups = vec![4];
    let borders = Borders::new(&ceiling);
    let mesh = room();
    let deepest = |near: &[&Borders], lod: &Lod| {
        let t = Topology::new(&mesh, vec![Some(bricks())], near, &Options::default()).unwrap();
        let mut deep = 0.0f32;
        for i in 0..t.pieces.len() {
            for t in triangles(&t.rebuild(i, lod, false).mesh) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    if a[2] <= 0.0 && b[2] <= 0.0 && (a[1] - y) * (b[1] - y) < 0.0 {
                        let p = lerp3(a, b, (y - a[1]) / (b[1] - a[1]));
                        // The wall's own ends are cut coarsely.
                        if (6.0..294.0).contains(&p[0]) {
                            deep = deep.max(-p[2]);
                        }
                    }
                }
            }
        }
        deep
    };
    assert!(deepest(&[], &LODS[0]) > 3.0);
    for (lod, most) in LODS.iter().zip([0.1; 4]) {
        let d = deepest(&[&borders], lod);
        assert!(d < most, "{d} at {lod:?}");
    }
    // The same for one that goes through the wall.
    for v in &mut ceiling.vertices {
        v.pos[2] -= 45.0;
    }
    let d = deepest(&[&Borders::new(&ceiling)], &LODS[0]);
    assert!(d < 0.1, "{d}");
}

/// A post's edge is chipped, not molten.
#[test]
fn an_outer_corner_stays_put() {
    let mut m = room();
    // Seen from the other side the room's corner is an outer one.
    for v in &mut m.vertices {
        v.rgbf[3] ^= if v.rgbf[3] & 2 == 0 { 1 } else { 0 };
    }
    let t = Topology::new(&m, vec![Some(bricks())], &[], &Options::default()).unwrap();
    let (mut corner, mut inside) = (0.0f32, 0.0f32);
    for i in 0..t.pieces.len() {
        for p in triangles(&t.rebuild(i, &LODS[0], false).mesh).into_iter().flatten() {
            let d = p[1].max(p[2]).min(p[1].abs() + p[2].abs());
            if p[1] < 5.0 && p[2] < 5.0 {
                corner = corner.max(d);
            } else {
                inside = inside.max(p[1].min(p[2]));
            }
        }
    }
    assert!(corner < 5.0 && inside > 3.0, "{corner} {inside}");
}

/// Behind the relief there is a closed back, deeper than any of it.
#[test]
fn the_back_is_closed() {
    let t = Topology::new(&room(), vec![Some(bricks())], &[], &Options { chunk: 130.0, ..Default::default() }).unwrap();
    let mut back = Vec::new();
    for i in 0..t.pieces.len() {
        let b = t.chunk(i, &LODS[1]);
        let (m, normals, flat) = b.traced();
        assert!(m.vertices.len() == normals.len() && normals.len() == flat.len());
        assert_eq!(m.groups.iter().sum::<u32>() as usize, m.vertices.len());
        assert_eq!(stage_strip(&m).len(), stage_strip(&b.mesh).len() + b.back.len());
        back.extend(b.back.iter().map(|b| b.1.map(|v| v.pos.map(|v| (v * 64.0).round() / 64.0))));
    }
    // Open only along the room's outline.
    let outline = |p: V3| (p[0] == 0.0 || p[0] == 300.0 || p[1] == 300.0 || p[2] == 300.0) && p[1] >= 0.0 && p[2] >= 0.0;
    for (a, b) in open_sides(&back) {
        assert!(outline(a) && outline(b), "gap at {a:?} {b:?}");
    }
}

#[test]
fn a_thin_wall_is_not_dented_through() {
    // 12 units behind the room's back wall, the next room's.
    let mut other = StageMesh::default();
    quad(&mut other, [[0.0, 300.0, -12.0], [300.0, 300.0, -12.0], [0.0, 0.0, -12.0], [300.0, 0.0, -12.0]], [[0.0; 2]; 4], true);
    other.groups = vec![4];
    let deepest = |near: &[&Borders]| {
        let t = Topology::new(&room(), vec![Some(bricks())], near, &Options::default()).unwrap();
        t.faces.iter().filter(|f| f.n[2] > 0.9).fold(0.0f32, |m, f| m.max(f.amp))
    };
    assert!(deepest(&[]) > 10.0);
    let d = deepest(&[&Borders::new(&other)]);
    assert!((4.0..6.0).contains(&d), "{d}");
}

/// A wall in the plane z = 0, facing +z, `w` wide and `h` high.
fn wall(w: f32, h: f32) -> StageMesh {
    let (u, v) = (w / 200.0, h / 200.0);
    let mut m = StageMesh::default();
    quad(&mut m, [[0.0, h, 0.0], [w, h, 0.0], [0.0, 0.0, 0.0], [w, 0.0, 0.0]], [[0.0, 0.0], [u, 0.0], [0.0, v], [u, v]], false);
    m.groups = vec![4];
    m
}

#[test]
fn a_door_frame_stays_nearly_smooth() {
    let deepest = |w: f32, h: f32| {
        let t = Topology::new(&wall(w, h), vec![Some(bricks())], &[], &Options::default()).unwrap();
        t.faces.iter().fold(0.0f32, |m, f| m.max(f.amp))
    };
    let full = deepest(400.0, 300.0);
    assert!(full > 10.0, "{full}");
    // Upright (the cell gate's frame) and lying along a wall.
    assert!(deepest(63.0, 295.0) < 0.2 * full);
    assert!(deepest(900.0, 60.0) < 0.2 * full);
}

#[test]
fn coarse_normals_follow_the_coarse_mesh() {
    // Fine noise-like joints that a coarse mesh cannot follow.
    let h: Vec<u8> = (0..256 * 256).map(|i| if (i % 256) % 8 < 2 || (i / 256) % 8 < 2 { 0 } else { 255 }).collect();
    let r = Arc::new(Relief::from_height(256, 256, &h));
    let t = Topology::new(&wall(400.0, 400.0), vec![Some(r)], &[], &Options::default()).unwrap();
    let lean = |lod: usize| {
        let all: Vec<f32> = (0..t.pieces.len()).flat_map(|i| t.chunk(i, &LODS[lod]).normals).map(|n| n[2].abs()).collect();
        all.iter().sum::<f32>() / all.len() as f32
    };
    // (1 = straight out of the wall.)
    assert!(lean(2) > 0.95 && lean(2) > lean(0), "{} {}", lean(0), lean(2));
}

/// Two corners 0.1 units apart beside a third triangle's tip used to be cut
/// at each other without end (the City Arena's gate house).
#[test]
fn corners_next_to_each_other_do_not_cut_for_ever() {
    let mut m = StageMesh::default();
    let y = 462.5;
    for t in [
        [[3400.0, y, -1975.0], [3350.0, y, -1975.0], [3000.0, y, -1812.5]],
        [[3350.1, y, -1975.0], [3400.0, y, -1975.0], [3400.0, y, -2024.0]],
        [[3350.0, y, -1975.0], [3300.0, y, -2024.0], [3000.0, y, -1812.5]],
    ] {
        for (i, p) in t.into_iter().enumerate() {
            m.vertices.push(StageVertex { pos: p, uv: [0, 0], rgbf: [128, 128, 128, if i < 2 { 2 } else { 0 }] });
        }
    }
    m.groups = vec![9];
    let n = super::triangles(&m).0.len();
    assert!((3..12).contains(&n), "{n}");
}

/// No strip between two pieces sticks out of the wall or its top.
#[test]
fn skirts_stay_behind_the_surface() {
    // A wall (z = 0, facing +z) and its top (y = 300, facing up).
    let mut m = wall(600.0, 300.0);
    let uv = [[0.0, 0.0], [3.0, 0.0], [0.0, 1.0], [3.0, 1.0]];
    quad(&mut m, [[0.0, 300.0, -200.0], [600.0, 300.0, -200.0], [0.0, 300.0, 0.0], [600.0, 300.0, 0.0]], uv, false);
    m.groups = vec![8];
    let t = Topology::new(&m, vec![Some(bricks())], &[], &Options { chunk: 170.0, ..Options::default() }).unwrap();
    for lod in &LODS {
        for i in 0..t.pieces.len() {
            let b = t.chunk(i, lod);
            for (t, &(_, last)) in triangles(&b.mesh).iter().zip(&stage_strip(&b.mesh)) {
                let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
                // Of the top's strips (their flat normal points up), none
                // may lie in the wall's plane.
                if b.flat[last as usize][1] > 0.7 && len(n) > 0.5 && n[2].abs() > 0.9 * len(n) {
                    assert!(t.iter().all(|p| p[1] > 299.9 || p[2] < -0.5), "{t:?} at {lod:?}");
                }
            }
        }
    }
}

/// Only the listed textures are held back.
#[test]
fn a_listed_texture_goes_less_deep() {
    let r = bricks();
    let deepest = |r: &Relief| r.depth.iter().fold(0.0f32, |m, &d| m.max(d));
    assert!(ROUGH.is_sorted(), "searched by halves");
    let (rough, finished) = (Relief::clone(&r).of_texture(ROUGH[0]), Relief::clone(&r).of_texture(1));
    assert_eq!(rough.depth, r.depth);
    let share = deepest(&finished) / deepest(&r);
    assert!(share > FINISHED * 0.3 && share < FINISHED + 1e-4, "{share}");
    // Ground is shallow as it is.
    assert_eq!(finished.ground, r.ground);
}

/// Forest ground keeps its place: what hides its joins is drawn over it.
#[test]
fn loose_ground_stays_as_it_is() {
    let r = Some(Arc::new(Relief::clone(&bricks()).of_texture(crate::seams::GROUNDS[0].id)));
    assert!(Topology::new(&wall(600.0, 300.0), vec![r], &[], &Options::default()).is_none());
}

/// A texture that lies mostly on the ground is still a wall's on a wall.
#[test]
fn a_wall_with_a_floor_texture_is_a_wall() {
    let r = Arc::new(Relief::clone(&bricks()).of_texture(1));
    let mut m = wall(600.0, 300.0);
    quad(&mut m, [[0.0, 0.0, 0.0], [600.0, 0.0, 0.0], [0.0, 0.0, 900.0], [600.0, 0.0, 900.0]], [[0.0, 0.0], [3.0, 0.0], [0.0, 4.5], [3.0, 4.5]], false);
    m.groups = vec![8];
    let t = Topology::new(&m, vec![Some(r)], &[], &Options::default()).unwrap();
    let full = Options::default().wall;
    let deepest = (0..t.pieces.len()).flat_map(|i| t.chunk(i, &LODS[0]).mesh.vertices).filter(|v| v.pos[1] > 20.0).fold(0.0f32, |m, v| m.max(-v.pos[2]));
    assert!(deepest > 1.0 && deepest < full * FINISHED + 0.1, "{deepest}");
}

/// A joint in a wall that runs into the smooth ledge at its foot does not
/// pull the ledge in after it.
#[test]
fn a_ledge_is_not_pulled_into_the_wall() {
    // A wall (z = 0, facing +z) above a ledge (y = 0, facing up).
    let mut m = wall(600.0, 300.0);
    let uv = [[0.0, 0.0], [3.0, 0.0], [0.0, 0.1], [3.0, 0.1]];
    quad(&mut m, [[0.0, 0.0, 0.0], [600.0, 0.0, 0.0], [0.0, 0.0, 200.0], [600.0, 0.0, 200.0]], uv, false);
    m.groups = vec![8];
    let t = Topology::new(&m, vec![Some(bricks())], &[], &Options::default()).unwrap();
    assert!(t.faces.iter().any(|f| f.n[1] > 0.7 && f.amp > 0.0), "the ledge faces up");
    for i in 0..t.pieces.len() {
        let b = t.rebuild(i, &LODS[0], false);
        for (v, n) in b.mesh.vertices.iter().zip(&b.flat) {
            assert!(n[1] < 0.7 || v.pos[2] > -7.0, "{:?}", v.pos);
        }
    }
}

/// A quay whose wall has joints beside a sea of a hundred thousand units:
/// the sea is not cut into pieces of the wall's size.
#[test]
fn a_wide_sea_stays_in_few_pieces() {
    let quay = |sea: bool| {
        let mut m = wall(600.0, 300.0);
        m.groups = vec![4];
        if sea {
            let w = 100_000.0;
            quad(&mut m, [[-w, -50.0, 10.0], [w, -50.0, 10.0], [-w, -50.0, w], [w, -50.0, w]], [[0.0, 0.0], [400.0, 0.0], [0.0, 200.0], [400.0, 200.0]], false);
            m.groups.push(4);
        }
        let n = m.groups.len();
        Topology::new(&m, vec![Some(bricks()); n], &[], &Options::default()).unwrap()
    };
    let (with, without) = (quay(true), quay(false));
    let more = with.pieces.len() - without.pieces.len();
    assert!(more > 0 && more < 1500, "{more}");
    assert!(with.faces.iter().filter(|f| f.n[1] > 0.7).all(|f| f.amp == 0.0));
}

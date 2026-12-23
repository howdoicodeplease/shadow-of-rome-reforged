use super::*;

const PEBBLES: u64 = 0x0ffedaeda9a974df;
const MOSS: u64 = 0x46589b0f558480f2;
const EDGE: u64 = 0xf895bb60953f43e0;

/// A flat quad from (x0, 0) to (x1, 200) at height `y`, u from `u.0` to `u.1`
/// along x and one repeat along z.
fn quad(id: u64, x0: f32, x1: f32, y: f32, u: (f32, f32)) -> Part {
    let v = |x, z: f32, u: f32, f| StageVertex { pos: [x, y, z], uv: [(u * 4096.0) as u16, (z / 200.0 * 4096.0) as u16], rgbf: [100, 90, 80, f] };
    let vertices = vec![v(x0, 0.0, u.0, 2), v(x1, 0.0, u.1, 2), v(x0, 200.0, u.0, 0), v(x1, 200.0, u.1, 0)];
    Part { mesh: Arc::new(StageMesh { vertices, groups: vec![4] }), grounds: vec![ground(id)] }
}

fn weight(v: &StageVertex) -> f32 {
    (v.rgbf[3] >> 2) as f32 / 63.0 * MOST
}

#[test]
fn ground_that_runs_on_gets_no_overlay() {
    // One and the same texture, a whole repeat further.
    assert!(build(&[quad(PEBBLES, 0.0, 200.0, 0.0, (0.0, 1.0)), quad(PEBBLES, 200.0, 400.0, 0.0, (0.0, 1.0))]).is_empty());
    // Not ground.
    let mut wall = quad(MOSS, 200.0, 400.0, 0.0, (0.0, 1.0));
    wall.grounds = vec![None];
    assert!(build(&[quad(PEBBLES, 0.0, 200.0, 0.0, (0.0, 1.0)), wall]).is_empty());
}

#[test]
fn the_higher_ground_grows_over_the_lower_one() {
    let o = build(&[quad(MOSS, 0.0, 200.0, 0.0, (0.0, 1.0)), quad(PEBBLES, 200.0, 400.0, 0.0, (0.0, 1.0))]);
    assert_eq!(o.len(), 1, "on one side only");
    assert_eq!((o[0].part, o[0].grounds.as_slice()), (1, &[ground(MOSS).unwrap()][..]));
    for v in &o[0].mesh.vertices {
        assert!(v.pos[0] >= 200.0 && v.pos[0] <= 200.0 + WIDTH + SQUARE && v.pos[1] == 0.0);
        let far = v.pos[0] - 200.0;
        let w = weight(v);
        if far == 0.0 {
            assert!(w >= 1.0, "all of it at the join: {w}");
        }
        if far > WIDTH {
            assert_eq!(w, 0.0, "nothing left at {far}");
        }
        // The moss carries on as it was: one repeat in 200 units.
        let u = v.uv[0] as f32 / 4096.0 - v.pos[0] / 200.0;
        assert!((u - u.round()).abs() < 2e-3, "u {u}");
        assert_eq!(&v.rgbf[..3], &[100, 90, 80], "the light of the ground below");
    }
    // Every square is covered once.
    let area: f32 = o[0].mesh.vertices.chunks(3).map(|t| ((t[1].pos[0] - t[0].pos[0]) * (t[2].pos[2] - t[0].pos[2]) - (t[2].pos[0] - t[0].pos[0]) * (t[1].pos[2] - t[0].pos[2])).abs() / 2.0).sum();
    assert!(area >= 200.0 * WIDTH * 0.95 && area <= 200.0 * (WIDTH + SQUARE), "{area}");
}

#[test]
fn a_mirrored_neighbour_is_a_join() {
    let o = build(&[quad(PEBBLES, 0.0, 200.0, 0.0, (0.0, 1.0)), quad(PEBBLES, 200.0, 400.0, 0.0, (1.0, 0.0))]);
    assert_eq!(o.len(), 1);
}

#[test]
fn ground_on_a_ledge_does_not_meet() {
    assert!(build(&[quad(MOSS, 0.0, 200.0, 40.0, (0.0, 1.0)), quad(PEBBLES, 200.0, 400.0, 0.0, (0.0, 1.0))]).is_empty());
}

#[test]
fn an_edge_texture_does_not_start_over() {
    // Its v goes from moss (0) to soil (1): carried on past 1 it turns back.
    let b = Tri { part: 0, ground: ground(EDGE).unwrap(), f: 0, p: [[0.0; 3]; 3], uv: [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], rgb: [[0.0; 3]; 3], ux: [0.0; 2], uz: [0.0; 2], at: [0.0; 2], y: [0.0; 3] };
    let uv = carry_on(&b, vec![[-0.25, 1.25], [0.25, 0.5], [0.5, 1.0]]);
    assert_eq!(uv, vec![[3072, 3072], [5120, 2048], [6144, 4055]]);
}

#[test]
fn the_result_does_not_depend_on_the_order() {
    let (a, b) = (quad(MOSS, 0.0, 200.0, 0.0, (0.0, 1.0)), quad(PEBBLES, 200.0, 400.0, 0.0, (0.3, 1.3)));
    let (x, y) = (build(&[a.clone(), b.clone()]), build(&[b, a]));
    assert_eq!((x[0].part, y[0].part), (1, 0));
    assert_eq!(x[0].mesh, y[0].mesh);
}

#[test]
fn keys_are_told_from_the_games() {
    for n in [0, 5, 0xffff, 0x1_0000, 0x12_3456] {
        assert!(is_overlay(key(n)));
        assert!(!crate::relief::is_relief(key(n)));
    }
    assert!(!is_overlay(MeshKey { addr: 0x0123_4560, generation: 7 }));
    assert!(!is_overlay(crate::relief::key(3, MeshKey { addr: 0x0123_4560, generation: 7 })));
}

#[test]
fn the_shader_gets_what_the_table_says() {
    for (i, g) in GROUNDS.iter().enumerate() {
        assert_eq!(ground(g.id), Some(i as u8));
        let p = g.packed();
        assert_eq!(p & (HIDE_U | HIDE_V | DARK), g.flags());
        assert_eq!(p & OVERLAY, 0);
        assert_eq!(g.seam(true) as u32, g.u as u32 | (g.v as u32) << 1 | 4 | (g.dark as u32) << 3);
        assert_eq!(p >> 16 & 0xff, g.mean as u32);
        assert!(((p >> 24) as f32 / 2.0 - g.spread).abs() <= 0.5);
    }
}

const BARK: u64 = 0x07dd75d984add620;
const ROOT: u64 = 0xea6e786e4312c29d;

/// A trunk's side, 100 wide and 200 high, on a ring at height `y`, and the
/// roots' slope under it. The bark's grain runs along u.
fn trunk(y: f32) -> [Part; 2] {
    let part = |id, p: [[f32; 3]; 4], uv: [[f32; 2]; 4], light: u8| {
        let vertices = (0..4).map(|i| StageVertex { pos: p[i], uv: uv[i].map(|c| (c * 4096.0) as u16), rgbf: [light, light, light, if i < 2 { 2 } else { (i & 1) as u8 }] }).collect();
        Part { mesh: Arc::new(StageMesh { vertices, groups: vec![4] }), grounds: vec![ground(id)] }
    };
    let bark = part(BARK, [[0.0, y + 200.0, 0.0], [100.0, y + 200.0, 0.0], [0.0, y, 0.0], [100.0, y, 0.0]], [[0.0, 0.0], [0.0, 0.5], [0.8, 0.0], [0.8, 0.5]], 90);
    let root = part(ROOT, [[0.0, 40.0, 0.0], [100.0, 40.0, 0.0], [0.0, 0.0, 30.0], [100.0, 0.0, 30.0]], [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]], 60);
    [bark, root]
}

#[test]
fn bark_grows_down_over_the_roots() {
    let o = build(&trunk(40.0));
    assert_eq!(o.len(), 1);
    assert_eq!((o[0].part, o[0].grounds.as_slice()), (1, &[ground(BARK).unwrap()][..]));
    let v = &o[0].mesh.vertices;
    assert_eq!(v.len(), 6, "both triangles of the slope");
    for v in v {
        let uv = v.uv.map(|c| c as f32 / 4096.0);
        assert_eq!(&v.rgbf[..3], &[60; 3], "the light of the roots");
        assert!((uv[1] - v.pos[0] / 200.0).abs() < 2e-3, "v {uv:?}");
        // The slope is 50 long, and the bark takes 0.8 of its picture for 200.
        let (want, shows) = if v.pos[1] == 40.0 { (1.8, true) } else { (2.0, false) };
        assert!((uv[0] - want).abs() < 2e-3, "u {uv:?}");
        assert_eq!(weight(v) >= 1.0, shows);
        assert!(shows || weight(v) == 0.0);
    }
}

#[test]
fn bark_that_ends_elsewhere_stays_as_it_is() {
    assert!(build(&trunk(80.0)).is_empty());
}

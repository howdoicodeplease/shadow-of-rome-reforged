#![allow(clippy::too_many_arguments, clippy::identity_op)]
//! Draws GS packets built by hand and checks the pixels (no game data).

use sor_gs::regs::*;
use sor_gs::Gs;
use sor_render::{Renderer, Settings};

fn qw(lo: u64, hi: u64) -> Vec<u8> {
    let mut v = lo.to_le_bytes().to_vec();
    v.extend_from_slice(&hi.to_le_bytes());
    v
}

/// A+D packet setting a frame buffer at page 0, 640 wide, full scissor.
fn setup(gs: &mut Gs) {
    let regs: &[(u8, u64)] = &[
        (FRAME_1, 10u64 << 16),
        (ZBUF_1, (100u64) | (1u64 << 32)),
        (SCISSOR_1, (639u64 << 16) | (447u64 << 48)),
        (XYOFFSET_1, 0),
        (TEST_1, 0),
        (PRMODECONT, 1),
    ];
    let mut p = qw(regs.len() as u64 | (1 << 15) | (1u64 << 60), 0xe);
    for &(r, v) in regs {
        p.extend(qw(v, r as u64));
    }
    gs.feed_path(3, &p);
}

fn sprite(gs: &mut Gs, rgba: [u8; 4], x0: u64, y0: u64, x1: u64, y1: u64, abe: bool, alpha: u64) {
    let mut p = Vec::new();
    // A+D: ALPHA_1.
    p.extend(qw(1 | (1u64 << 60), 0xe));
    p.extend(qw(alpha, ALPHA_1 as u64));
    // PACKED sprite: RGBAQ, XYZ2, XYZ2.
    let prim = 6u64 | if abe { 1 << 6 } else { 0 };
    p.extend(qw(
        1 | (1 << 15) | (1 << 46) | (prim << 47) | (3u64 << 60),
        0x1 | (0x5 << 4) | (0x5 << 8),
    ));
    p.extend(qw(
        rgba[0] as u64 | ((rgba[1] as u64) << 32),
        rgba[2] as u64 | ((rgba[3] as u64) << 32),
    ));
    p.extend(qw((x0 << 4) | ((y0 << 4) << 32), 0));
    p.extend(qw((x1 << 4) | ((y1 << 4) << 32), 0));
    gs.feed_path(3, &p);
}

fn display_regs() -> PrivRegs {
    PrivRegs {
        pmode: 1 | (1 << 5),
        smode2: 0,
        dispfb: [10u64 << 9, 0],
        display: [(639u64 << 32) | (447u64 << 44), 0],
        ..Default::default()
    }
}

#[test]
fn sprite_and_blend() {
    let mut r = match Renderer::new(Settings {
        scale: [2.0, 2.0],
        smooth_textures: false,
        ..Default::default()
    }) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipping: {e}");
            return;
        }
    };
    let mut gs = Gs::new();
    setup(&mut gs);
    // Opaque red background, then a half-transparent blue square on top:
    // ALPHA = (Cs - Cd) * As + Cd.
    sprite(&mut gs, [255, 0, 0, 128], 0, 0, 640, 448, false, 0);
    sprite(
        &mut gs,
        [0, 0, 255, 64],
        100,
        100,
        200,
        200,
        true,
        0 | (1 << 2) | (0 << 4) | (1 << 6),
    );
    let cmds = gs.take_commands();
    r.execute(&cmds, &gs.mem);
    let tex = r.present(&display_regs(), &gs.mem).expect("display on");
    let (w, h, px) = r.read_rgba(&tex);
    assert_eq!((w, h), (1280, 896));
    let at = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2]]
    };
    assert_eq!(at(20, 20), [255, 0, 0]);
    let mid = at(300, 300);
    // As = 64 -> 0.5: half red, half blue.
    assert!(
        (mid[0] as i32 - 128).abs() <= 2 && (mid[2] as i32 - 128).abs() <= 2,
        "{mid:?}"
    );
    // Edge: sprite covers [100, 200) in GS pixels -> [200, 400) at 2x.
    assert_eq!(at(199, 300), [255, 0, 0]);
    assert_ne!(at(200, 300), [255, 0, 0]);
    assert_eq!(at(400, 300), [255, 0, 0]);
}

/// Uploads a 16x16 PSMT8 texture and a CSM1 palette with image transfers,
/// draws it as a sprite (DECAL, nearest) and checks texels land in place.
#[test]
fn palettized_texture() {
    let mut r = match Renderer::new(Settings {
        scale: [1.0, 1.0],
        smooth_textures: false,
        ..Default::default()
    }) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipping: {e}");
            return;
        }
    };
    let mut gs = Gs::new();
    setup(&mut gs);
    let upload = |gs: &mut Gs, dbp: u64, dbw: u64, dpsm: u64, w: u64, h: u64, data: &[u8]| {
        let mut p = qw(4 | (1u64 << 60), 0xe);
        p.extend(qw(
            (dbp << 32) | (dbw << 48) | (dpsm << 56),
            BITBLTBUF as u64,
        ));
        p.extend(qw(0, TRXPOS as u64));
        p.extend(qw(w | (h << 32), TRXREG as u64));
        p.extend(qw(0, TRXDIR as u64));
        let q = (data.len() as u64).div_ceil(16);
        p.extend(qw(q | (1 << 15) | (2u64 << 58), 0));
        let mut d = data.to_vec();
        d.resize(q as usize * 16, 0);
        p.extend(d);
        gs.feed_path(3, &p);
    };
    // Texture at block 0x2000: index = x + y*16 (so every index is used).
    let idx: Vec<u8> = (0..256).map(|i| i as u8).collect();
    upload(&mut gs, 0x2000, 2, psm::T8 as u64, 16, 16, &idx);
    // Palette (CT32, CSM1, 16x16 at block 0x3000): colour i = (i, 255 - i, 7, 0x80),
    // stored at the swizzled position (bits 3 and 4 of the index swapped).
    let mut pal = vec![0u8; 256 * 4];
    for i in 0..256usize {
        let j = (i & 0xe7) | ((i & 0x08) << 1) | ((i & 0x10) >> 1);
        pal[j * 4..j * 4 + 4].copy_from_slice(&[i as u8, 255 - i as u8, 7, 0x80]);
    }
    upload(&mut gs, 0x3000, 1, psm::CT32 as u64, 16, 16, &pal);
    // TEX0: TBP 0x2000, TBW 2, T8, 16x16, TCC, DECAL, CBP 0x3000, CPSM CT32, CLD 1.
    let tex0 = 0x2000u64
        | (2 << 14)
        | ((psm::T8 as u64) << 20)
        | (4 << 26)
        | (4 << 30)
        | (1 << 34)
        | (1 << 35)
        | (0x3000u64 << 37)
        | (1u64 << 61);
    let mut p = qw(2 | (1u64 << 60), 0xe);
    p.extend(qw(tex0, TEX0_1 as u64));
    p.extend(qw(0, TEX1_1 as u64));
    // Sprite with UV: PRIM sprite|TME|FST; regs UV, XYZ2, UV, XYZ2.
    let prim = 6u64 | (1 << 4) | (1 << 8);
    p.extend(qw(
        1 | (1 << 15) | (1 << 46) | (prim << 47) | (5u64 << 60),
        0x1 | (0x3 << 4) | (0x5 << 8) | (0x3 << 12) | (0x5 << 16),
    ));
    p.extend(qw(128 | (128 << 32), 128 | (128 << 32)));
    p.extend(qw(0, 0));
    p.extend(qw(0, 0));
    p.extend(qw((16u64 << 4) | ((16u64 << 4) << 32), 0));
    p.extend(qw((16u64 << 4) | ((16u64 << 4) << 32), 0));
    gs.feed_path(3, &p);
    let cmds = gs.take_commands();
    r.execute(&cmds, &gs.mem);
    let tex = r.present(&display_regs(), &gs.mem).expect("display on");
    let (w, _h, px) = r.read_rgba(&tex);
    for (x, y) in [(0u32, 0u32), (5, 0), (9, 1), (15, 15), (3, 12)] {
        let i = ((y * w + x) * 4) as usize;
        let k = (x + y * 16) as u8;
        assert_eq!(
            [px[i], px[i + 1], px[i + 2]],
            [k, 255 - k, 7],
            "texel {x},{y}"
        );
    }
}

/// With an output set, the picture is drawn 1:1 at the output's size, at a
/// fractional scale (here 3 x 2.41 for a 16:9 1080p window), not a whole
/// multiple of the PS2 size.
#[test]
fn renders_at_output_resolution() {
    let mut s = Settings::for_display(1920, 1080);
    s.widescreen = true;
    // Stretched 2D: with the true-shape option a screen with no 3D is
    // shown 4:3 (see `wide`).
    s.fix_2d = false;
    s.smooth_textures = false;
    let mut r = match Renderer::new(s) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skipping: {e}");
            return;
        }
    };
    let mut gs = Gs::new();
    setup(&mut gs);
    let mut frame = |r: &mut Renderer| {
        sprite(&mut gs, [255, 0, 0, 128], 0, 0, 640, 448, false, 0);
        sprite(&mut gs, [0, 0, 255, 128], 100, 100, 200, 200, false, 0);
        let cmds = gs.take_commands();
        r.execute(&cmds, &gs.mem);
        r.present(&display_regs(), &gs.mem).expect("display on")
    };
    // The read-out size (640x448) refits the scale once it has held for
    // 30 frames.
    for _ in 0..30 {
        frame(&mut r);
    }
    let tex = frame(&mut r);
    assert_eq!(r.settings().scale, [3.0, 1080.0 / 448.0]);
    let (w, h, px) = r.read_rgba(&tex);
    assert_eq!((w, h), (1920, 1080));
    let at = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2]]
    };
    // Sprite [100, 200) -> x [300, 600), y [241, 482).
    assert_eq!(at(299, 350), [255, 0, 0]);
    assert_eq!(at(300, 350), [0, 0, 255]);
    assert_eq!(at(599, 350), [0, 0, 255]);
    assert_eq!(at(600, 350), [255, 0, 0]);
    assert_eq!(at(450, 240), [255, 0, 0]);
    assert_eq!(at(450, 242), [0, 0, 255]);
    assert_eq!(at(450, 481), [0, 0, 255]);
    assert_eq!(at(450, 483), [255, 0, 0]);
}

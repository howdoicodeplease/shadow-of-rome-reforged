//! Runs the game's VU1 programs (from the user's ELF, via SOR_ELF) on
//! synthetic inputs and compares every kicked GIF qword with the reference
//! formulas from docs/vu1. Skipped when SOR_ELF is not set.

use vu1_dis::elf::Image;
use vu1_dis::scene::{self, kicked_vertices, ModelScene, StageScene};

fn image() -> Option<Image> {
    let path = std::env::var("SOR_ELF").ok()?;
    let bytes = std::fs::read(path).expect("SOR_ELF unreadable");
    Some(Image::parse(&bytes).expect("bad ELF"))
}

type Out = Vec<Vec<[[u32; 4]; 3]>>;

fn compare(name: &str, got: &Out, want: &Out) {
    assert_eq!(got.len(), want.len(), "{name}: kick count");
    for (b, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g.len(), w.len(), "{name}: batch {b} vertex count");
        for (k, (gv, wv)) in g.iter().zip(w).enumerate() {
            assert_eq!(gv, wv, "{name}: batch {b} vertex {k} (ST, RGBAQ, XYZF2)");
        }
    }
}

#[test]
fn model0_matches_reference() {
    let Some(img) = image() else { return };
    let p = scene::program(&img, 0x40c280).unwrap();
    for seed in 1..=20 {
        let s = ModelScene::random(seed, 3, 24);
        let mut v = scene::load(&p);
        s.run(&mut v).unwrap();
        compare(
            "0x40c280",
            &kicked_vertices(&v.kicks),
            &scene::ref_model0(&s),
        );
    }
}

#[test]
fn stage0_matches_reference() {
    let Some(img) = image() else { return };
    let p = scene::program(&img, 0x40c3d0).unwrap();
    for seed in 1..=20 {
        let s = StageScene::random(seed, 3, 20);
        let mut v = scene::load(&p);
        s.run(&mut v).unwrap();
        compare(
            "0x40c3d0",
            &kicked_vertices(&v.kicks),
            &scene::ref_stage(&s, false),
        );
    }
}

#[test]
fn stage2_matches_reference() {
    let Some(img) = image() else { return };
    let p = scene::program(&img, 0x40c420).unwrap();
    for seed in 1..=20 {
        let s = StageScene::random(seed, 3, 20);
        let mut v = scene::load(&p);
        s.run(&mut v).unwrap();
        compare(
            "0x40c420",
            &kicked_vertices(&v.kicks),
            &scene::ref_stage(&s, true),
        );
    }
}

#[test]
fn every_program_runs_on_synthetic_input() {
    let Some(img) = image() else { return };
    for p in vu1_dis::programs(&img).unwrap() {
        let runs =
            scene::drive(&p, 3, Default::default()).unwrap_or_else(|e| panic!("{:#x}: {e}", p.tag));
        if p.code.is_empty() || p.tag == 0x40c380 {
            assert!(runs.is_empty());
            continue;
        }
        assert!(
            runs.iter().all(|v| !v.kicks.is_empty()),
            "{:#x}: no kick",
            p.tag
        );
    }
}

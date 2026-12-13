//! The native programs against the reference formulas in tools/vu1-dis
//! (which match the original microcode bit-exactly in the interpreter), fed
//! through real VIF1 packets in the game's batch layouts. With SOR_ELF set,
//! also against the interpreter running the user's own ELF.

use sor_vu1::{Output, ProgramTable, Vif1};
use vu1_dis::scene::{self, Header, ModelScene, StageScene, ITOP};

type Out = Vec<Vec<[[u32; 4]; 3]>>;

struct P(Vec<u8>);

impl P {
    fn w(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    fn code(&mut self, cmd: u32, num: u32, imm: u32) -> &mut Self {
        self.w((cmd << 24) | (num << 16) | imm)
    }
    fn unpack(
        &mut self,
        fmt: u32,
        num: u32,
        addr: u32,
        usn: bool,
        flg: bool,
        words: &[u32],
    ) -> &mut Self {
        self.code(
            fmt,
            num,
            addr | (u32::from(usn) << 14) | (u32::from(flg) << 15),
        );
        for &x in words {
            self.w(x);
        }
        self
    }
    /// Pads with NOPs so the next code sits at word `pos` of a qword.
    fn align(&mut self, pos: usize) -> &mut Self {
        while (self.0.len() / 4) % 4 != pos {
            self.w(0);
        }
        self
    }
    fn bytes16(&mut self, v: &[u16]) -> Vec<u32> {
        let mut out = Vec::new();
        for c in v.chunks(2) {
            out.push(u32::from(c[0]) | (u32::from(*c.get(1).unwrap_or(&0)) << 16));
        }
        out
    }
}

const V4_32: u32 = 0x6c;
const V3_32: u32 = 0x68;
const V2_16: u32 = 0x65;
const V4_8: u32 = 0x6e;
const V4_5: u32 = 0x6f;

fn header_packet(p: &mut P, h: &Header) {
    let f = |m: &[[f32; 4]; 4]| {
        m.iter()
            .flat_map(|c| c.map(f32::to_bits))
            .collect::<Vec<u32>>()
    };
    p.code(0x03, 0, 0x1c6)
        .code(0x02, 0, 0x114)
        .code(0x04, 0, u32::from(ITOP));
    p.code(0x01, 0, 0x0404);
    let mut words = vec![0, 0, h.alpha, h.fog_scale.to_bits()];
    words.extend([
        h.base[0].to_bits(),
        h.base[1].to_bits(),
        h.base[2].to_bits(),
        h.fog_word,
    ]);
    words.extend(f(&h.wc));
    words.extend(f(&h.ws));
    words.extend(f(&h.lc));
    words.extend(f(&h.lv));
    p.unpack(V4_32, 18, u32::from(ITOP), false, false, &words);
}

/// Uploads `code` in MPGs of at most 256 instructions, as the game's
/// packets do, then `MSCAL 0`.
fn mpg(p: &mut P, code: &[u8]) {
    for (k, chunk) in code.chunks(256 * 8).enumerate() {
        let num = (chunk.len() / 8) as u32 & 0xff;
        p.align(1).code(0x4a, num, 256 * k as u32);
        p.0.extend_from_slice(chunk);
    }
    p.code(0x14, 0, 0);
}

fn giftag(n: u32) -> [u32; 4] {
    [n | 0x8000, 3 << 28, 0x412, 0]
}

fn stage_batch(p: &mut P, verts: &[scene::SVert]) {
    let n = verts.len() as u32;
    p.code(0x20, 0, 0).w(0).code(0x01, 0, 0x0404);
    p.unpack(V4_32, 1, 0, false, true, &giftag(n));
    p.code(0x01, 0, 0x0104);
    let rgbf: Vec<u32> = verts.iter().map(|v| u32::from_le_bytes(v.rgbf)).collect();
    p.unpack(V4_8, n, 4, true, true, &rgbf);
    let pos: Vec<u32> = verts.iter().flat_map(|v| v.p.map(f32::to_bits)).collect();
    p.unpack(V3_32, n, 1, false, true, &pos);
    let uv: Vec<u16> = verts.iter().flat_map(|v| v.uv).collect();
    let uvw = p.bytes16(&uv);
    p.unpack(V2_16, n, 3, true, true, &uvw);
    let nrm: Vec<u32> = verts.iter().flat_map(|v| v.n.map(f32::to_bits)).collect();
    p.unpack(V3_32, n, 2, false, true, &nrm);
    p.code(0x17, 0, 0).code(0x01, 0, 0x0404);
}

fn model_batch(p: &mut P, verts: &[scene::MVert]) {
    let n = verts.len() as u32;
    p.code(0x01, 0, 0x0404);
    p.unpack(V4_32, 1, 0, false, true, &giftag(n));
    p.code(0x01, 0, 0x0104);
    let pos: Vec<u32> = verts
        .iter()
        .flat_map(|v| {
            [
                v.p[0].to_bits(),
                v.p[1].to_bits(),
                v.p[2].to_bits(),
                v.idx_a,
            ]
        })
        .collect();
    p.unpack(V4_32, n, 1, false, true, &pos);
    let nrm: Vec<u32> = verts
        .iter()
        .flat_map(|v| {
            [
                v.n[0].to_bits(),
                v.n[1].to_bits(),
                v.n[2].to_bits(),
                v.idx_b,
            ]
        })
        .collect();
    p.unpack(V4_32, n, 2, false, true, &nrm);
    let uv: Vec<u16> = verts.iter().flat_map(|v| v.uv).collect();
    let uvw = p.bytes16(&uv);
    p.unpack(V2_16, n, 3, true, true, &uvw);
    let hs: Vec<u16> = verts.iter().map(|v| v.h).collect();
    let hw = p.bytes16(&hs);
    p.unpack(V4_5, n, 4, true, true, &hw);
    p.code(0x17, 0, 0).code(0x01, 0, 0x0404);
}

fn kicks(out: &[Output]) -> Out {
    let mut res = Vec::new();
    for o in out {
        match o {
            Output::Path1(b) | Output::Skim(b) => {
                let w: Vec<u32> = b
                    .chunks(4)
                    .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                    .collect();
                let q: Vec<[u32; 4]> = w.chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
                res.push(q[1..].chunks(3).map(|c| [c[0], c[1], c[2]]).collect());
            }
            Output::Unsupported { .. } => panic!("program not recognised"),
            Output::Path2(_) => {}
        }
    }
    res
}

fn compare(name: &str, got: &Out, want: &Out) {
    assert_eq!(got.len(), want.len(), "{name}: kick count");
    for (b, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g.len(), w.len(), "{name}: batch {b} vertex count");
        for (k, (gv, wv)) in g.iter().zip(w).enumerate() {
            assert_eq!(gv, wv, "{name}: batch {b} vertex {k} (ST, RGBAQ, XYZF2)");
        }
    }
}

fn run_stage(s: &StageScene, tag: u32, code: &[u8]) -> Out {
    let mut t = ProgramTable::new();
    assert!(t.register(tag, code));
    let mut v = Vif1::new(t);
    let mut p = P(Vec::new());
    header_packet(&mut p, &s.header);
    mpg(&mut p, code);
    for b in &s.batches {
        stage_batch(&mut p, b);
    }
    kicks(&v.feed(&p.0))
}

fn run_model(s: &ModelScene, code: &[u8]) -> Out {
    run_model_tag(s, 0x40c280, code)
}

fn run_model_tag(s: &ModelScene, tag: u32, code: &[u8]) -> Out {
    let mut t = ProgramTable::new();
    assert!(t.register(tag, code));
    let mut v = Vif1::new(t);
    let mut p = P(Vec::new());
    header_packet(&mut p, &s.header);
    // Joint matrices at VU 0, 4 qwords each.
    let joints: Vec<u32> = s
        .joints
        .iter()
        .flat_map(|m| m.iter().flat_map(|c| c.map(f32::to_bits)))
        .collect();
    p.code(0x01, 0, 0x0404);
    p.unpack(V4_32, (joints.len() / 4) as u32, 0, false, false, &joints);
    mpg(&mut p, code);
    for b in &s.batches {
        model_batch(&mut p, b);
    }
    kicks(&v.feed(&p.0))
}

/// Any bytes stand in for the microcode when only the formulas are tested.
const FAKE: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];

#[test]
fn stage0_matches_formulas() {
    for seed in 1..=20 {
        let s = StageScene::random(seed, 3, 20);
        compare(
            "stage0",
            &run_stage(&s, 0x40c3d0, &FAKE),
            &scene::ref_stage(&s, false),
        );
    }
}

#[test]
fn stage2_matches_formulas() {
    for seed in 1..=20 {
        let s = StageScene::random(seed, 3, 20);
        compare(
            "stage2",
            &run_stage(&s, 0x40c420, &FAKE),
            &scene::ref_stage(&s, true),
        );
    }
}

#[test]
fn model0_matches_formulas() {
    for seed in 1..=20 {
        let s = ModelScene::random(seed, 3, 24);
        compare("model0", &run_model(&s, &FAKE), &scene::ref_model0(&s));
    }
}

#[test]
fn unknown_program_is_reported() {
    let mut v = Vif1::new(ProgramTable::new());
    let mut p = P(Vec::new());
    mpg(&mut p, &FAKE);
    let out = v.feed(&p.0);
    assert!(matches!(
        out.as_slice(),
        [Output::Unsupported { entry: Some(0), .. }]
    ));
    assert_eq!(v.unsupported.len(), 1);
}

// ---- against the interpreter, with the user's ELF ----

fn image() -> Option<vu1_dis::elf::Image> {
    let path = std::env::var("SOR_ELF").ok()?;
    let bytes = std::fs::read(path).expect("SOR_ELF unreadable");
    Some(vu1_dis::elf::Image::parse(&bytes).expect("bad ELF"))
}

fn code_bytes(p: &vu1_dis::Program) -> Vec<u8> {
    p.code
        .iter()
        .flat_map(|&(lo, hi)| lo.to_le_bytes().into_iter().chain(hi.to_le_bytes()))
        .collect()
}

#[test]
fn native_matches_interpreter() {
    let Some(img) = image() else { return };
    for tag in [0x40c3d0u32, 0x40c420] {
        let p = scene::program(&img, tag).unwrap();
        let code = code_bytes(&p);
        for seed in 1..=10 {
            let s = StageScene::random(seed, 3, 20);
            let mut v = scene::load(&p);
            s.run(&mut v).unwrap();
            compare(
                &format!("{tag:#x}"),
                &run_stage(&s, tag, &code),
                &scene::kicked_vertices(&v.kicks),
            );
        }
    }
    let p = scene::program(&img, 0x40c280).unwrap();
    let code = code_bytes(&p);
    for seed in 1..=10 {
        let s = ModelScene::random(seed, 3, 24);
        let mut v = scene::load(&p);
        s.run(&mut v).unwrap();
        compare(
            "0x40c280",
            &run_model(&s, &code),
            &scene::kicked_vertices(&v.kicks),
        );
    }
}

#[test]
fn model_family_matches_interpreter() {
    let Some(img) = image() else { return };
    for tag in [
        0x40c290u32,
        0x40c2a0,
        0x40c2d0,
        0x40c2e0,
        0x40c300,
        0x40c3a0,
        0x40c3b0,
        0x40c3c0,
    ] {
        let p = scene::program(&img, tag).unwrap();
        let code = code_bytes(&p);
        for seed in 1..=10 {
            let s = ModelScene::random(seed, 3, 24);
            let mut v = scene::load(&p);
            s.run(&mut v).unwrap();
            compare(
                &format!("{tag:#x} seed {seed}"),
                &run_model_tag(&s, tag, &code),
                &scene::kicked_vertices(&v.kicks),
            );
        }
    }
}

/// The clipper's constant qwords at VU 0x100..0x106 (null tag, Prim0, V,
/// Prim1), as `make_scis_parts_trans` sends them.
fn clip_consts(v_mat: &[[f32; 4]; 4], prim: u32) -> Vec<[u32; 4]> {
    let tag = |pre: bool, prim: u32| {
        [
            0x8000,
            (u32::from(pre) << 14) | (prim << 15) | (3 << 28),
            0x412,
            0,
        ]
    };
    let mut q = vec![tag(false, 0), tag(true, prim)];
    q.extend(v_mat.iter().map(|c| c.map(f32::to_bits)));
    q.push(tag(true, (prim & 0x7df) | 1));
    q
}

fn run_model_clip(s: &ModelScene, tag: u32, code: &[u8], consts: &[[u32; 4]]) -> Out {
    let mut t = ProgramTable::new();
    assert!(t.register(tag, code));
    let mut v = Vif1::new(t);
    let mut p = P(Vec::new());
    header_packet(&mut p, &s.header);
    let joints: Vec<u32> = s
        .joints
        .iter()
        .flat_map(|m| m.iter().flat_map(|c| c.map(f32::to_bits)))
        .collect();
    p.code(0x01, 0, 0x0404);
    p.unpack(V4_32, (joints.len() / 4) as u32, 0, false, false, &joints);
    let cw: Vec<u32> = consts.iter().flatten().copied().collect();
    p.unpack(V4_32, consts.len() as u32, 0x100, false, false, &cw);
    mpg(&mut p, code);
    for b in &s.batches {
        model_batch(&mut p, b);
    }
    kicks(&v.feed(&p.0))
}

#[test]
fn model_clip_matches_interpreter() {
    let Some(img) = image() else { return };
    for tag in [0x40c2b0u32, 0x40c2c0] {
        let p = scene::program(&img, tag).unwrap();
        let code = code_bytes(&p);
        let mut clipped = 0;
        for seed in 1..=20 {
            let s = ModelScene::random(seed, 3, 24);
            let consts = clip_consts(&s.header.ws, 0x3c);
            let mut v = scene::load(&p);
            for (k, q) in consts.iter().enumerate() {
                v.set_u(0x100 + k as u32, *q);
            }
            s.run(&mut v).unwrap();
            let want = scene::kicked_vertices(&v.kicks);
            clipped += want.len() - 3;
            compare(
                &format!("{tag:#x} seed {seed}"),
                &run_model_clip(&s, tag, &code, &consts),
                &want,
            );
        }
        assert!(clipped > 20, "{tag:#x}: only {clipped} clip kicks");
    }
}

fn run_stage_consts(s: &StageScene, tag: u32, code: &[u8], consts: &[[u32; 4]]) -> Out {
    let mut t = ProgramTable::new();
    assert!(t.register(tag, code));
    let mut v = Vif1::new(t);
    let mut p = P(Vec::new());
    header_packet(&mut p, &s.header);
    let cw: Vec<u32> = consts.iter().flatten().copied().collect();
    p.code(0x01, 0, 0x0404);
    p.unpack(V4_32, consts.len() as u32, 0x100, false, false, &cw);
    mpg(&mut p, code);
    for b in &s.batches {
        stage_batch(&mut p, b);
    }
    kicks(&v.feed(&p.0))
}

#[test]
fn stage_family_matches_interpreter() {
    let Some(img) = image() else { return };
    let simple = [0x40c3e0u32, 0x40c430, 0x40c3f0, 0x40c490, 0x40c4e0];
    let clipping = [0x40c400u32, 0x40c410, 0x40c450, 0x40c460, 0x40c4f0];
    for tag in simple.into_iter().chain(clipping) {
        let p = scene::program(&img, tag).unwrap();
        let code = code_bytes(&p);
        let mut extra = 0;
        for seed in 1..=20 {
            let s = StageScene::random(seed, 3, 20);
            let prim = if tag == 0x40c4f0 { 0x7c } else { 0x3c };
            let consts = clip_consts(&s.header.ws, prim);
            let mut v = scene::load(&p);
            for (k, q) in consts.iter().enumerate() {
                v.set_u(0x100 + k as u32, *q);
            }
            s.run(&mut v).unwrap();
            let want = scene::kicked_vertices(&v.kicks);
            extra += want.len() - 3;
            compare(
                &format!("{tag:#x} seed {seed}"),
                &run_stage_consts(&s, tag, &code, &consts),
                &want,
            );
        }
        if clipping.contains(&tag) {
            assert!(extra > 20, "{tag:#x}: only {extra} clip kicks");
        }
    }
}

type Raw = Vec<Vec<[u32; 4]>>;

fn raw_native(out: &[Output]) -> Raw {
    out.iter()
        .filter_map(|o| match o {
            Output::Path1(b) | Output::Skim(b) => Some(
                b.chunks(16)
                    .map(|c| {
                        let w = |i: usize| u32::from_le_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]);
                        [w(0), w(4), w(8), w(12)]
                    })
                    .collect(),
            ),
            Output::Unsupported { .. } => panic!("program not recognised"),
            Output::Path2(_) => None,
        })
        .collect()
}

fn raw_interp(kicks: &[vu1_dis::sim::Kick]) -> Raw {
    kicks
        .iter()
        .map(|k| {
            k.blocks
                .iter()
                .flat_map(|b| std::iter::once(b.tag).chain(b.data.iter().copied()))
                .collect()
        })
        .collect()
}

fn compare_raw(name: &str, got: &Raw, want: &Raw) {
    assert_eq!(got.len(), want.len(), "{name}: kick count");
    for (k, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g.len(), w.len(), "{name}: kick {k} length");
        for (q, (gq, wq)) in g.iter().zip(w).enumerate() {
            if gq != wq && std::env::var("DUMP").is_ok() {
                eprintln!("{name} k{k} q{q} got {gq:?} want {wq:?}");
                continue;
            }
            assert_eq!(gq, wq, "{name}: kick {k} qword {q}");
        }
    }
}

/// Inputs the effect passes read besides the header: the mask matrix,
/// the light-map colour, R and H, the TEX0 A+D packet and the two GS
/// blocks of model[12].
fn effect_consts(seed: u64, refract: bool) -> Vec<(u32, [u32; 4])> {
    let mut r = scene::Rng::new(seed ^ 0x5eed);
    let mut f = |lo: f32, hi: f32| r.range(lo, hi).to_bits();
    let mut out = Vec::new();
    for k in 0..4 {
        out.push((
            0x284 + k,
            [f(-1.0, 1.0), f(-1.0, 1.0), f(-1.0, 1.0), f(-1.0, 1.0)],
        ));
    }
    out.push((0x3e7, [200, 150, 100, 0x40]));
    for k in 0..3 {
        out.push((0x3e8 + k, [f(-1.0, 1.0), f(-1.0, 1.0), f(-1.0, 1.0), 0]));
    }
    if refract {
        out[5] = (
            0x3e8,
            [1792f32.to_bits(), 1936f32.to_bits(), f(0.0, 0.05), 0],
        );
    }
    out.push((0x3eb, [f(-1.0, 1.0), f(-1.0, 1.0), f(-1.0, 1.0), 0]));
    // GIF tag NLOOP 1, EOP, NREG 1, A+D; REGS high word holds the rate.
    out.push((0x3ec, [0x8001, 1 << 28, 0xe, f(0.0, 0.1)]));
    out.push((0x3ed, [0x1234, 0x5678, 0x06, 0]));
    for blk in [0x1aeu32, 0x1b5] {
        out.push((blk, [6, 1 << 28, 0xe, 0]));
        for k in 1..7 {
            out.push((blk + k, [k, blk, 0x42 + k, 0]));
        }
    }
    out
}

fn run_effect(s: &ModelScene, tag: u32, code: &[u8], consts: &[(u32, [u32; 4])]) -> Raw {
    let mut t = ProgramTable::new();
    assert!(t.register(tag, code));
    let mut v = Vif1::new(t);
    let mut p = P(Vec::new());
    header_packet(&mut p, &s.header);
    let joints: Vec<u32> = s
        .joints
        .iter()
        .flat_map(|m| m.iter().flat_map(|c| c.map(f32::to_bits)))
        .collect();
    p.code(0x01, 0, 0x0404);
    p.unpack(V4_32, (joints.len() / 4) as u32, 0, false, false, &joints);
    for (a, q) in consts {
        p.unpack(V4_32, 1, *a, false, false, q);
    }
    mpg(&mut p, code);
    for b in &s.batches {
        model_batch(&mut p, b);
    }
    raw_native(&v.feed(&p.0))
}

#[test]
fn model_effects_match_interpreter() {
    let Some(img) = image() else { return };
    for tag in [
        0x40c360u32,
        0x40c370,
        0x40c320,
        0x40c330,
        0x40c390,
        0x40c340,
    ] {
        let p = scene::program(&img, tag).unwrap();
        let code = code_bytes(&p);
        for seed in 1..=10 {
            let s = ModelScene::random(seed, 3, 24);
            let consts = effect_consts(seed, tag == 0x40c320);
            let mut v = scene::load(&p);
            for (a, q) in &consts {
                v.set_u(*a, *q);
            }
            s.run(&mut v).unwrap();
            compare_raw(
                &format!("{tag:#x} seed {seed}"),
                &run_effect(&s, tag, &code, &consts),
                &raw_interp(&v.kicks),
            );
        }
    }
}

/// The same scene `scene::run_particle` builds, as VIF1 packets.
fn particle_packet(seed: u64, mode: u32, code: &[u8]) -> Vec<u8> {
    let mut r = scene::Rng::new(seed);
    let h = Header::random(&mut r);
    let mut p = P(Vec::new());
    p.code(0x03, 0, 36).code(0x02, 0, 482).code(0x01, 0, 0x0404);
    let f =
        |m: &[[f32; 4]; 4]| -> Vec<u32> { m.iter().flat_map(|c| c.map(f32::to_bits)).collect() };
    let mut wcws = f(&h.wc);
    wcws.extend(f(&h.ws));
    p.unpack(V4_32, 8, 0x3f0, false, false, &wcws);
    let mut table = Vec::new();
    for _ in 0..35u32 {
        let u0 = r.below(4000);
        let v0 = r.below(4000);
        table.extend([u0, v0, u0 + r.below(500), v0 + r.below(500)]);
    }
    table.extend([
        mode,
        r.below(64),
        r.range(0.5, 2.0).to_bits(),
        r.range(0.0, 2.0).to_bits(),
    ]);
    p.unpack(V4_32, 36, 0, false, false, &table);
    let ident: Vec<u32> = [
        [1.0f32, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
    .iter()
    .flat_map(|c| c.map(f32::to_bits))
    .collect();
    p.unpack(V4_32, 4, 1000, false, false, &ident);
    mpg(&mut p, code);
    for _ in 0..3 {
        let n = 32u32;
        let mut words = vec![n | 0x8000, if mode >= 2 { 9 << 28 } else { 5 << 28 }, 0, 0];
        for _ in 0..n {
            words.extend([
                r.range(-1.3, 1.3).to_bits(),
                r.range(-1.3, 1.3).to_bits(),
                r.range(-1.3, 1.3).to_bits(),
                r.range(0.01, 0.3).to_bits(),
            ]);
            let a = r.range(0.0, std::f32::consts::TAU);
            words.extend([
                (a.cos() * 32767.0) as i32 as u32,
                (a.sin() * 32767.0) as i32 as u32,
                0,
                r.below(35),
            ]);
            words.extend([r.below(256), r.below(256), r.below(256), r.below(128)]);
        }
        p.code(0x01, 0, 0x0404);
        p.unpack(V4_32, 1 + 3 * n, 0, false, true, &words);
        p.code(0x17, 0, 0);
    }
    p.0
}

#[test]
fn particles_match_interpreter() {
    let Some(img) = image() else { return };
    let prog = scene::program(&img, 0x40c500).unwrap();
    let code = code_bytes(&prog);
    for mode in 0..4 {
        for seed in 1..=6 {
            let mut v = scene::load(&prog);
            scene::run_particle(&mut v, seed, mode).unwrap();
            let mut t = ProgramTable::new();
            assert!(t.register(0x40c500, &code));
            let mut vif = Vif1::new(t);
            let got = raw_native(&vif.feed(&particle_packet(seed, mode, &code)));
            compare_raw(
                &format!("particles mode {mode} seed {seed}"),
                &got,
                &raw_interp(&v.kicks),
            );
        }
    }
}

/// The same scene `scene::run_water` builds, as VIF1 packets.
fn water_packet(seed: u64, kind: u32, code: &[u8]) -> Vec<u8> {
    let mut r = scene::Rng::new(seed);
    let h = Header::random(&mut r);
    let mut p = P(Vec::new());
    p.code(0x03, 0, 0).code(0x02, 0, 482).code(0x01, 0, 0x0404);
    let f =
        |m: &[[f32; 4]; 4]| -> Vec<u32> { m.iter().flat_map(|c| c.map(f32::to_bits)).collect() };
    let mut wcws = f(&h.wc);
    wcws.extend(f(&h.ws));
    p.unpack(V4_32, 8, 0x3f0, false, false, &wcws);
    let cell = [r.range(0.05, 0.2), r.range(0.05, 0.2)];
    let mut block = f(&[
        [cell[0], 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, cell[1], 0.0],
        [-1.0, 0.0, -1.0, 1.0],
    ]);
    block.extend([1.0f32 / 512.0, 1.0 / 512.0, -0.5, r.range(0.0, 20.0)].map(f32::to_bits));
    block.extend([-3.5f32, -3.8, 0.5, r.range(0.0, 4.0)].map(f32::to_bits));
    block.extend([
        kind,
        r.range(0.0, 1.0).to_bits(),
        r.range(0.0, 1.0).to_bits(),
        r.range(0.0, 2.0).to_bits(),
    ]);
    p.unpack(V4_32, 7, 0x3c4, false, false, &block);
    let mut tail = giftag(40).to_vec();
    tail.extend(f(&h.lc));
    p.unpack(V4_32, 5, 0x3cd, false, false, &tail);
    mpg(&mut p, code);
    // MSCAL flipped the double buffer; restart it so batch 0 lands at 0.
    p.code(0x02, 0, 482);
    for b in 0..3u32 {
        let mut words = giftag(40).to_vec();
        for i in 0..41u32 {
            let (col, row) = (i / 2 + 4 * b, i & 1);
            words.extend([
                col,
                r.range(-0.6, 0.6).to_bits(),
                row + b,
                u32::from(col == 0),
            ]);
            words.extend([r.below(256), r.below(256), r.below(256), r.below(256)]);
            words.extend([
                r.range(-1.0, 1.0).to_bits(),
                r.range(-1.0, 1.0).to_bits(),
                0,
                0,
            ]);
        }
        p.code(0x01, 0, 0x0404);
        p.unpack(V4_32, 1 + 3 * 41, 0, false, true, &words);
        p.code(0x17, 0, 0);
    }
    p.0
}

#[test]
fn water_matches_interpreter() {
    let Some(img) = image() else { return };
    let prog = scene::program(&img, 0x40c4d0).unwrap();
    let code = code_bytes(&prog);
    for kind in 1..=7 {
        for seed in 1..=6 {
            let mut v = scene::load(&prog);
            scene::run_water(&mut v, seed, kind).unwrap();
            let mut t = ProgramTable::new();
            assert!(t.register(0x40c4d0, &code));
            let mut vif = Vif1::new(t);
            let want = raw_interp(&v.kicks);
            assert!(!want.is_empty(), "water kind {kind}: no kicks");
            let got = raw_native(&vif.feed(&water_packet(seed, kind, &code)));
            compare_raw(&format!("water kind {kind} seed {seed}"), &got, &want);
        }
    }
}

/// The constant qwords a program's own packet unpacks (plain V4-32).
fn packet_consts(prog: &vu1_dis::Program) -> Vec<(u32, Vec<u32>)> {
    prog.codes
        .iter()
        .filter_map(|c| match &c.vif {
            vu1_dis::vif::Vif::Unpack(u) if u.format == "V4-32" && !u.masked && !u.flg => {
                Some((u.addr, u.data.clone()))
            }
            _ => None,
        })
        .collect()
}

/// The TEX0 A+D packet `shadowmap_draw` leaves at VU 0x3ec.
fn tex_packet(seed: u64) -> [[u32; 4]; 2] {
    let mut r = scene::Rng::new(seed ^ 0x5eed);
    [
        [0x8001, 1 << 28, 0xe, 0],
        [r.below(u32::MAX), r.below(u32::MAX), 0x07, 0],
    ]
}

#[test]
fn shadow_receiver_matches_interpreter() {
    let Some(img) = image() else { return };
    let prog = scene::program(&img, 0x40c4c0).unwrap();
    let code = code_bytes(&prog);
    let consts = packet_consts(&prog);
    let mut fans = 0;
    for seed in 1..=30 {
        let s = StageScene::random(seed, 3, 20);
        let tex = tex_packet(seed);
        let mut v = scene::load(&prog);
        v.set_u(0x3ec, tex[0]);
        v.set_u(0x3ed, tex[1]);
        s.run(&mut v).unwrap();
        let want = raw_interp(&v.kicks);
        fans += (want.len() - 6) / 3;

        let mut t = ProgramTable::new();
        assert!(t.register(0x40c4c0, &code));
        let mut vif = Vif1::new(t);
        let mut p = P(Vec::new());
        header_packet(&mut p, &s.header);
        for (addr, words) in &consts {
            p.unpack(V4_32, (words.len() / 4) as u32, *addr, false, false, words);
        }
        let tw: Vec<u32> = tex.iter().flatten().copied().collect();
        p.unpack(V4_32, 2, 0x3ec, false, false, &tw);
        mpg(&mut p, &code);
        for b in &s.batches {
            stage_batch(&mut p, b);
        }
        let got = raw_native(&vif.feed(&p.0));
        compare_raw(&format!("stage[22] seed {seed}"), &got, &want);
    }
    assert!(fans > 20, "only {fans} clipped fans");
}

#[test]
fn model13_matches_interpreter() {
    let Some(img) = image() else { return };
    let tag = 0x40c350;
    let p = scene::program(&img, tag).unwrap();
    let code = code_bytes(&p);
    let mut fans = 0;
    for seed in 1..=20 {
        let s = ModelScene::random(seed, 3, 24);
        let mut consts = effect_consts(seed, false);
        for (k, q) in clip_consts(&s.header.ws, 0x3c).into_iter().enumerate() {
            consts.push((0x100 + k as u32, q));
        }
        let mut v = scene::load(&p);
        for (a, q) in &consts {
            v.set_u(*a, *q);
        }
        s.run(&mut v).unwrap();
        let want = raw_interp(&v.kicks);
        fans += (want.len() - 3) / 3;
        compare_raw(
            &format!("model[13] seed {seed}"),
            &run_effect(&s, tag, &code, &consts),
            &want,
        );
    }
    assert!(fans > 20, "only {fans} clipped fans");
}

/// `ProgramTable::from_ram` over the ELF as loaded in guest RAM finds every
/// native program, under the same hashes as uploading each one by hand.
#[test]
fn table_from_ram_finds_every_program() {
    let Some(img) = image() else { return };
    // The program tags and packets live in 0x400000..0x480000.
    let mut ram = vec![0u8; 0x48_0000];
    let lo = 0x40_0000u32;
    if let Some(b) = img.bytes(lo, 0x8_0000) {
        ram[lo as usize..].copy_from_slice(b);
    }
    let t = ProgramTable::from_ram(&ram);
    assert_eq!(t.len(), sor_vu1::Kind::ALL.len());
    for k in sor_vu1::Kind::ALL {
        let prog = scene::program(&img, k.tag()).unwrap();
        let h = sor_vu1::programs::hash_code(&code_bytes(&prog));
        assert_eq!(t.kind(h), Some(k), "{k:?}");
    }
}

/// Widescreen squeezes 3D about the screen centre by 3/4 and leaves y, z
/// and everything else alone; off, the output is unchanged.
#[test]
fn widescreen_squeezes_x_about_centre() {
    let run = |s: &StageScene, wide: bool| {
        let mut t = ProgramTable::new();
        assert!(t.register(0x40c3d0, &FAKE));
        let mut v = Vif1::new(t);
        v.widescreen = wide;
        let mut p = P(Vec::new());
        header_packet(&mut p, &s.header);
        mpg(&mut p, &FAKE);
        for b in &s.batches {
            stage_batch(&mut p, b);
        }
        let out = kicks(&v.feed(&p.0));
        (out, v.mem.q(0x3f4))
    };
    for seed in 1..=5 {
        let s = StageScene::random(seed, 3, 20);
        let (narrow, ws_before) = run(&s, false);
        let (wide, ws_after) = run(&s, true);
        assert_eq!(ws_before, ws_after, "VU memory is restored");
        for (bn, bw) in narrow.iter().zip(&wide) {
            for (n, w) in bn.iter().zip(bw) {
                let (xn, xw) = (n[2][0] as i32 as f32 / 16.0, w[2][0] as i32 as f32 / 16.0);
                let want = 2048.0 + 0.75 * (xn - 2048.0);
                assert!((xw - want).abs() < 0.2, "x {xn} -> {xw}, want {want}");
                assert!((n[2][1] as i32 - w[2][1] as i32).abs() <= 1, "y moved");
                assert_eq!(n[1], w[1], "colour changed");
            }
        }
    }
}

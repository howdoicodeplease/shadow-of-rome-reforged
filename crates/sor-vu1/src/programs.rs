//! Rust ports of the VU1 microprograms (maths and operation order from
//! `docs/vu1`).

use crate::effects::{Effect, Fx};
use crate::mem::VuMem;
use crate::stage::{Cull, StageColour as SC, StageProg, StageVariant};
use sor_ps2::Ps2F32;
use std::collections::HashMap;

/// A microprogram with a native port, named by its DMA tag in the retail
/// ELF (SLES_529.50 v1.00).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// 0x40c280, model[0]: lit, 2-matrix blended, trivial-reject clip test
    /// (docs/vu1/model-base.md §3).
    Model0,
    /// 0x40c290, model[1]: model[0] without the clip test (§4.1).
    Model1,
    /// 0x40c2a0, model[2]: model[0] plus a screen-space back-face test (§4.2).
    Model2,
    /// 0x40c2b0, model[3]: model[0] with full polygon clipping
    /// (docs/vu1/clipping.md).
    Model3,
    /// 0x40c2c0, model[4]: model[2] with full polygon clipping.
    Model4,
    /// 0x40c2d0, model[5]: one rigid matrix per vertex, clip test (§4.4).
    Model5,
    /// 0x40c2e0, model[6]: one rigid matrix per vertex, no clip test (§4.5).
    Model6,
    /// 0x40c300, model[8]: RGB 128, lighting into alpha (§4.3).
    Model8,
    /// 0x40c320, model[10]: refraction, UV into the copied frame
    /// (model-effects.md §4).
    Model10,
    /// 0x40c330, model[11]: specular light-map pass.
    Model11,
    /// 0x40c340, model[12]: lit pass plus specular light-map pass.
    Model12,
    /// 0x40c360, model[14]: mask plane cull.
    Model14,
    /// 0x40c370, model[15]: semi-transparent, screen-space UV.
    Model15,
    /// 0x40c390, model[16]: shadow-map caster.
    Model16,
    /// 0x40c3a0, model[17]: skinned, constant unlit colour (§4.7).
    Model17,
    /// 0x40c3b0, model[18]: world-space vertices, lit (§4.6).
    Model18,
    /// 0x40c3c0, model[19]: debug joint-influence colours (§4.8).
    Model19,
    /// 0x40c3d0, stage[0]: prelit stage geometry with fog and clip test
    /// (docs/vu1/stage.md §3).
    Stage0,
    /// 0x40c3e0, stage[1]: stage[0] plus back-face culling (§5.1).
    Stage1,
    /// 0x40c420, stage[2]: stage[0] plus four point lights (stage.md §5.3).
    Stage2,
    /// 0x40c430, stage[3]: stage[2] plus back-face culling (§5.4).
    Stage3,
    /// 0x40c400, stage[4]: stage[0] with full clipping (clipping.md §7.1).
    Stage4,
    /// 0x40c410, stage[5]: stage[1] with full clipping (§7.2).
    Stage5,
    /// 0x40c450, stage[6]: stage[2] with full clipping (§7.3).
    Stage6,
    /// 0x40c460, stage[7]: stage[3] with full clipping (§7.4).
    Stage7,
    /// 0x40c3f0, stage[11]/[12]: mirrored-pass back-face (stage.md §5.2).
    StageMirror,
    /// 0x40c490, stage[21]: constant colour (§5.6).
    Stage21,
    /// 0x40c4e0: blood decal, per-vertex alpha (§5.9).
    Blood,
    /// 0x40c4f0: blood decal with full clipping (clipping.md §7.5).
    BloodClip,
    /// 0x40c500: particles, four modes (special.md §3).
    Particles,
    Water,
    Stage22,
    Model13,
}

impl Kind {
    /// Every program with a native port.
    pub const ALL: [Kind; 33] = [
        Kind::Model0,
        Kind::Model1,
        Kind::Model2,
        Kind::Model3,
        Kind::Model4,
        Kind::Model5,
        Kind::Model6,
        Kind::Model8,
        Kind::Model10,
        Kind::Model11,
        Kind::Model12,
        Kind::Model14,
        Kind::Model15,
        Kind::Model16,
        Kind::Model17,
        Kind::Model18,
        Kind::Model19,
        Kind::Stage0,
        Kind::Stage1,
        Kind::Stage2,
        Kind::Stage3,
        Kind::Stage4,
        Kind::Stage5,
        Kind::Stage6,
        Kind::Stage7,
        Kind::StageMirror,
        Kind::Stage21,
        Kind::Blood,
        Kind::BloodClip,
        Kind::Particles,
        Kind::Water,
        Kind::Stage22,
        Kind::Model13,
    ];

    /// The ELF DMA tag of the program.
    pub fn tag(self) -> u32 {
        match self {
            Kind::Model0 => 0x40c280,
            Kind::Model1 => 0x40c290,
            Kind::Model2 => 0x40c2a0,
            Kind::Model3 => 0x40c2b0,
            Kind::Model4 => 0x40c2c0,
            Kind::Model5 => 0x40c2d0,
            Kind::Model6 => 0x40c2e0,
            Kind::Model8 => 0x40c300,
            Kind::Model10 => 0x40c320,
            Kind::Model11 => 0x40c330,
            Kind::Model12 => 0x40c340,
            Kind::Model14 => 0x40c360,
            Kind::Model15 => 0x40c370,
            Kind::Model16 => 0x40c390,
            Kind::Model17 => 0x40c3a0,
            Kind::Model18 => 0x40c3b0,
            Kind::Model19 => 0x40c3c0,
            Kind::Stage0 => 0x40c3d0,
            Kind::Stage1 => 0x40c3e0,
            Kind::Stage2 => 0x40c420,
            Kind::Stage3 => 0x40c430,
            Kind::Stage4 => 0x40c400,
            Kind::Stage5 => 0x40c410,
            Kind::Stage6 => 0x40c450,
            Kind::Stage7 => 0x40c460,
            Kind::StageMirror => 0x40c3f0,
            Kind::Stage21 => 0x40c490,
            Kind::Blood => 0x40c4e0,
            Kind::BloodClip => 0x40c4f0,
            Kind::Particles => 0x40c500,
            Kind::Water => 0x40c4d0,
            Kind::Stage22 => 0x40c4c0,
            Kind::Model13 => 0x40c350,
        }
    }

    pub fn from_tag(tag: u32) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.tag() == tag)
    }
}

/// Maps code hashes to native ports. Built from the user's own ELF at start
/// (the programs are not stored in this repository), or from known hashes.
#[derive(Debug, Clone, Default)]
pub struct ProgramTable {
    map: HashMap<u64, Kind>,
}

impl ProgramTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers the code of the program at DMA tag `tag` (the bytes its
    /// `MPG` uploads). Returns false when no native port exists for it.
    pub fn register(&mut self, tag: u32, code: &[u8]) -> bool {
        match Kind::from_tag(tag) {
            Some(k) => {
                self.map.insert(hash_code(code), k);
                true
            }
            None => false,
        }
    }

    /// Builds the table from the game's own program packets in guest RAM
    /// (physical addresses, the ELF loaded as the game sees it): each
    /// `Kind`'s DMA REF tag is followed to its VIF packet, which is run
    /// through a scratch VIF1 so the hash is exactly the one a live upload
    /// gives. Programs whose tag or packet is missing are skipped.
    pub fn from_ram(ram: &[u8]) -> Self {
        let mut table = Self::new();
        let rd64 = |a: usize| -> Option<u64> {
            Some(u64::from_le_bytes(ram.get(a..a + 8)?.try_into().ok()?))
        };
        for kind in Kind::ALL {
            let at = (kind.tag() & 0x1fff_ffff) as usize;
            let Some(t) = rd64(at) else { continue };
            if (t >> 28) & 7 != 3 {
                continue;
            }
            let data = ((t >> 32) as u32 & 0x1fff_fff0) as usize;
            let len = (t & 0xffff) as usize * 16;
            let Some(packet) = ram.get(data..data + len) else {
                continue;
            };
            let mut vif = crate::Vif1::new(Self::new());
            let hash = vif.feed(packet).into_iter().find_map(|o| match o {
                crate::Output::Unsupported { hash, .. } if hash != 0 => Some(hash),
                _ => None,
            });
            if let Some(h) = hash {
                table.insert_hash(h, kind);
            }
        }
        table
    }

    pub fn insert_hash(&mut self, hash: u64, kind: Kind) {
        self.map.insert(hash, kind);
    }

    pub fn kind(&self, hash: u64) -> Option<Kind> {
        self.map.get(&hash).copied()
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Every (hash, port) pair, sorted by hash.
    pub fn entries(&self) -> Vec<(u64, Kind)> {
        let mut v: Vec<_> = self.map.iter().map(|(&h, &k)| (h, k)).collect();
        v.sort_by_key(|e| e.0);
        v
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// FNV-1a over the uploaded code bytes.
pub fn hash_code(code: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in code {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// VU1 register state that outlives one program run. The programs rely on
/// it: the clip-flag history spans batches (and parts), so a strip that
/// continues across a batch boundary is tested correctly.
#[derive(Debug, Clone, Copy, Default)]
pub struct VuState {
    /// Clip flag register: 6 bits per `CLIP`, newest in the low bits.
    pub clip: u32,
}

/// One program start.
#[derive(Debug, Clone, Copy)]
pub struct Call {
    /// `MSCAL` start address in 64-bit instruction slots, or `None` for
    /// `MSCNT` (continue after the last `[E]`).
    pub entry: Option<u32>,
    /// VU TOP (the batch buffer), and ITOP.
    pub top: u32,
    pub itop: u32,
}

/// A native microprogram.
pub trait Native: Send {
    /// Runs from `call.entry` (or continues, for `MSCNT`). Each `XGKICK`
    /// appends its GIF packet to `kicks`.
    fn call(&mut self, mem: &mut VuMem, st: &mut VuState, call: Call, kicks: &mut Vec<Vec<u8>>);
}

pub fn make(kind: Kind) -> Box<dyn Native> {
    match kind {
        Kind::Model0 => model(Skin::Blend, Colour::Lit, true, false),
        Kind::Model1 => model(Skin::Blend, Colour::Lit, false, false),
        Kind::Model2 => model(Skin::Blend, Colour::Lit, true, true),
        Kind::Model3 => Box::new(crate::clip::ModelClip::new(false)),
        Kind::Model4 => Box::new(crate::clip::ModelClip::new(true)),
        Kind::Model5 => model(Skin::Rigid, Colour::Lit, true, false),
        Kind::Model6 => model(Skin::Rigid, Colour::Lit, false, false),
        Kind::Model8 => model(Skin::Blend, Colour::LightAlpha, true, false),
        Kind::Model10 => Box::new(Effect::new(Fx::Refract)),
        Kind::Model11 => Box::new(Effect::new(Fx::Spec2)),
        Kind::Model12 => Box::new(Effect::new(Fx::Spec3)),
        Kind::Model14 => Box::new(Effect::new(Fx::Mask)),
        Kind::Model15 => Box::new(Effect::new(Fx::Semi)),
        Kind::Model16 => Box::new(Effect::new(Fx::Shadow)),
        Kind::Model17 => model(Skin::Blend, Colour::Const, true, false),
        Kind::Model18 => model(Skin::World, Colour::Lit, true, false),
        Kind::Model19 => model(Skin::Blend, Colour::Debug, true, false),
        Kind::Stage0 => stage(SC::Prelit, Cull::None, false),
        Kind::Stage1 => stage(SC::Prelit, Cull::Normal, false),
        Kind::Stage2 => stage(SC::Lit, Cull::None, false),
        Kind::Stage3 => stage(SC::Lit, Cull::Normal, false),
        Kind::Stage4 => stage(SC::Prelit, Cull::None, true),
        Kind::Stage5 => stage(SC::Prelit, Cull::Normal, true),
        Kind::Stage6 => stage(SC::Lit, Cull::None, true),
        Kind::Stage7 => stage(SC::Lit, Cull::Normal, true),
        Kind::StageMirror => stage(SC::Prelit, Cull::Mirror, false),
        Kind::Stage21 => stage(SC::Const, Cull::None, false),
        Kind::Blood => stage(SC::Blood, Cull::None, false),
        Kind::BloodClip => stage(SC::Blood, Cull::None, true),
        Kind::Particles => Box::<crate::particles::Particles>::default(),
        Kind::Water => Box::<crate::water::Water>::default(),
        Kind::Stage22 => Box::<crate::shadow::ShadowReceiver>::default(),
        Kind::Model13 => Box::<crate::spec_clip::SpecClip>::default(),
    }
}

fn stage(colour: SC, cull: Cull, clip: bool) -> Box<dyn Native> {
    Box::new(StageProg::new(StageVariant { colour, cull, clip }))
}

fn model(skin: Skin, colour: Colour, clip: bool, backface: bool) -> Box<dyn Native> {
    Box::new(ModelBase::new(ModelVariant {
        skin,
        colour,
        clip,
        backface,
    }))
}

// ------------------------------------------------------------- helpers --

pub(crate) type V4 = [Ps2F32; 4];

pub(crate) fn lanes(f: impl Fn(usize) -> Ps2F32) -> V4 {
    [f(0), f(1), f(2), f(3)]
}

pub(crate) fn mul_s(a: V4, s: Ps2F32) -> V4 {
    lanes(|l| a[l] * s)
}

pub(crate) fn madd_s(acc: V4, a: V4, s: Ps2F32) -> V4 {
    lanes(|l| a[l].mul_add(s, acc[l]))
}

/// `ACC = m[o0]*s[o0]; ACC += ...; r = ACC + m[o3]*s[o3]`.
pub(crate) fn chain(m: &[V4; 4], s: V4, order: [usize; 4]) -> V4 {
    let mut acc = mul_s(m[order[0]], s[order[0]]);
    for &c in &order[1..] {
        acc = madd_s(acc, m[c], s[c]);
    }
    acc
}

pub(crate) fn ps(x: f32) -> Ps2F32 {
    Ps2F32::from_f32_bits(x)
}

/// `FTOIn`.
pub(crate) fn ftoi(x: Ps2F32, n: i32) -> u32 {
    (x * Ps2F32::from_bits(((127 + n) as u32) << 23)).to_i32() as u32
}

/// `ITOF12`.
pub(crate) fn itof12(v: u32) -> Ps2F32 {
    Ps2F32::from_i32(v as i32) * Ps2F32::from_bits((127 - 12) << 23)
}

/// `CLIPw.xyz` flags of one vertex.
pub(crate) fn clip_bits(k: V4) -> u32 {
    let w = k[3].abs();
    let mut b = 0;
    for (i, x) in k.iter().take(3).enumerate() {
        if w.ps2_lt(*x) {
            b |= 1 << (2 * i);
        }
        if x.ps2_lt(-w) {
            b |= 1 << (2 * i + 1);
        }
    }
    b
}

/// The vertex alpha: `MFIR` of the 16-bit 0x3ee.z, sign-extended.
pub(crate) fn part_alpha(mem: &VuMem) -> u32 {
    mem.lane(0x3ee, 2) as u16 as i16 as i32 as u32
}

/// Writes the output packet (GIF tag + 3 qwords per vertex) to VU memory at
/// `out` and kicks it.
pub(crate) fn emit(
    mem: &mut VuMem,
    out: u32,
    tag: [u32; 4],
    verts: &[[[u32; 4]; 3]],
    kicks: &mut Vec<Vec<u8>>,
) {
    mem.set_q(out, tag);
    for (k, v) in verts.iter().enumerate() {
        for (j, q) in v.iter().enumerate() {
            mem.set_q(out + 1 + 3 * k as u32 + j as u32, *q);
        }
    }
    kick_mem(mem, out, 1 + 3 * verts.len() as u32, kicks);
}

/// `XGKICK`: sends `nq` qwords from VU memory at `addr` as one GIF packet.
pub(crate) fn kick_mem(mem: &VuMem, addr: u32, nq: u32, kicks: &mut Vec<Vec<u8>>) {
    let mut k = Vec::with_capacity(16 * nq as usize);
    for a in 0..nq {
        for w in mem.q(addr + a) {
            k.extend_from_slice(&w.to_le_bytes());
        }
    }
    kicks.push(k);
}

/// Qwords one GIF tag (with EOP) moves, counting the tag itself.
pub(crate) fn gif_qwords(tag: [u32; 4]) -> u32 {
    let nloop = tag[0] & 0x7fff;
    let nreg = match tag[1] >> 28 {
        0 => 16,
        r => r,
    };
    1 + match (tag[1] >> 26) & 3 {
        0 => nloop * nreg,
        1 => (nloop * nreg).div_ceil(2),
        _ => nloop,
    }
}

// --------------------------------------------------------------- stage --

// --------------------------------------------------------------- model --

#[derive(Clone, Copy)]
pub(crate) struct ModelHeader {
    alpha: u32,
    fog_word: u32,
    wc: [V4; 4],
    ws: [V4; 4],
    lc: [V4; 4],
    lv: [V4; 4],
}

/// How a model-family program finds a vertex's matrix.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Skin {
    /// Two matrices blended by 5-bit weights (idxB = 0: Ma unweighted).
    Blend,
    /// idxA only.
    Rigid,
    /// No matrices: positions and normals are already in world space.
    World,
}

/// How a model-family program colours a vertex.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Colour {
    /// Lv/Lc lighting, clamped to (255, 255, 255, 128); alpha from 0x3ee.z.
    Lit,
    /// RGB fixed at 128, lighting into alpha (model[8]).
    LightAlpha,
    /// `ftoi0(Lc[3] * base)`, the same for every vertex (model[17]).
    Const,
    /// Debug joint-influence colours, alpha 128 (model[19]).
    Debug,
}

/// One member of the model-base family (docs/vu1/model-base.md).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct ModelVariant {
    skin: Skin,
    colour: Colour,
    clip: bool,
    backface: bool,
}

/// The model-base family: 0x40c280 (model[0]) and its variants 290, 2a0,
/// 2d0, 2e0, 300, 3a0, 3b0 and 3c0 (model-base.md §4).
struct ModelBase {
    v: ModelVariant,
    h: Option<ModelHeader>,
    /// Debug selector (0x3ee.x at init, model[19]).
    sel: u32,
    /// Constant colour (model[17]).
    konst: [u32; 3],
    /// Screen positions of the previous two vertices (VF22/VF23 of
    /// model[2]); VU registers keep them across batches.
    hist: [[Ps2F32; 3]; 2],
}

impl ModelBase {
    fn new(v: ModelVariant) -> Self {
        ModelBase {
            v,
            h: None,
            sel: 0,
            konst: [0; 3],
            hist: [[Ps2F32::ZERO; 3]; 2],
        }
    }
}

impl Native for ModelBase {
    fn call(&mut self, mem: &mut VuMem, st: &mut VuState, call: Call, kicks: &mut Vec<Vec<u8>>) {
        let v = self.v;
        if call.entry.is_some() {
            let it = call.itop;
            let b = mem.f(it + 1);
            let wscale = if v.colour == Colour::LightAlpha {
                255.0
            } else {
                128.0
            };
            let base4 = [b[0], b[1], b[2], ps(wscale)];
            let lc = mem.mat(it + 10);
            self.konst = [0, 1, 2].map(|l| ftoi(lc[3][l] * b[l], 0));
            self.sel = mem.lane(0x3ee, 0);
            self.h = Some(ModelHeader {
                alpha: if v.colour == Colour::Debug {
                    128
                } else {
                    part_alpha(mem)
                },
                fog_word: mem.lane(it + 1, 3),
                wc: mem.mat(it + 2),
                ws: mem.mat(it + 6),
                lc: lc.map(|c| lanes(|l| c[l] * base4[l])),
                lv: mem.mat(it + 14),
            });
            return;
        }
        let Some(h) = self.h else { return };
        // Built as `MULi.w VF31, VF00, I` (1.0 * I), as the program does.
        let w_scale = Ps2F32::ONE * Ps2F32::from_bits(0x3b84_2108);
        let one = Ps2F32::ONE;
        let zero = Ps2F32::ZERO;
        let clamp = [ps(255.0), ps(255.0), ps(255.0), ps(128.0)];
        let top = call.top;
        let tag = mem.q(top);
        let n = tag[0] & 0x7fff;
        let mut verts = Vec::with_capacity(n as usize);
        for k in 0..n {
            let q = top + 1 + 4 * k;
            let pq = mem.q(q);
            let nq = mem.q(q + 1);
            let uv = mem.q(q + 2);
            let hv = mem.q(q + 3);
            let f = |x: u32| Ps2F32::from_bits(x);
            let nv = [f(nq[0]), f(nq[1]), f(nq[2]), one];
            let p = [f(pq[0]), f(pq[1]), f(pq[2]), one];
            let (pw1, nw1) = if v.skin == Skin::World {
                (p, nv)
            } else {
                let ma = mem.mat(pq[3]);
                let m: [V4; 4] = if v.skin == Skin::Rigid || nq[3] == 0 {
                    ma
                } else {
                    let wx = Ps2F32::from_i32(hv[0] as i32) * w_scale;
                    let wy = Ps2F32::from_i32(hv[1] as i32) * w_scale;
                    let mb = mem.mat(nq[3]);
                    [0, 1, 2, 3].map(|c| madd_s(mul_s(ma[c], wx), mb[c], wy))
                };
                let nw = madd_s(madd_s(mul_s(m[0], nv[0]), m[1], nv[1]), m[2], nv[2]);
                let pw = chain(&m, p, [0, 1, 2, 3]);
                ([pw[0], pw[1], pw[2], one], [nw[0], nw[1], nw[2], one])
            };
            let sc = chain(&h.ws, pw1, [0, 1, 2, 3]);
            let rgba = match v.colour {
                Colour::Lit | Colour::LightAlpha => {
                    let mut lv = h.lv;
                    // model[8] adds (0,0,0,1) instead of Lv[3] after vertex 0.
                    if v.colour == Colour::LightAlpha && k > 0 {
                        lv[3] = [zero, zero, zero, one];
                    }
                    let d = chain(&lv, nw1, [0, 1, 2, 3]);
                    let d = lanes(|l| d[l].max(zero));
                    let c = chain(&h.lc, d, [3, 0, 1, 2]);
                    if v.colour == Colour::Lit {
                        let c = lanes(|l| c[l].min(clamp[l]));
                        [ftoi(c[0], 0), ftoi(c[1], 0), ftoi(c[2], 0), h.alpha]
                    } else {
                        [128, 128, 128, ftoi(c[3].min(ps(255.0)), 0)]
                    }
                }
                Colour::Const => [self.konst[0], self.konst[1], self.konst[2], h.alpha],
                Colour::Debug => {
                    let (ia, ib) = (pq[3], nq[3]);
                    let vi15 = if k > 0 && ib == 0 { ia } else { ib };
                    let c = if ia == self.sel {
                        [128, 3, 3]
                    } else if vi15 != 0 && vi15 == self.sel {
                        [3, 3, 128]
                    } else {
                        [3, 3, 3]
                    };
                    [c[0], c[1], c[2], h.alpha]
                }
            };
            let qq = one / sc[3];
            let stq = [itof12(uv[0]) * qq, itof12(uv[1]) * qq, one * qq, zero * qq];
            let scr = [sc[0] * qq, sc[1] * qq, sc[2] * qq];
            let mut adc = hv[2] & 0x10 != 0;
            if v.clip {
                let kc = chain(&h.wc, pw1, [0, 1, 2, 3]);
                st.clip = ((st.clip << 6) | clip_bits(kc)) & 0xff_ffff;
                adc |= st.clip & 0x3ffff != 0;
            }
            if v.backface {
                let [p2, p1] = self.hist;
                let a = [0, 1].map(|l| p1[l] - scr[l]);
                let b = [0, 1].map(|l| p2[l] - scr[l]);
                // OPMULA ACC, a, b; OPMSUB VF00, b, a: z = a.x*b.y - b.x*a.y.
                let cz = b[0].mul_sub(a[1], a[0] * b[1]);
                let neg = cz.to_bits() >> 31 != 0;
                adc |= if hv[2] & 0x08 != 0 { neg } else { !neg };
                self.hist = [p1, scr];
            }
            let fw = if adc { 0x8000 | h.fog_word } else { h.fog_word };
            verts.push([
                stq.map(Ps2F32::to_bits),
                rgba,
                [ftoi(scr[0], 4), ftoi(scr[1], 4), ftoi(scr[2], 4), fw],
            ]);
        }
        emit(mem, top + 1 + 4 * n, tag, &verts, kicks);
    }
}

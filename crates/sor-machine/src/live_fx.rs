//! Effects between two steps of the game (see [`crate::live`]): what the
//! game's effect list (`classPRIM_OT` 0x4f07f0: sparks, slash trails, dust,
//! particles) holds after a whole step, and what it would hold after the
//! next one.
//!
//! The second comes from the game's own code: a wide trial ends with the
//! effect calls of `task_move_main`, made with the camera the last step
//! ended with, so the two lists differ by what moved in the world alone.
//! The camera's own way is put back per picture
//! ([`sor_native::live_fx::at`]).
//!
//! Each record is known by the effect that entered it (its `classEFC_WORK`
//! and the `entryNN` routine) and its place among that effect's records;
//! each particle by its packet number.

use std::collections::BTreeMap;

use sor_native::live_fx::{Fx, Key, Kind, Rec, Sprite, Turn};
use sor_sim::guest::Guest;

use crate::Ctx;

/// The effects' `classPRIM_OT`.
pub const EFFECT_OT: u32 = 0x004f_07f0;
const ENTRY_DEPTH: u32 = 0x0013_78e0;
const ENTRY: u32 = 0x0013_7910;
/// `classPARTICLE::prim_entry(this, header, depth)`.
const PARTICLE_ENTRY: u32 = 0x003b_9e50;
/// `classEFC_SYS_COMMON::entry17_mass_packet_polygon`, the one routine that
/// builds particle headers.
const ENTRY_MASS: u32 = 0x001e_d3a0;
/// Puts a world point (its second argument) on the screen. The effect
/// routines call it right before they enter what stands at that point. Too
/// frequent for `CHECKED`: `call_unhooked` looks for it itself.
pub(crate) const PROJECT: u32 = 0x0013_2c60;
const EFC_SYS: u32 = 0x004e_7490;
const PARTICLE: u32 = 0x0056_0970;
const SYSTEM: u32 = 0x004e_a140;
/// `classSYSTEM`: which of the two packet buffers is written, where the
/// next packet goes, and the buffer's end.
const SIDE: u32 = SYSTEM + 0xa;
const PACKET_AT: u32 = SYSTEM + 0x2bfc;
const PACKET_END: u32 = SYSTEM + 0x2c00;

/// Calls the notes need to see: they belong in `CHECKED` (lib.rs).
pub(crate) const NOTED: [u32; 3] = [ENTRY_DEPTH, ENTRY, PARTICLE_ENTRY];

/// Before the moves, in the step's order.
const FIRST: [(u32, u32); 3] = [(0x0013_7930, EFFECT_OT), (0x0018_fc60, EFC_SYS), (0x003b_ae00, PARTICLE)];
/// After the camera: `move_before`, `move`, `entry`, `entry_after`,
/// `classPARTICLE::draw`.
const LAST: [(u32, u32); 5] = [(0x0018_fc50, EFC_SYS), (0x001e_b870, EFC_SYS), (0x001e_b240, EFC_SYS), (0x0018_fb10, EFC_SYS), (0x003b_a060, PARTICLE)];
/// `classSYSTEM::set_prim_main_reg`: `main_loop` enters the list's settings
/// (tests, depth, blending) with it once the tasks have run.
const MAIN_REG: u32 = 0x001e_7f00;
const SCENE_WC: u32 = 0x004d_38b0;
const SCENE_WS: u32 = 0x004d_3930;

/// Who entered what, noted while the game runs.
#[derive(Clone, Default)]
pub(crate) struct Noted {
    /// Record (or particle header) address: its effect.
    recs: BTreeMap<u32, Key>,
    /// Records so far, per effect and routine.
    count: BTreeMap<(u32, u32), u16>,
    /// Particle header: the packet number of each of its particles.
    ids: BTreeMap<u32, Vec<u16>>,
    /// The last point put on the screen.
    point: u32,
}

/// The packets `entry17` shows, in its order.
fn packets(g: &mut dyn Guest, work: u32) -> Vec<u16> {
    let head = g.read_u32(work + 0x38);
    if head == 0 {
        return Vec::new();
    }
    let (num, size, mut at) = (g.read_u16(head + 2), g.read_u16(head + 4) as u32, g.read_u16(head + 8) as i16);
    let mut v = Vec::new();
    for _ in 0..num {
        if at < 0 {
            break;
        }
        let p = head + 0x10 + at as u32 * size;
        if g.read_u8(p + 0x1b) != 0 {
            v.push(at as u16);
        }
        at = g.read_u16(p + 2) as i16;
    }
    v
}

impl Ctx<'_> {
    /// A call to [`PROJECT`].
    #[cold]
    pub(crate) fn note_point(&mut self, int: &[u64]) {
        let at = int.get(1).copied().unwrap_or(0) as u32;
        if let Some(n) = self.fx_notes() {
            n.point = at;
        }
    }

    /// A call to one of [`NOTED`], seen before it runs.
    pub(crate) fn note_fx(&mut self, addr: u32, int: &[u64]) {
        let arg = |i: usize| int.get(i).copied().unwrap_or(0) as u32;
        if addr != PARTICLE_ENTRY && arg(0) != EFFECT_OT {
            return;
        }
        let rec = arg(1);
        let (entry, work) = self.stack.last().map_or((0, 0), |f| (f.0, f.1.int[0] as u32));
        let ids = (addr == PARTICLE_ENTRY && entry == ENTRY_MASS).then(|| packets(self, work));
        // What makes a work slot the same effect as a step ago.
        let same = if (0x10_0000..0x200_0000).contains(&work) && work != EFC_SYS && work != PARTICLE {
            (0..3).fold(0u32, |h, i| h.rotate_left(9) ^ self.read_u32(work + 0x30 + i * 4))
        } else {
            0
        };
        let point = self.fx_notes().map_or(0, |n| n.point);
        let packet = if same != 0 { self.packet_at(work, point) } else { None };
        let Some(n) = self.fx_notes() else { return };
        if let Some(p) = packet {
            n.recs.insert(rec, Key { work, entry, same, ord: 0x8000 | p });
            return;
        }
        let c = n.count.entry((work, entry)).or_default();
        n.recs.insert(rec, Key { work, entry, same, ord: *c });
        *c += 1;
        if let Some(ids) = ids {
            n.ids.insert(rec, ids);
        }
    }

    /// The number of the packet of effect `work` that `point` lies in. An
    /// effect of many sparks keeps one for each; they come and go, so the
    /// order of its records does not tell them apart.
    fn packet_at(&mut self, work: u32, point: u32) -> Option<u16> {
        let head = self.read_u32(work + 0x38);
        if head == 0 || point < head + 0x10 {
            return None;
        }
        let (num, size) = (self.read_u16(head + 2) as u32, self.read_u16(head + 4) as u32);
        let at = point - head - 0x10;
        // Its place is at +0x20 of a packet.
        (size >= 0x30 && at / size < num && at % size == 0x20).then(|| (at / size) as u16)
    }

    fn fx_notes(&mut self) -> Option<&mut Noted> {
        if self.trial.is_some() {
            return self.trial.as_mut().and_then(|t| t.fx.as_mut());
        }
        self.m().live_fx.as_mut()
    }

    /// The start of a trial that ends with [`Ctx::fx_last`]: the other
    /// packet buffer, empty, as `main_loop` gives each frame.
    pub(crate) fn fx_side(&mut self) {
        let side = self.read_u8(SIDE) ^ 1;
        self.write_u8(SIDE, side);
        self.write_u32(PACKET_AT, if side != 0 { 0x7a_0000 } else { 0x91_8000 });
        self.write_u32(PACKET_END, if side != 0 { 0x91_8000 } else { 0xa9_0000 });
    }

    /// The step's calls before the moves; the `whole` step makes all but
    /// the first (`main_loop`'s, which empties the list) itself.
    pub(crate) fn fx_first(&mut self, whole: bool) {
        for (f, this) in FIRST.into_iter().take(if whole { 1 } else { FIRST.len() }) {
            self.call(f, &[this as u64], &[]);
        }
    }

    /// The effects' own part of the step, seen by the camera `(wc, ws)`,
    /// and the list it leaves.
    pub(crate) fn fx_last(&mut self, cam: Option<(&sor_native::items::Mat4, &sor_native::items::Mat4)>) -> Fx {
        let own = (crate::live::mat4(self, SCENE_WC), crate::live::mat4(self, SCENE_WS));
        if let Some((wc, ws)) = cam {
            self.set_camera(wc, ws);
        }
        for (f, this) in LAST {
            self.call(f, &[this as u64, 0], &[]);
        }
        let list = self.fx_read();
        self.set_camera(&own.0, &own.1);
        list
    }

    fn set_camera(&mut self, wc: &sor_native::items::Mat4, ws: &sor_native::items::Mat4) {
        for (at, m) in [(SCENE_WC, wc), (SCENE_WS, ws)] {
            for (i, v) in m.iter().flatten().enumerate() {
                self.write_u32(at + i as u32 * 4, v.to_bits());
            }
        }
    }

    pub(crate) fn fx_read(&mut self) -> Fx {
        // Without its settings the list is drawn with whatever the one
        // before it left, and most of that no effect can be drawn with.
        if !self.fx_notes().is_some_and(|n| n.recs.values().any(|k| k.entry == MAIN_REG)) {
            self.call(MAIN_REG, &[SYSTEM as u64], &[]);
        }
        let n = self.trial.as_mut().and_then(|t| t.fx.take()).unwrap_or_default();
        let list = read(self, &n);
        if own_camera() {
            self.fx_check(&n);
        }
        list
    }
}

/// `SPRT_EX_UV` (9) or `SPRT_EX_R_UV` (10).
fn sprite(g: &mut dyn Guest, p: u32, turned: bool) -> Sprite {
    /// What `draw_tag_make` scales every such sprite by.
    const SCALE: u32 = 0x004b_1ba8;
    let f = |g: &mut dyn Guest, a: u32| f32::from_bits(g.read_u32(a));
    let (t, pix, clut) = (g.read_u32(p + 0x10), g.read_u16(p + 0x14) as u32, g.read_u16(p + 0x16) as u32);
    let whole = f(g, p + 0x34) * f(g, SCALE) * g.read_u16(p + 0x24) as f32;
    Sprite {
        prim: (g.read_u32(p + 4) & 0x7ff) as u16,
        tex0: sor_sim::gen::c_vram::get_tex0_12ea90(g, t, pix, clut),
        rgba: g.read_u32(p + 8),
        at: [g.read_u32(p + 0x28) as i32 as f32, g.read_u32(p + 0x2c) as i32 as f32, g.read_u32(p + 0x30) as f32],
        // The game leaves out one smaller than 1 / 4096.
        scale: if whole >= 1.0 { whole / 4096.0 } else { 0.0 },
        uv: [g.read_u16(p + 0x18), g.read_u16(p + 0x1a)],
        size: [g.read_u16(p + 0x1c), g.read_u16(p + 0x1e)],
        flip: !turned && g.read_u16(p + 0x26) & 1 != 0,
        how: if turned {
            Turn::Angle((g.read_u16(p + 0x26) & 0xfff) as f32)
        } else {
            Turn::Corner([g.read_u16(p + 0x20) as i16, g.read_u16(p + 0x22) as i16])
        },
    }
}

/// The effect list as it stands, with who entered what.
pub(crate) fn read(g: &mut dyn Guest, n: &Noted) -> Fx {
    let mut out = Fx { recs: Vec::new(), ws: crate::live::mat4(g, SCENE_WS), hud: Default::default() };
    // Each header's packets start where its record in the list points.
    let mut heads = BTreeMap::new();
    let mut h = g.read_u32(PARTICLE + 4);
    while h != 0 && heads.len() < 4096 {
        heads.insert(g.read_u32(h + 0x2c), h);
        h = g.read_u32(h);
    }
    let mut p = g.read_u32(EFFECT_OT + 8);
    for _ in 0..1 << 16 {
        if p == 0 {
            break;
        }
        let tag = g.read_u32(p);
        if tag & 0x8000_0000 == 0 {
            p = tag;
            continue;
        }
        let key = n.recs.get(&p).copied().unwrap_or_default();
        let kind = g.read_u32(p + 4) >> 26;
        let mut v = Vec::new();
        if kind == 2 {
            let head = heads.get(&g.read_u32(p + 8)).copied();
            let draw = head.and_then(|h| Some((h, crate::native::particle_draw(g, PARTICLE, h)?)));
            out.recs.push(match draw {
                Some((h, draw)) => Rec {
                    key: n.recs.get(&h).copied().unwrap_or_default(),
                    kind: Kind::Particles { header: h, draw, ids: n.ids.get(&h).cloned().unwrap_or_default() },
                },
                None => Rec { key, kind: Kind::Other(kind) },
            });
        } else if kind == 9 || kind == 10 {
            // The settings the record brings.
            let _ = crate::native::hud::pc::record(g, p, key.entry, 0, &mut v);
            out.recs.extend(v.into_iter().map(|r| Rec { key, kind: Kind::Shape(r.kind) }));
            let s = sprite(g, p, kind == 10);
            out.recs.push(Rec { key, kind: Kind::Sprite(s) });
        } else if crate::native::hud::pc::record(g, p, key.entry, 0, &mut v).is_ok() {
            out.recs.extend(v.into_iter().map(|r| Rec { key, kind: Kind::Shape(r.kind) }));
        } else {
            out.recs.push(Rec { key, kind: Kind::Other(kind) });
        }
        p = tag & 0x7fff_ffff;
    }
    out
}

/// Tests (`SOR_LIVE_FX_OWN=1`): the trial's effects are seen by the camera
/// it ends with, so its list must be the next whole step's.
pub(crate) fn own_camera() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var_os("SOR_LIVE_FX_OWN").is_some())
}

impl crate::Boot {
    /// Turns the effects of [`crate::live::Poses::fx`] on or off. It only
    /// reads the game.
    pub fn live_fx_watch(&mut self, on: bool) {
        crate::native::hud::pc::watch(on);
        if let Some(m) = self.m.as_mut() {
            if on != m.live_fx.is_some() {
                m.live_fx = on.then(Default::default);
            }
        }
    }
}

impl Ctx<'_> {
    /// Tests: each record drawn by the game's own `draw_tag_make`, one at a
    /// time, against how this reads it: the corners must be in its packet
    /// to 1/16 px (1/8 for turned sprites, which the game cuts to whole
    /// numbers three times).
    fn fx_check(&mut self, n: &Noted) {
        const OT: u32 = 0x00a8_0000;
        const OUT: u32 = 0x00a8_1000;
        let mut p = self.read_u32(EFFECT_OT + 8);
        while p != 0 {
            let tag = self.read_u32(p);
            let kind = self.read_u32(p + 4) >> 26;
            if tag & 0x8000_0000 == 0 {
                p = tag;
                continue;
            }
            self.write_u32(p, 0x8000_0000);
            self.write_u32(OT + 8, p);
            self.write_u32(EFFECT_OT + 8, p);
            let mine = read(self, n);
            self.write_u32(p, tag);
            if kind != 1 && kind != 2 {
                self.write_u32(p, 0x8000_0000);
                let end = self.call(0x0013_3960, &[OT as u64, OUT as u64, OUT as u64 + 0x4000], &[]).0 as u32;
                self.write_u32(p, tag);
                let words: Vec<u64> = (0..(end - OUT) / 8).map(|i| self.read_u64(OUT + i * 8)).collect();
                for r in &mine.recs {
                    let shape = match &r.kind {
                        Kind::Shape(s) => Some(s.clone()),
                        Kind::Sprite(s) => s.shape(),
                        _ => None,
                    };
                    let Some(sor_native::items::HudKind::Prim { verts, .. }) = shape else { continue };
                    let slack = if kind == 10 { 2 } else { 1 };
                    let near = |a: u64, b: u64, s: u32| ((a >> s & 0xffff) as i64 - (b >> s & 0xffff) as i64).abs() <= slack;
                    let found = verts.iter().all(|v| words.iter().any(|w| near(*w, v.xyz, 0) && near(*w, v.xyz, 16) && (w >> 32) & 0xff_ffff == (v.xyz >> 32) & 0xff_ffff));
                    println!("FXDRAW kind {kind} {}", if found { "same" } else { "OFF" });
                    if !found {
                        println!("FXOFF {:x?} words {words:x?}", verts.iter().map(|v| v.xyz).collect::<Vec<_>>());
                    }
                }
            }
            p = tag & 0x7fff_ffff;
        }
    }
}

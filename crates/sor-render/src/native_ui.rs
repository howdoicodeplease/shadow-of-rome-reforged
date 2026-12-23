//! Native 2D primitive lists (`sor_native::items::UiList`): the HUD,
//! menus, text, fades and screen-space effects of one `classPRIM_OT`.
//!
//! A list is the register stream the game's primitive builder wrote. It is
//! assembled here from the GS state at the item's mark (the `Env` and
//! vertex registers the packets before it left, in [`NativeCtx`]), with the
//! same rules as `sor_gs::Gs`, into ordinary [`Draw`]s that take the place
//! of the item in the frame's command list before anything looks at it.
//! The 2D passes (widescreen HUD anchoring, the UI layer, crisp text, the
//! PC button prompts) then see exactly the draws the GS path would have
//! made. Game pictures come from the texture table (`TableTex`), anything
//! else (render targets, pictures the table lacks) from what the GS model
//! captured for the replaced packets.

use std::collections::HashMap;
use std::sync::Arc;

use sor_gs::draw::{ClutFrom, Command, Draw, DrawKind, DrawState, NativeCtx, Vertex};
use sor_gs::gs::{Context, Env, VertexRegs};
use sor_gs::regs::*;
use sor_gs::tex::{TexRef, Texture};
use sor_native::items::{HudList, UiList, UiOp};
use sor_native::textab::Table;

/// Lists assembled, the draws they made, and textured primitives with no
/// captured texture (should stay 0).
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Stats {
    pub lists: u64,
    pub draws: u64,
    pub missing: u64,
}

/// A vertex before primitive assembly (as `sor_gs`'s).
#[derive(Clone, Copy)]
struct QVert {
    x: f32,
    y: f32,
    z: u32,
    rgba: [u8; 4],
    s: f32,
    t: f32,
    q: f32,
    fog: u8,
}

struct Asm<'a> {
    env: Env,
    /// Which palettes the GS's buffer holds (both contexts share it).
    clut: ClutFrom,
    vregs: VertexRegs,
    queue: Vec<QVert>,
    fan_first: Option<QVert>,
    whole_lines: bool,
    path: u8,
    ctx: &'a NativeCtx,
    table: Option<(&'a Table, &'a mut TableTex)>,
    out: Vec<Command>,
    /// Textured draws whose texture was not among the replaced packets'.
    missing: u64,
    /// The HUD element of the ops being assembled (`HudRec::elem`), and
    /// of each draw in `out` (draws of two elements never merge).
    elem: u32,
    elems: Vec<u32>,
}

/// The texture table's pictures as the renderer's textures, by content id.
///
/// 2D lists take a game picture's texels from the table, as levels and
/// characters do. The game keeps several menus' and areas' pictures at the
/// same GS addresses and sends the ones it needs again before each use, so
/// GS memory holds the right one only while every send arrives.
#[derive(Default)]
pub(crate) struct TableTex(HashMap<u64, Arc<TexRef>>);

/// Pictures kept ready (a few screens' worth; dropped together).
const TABLE_TEX_MAX: usize = 256;

impl TableTex {
    /// The table's picture for `tex0` in the draw's own palette. `None`:
    /// not a game picture the table holds (render targets, true-colour
    /// pictures).
    fn get(&mut self, table: &Table, tex0: Tex0, texa: Texa, palette: Option<&[u32; 256]>) -> Option<Arc<TexRef>> {
        let t = table.lookup_pal(tex0.0, texa.0, palette?)?;
        if let Some(r) = self.0.get(&t.id) {
            return Some(r.clone());
        }
        if self.0.len() >= TABLE_TEX_MAX {
            self.0.clear();
        }
        let r = Arc::new(TexRef::decoded(Texture { id: t.id, width: t.width, height: t.height, texels: t.texels.clone(), tex0 }));
        self.0.insert(t.id, r.clone());
        Some(r)
    }
}

/// The draws a list makes from the state at its mark, and how many
/// textured primitives found no texture.
pub(crate) fn assemble(list: &UiList, ctx: &NativeCtx, table: Option<(&Table, &mut TableTex)>) -> (Vec<Command>, u64) {
    let mut a = Asm {
        env: ctx.env,
        clut: ctx.clut_from.clone(),
        vregs: ctx.vregs,
        queue: Vec::new(),
        fan_first: None,
        whole_lines: ctx.whole_lines,
        path: ctx.path,
        ctx,
        table,
        out: Vec::new(),
        missing: 0,
        elem: 0,
        elems: Vec::new(),
    };
    for op in &list.ops {
        a.op(op);
    }
    (a.out, a.missing)
}

/// The draws of the PC HUD (`HudList`): its records as register writes
/// on the state at its mark, with the HUD element of each draw.
pub(crate) fn assemble_hud(list: &HudList, ctx: &NativeCtx, table: Option<(&Table, &mut TableTex)>) -> (Vec<Command>, Vec<u32>, u64) {
    let mut a = Asm {
        env: ctx.env,
        clut: ctx.clut_from.clone(),
        vregs: ctx.vregs,
        queue: Vec::new(),
        fan_first: None,
        whole_lines: ctx.whole_lines,
        path: ctx.path,
        ctx,
        table,
        out: Vec::new(),
        missing: 0,
        elem: 0,
        elems: Vec::new(),
    };
    let (ops, elems) = list.ops();
    for (op, e) in ops.iter().zip(elems) {
        a.elem = e;
        a.op(op);
    }
    (a.out, a.elems, a.missing)
}

impl Asm<'_> {
    fn attrs(&self) -> Prim {
        if self.env.prmodecont {
            self.env.prim
        } else {
            Prim((self.env.prim.0 & 7) | (self.env.prmode.0 & !7))
        }
    }

    fn op(&mut self, o: &UiOp) {
        if o.packed {
            self.write_packed(o.reg, o.lo, o.hi);
        } else {
            self.write_reg(o.reg, o.lo);
        }
    }

    /// As `Gs::write_packed`.
    fn write_packed(&mut self, reg: u8, lo: u64, hi: u64) {
        let w = |i: usize| -> u32 {
            match i {
                0 => lo as u32,
                1 => (lo >> 32) as u32,
                2 => hi as u32,
                _ => (hi >> 32) as u32,
            }
        };
        match reg {
            0x0 => self.write_reg(PRIM, lo & 0x7ff),
            0x1 => {
                self.vregs.rgba = [w(0) as u8, w(1) as u8, w(2) as u8, w(3) as u8];
                self.vregs.q = self.vregs.packed_q;
            }
            0x2 => {
                self.vregs.s = f32::from_bits(w(0));
                self.vregs.t = f32::from_bits(w(1));
                self.vregs.packed_q = f32::from_bits(w(2));
            }
            0x3 => {
                self.vregs.u = w(0) & 0x3fff;
                self.vregs.v = w(1) & 0x3fff;
            }
            0x4 => {
                let (x, y) = (w(0) & 0xffff, w(1) & 0xffff);
                let z = ((hi >> 4) & 0x00ff_ffff) as u32;
                self.vregs.fog = ((hi >> 36) & 0xff) as u8;
                let adc = (hi >> 47) & 1 != 0;
                self.vertex(x, y, z, !adc);
            }
            0x5 => {
                let (x, y, z) = (w(0) & 0xffff, w(1) & 0xffff, w(2));
                let adc = (hi >> 47) & 1 != 0;
                self.vertex(x, y, z, !adc);
            }
            0xc | 0xd => {
                let (x, y) = (w(0) & 0xffff, w(1) & 0xffff);
                let z = if reg == 0xc { ((hi >> 4) & 0x00ff_ffff) as u32 } else { w(2) };
                if reg == 0xc {
                    self.vregs.fog = ((hi >> 36) & 0xff) as u8;
                }
                self.vertex(x, y, z, false);
            }
            0xa => self.vregs.fog = ((hi >> 36) & 0xff) as u8,
            0xe => self.write_reg((hi & 0xff) as u8, lo),
            0xf => {}
            r => self.write_reg(r, lo),
        }
    }

    /// As `Gs::write_reg`, for the registers a primitive list writes (the
    /// capture leaves lists with image transfers to the GS path).
    fn write_reg(&mut self, r: u8, v: u64) {
        match r {
            PRIM => {
                self.env.prim = Prim(v & 0x7ff);
                self.queue.clear();
                self.fan_first = None;
            }
            RGBAQ => {
                self.vregs.rgba = [v as u8, (v >> 8) as u8, (v >> 16) as u8, (v >> 24) as u8];
                self.vregs.q = f32::from_bits((v >> 32) as u32);
            }
            ST => {
                self.vregs.s = f32::from_bits(v as u32);
                self.vregs.t = f32::from_bits((v >> 32) as u32);
            }
            UV => {
                self.vregs.u = (v & 0x3fff) as u32;
                self.vregs.v = ((v >> 16) & 0x3fff) as u32;
            }
            XYZF2 | XYZF3 => {
                self.vregs.fog = (v >> 56) as u8;
                let z = ((v >> 32) & 0x00ff_ffff) as u32;
                self.vertex((v & 0xffff) as u32, ((v >> 16) & 0xffff) as u32, z, r == XYZF2);
            }
            XYZ2 | XYZ3 => {
                self.vertex((v & 0xffff) as u32, ((v >> 16) & 0xffff) as u32, (v >> 32) as u32, r == XYZ2)
            }
            FOG => self.vregs.fog = (v >> 56) as u8,
            TEX0_1 | TEX0_2 => {
                self.env.ctx[(r - TEX0_1) as usize].tex0 = Tex0(v);
                self.clut.write(Tex0(v));
            }
            TEX2_1 | TEX2_2 => {
                let i = (r - TEX2_1) as usize;
                let mask: u64 = (0x3f << 20) | (!0u64 << 37);
                self.env.ctx[i].tex0 = Tex0((self.env.ctx[i].tex0.0 & !mask) | (v & mask));
                self.clut.write(self.env.ctx[i].tex0);
            }
            CLAMP_1 | CLAMP_2 => self.env.ctx[(r - CLAMP_1) as usize].clamp = Clamp(v),
            TEX1_1 | TEX1_2 => self.env.ctx[(r - TEX1_1) as usize].tex1 = Tex1(v),
            XYOFFSET_1 | XYOFFSET_2 => self.env.ctx[(r - XYOFFSET_1) as usize].xyoffset = XyOffset(v),
            PRMODECONT => self.env.prmodecont = v & 1 != 0,
            PRMODE => self.env.prmode = Prim(v & 0x7f8),
            TEXCLUT => self.env.texclut = TexClut(v),
            SCANMSK => self.env.scanmsk = v,
            MIPTBP1_1 | MIPTBP1_2 => self.env.ctx[(r - MIPTBP1_1) as usize].miptbp1 = v,
            MIPTBP2_1 | MIPTBP2_2 => self.env.ctx[(r - MIPTBP2_1) as usize].miptbp2 = v,
            TEXA => self.env.texa = Texa(v),
            FOGCOL => self.env.fogcol = (v & 0xff_ffff) as u32,
            SCISSOR_1 | SCISSOR_2 => self.env.ctx[(r - SCISSOR_1) as usize].scissor = Scissor(v),
            ALPHA_1 | ALPHA_2 => self.env.ctx[(r - ALPHA_1) as usize].alpha = Alpha(v),
            DIMX => self.env.dimx = v,
            DTHE => self.env.dthe = v & 1 != 0,
            COLCLAMP => self.env.colclamp = v & 1 != 0,
            TEST_1 | TEST_2 => self.env.ctx[(r - TEST_1) as usize].test = Test(v),
            PABE => self.env.pabe = v & 1 != 0,
            FBA_1 | FBA_2 => self.env.ctx[(r - FBA_1) as usize].fba = v & 1 != 0,
            FRAME_1 | FRAME_2 => self.env.ctx[(r - FRAME_1) as usize].frame = Frame(v),
            ZBUF_1 | ZBUF_2 => self.env.ctx[(r - ZBUF_1) as usize].zbuf = Zbuf(v),
            _ => {}
        }
    }

    /// As `Gs::vertex`.
    fn vertex(&mut self, x: u32, y: u32, z: u32, kick: bool) {
        let a = self.attrs();
        let c = self.env.ctx[a.ctxt()];
        let ox = c.xyoffset.ofx() as i32;
        let mut oy = c.xyoffset.ofy() as i32;
        if self.whole_lines {
            oy &= !15;
        }
        let (s, t, q) = if a.fst() {
            (self.vregs.u as f32 / 16.0, self.vregs.v as f32 / 16.0, 1.0)
        } else {
            (self.vregs.s, self.vregs.t, self.vregs.q)
        };
        let v = QVert {
            x: (x as i32 - ox) as f32 / 16.0,
            y: (y as i32 - oy) as f32 / 16.0,
            z,
            rgba: self.vregs.rgba,
            s,
            t,
            q,
            fog: self.vregs.fog,
        };
        let pt = self.env.prim.prim();
        let need = match pt {
            PrimType::Point => 1,
            PrimType::Line | PrimType::LineStrip | PrimType::Sprite => 2,
            PrimType::Triangle | PrimType::TriangleStrip | PrimType::TriangleFan => 3,
            PrimType::Invalid => {
                self.queue.clear();
                return;
            }
        };
        if pt == PrimType::TriangleFan && self.fan_first.is_none() {
            self.fan_first = Some(v);
        }
        self.queue.push(v);
        if self.queue.len() < need {
            return;
        }
        if kick {
            let verts: Vec<QVert> = match pt {
                PrimType::TriangleFan => {
                    let f = self.fan_first.unwrap_or(self.queue[0]);
                    vec![f, self.queue[1], self.queue[2]]
                }
                _ => self.queue.clone(),
            };
            self.emit(pt, a, &verts);
        }
        match pt {
            PrimType::Point | PrimType::Line | PrimType::Triangle | PrimType::Sprite => self.queue.clear(),
            PrimType::LineStrip | PrimType::TriangleStrip | PrimType::TriangleFan => {
                self.queue.remove(0);
            }
            PrimType::Invalid => {}
        }
    }

    /// As `Gs::emit`, with the texture the GS model captured for it.
    fn emit(&mut self, pt: PrimType, a: Prim, v: &[QVert]) {
        let c = self.env.ctx[a.ctxt()];
        let tme = a.tme();
        if !valid_setup(&c, tme) {
            return;
        }
        let (texture, palette, clut_hash) = if tme {
            match self.ctx.texture_from(c.tex0.0, self.clut.of(c.tex0)) {
                Some(t) => {
                    let held = self.table.as_mut().and_then(|(table, seen)| seen.get(table, c.tex0, self.env.texa, t.palette.as_deref()));
                    (Some(held.unwrap_or_else(|| t.texture.clone())), t.palette.clone(), t.clut_hash)
                }
                None => {
                    self.missing += 1;
                    return;
                }
            }
        } else {
            (None, None, 0)
        };
        let state = DrawState {
            frame: c.frame,
            zbuf: c.zbuf,
            test: c.test,
            alpha: c.alpha,
            abe: a.abe() || a.aa1(),
            tme,
            fst: a.fst(),
            fge: a.fge(),
            tex0: if tme { c.tex0 } else { Tex0(0) },
            tex1: if tme { c.tex1 } else { Tex1(0) },
            clamp: if tme { c.clamp } else { Clamp(0) },
            texa: if tme { self.env.texa } else { Texa(0) },
            clut_hash,
            scissor: c.scissor,
            fogcol: self.env.fogcol,
            fba: c.fba,
            pabe: self.env.pabe,
            colclamp: self.env.colclamp,
            dthe: self.env.dthe,
        };
        let flat = !a.iip();
        let last = v[v.len() - 1];
        let mk = |q: &QVert| Vertex {
            x: q.x,
            y: q.y,
            z: q.z,
            rgba: if flat { last.rgba } else { q.rgba },
            s: q.s,
            t: q.t,
            q: q.q,
            fog: q.fog,
        };
        let (kind, out): (DrawKind, Vec<Vertex>) = match pt {
            PrimType::Triangle | PrimType::TriangleStrip | PrimType::TriangleFan => {
                (DrawKind::Triangles, vec![mk(&v[0]), mk(&v[1]), mk(&v[2])])
            }
            PrimType::Sprite => {
                let (a0, b0) = (v[0], v[1]);
                let (s0, t0, s1, t1) = if a.fst() {
                    (a0.s, a0.t, b0.s, b0.t)
                } else {
                    let q0 = if a0.q == 0.0 { 1.0 } else { a0.q };
                    let q1 = if b0.q == 0.0 { 1.0 } else { b0.q };
                    (a0.s / q0, a0.t / q0, b0.s / q1, b0.t / q1)
                };
                let corner =
                    |x: f32, y: f32, s: f32, t: f32| Vertex { x, y, z: b0.z, rgba: b0.rgba, s, t, q: 1.0, fog: b0.fog };
                let p00 = corner(a0.x, a0.y, s0, t0);
                let p10 = corner(b0.x, a0.y, s1, t0);
                let p01 = corner(a0.x, b0.y, s0, t1);
                let p11 = corner(b0.x, b0.y, s1, t1);
                (DrawKind::Sprites, vec![p00, p10, p01, p10, p11, p01])
            }
            PrimType::Line | PrimType::LineStrip => {
                let (p, q) = (mk(&v[0]), mk(&v[1]));
                let (dx, dy) = (q.x - p.x, q.y - p.y);
                let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                let (nx, ny) = (-dy / len * 0.5, dx / len * 0.5);
                let off = |w: Vertex, sx: f32| Vertex { x: w.x + nx * sx, y: w.y + ny * sx, ..w };
                let (a1, a2, b1, b2) = (off(p, 1.0), off(p, -1.0), off(q, 1.0), off(q, -1.0));
                (DrawKind::Lines, vec![a1, b1, a2, b1, b2, a2])
            }
            PrimType::Point => {
                let p = mk(&v[0]);
                let at = |x: f32, y: f32| Vertex { x, y, ..p };
                let (x0, y0, x1, y1) = (p.x, p.y, p.x + 1.0, p.y + 1.0);
                (DrawKind::Points, vec![at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y0), at(x1, y1), at(x0, y1)])
            }
            PrimType::Invalid => return,
        };
        if let Some(Command::Draw(d)) = self.out.last_mut() {
            let same_tex = match (&d.texture, &texture) {
                (Some(x), Some(y)) => Arc::ptr_eq(x, y) || x == y,
                (None, None) => true,
                _ => false,
            };
            let same_elem = self.elems.last().is_none_or(|&e| e == self.elem);
            if d.state == state && d.kind == kind && same_tex && d.path == self.path && same_elem {
                d.vertices.extend_from_slice(&out);
                return;
            }
        }
        self.out.push(Command::Draw(Draw { state, vertices: out, kind, texture, palette, path: self.path }));
        self.elems.push(self.elem);
    }
}

/// As `sor_gs`'s check: formats and widths a real GS setup uses.
fn valid_setup(c: &Context, tme: bool) -> bool {
    let fb_psm =
        matches!(c.frame.psm(), psm::CT32 | psm::CT24 | psm::CT16 | psm::CT16S | psm::Z32 | psm::Z24 | psm::Z16 | psm::Z16S);
    let z_psm = c.zbuf.zmsk() || matches!(c.zbuf.psm(), psm::Z32 | psm::Z24 | psm::Z16 | psm::Z16S);
    let tex_ok = !tme
        || (matches!(
            c.tex0.psm(),
            psm::CT32
                | psm::CT24
                | psm::CT16
                | psm::CT16S
                | psm::T8
                | psm::T4
                | psm::T8H
                | psm::T4HL
                | psm::T4HH
                | psm::Z32
                | psm::Z24
                | psm::Z16
                | psm::Z16S
        ) && c.tex0.tbw() <= 32);
    fb_psm && c.frame.fbw() <= 32 && z_psm && tex_ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_gs::draw::NativeTex;

    #[test]
    fn a_reglist_sprite_assembles_like_the_gs() {
        // The SPRT_UV register stream draw_tag_make writes, against a
        // context with a 640-wide CT32 frame and XYOFFSET (2048-320,
        // 2048-224) in 1/16 pixels; untextured to keep the texture out.
        let mut ctx = NativeCtx::default();
        ctx.env.ctx[0].frame = Frame(10 << 16);
        ctx.env.ctx[0].xyoffset = XyOffset(((2048 - 320) << 4) | (((2048 - 224) << 4) << 32));
        let x = |px: u64, py: u64| ((2048 - 320 + px) << 4) | (((2048 - 224 + py) << 4) << 16);
        let op = |reg: u8, lo: u64| UiOp { packed: false, reg, lo, hi: 0 };
        let list = UiList {
            ot: 0,
            ops: vec![
                op(PRIM, 6 | 0x100),
                op(RGBAQ, 0x8040_2010),
                op(UV, 0),
                op(XYZ2, x(10, 20)),
                op(UV, 0),
                op(XYZ2, x(30, 40)),
                op(XYZ2, x(50, 60)),
                op(XYZ2, x(70, 80)),
            ],
        };
        let (cmds, missing) = assemble(&list, &ctx, None);
        assert_eq!(missing, 0);
        assert_eq!(cmds.len(), 1, "two sprites with one state merge");
        let Command::Draw(d) = &cmds[0] else { panic!() };
        assert_eq!(d.kind, DrawKind::Sprites);
        assert_eq!(d.vertices.len(), 12);
        assert_eq!((d.vertices[0].x, d.vertices[0].y), (10.0, 20.0));
        assert_eq!((d.vertices[4].x, d.vertices[4].y), (30.0, 40.0));
        assert_eq!(d.vertices[4].rgba, [0x10, 0x20, 0x40, 0x80]);
    }

    #[test]
    fn a_picture_keeps_its_own_palette_beside_a_borrowed_one() {
        // A sprite in the second context draws with the palette the first
        // one's TEX0 just loaded; the splashes after it load their own.
        // Same TEX0, two pictures (dark squares instead of blood).
        let tex = |clut_from: u32| Texture { id: clut_from as u64, width: 1, height: 1, texels: vec![clut_from], tex0: Tex0(0) };
        let blood = 0x2003_aa86_2141_2160u64;
        let other = 0x2003_a186_2141_1fe0u64;
        let entry = |t: u64, clut_from: u32| NativeTex {
            tex0: Tex0(t),
            tex1: Tex1(0),
            clamp: Clamp(0),
            clut_hash: clut_from as u64,
            texture: Arc::new(TexRef::decoded(tex(clut_from))),
            palette: None,
            clut_from,
        };
        let (own, foreign) = (Tex0(blood).cbp(), Tex0(other).cbp());
        let mut ctx = NativeCtx { textures: vec![entry(blood, foreign), entry(blood, own)], ..Default::default() };
        ctx.env.prmodecont = true;
        for c in &mut ctx.env.ctx {
            c.frame = Frame(10 << 16);
        }
        let op = |reg: u8, lo: u64| UiOp { packed: false, reg, lo, hi: 0 };
        let sprite = |prim: u64| [op(PRIM, prim), op(UV, 0), op(XYZ2, 0), op(XYZ2, 160 | 160 << 16)];
        let mut ops = vec![op(TEX0_2, blood), op(TEX0_1, other)];
        ops.extend(sprite(6 | 0x10 | 0x100 | 0x200));
        ops.push(op(TEX0_1, blood));
        ops.extend(sprite(6 | 0x10 | 0x100));
        let (cmds, missing) = assemble(&UiList { ot: 0, ops }, &ctx, None);
        assert_eq!(missing, 0);
        let from: Vec<u64> = cmds.iter().map(|c| match c { Command::Draw(d) => d.state.clut_hash, _ => 0 }).collect();
        assert_eq!(from, [foreign as u64, own as u64]);
    }
}

//! What the GS model hands to a GPU backend.

use crate::regs::{Alpha, Clamp, Frame, Scissor, Test, Tex0, Tex1, Texa, Zbuf};

/// One vertex after primitive assembly, in frame-buffer pixel space.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vertex {
    /// Frame-buffer pixel coordinates (XYOFFSET already removed).
    pub x: f32,
    pub y: f32,
    /// Raw depth value (24- or 32-bit integer as written by the game).
    pub z: u32,
    /// Colour as the GS sees it, 0..=255 per channel (alpha 0x80 = 1.0).
    pub rgba: [u8; 4],
    /// Texture coordinates. With `FST = 0` these are S, T, Q (normalised,
    /// perspective divide in the shader). With `FST = 1` they are U, V in
    /// texels and Q = 1.
    pub s: f32,
    pub t: f32,
    pub q: f32,
    /// Fog coefficient 0..=255 (255 = no fog).
    pub fog: u8,
}

/// Every GS setting a draw depends on. Two draws with equal state can be
/// merged into one GPU draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct DrawState {
    pub frame: Frame,
    pub zbuf: Zbuf,
    pub test: Test,
    pub alpha: Alpha,
    /// `PRIM.ABE` (or the antialias-implied blend).
    pub abe: bool,
    pub tme: bool,
    pub fst: bool,
    pub fge: bool,
    pub tex0: Tex0,
    pub tex1: Tex1,
    pub clamp: Clamp,
    pub texa: Texa,
    /// Hash of the CLUT buffer contents a palettized texture used.
    pub clut_hash: u64,
    pub scissor: Scissor,
    pub fogcol: u32,
    pub fba: bool,
    pub pabe: bool,
    pub colclamp: bool,
    pub dthe: bool,
}

/// A batch of triangles (points, lines and sprites are expanded to
/// triangles; the GS has no other primitive a GPU needs to know about).
#[derive(Debug, Clone, PartialEq)]
pub struct Draw {
    pub state: DrawState,
    /// Three vertices per triangle.
    pub vertices: Vec<Vertex>,
    /// What the vertices came from (lines/points are drawn as thin quads).
    pub kind: DrawKind,
    /// The texture as it was in local memory when the draw was issued
    /// (`None` when `TME = 0`), decoded to RGBA8 on first use. A backend
    /// may substitute a GPU frame buffer that covers the same address.
    pub texture: Option<std::sync::Arc<crate::tex::TexRef>>,
    /// For palettized textures, the palette decoded to RGBA8 (raw alpha),
    /// so a backend can look indices up itself when it samples a GPU
    /// frame buffer as an indexed texture (for example PSMT8H).
    pub palette: Option<std::sync::Arc<[u32; 256]>>,
    /// The GIF path the primitives came in on: 1 for VU1 programs (the
    /// game's 3D), 2 for VIF1 `DIRECT`, 3 for the GIF channel (most 2D:
    /// HUD, menus, post-processing). 0 when not known.
    pub path: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrawKind {
    Triangles,
    Sprites,
    Lines,
    Points,
}

/// A rectangle written into local memory by a transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemRect {
    pub bp: u32,
    pub bw: u32,
    pub psm: u8,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Ordered output of the GS model.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Draw(Draw),
    /// Local memory was written by a host→local or local→local transfer
    /// (already applied to the model's [`crate::LocalMemory`]). A backend
    /// that keeps frame buffers on the GPU must refresh any it overlaps.
    MemWrite {
        rect: MemRect,
        /// For colour formats (CT32/24/16/16S), the written pixels as
        /// RGBA8 rows (`w * h` entries, alpha raw 0..=255), so a backend can
        /// update a GPU frame buffer without reading memory later.
        pixels: Option<std::sync::Arc<Vec<u32>>>,
    },
    /// The game read local memory back (`TRXDIR = 1`). A backend must first
    /// write its GPU frame buffers covering this rectangle into memory.
    MemRead(MemRect),
    /// End of a frame (VSync).
    VSync {
        field: u8,
    },
    /// Where a native renderer item takes the place of the packets it
    /// replaced (`sor-native`): item `anchor` of the game frame `frame`.
    /// Never emitted unless the front end runs with native systems on; a
    /// backend without the native renderer ignores it.
    Native {
        frame: u64,
        anchor: u32,
        /// The GS context at the mark (what the replaced packets drew
        /// into), and the textures they used (see [`NativeCtx`]).
        ctx: Box<NativeCtx>,
    },
}

/// GS state a native item needs from the stream it replaces: the target
/// and depth buffer the packets drew into, their pixel offset, and the
/// textures (with palettes) exactly as the GS would have sampled them, so
/// an item drawn in their place sees the same memory even when the game
/// reloads texture pages later in the frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NativeCtx {
    /// Context 1 `FRAME`, `ZBUF`, `SCISSOR`, `TEXA` and `FOGCOL`.
    pub frame: Frame,
    pub zbuf: Zbuf,
    pub scissor: Scissor,
    pub texa: Texa,
    pub fogcol: u32,
    /// `XYOFFSET` in pixels, as vertices use it (the stable-fields fix
    /// applied).
    pub offset: [f32; 2],
    /// Textures the owned packets drew with, in order of first use.
    pub textures: Vec<NativeTex>,
    /// The whole register state at the mark (before the owned packets),
    /// for items that are register streams themselves (the 2D primitive
    /// lists of `System::Hud`, which start from whatever the packets
    /// before them left).
    pub env: crate::gs::Env,
    pub vregs: crate::gs::VertexRegs,
    /// The palettes in the GS's buffer at the mark.
    pub clut_from: ClutFrom,
    /// The GIF path the owned data came in on.
    pub path: u8,
    /// Offsets keep whole lines only (the stable-fields fix, interlaced).
    pub whole_lines: bool,
    /// The item carries its own draw state and its textures were resolved
    /// at the mark (`Gs::resolve_declared`): their `TEX1`/`CLAMP` are the
    /// context's at the mark, not the item's, so the item's own sampler
    /// settings win.
    pub own_state: bool,
}

/// A texture a native item's replaced packets used.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeTex {
    pub tex0: Tex0,
    pub tex1: Tex1,
    pub clamp: Clamp,
    /// Hash of the palette contents (palettized formats), as in
    /// [`DrawState::clut_hash`].
    pub clut_hash: u64,
    pub texture: std::sync::Arc<crate::tex::TexRef>,
    pub palette: Option<std::sync::Arc<[u32; 256]>>,
    /// Which palette the GS's buffer held for it ([`ClutFrom::of`]).
    pub clut_from: u32,
}

/// Where each 16-entry part of the GS's palette buffer was loaded from
/// (`CBP`; `u32::MAX`: not known).
///
/// Both contexts share the one buffer, so a primitive can draw with a
/// palette its own `TEX0` does not name: two primitives with the same
/// `TEX0` then have different texels.
#[derive(Debug, Clone, PartialEq)]
pub struct ClutFrom {
    parts: [u32; 32],
    /// `CBP0` and `CBP1`, for `CLD` 2 to 5.
    last: [u32; 2],
}

impl Default for ClutFrom {
    fn default() -> Self {
        Self { parts: [u32::MAX; 32], last: [u32::MAX; 2] }
    }
}

impl ClutFrom {
    /// The parts of the buffer `t` uses.
    fn range(t: Tex0) -> std::ops::Range<usize> {
        let wide = t.cpsm() == crate::regs::psm::CT32 || t.cpsm() == crate::regs::psm::CT24;
        match (matches!(t.psm(), crate::regs::psm::T8 | crate::regs::psm::T8H), wide) {
            (true, _) => 0..16,
            (false, true) => (t.csa() as usize & 15)..(t.csa() as usize & 15) + 1,
            (false, false) => (t.csa() as usize & 31)..(t.csa() as usize & 31) + 1,
        }
    }

    /// `TEX0` or `TEX2` was written.
    pub fn write(&mut self, t: Tex0) {
        if !crate::regs::psm::is_palettized(t.psm()) {
            return;
        }
        let load = match t.cld() {
            1 => true,
            n @ (2 | 3) => {
                self.last[n as usize - 2] = t.cbp();
                true
            }
            n @ (4 | 5) => std::mem::replace(&mut self.last[n as usize - 4], t.cbp()) != t.cbp(),
            _ => false,
        };
        if load {
            self.parts[Self::range(t)].fill(t.cbp());
        }
    }

    /// Where the palette a primitive with `t` draws with came from.
    pub fn of(&self, t: Tex0) -> u32 {
        if crate::regs::psm::is_palettized(t.psm()) { self.parts[Self::range(t).start] } else { u32::MAX }
    }
}

impl NativeCtx {
    /// [`NativeCtx::texture`] in the palette loaded from `from`. Without
    /// one, in the palette `tex0` names; else the first.
    pub fn texture_from(&self, tex0: u64, from: u32) -> Option<&NativeTex> {
        let own = Tex0(tex0).cbp();
        let mut best: Option<(u8, &NativeTex)> = None;
        for t in self.textures.iter().filter(|t| (t.tex0.0 ^ tex0) & Self::KEY == 0) {
            let rank = if t.clut_from == from { 2 } else { u8::from(t.clut_from == own) };
            if best.is_none_or(|b| rank > b.0) {
                best = Some((rank, t));
            }
        }
        best.map(|b| b.1)
    }

    // TBP0, TBW, PSM, TW, TH (bits 0-33) and CBP, CPSM, CSM, CSA (bits
    // 37-60).
    const KEY: u64 = 0x0000_0003_ffff_ffff | (0x00ff_ffffu64 << 37);

    /// The texture with these addresses and formats (`TEX0` without the
    /// function, alpha and CLUT-load bits, which do not change texels).
    pub fn texture(&self, tex0: u64) -> Option<&NativeTex> {
        self.textures.iter().find(|t| (t.tex0.0 ^ tex0) & Self::KEY == 0)
    }
}

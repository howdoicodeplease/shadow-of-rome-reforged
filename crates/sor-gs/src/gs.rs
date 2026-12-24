//! The GS drawing environment and primitive assembly.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::draw::{Command, Draw, DrawKind, DrawState, MemRect, Vertex};
use crate::gif::GifPath;
use crate::mem::{local_copy, LocalMemory, Transfer};
use crate::regs::*;
use crate::tex::{self, TexRef};

/// One drawing context (`_1` / `_2` registers).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Context {
    pub xyoffset: XyOffset,
    pub tex0: Tex0,
    pub tex1: Tex1,
    pub clamp: Clamp,
    pub scissor: Scissor,
    pub alpha: Alpha,
    pub test: Test,
    pub fba: bool,
    pub frame: Frame,
    pub zbuf: Zbuf,
    pub miptbp1: u64,
    pub miptbp2: u64,
}

/// The general-purpose register state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Env {
    pub prim: Prim,
    pub prmodecont: bool,
    pub prmode: Prim,
    pub ctx: [Context; 2],
    pub texclut: TexClut,
    pub texa: Texa,
    pub fogcol: u32,
    pub dthe: bool,
    pub colclamp: bool,
    pub pabe: bool,
    pub dimx: u64,
    pub scanmsk: u64,
    pub bitbltbuf: BitBltBuf,
    pub trxpos: TrxPos,
    pub trxreg: TrxReg,
    pub trxdir: u64,
}

/// The vertex registers.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct VertexRegs {
    pub rgba: [u8; 4],
    pub q: f32,
    pub s: f32,
    pub t: f32,
    pub u: u32,
    pub v: u32,
    pub fog: u8,
    /// Q from the last packed ST write, used by the next packed RGBAQ.
    pub packed_q: f32,
}

#[derive(Debug, Clone, Copy, Default)]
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

/// The GS model. Feed it GIF data with [`Gs::feed_path`]; take the draws
/// and memory writes it produced with [`Gs::take_commands`].
pub struct Gs {
    pub env: Env,
    pub vregs: VertexRegs,
    pub mem: LocalMemory,
    pub paths: [GifPath; 4],
    pub priv_regs: PrivRegs,
    queue: Vec<QVert>,
    /// For triangle fans, the first vertex.
    fan_first: Option<QVert>,
    /// CLUT buffer: 512 halfwords (32-bit entries split into low and high
    /// halves 256 entries apart).
    pub(crate) clut: [u16; 512],
    /// Bumped whenever `clut` is loaded.
    pub(crate) clut_gen: u64,
    /// The last `clut_gen` handed out: a new buffer state always gets a
    /// new one, also after `resolve_declared` put an older state back.
    clut_serial: u64,
    /// Pages drawn to as a frame buffer at some point, and the FRAME and
    /// SCISSOR last marked. Uploads elsewhere (textures) need no pixels
    /// for the renderer.
    pub(crate) frame_pages: Vec<bool>,
    pub(crate) frame_marked: (u64, u64),
    /// The texture and palette of the last textured primitive, with what
    /// they were made from (TEX0, TEXA, CLUT and memory generations): the
    /// game draws thousands of primitives with one texture, and looking it
    /// up again for each was a large share of the frame.
    #[allow(clippy::type_complexity)]
    last_tex: Option<((u64, u64, u64, u32), Arc<TexRef>, u64, Option<Arc<[u32; 256]>>)>,
    /// Textures resolved at marks (`resolve_declared`) by the same key as
    /// `last_tex`: 2D lists name the same few pictures again and again.
    #[allow(clippy::type_complexity)]
    mark_tex: HashMap<(u64, u64, u64, u32), (Option<Arc<TexRef>>, u64, Option<Arc<[u32; 256]>>)>,
    /// The last palette load (what it read from, memory's write count) and
    /// `clut_gen` after it: the same load again changes nothing.
    last_clut_load: Option<((u64, u8, u64, u32), u64)>,
    pub(crate) cbp0: u32,
    /// Which palettes `clut` holds.
    clut_from: crate::draw::ClutFrom,
    pub(crate) cbp1: u32,
    transfer: Transfer,
    /// Uploads kept as PC-side copies, which textures and palettes are
    /// read from (see [`crate::store`]).
    pub(crate) store: crate::store::Store,
    /// Whole uploads done before (see `image_data`): by destination and
    /// data, the pages they cover with their write generations right after,
    /// and the transfer's end state.
    upload_memo: HashMap<(u64, u64), (Vec<(usize, u32)>, Transfer)>,
    /// Pages of the upload just started, whose textures still need
    /// settling before its data changes them.
    pending_settle: Option<Vec<usize>>,
    /// Uploads go to the texture store only: local memory gets their
    /// bytes when something reads it ([`Gs::flush_mem`]). Page write
    /// generations still move at upload time, so caches see the change.
    pub lazy_mem: bool,
    /// The data of the upload under way (lazy mode).
    lazy_buf: Option<Vec<u8>>,
    /// The data of the lazy upload that just ended, for its `MemWrite`.
    lazy_last: Option<Arc<Vec<u8>>>,
    /// Uploads not yet written to local memory, oldest first.
    lazy_pending: Vec<(Transfer, Arc<Vec<u8>>)>,
    lazy_pending_bytes: usize,
    /// Something since the last [`Gs::take_mem_wanted`] may read local
    /// memory (a texture or palette the store does not hold).
    mem_wanted: bool,
    /// Lazy mode counts: uploads kept off memory, their bytes, flushes,
    /// uploads written by flushes.
    pub lazy_stats: [u64; 4],
    /// Draws the GS model made so far (each `Command::Draw` issued).
    pub draws_made: u64,
    commands: Vec<Command>,
    tex_cache: HashMap<u64, Arc<TexRef>>,
    tex_cache_bytes: usize,
    /// Textures dropped from the cache and not freed yet (all at once held
    /// the whole game up, see [`crate::tex`]'s decode cache).
    tex_dying: Vec<Arc<TexRef>>,
    /// Textures not decoded yet (see `settle_textures`).
    lazy: Vec<std::sync::Weak<TexRef>>,
    lazy_epoch: u64,
    /// Primitives dropped because they were degenerate or invalid.
    pub dropped: u64,
    /// Of those, dropped for register values no GS setup uses (see
    /// `valid_setup`).
    pub invalid: u64,
    /// Work counters for profiling: textures decoded, image bytes uploaded.
    pub decodes: u64,
    pub upload_bytes: u64,
    /// PC option (on by default): on an interlaced display, ignore the
    /// half-line `XYOFFSET` shift the game adds on alternate fields. A TV
    /// shows odd fields half a line lower, which the shift cancels; a PC
    /// screen shows every field in the same place, so the shift makes the
    /// picture bob up and down (by several pixels at high internal
    /// resolutions). Off reproduces the PS2's GS output exactly.
    pub stable_fields: bool,
    /// Native renderer (on by default): when off, primitives are assembled
    /// (so vertex and register state stay as the game left them) but no
    /// `Draw` is emitted. Uploads, memory reads and VSyncs are unaffected.
    /// The front end turns it off while it feeds packets a native item
    /// replaces.
    pub draws_enabled: bool,
    /// Primitives not emitted because `draws_enabled` was off.
    pub suppressed: u64,
    /// Native renderer: the data being fed (draws off) is a skimmed
    /// program call (`sor_vu1::Output::Skim`), so each primitive tag in it
    /// counts as the primitives it stood for (see `gif_tag_start`).
    pub skim: bool,
    /// Profiling: ns in [settle, image feed, mem-write capture, texture
    /// lookup, vertex] (`None` unless `SOR_VU1_PROF` is set).
    pub prof: Option<Box<[u64; 5]>>,
    /// Dump being written (see `record`).
    recorder: Option<crate::record::Recorder>,
    /// VSyncs seen.
    vsyncs: u64,
    /// Path of the data being fed (see `Draw::path`).
    cur_path: u8,
    /// Index in `commands` of the last `Command::Native`, which collects
    /// the textures of the draws suppressed after it.
    native_at: Option<usize>,
    /// The mark at `native_at` has not seen its first replaced draw yet.
    native_fresh: bool,
    /// VSyncs fed (texture store log).
    vsyncs_seen: u64,
    /// The state the last `virtual_kick` took its texture with.
    last_virtual: Option<(usize, u64, u64, u64, u64, u64, u64)>,
}

impl Default for Gs {
    fn default() -> Self {
        Self::new()
    }
}

impl Gs {
    pub fn new() -> Self {
        Gs {
            env: Env::default(),
            vregs: VertexRegs {
                q: 1.0,
                packed_q: 1.0,
                ..Default::default()
            },
            mem: LocalMemory::new(),
            paths: [GifPath::default(); 4],
            priv_regs: PrivRegs::default(),
            queue: Vec::with_capacity(4),
            fan_first: None,
            clut: [0; 512],
            clut_gen: 0,
            clut_serial: 0,
            frame_pages: vec![false; crate::mem::PAGES],
            frame_marked: (u64::MAX, u64::MAX),
            last_tex: None,
            mark_tex: HashMap::new(),
            last_clut_load: None,
            cbp0: u32::MAX,
            clut_from: Default::default(),
            cbp1: u32::MAX,
            transfer: Transfer::default(),
            store: crate::store::Store::default(),
            upload_memo: HashMap::new(),
            pending_settle: None,
            lazy_mem: false,
            lazy_buf: None,
            lazy_last: None,
            lazy_pending: Vec::new(),
            lazy_pending_bytes: 0,
            mem_wanted: false,
            lazy_stats: [0; 4],
            draws_made: 0,
            commands: Vec::new(),
            tex_cache: HashMap::new(),
            tex_cache_bytes: 0,
            tex_dying: Vec::new(),
            lazy: Vec::new(),
            lazy_epoch: 0,
            dropped: 0,
            invalid: 0,
            decodes: 0,
            upload_bytes: 0,
            stable_fields: true,
            draws_enabled: true,
            suppressed: 0,
            skim: false,
            prof: std::env::var_os("SOR_VU1_PROF").map(|_| Box::new([0; 5])),
            recorder: None,
            vsyncs: 0,
            cur_path: 0,
            native_at: None,
            native_fresh: false,
vsyncs_seen: 0,
                        last_virtual: None,
        }
    }

    /// Puts a native item's place in the command stream (see
    /// [`Command::Native`]). Also keeps later draws from merging with
    /// earlier ones across it.
    pub fn mark_native(&mut self, frame: u64, anchor: u32) {
        let c = self.env.ctx[0];
        let mut oy = c.xyoffset.ofy() as i32;
        if self.stable_fields && self.priv_regs.interlaced() {
            oy &= !15;
        }
        let ctx = crate::draw::NativeCtx {
            frame: c.frame,
            zbuf: c.zbuf,
            scissor: c.scissor,
            texa: self.env.texa,
            fogcol: self.env.fogcol,
            offset: [c.xyoffset.ofx() as f32 / 16.0, oy as f32 / 16.0],
            textures: Vec::new(),
            env: self.env,
            vregs: self.vregs,
            clut_from: self.clut_from.clone(),
            path: self.cur_path,
            whole_lines: self.stable_fields && self.priv_regs.interlaced(),
            own_state: false,
        };
        self.native_at = Some(self.commands.len());
        self.native_fresh = true;
        self.last_virtual = None;
        self.commands.push(Command::Native { frame, anchor, ctx: Box::new(ctx) });
    }

    /// Feeds GIF data on a path (0..=3; the index only keeps separate
    /// partial-packet state).
    pub fn feed_path(&mut self, path: usize, data: &[u8]) {
        if let Some(r) = self.recorder.as_mut() {
            r.transfer(path, data);
        }
        let mut p = self.paths[path % 4];
        self.cur_path = (path % 4) as u8;
        p.feed(self, data);
        self.paths[path % 4] = p;
    }

    /// Marks the end of a frame.
    pub fn vsync(&mut self, field: u8) {
        // Memoised mark textures hold this frame's reads only.
        self.mark_tex.clear();
        self.last_clut_load = None;
        if std::env::var_os("SOR_FIELD_LOG").is_some() {
            let r = &self.priv_regs;
            let c = [r.circuit(0), r.circuit(1)];
            eprintln!(
                "field {field} smode2 {:#x} ofy1 {} ofy2 {} dispfb fbp {}/{} dby {}/{} display dy {}/{} h {}",
                r.smode2,
                self.env.ctx[0].xyoffset.ofy(),
                self.env.ctx[1].xyoffset.ofy(),
                c[0].fbp,
                c[1].fbp,
                c[0].dby,
                c[1].dby,
                c[0].dy,
                c[1].dy,
                c[0].height,
            );
        }
        self.commands.push(Command::VSync { field });
        self.record_vsync(field);
        self.vsyncs_seen = self.vsyncs_seen.wrapping_add(1);
        if crate::store::logging() && self.vsyncs_seen % 100 == 0 {
            eprintln!("tex-store: {:?} ({} uploads held)", crate::store::stats(), self.store.len());
        }
    }

    /// Starts, continues or ends a dump (see `record`).
    fn record_vsync(&mut self, field: u8) {
        if let Some(r) = self.recorder.as_mut() {
            if !r.vsync(&self.priv_regs, field) {
                self.recorder = None;
                eprintln!("gs: recording finished");
            }
        }
        let n = self.vsyncs;
        self.vsyncs += 1;
        if self.recorder.is_some() || n == u64::MAX {
            return;
        }
        let Some(path) = std::env::var_os("SOR_GS_RECORD") else {
            return;
        };
        let var = |k: &str, d: u64| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(d)
        };
        if n != var("SOR_GS_RECORD_FROM", 0) {
            return;
        }
        let frames = var("SOR_GS_RECORD_FRAMES", 300) as u32;
        match crate::record::Recorder::start(std::path::Path::new(&path), self, frames) {
            Ok(r) => {
                eprintln!("gs: recording {frames} frames from VSync {n}");
                self.recorder = Some(r);
            }
            Err(e) => eprintln!("gs: cannot record: {e}"),
        }
    }

    pub fn take_commands(&mut self) -> Vec<Command> {
        self.native_at = None;
        std::mem::take(&mut self.commands)
    }


    fn attrs(&self) -> Prim {
        if self.env.prmodecont {
            self.env.prim
        } else {
            Prim((self.env.prim.0 & 7) | (self.env.prmode.0 & !7))
        }
    }

    // ---- register writes -------------------------------------------------

    /// A PACKED-mode register descriptor with its 128-bit data.
    pub fn write_packed(&mut self, reg: u8, q: &[u8]) {
        let lo = u64::from_le_bytes(q[0..8].try_into().unwrap_or([0; 8]));
        let hi = u64::from_le_bytes(q[8..16].try_into().unwrap_or([0; 8]));
        let w = |i: usize| u32::from_le_bytes(q[i * 4..i * 4 + 4].try_into().unwrap_or([0; 4]));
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
                // XYZF2: X, Y 16 bits; Z 24 bits at 68; F at 100; ADC at 111.
                let x = w(0) & 0xffff;
                let y = w(1) & 0xffff;
                let z = ((hi >> 4) & 0x00ff_ffff) as u32;
                let f = ((hi >> 36) & 0xff) as u8;
                let adc = (hi >> 47) & 1 != 0;
                self.vregs.fog = f;
                self.vertex(x, y, z, !adc);
            }
            0x5 => {
                let x = w(0) & 0xffff;
                let y = w(1) & 0xffff;
                let z = w(2);
                let adc = (hi >> 47) & 1 != 0;
                self.vertex(x, y, z, !adc);
            }
            0xc | 0xd => {
                // XYZF3 / XYZ3 in packed form: add the vertex without drawing.
                let x = w(0) & 0xffff;
                let y = w(1) & 0xffff;
                let z = if reg == 0xc {
                    ((hi >> 4) & 0x00ff_ffff) as u32
                } else {
                    w(2)
                };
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

    /// A register write (A+D, REGLIST, or a packed descriptor that takes
    /// the register format).
    pub fn write_reg(&mut self, r: u8, v: u64) {
        if regcount_on() {
            REGCOUNT[(!self.draws_enabled) as usize][r as usize].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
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
                self.vertex(
                    (v & 0xffff) as u32,
                    ((v >> 16) & 0xffff) as u32,
                    z,
                    r == XYZF2,
                );
            }
            XYZ2 | XYZ3 => {
                self.vertex(
                    (v & 0xffff) as u32,
                    ((v >> 16) & 0xffff) as u32,
                    (v >> 32) as u32,
                    r == XYZ2,
                );
            }
            FOG => self.vregs.fog = (v >> 56) as u8,
            TEX0_1 | TEX0_2 => {
                let i = (r - TEX0_1) as usize;
                self.env.ctx[i].tex0 = Tex0(v);
                self.clut_load(Tex0(v));
            }
            TEX2_1 | TEX2_2 => {
                let i = (r - TEX2_1) as usize;
                let mask: u64 = (0x3f << 20) | (!0u64 << 37);
                let t = Tex0((self.env.ctx[i].tex0.0 & !mask) | (v & mask));
                self.env.ctx[i].tex0 = t;
                self.clut_load(t);
            }
            CLAMP_1 | CLAMP_2 => self.env.ctx[(r - CLAMP_1) as usize].clamp = Clamp(v),
            TEX1_1 | TEX1_2 => self.env.ctx[(r - TEX1_1) as usize].tex1 = Tex1(v),
            XYOFFSET_1 | XYOFFSET_2 => {
                self.env.ctx[(r - XYOFFSET_1) as usize].xyoffset = XyOffset(v)
            }
            PRMODECONT => self.env.prmodecont = v & 1 != 0,
            PRMODE => self.env.prmode = Prim(v & 0x7f8),
            TEXCLUT => self.env.texclut = TexClut(v),
            SCANMSK => self.env.scanmsk = v,
            MIPTBP1_1 | MIPTBP1_2 => self.env.ctx[(r - MIPTBP1_1) as usize].miptbp1 = v,
            MIPTBP2_1 | MIPTBP2_2 => self.env.ctx[(r - MIPTBP2_1) as usize].miptbp2 = v,
            TEXA => self.env.texa = Texa(v),
            FOGCOL => self.env.fogcol = (v & 0xff_ffff) as u32,
            TEXFLUSH => {}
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
            BITBLTBUF => self.env.bitbltbuf = BitBltBuf(v),
            TRXPOS => self.env.trxpos = TrxPos(v),
            TRXREG => self.env.trxreg = TrxReg(v),
            TRXDIR => {
                self.env.trxdir = v & 3;
                self.start_transfer();
            }
            HWREG => self.image_data(&v.to_le_bytes()),
            _ => {}
        }
    }

    // ---- transfers --------------------------------------------------------

    fn start_transfer(&mut self) {
        let b = self.env.bitbltbuf;
        let p = self.env.trxpos;
        let r = self.env.trxreg;
        self.pending_settle = None;
        self.lazy_buf = None;
        self.lazy_last = None;
        // Reads and local copies see memory as the GS would.
        if matches!(self.env.trxdir, 1 | 2) {
            self.flush_mem_why("read-back or local copy");
        }
        if matches!(self.env.trxdir, 0 | 2) {
            let pages = LocalMemory::pages_covered(
                b.dpsm(),
                b.dbp(),
                b.dbw().max(1),
                p.dsax(),
                p.dsay(),
                r.rrw(),
                r.rrh(),
            );
            if self.env.trxdir == 0 {
                // An upload settles when its data comes and is about to
                // change memory (`feed_transfer`): one that repeats what
                // memory holds changes nothing.
                self.pending_settle = Some(pages);
            } else {
                self.settle_pages(&pages);
            }
        }
        self.store.cancel();
        match self.env.trxdir {
            0 => {
                self.store.begin(b.dbp(), b.dbw(), b.dpsm(), p.dsax(), p.dsay(), r.rrw(), r.rrh(), &self.mem);
                self.transfer = Transfer::start(
                    b.dbp(),
                    b.dbw(),
                    b.dpsm(),
                    p.dsax(),
                    p.dsay(),
                    r.rrw(),
                    r.rrh(),
                );
                // (Not depth formats: their swapped block order can reach
                // the page before an unaligned base, which `pages_covered`
                // does not list.)
                let colour = !matches!(b.dpsm(), psm::Z32 | psm::Z24 | psm::Z16 | psm::Z16S);
                if self.lazy_mem && colour && self.transfer.active {
                    self.lazy_buf = Some(Vec::with_capacity(self.transfer_need()));
                }
            }
            1 => {
                self.commands.push(Command::MemRead(MemRect {
                    bp: b.sbp(),
                    bw: b.sbw(),
                    psm: b.spsm(),
                    x: p.ssax(),
                    y: p.ssay(),
                    w: r.rrw(),
                    h: r.rrh(),
                }));
            }
            2 => {
                local_copy(
                    &mut self.mem,
                    b.spsm(),
                    b.sbp(),
                    b.sbw(),
                    p.ssax(),
                    p.ssay(),
                    b.dpsm(),
                    b.dbp(),
                    b.dbw(),
                    p.dsax(),
                    p.dsay(),
                    r.rrw(),
                    r.rrh(),
                    p.dir(),
                );
                let rect = MemRect {
                    bp: b.dbp(),
                    bw: b.dbw(),
                    psm: b.dpsm(),
                    x: p.dsax(),
                    y: p.dsay(),
                    w: r.rrw(),
                    h: r.rrh(),
                };
                self.emit_mem_write(rect);
            }
            _ => {}
        }
    }

    /// IMAGE-mode data (or `HWREG` writes) for the current transfer.
    pub fn image_data(&mut self, data: &[u8]) {
        if !self.transfer.active {
            return;
        }
        self.upload_bytes += data.len() as u64;
        let t0 = self.prof.is_some().then(std::time::Instant::now);
        self.store.data(data);
        if self.lazy_buf.is_some() {
            self.feed_lazy(data);
        } else {
            self.feed_transfer(data);
        }
        if let (Some(t0), Some(p)) = (t0, self.prof.as_mut()) {
            p[1] += t0.elapsed().as_nanos() as u64;
        }
        if !self.transfer.active {
            self.store.end(&self.mem);
            let t = self.transfer;
            let rect = MemRect {
                bp: t.dbp,
                bw: t.dbw,
                psm: t.dpsm,
                x: t.x0,
                y: t.y0,
                w: t.w,
                h: t.h,
            };
            self.emit_mem_write(rect);
        }
    }

    /// Bytes of data the current transfer takes.
    fn transfer_need(&self) -> usize {
        let t = self.transfer;
        (u64::from(t.w) * u64::from(t.h) * u64::from(psm::transfer_bpp(t.dpsm))).div_ceil(8) as usize
    }

    /// Lazy mode: collects the upload's data; once it is all there, the
    /// pages it covers are marked written (unless it repeats an upload
    /// memory already holds) and the data waits for [`Gs::flush_mem`].
    fn feed_lazy(&mut self, data: &[u8]) {
        let need = self.transfer_need();
        let Some(buf) = self.lazy_buf.as_mut() else { return };
        let take = data.len().min(need - buf.len());
        buf.extend_from_slice(&data[..take]);
        if buf.len() < need {
            return;
        }
        let buf = Arc::new(self.lazy_buf.take().unwrap_or_default());
        self.lazy_last = Some(buf.clone());
        let start = self.transfer;
        self.transfer.active = false;
        let t = start;
        let key = {
            let mut a: u64 = 0x9e37_79b9_7f4a_7c15 ^ (u64::from(t.dbp) | u64::from(t.dbw) << 16 | u64::from(t.dpsm) << 32);
            let mut b: u64 = 0xc2b2_ae3d_27d4_eb4f ^ (u64::from(t.x0) | u64::from(t.y0) << 16 | u64::from(t.w) << 32 | u64::from(t.h) << 48);
            for c in buf.chunks(8) {
                let mut w = [0u8; 8];
                w[..c.len()].copy_from_slice(c);
                let w = u64::from_le_bytes(w);
                a = (a ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31);
                b = (b.rotate_left(17) ^ w).wrapping_mul(0xff51_afd7_ed55_8ccd);
            }
            (a, b)
        };
        let whole = t.x0 + t.w <= 2048 && t.y0 + t.h <= 2048;
        if whole {
            if let Some((pages, _)) = self.upload_memo.get(&key) {
                if pages.iter().all(|&(p, g)| self.mem.page_gen(p) == g) {
                    self.pending_settle = None;
                    return;
                }
            }
        }
        if let Some(p) = self.pending_settle.take() {
            self.settle_pages(&p);
        }
        let pages = LocalMemory::pages_covered(t.dpsm, t.dbp, t.dbw.max(1), t.x0, t.y0, t.w, t.h);
        self.mem.touch_pages(&pages);
        self.lazy_stats[0] += 1;
        self.lazy_stats[1] += buf.len() as u64;
        // An older held upload to exactly the same rectangle is all
        // written over by this one.
        let same = |t: &Transfer| (t.dbp, t.dbw, t.dpsm, t.x0, t.y0, t.w, t.h) == (start.dbp, start.dbw, start.dpsm, start.x0, start.y0, start.w, start.h);
        if let Some(i) = self.lazy_pending.iter().position(|(t, _)| same(t)) {
            let (_, old) = self.lazy_pending.remove(i);
            self.lazy_pending_bytes -= old.len().min(self.lazy_pending_bytes);
        }
        self.lazy_pending_bytes += buf.len();
        self.lazy_pending.push((start, buf));
        // Backends read frame-buffer memory at the frame's end (a native
        // movie picture is refiltered from it, new targets are seeded from
        // it), whoever owns the upload: memory catches up then.
        if pages.iter().any(|&p| self.frame_pages[p % crate::mem::PAGES]) {
            self.mem_wanted = true;
        }
        if whole {
            if self.upload_memo.len() >= 4096 {
                self.upload_memo.clear();
            }
            let gens = pages.iter().map(|&p| (p, self.mem.page_gen(p))).collect();
            self.upload_memo.insert(key, (gens, self.transfer));
        }
        // Bounded: memory catches up now and then.
        if self.lazy_pending_bytes > 16 << 20 {
            self.flush_mem();
        }
    }

    /// Writes the uploads lazy mode held back into local memory, keeping
    /// the page generations they were given at upload time.
    pub fn flush_mem(&mut self) {
        self.flush_mem_why("");
    }

    /// Writes the held-back uploads up to the last one over `pages` (the
    /// rest stay held: none of them is over those pages, and they come
    /// after everything written, so order is kept).
    fn flush_mem_rect(&mut self, p: u8, bp: u32, bw: u32, x: u32, y: u32, w: u32, h: u32, why: &str) {
        if self.lazy_pending.is_empty() {
            return;
        }
        let want = crate::mem::blocks_covered(p, bp, bw, x, y, w, h);
        let over = |t: &Transfer| {
            crate::mem::blocks_covered(t.dpsm, t.dbp, t.dbw, t.x0, t.y0, t.w, t.h)
                .iter()
                .any(|b| want.binary_search(b).is_ok())
        };
        let Some(last) = self.lazy_pending.iter().rposition(|(t, _)| over(t)) else { return };
        if last + 1 == self.lazy_pending.len() {
            self.flush_mem_why(why);
            return;
        }
        let rest = self.lazy_pending.split_off(last + 1);
        self.flush_mem_why(why);
        self.lazy_pending_bytes = rest.iter().map(|(_, d)| d.len()).sum();
        self.lazy_pending = rest;
    }


    fn flush_mem_why(&mut self, why: &str) {
        if self.lazy_pending.is_empty() {
            return;
        }
        if lazy_why() {
            let (t, _) = &self.lazy_pending[self.lazy_pending.len() - 1];
            eprintln!("gs lazy flush ({why}): {} uploads, last dbp {:#x} psm {:#x} {}x{} frame page {}", self.lazy_pending.len(), t.dbp, t.dpsm, t.w, t.h,
                LocalMemory::pages_covered(t.dpsm, t.dbp, t.dbw.max(1), t.x0, t.y0, t.w, t.h).iter().any(|&p| self.frame_pages[p % crate::mem::PAGES]));
        }
        let gens = self.mem.gens().to_vec();
        for (start, data) in std::mem::take(&mut self.lazy_pending) {
            let mut t = start;
            t.feed(&mut self.mem, &data);
            self.lazy_stats[3] += 1;
        }
        self.mem.set_gens(&gens);
        self.lazy_pending_bytes = 0;
        self.lazy_stats[2] += 1;
    }

    /// Turns lazy uploads on or off (off writes what is held back).
    pub fn set_lazy_mem(&mut self, on: bool) {
        if !on {
            self.flush_mem();
        }
        self.lazy_mem = on;
    }

    /// Local memory's bytes with every held-back upload written in.
    pub fn mem_bytes_now(&self) -> std::borrow::Cow<'_, [u8]> {
        if self.lazy_pending.is_empty() {
            return std::borrow::Cow::Borrowed(&self.mem.bytes);
        }
        let mut m = self.mem.clone();
        for (start, data) in &self.lazy_pending {
            let mut t = *start;
            t.feed(&mut m, data);
        }
        std::borrow::Cow::Owned(m.bytes)
    }

    /// Writes the held-back uploads into frame-buffer pages (and any
    /// earlier held upload under them), for backends that read the frame
    /// buffer's memory: new render targets are seeded from it, movie
    /// pictures refiltered. Texture uploads stay held.
    pub fn flush_frame_pages(&mut self) {
        let fp = &self.frame_pages;
        let on_frame = |t: &Transfer| {
            LocalMemory::pages_covered(t.dpsm, t.dbp, t.dbw.max(1), t.x0, t.y0, t.w, t.h).iter().any(|&p| fp[p % crate::mem::PAGES])
        };
        let mut pick: Vec<bool> = self.lazy_pending.iter().map(|(t, _)| on_frame(t)).collect();
        if !pick.iter().any(|&b| b) {
            return;
        }
        if pick.iter().all(|&b| b) {
            self.flush_mem_why("frame pages");
            return;
        }
        // Earlier held uploads under a picked one go first (order kept).
        let blocks: Vec<Vec<u32>> = self
            .lazy_pending
            .iter()
            .map(|(t, _)| crate::mem::blocks_covered(t.dpsm, t.dbp, t.dbw, t.x0, t.y0, t.w, t.h))
            .collect();
        for i in (0..pick.len()).rev() {
            if !pick[i] {
                continue;
            }
            for j in 0..i {
                if !pick[j] && blocks[j].iter().any(|b| blocks[i].binary_search(b).is_ok()) {
                    pick[j] = true;
                }
            }
        }
        let gens = self.mem.gens().to_vec();
        let mut keep = Vec::new();
        for ((start, data), p) in std::mem::take(&mut self.lazy_pending).into_iter().zip(pick) {
            if p {
                let mut t = start;
                t.feed(&mut self.mem, &data);
                self.lazy_stats[3] += 1;
            } else {
                keep.push((start, data));
            }
        }
        self.mem.set_gens(&gens);
        self.lazy_pending_bytes = keep.iter().map(|(_, d)| d.len()).sum();
        self.lazy_pending = keep;
        self.lazy_stats[2] += 1;
    }

    /// Whether anything since the last call may read local memory
    /// (then [`Gs::flush_mem`] before handing memory on).
    pub fn take_mem_wanted(&mut self) -> bool {
        std::mem::take(&mut self.mem_wanted)
    }

    /// Uploads waiting for [`Gs::flush_mem`].
    pub fn mem_pending(&self) -> usize {
        self.lazy_pending.len()
    }

    fn settle_pages(&mut self, pages: &[usize]) {
        let t0 = self.prof.is_some().then(std::time::Instant::now);
        self.settle_textures(pages);
        if let (Some(t0), Some(p)) = (t0, self.prof.as_mut()) {
            p[0] += t0.elapsed().as_nanos() as u64;
        }
    }

    /// Feeds image data to the transfer. A whole upload that was done
    /// before with the same data to the same place, with nothing written
    /// to its pages since, is not written again: memory already holds
    /// exactly what it would write (the game re-uploads its textures every
    /// frame).
    fn feed_transfer(&mut self, data: &[u8]) {
        let t = self.transfer;
        let bits = u64::from(t.w) * u64::from(t.h) * u64::from(psm::transfer_bpp(t.dpsm));
        let need = bits.div_ceil(8) as usize;
        // (Not depth formats: their swapped block order can reach the page
        // before an unaligned base, which `pages_covered` does not list.)
        let colour = !matches!(t.dpsm, psm::Z32 | psm::Z24 | psm::Z16 | psm::Z16S);
        let whole = colour && t.fresh() && need >= 4096 && data.len() >= need && t.x0 + t.w <= 2048 && t.y0 + t.h <= 2048;
        if !whole {
            if let Some(p) = self.pending_settle.take() {
                self.settle_pages(&p);
            }
            self.transfer.feed(&mut self.mem, data);
            return;
        }
        let key = {
            let mut a: u64 = 0x9e37_79b9_7f4a_7c15 ^ (u64::from(t.dbp) | u64::from(t.dbw) << 16 | u64::from(t.dpsm) << 32);
            let mut b: u64 = 0xc2b2_ae3d_27d4_eb4f ^ (u64::from(t.x0) | u64::from(t.y0) << 16 | u64::from(t.w) << 32 | u64::from(t.h) << 48);
            for c in data[..need].chunks(8) {
                let mut w = [0u8; 8];
                w[..c.len()].copy_from_slice(c);
                let w = u64::from_le_bytes(w);
                a = (a ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31);
                b = (b.rotate_left(17) ^ w).wrapping_mul(0xff51_afd7_ed55_8ccd);
            }
            (a, b)
        };
        if let Some((pages, end)) = self.upload_memo.get(&key) {
            if pages.iter().all(|&(p, g)| self.mem.page_gen(p) == g) {
                self.transfer = *end;
                self.pending_settle = None;
                return;
            }
        }
        if let Some(p) = self.pending_settle.take() {
            self.settle_pages(&p);
        }
        self.transfer.feed(&mut self.mem, data);
        if self.upload_memo.len() >= 4096 {
            self.upload_memo.clear();
        }
        let pages = LocalMemory::pages_covered(t.dpsm, t.dbp, t.dbw.max(1), t.x0, t.y0, t.w, t.h)
            .into_iter()
            .map(|p| (p, self.mem.page_gen(p)))
            .collect();
        self.upload_memo.insert(key, (pages, self.transfer));
    }

    /// Restores a transfer interrupted mid-way (dump state).
    pub fn resume_transfer(&mut self, x: u32, y: u32) {
        if self.env.trxdir != 0 {
            return;
        }
        self.start_transfer();
        self.store.cancel();
        self.transfer.x = x;
        self.transfer.y = y;
        if y >= self.transfer.h {
            self.transfer.active = false;
        }
    }

    fn emit_mem_write(&mut self, rect: MemRect) {
        let t0 = self.prof.is_some().then(std::time::Instant::now);
        self.emit_mem_write_inner(rect);
        if let (Some(t0), Some(p)) = (t0, self.prof.as_mut()) {
            p[2] += t0.elapsed().as_nanos() as u64;
        }
    }

    fn emit_mem_write_inner(&mut self, rect: MemRect) {
        let lazy_data = self.lazy_last.take();
        let pixels = if !self.draws_enabled {
            // Data a native renderer item owns (draws off): the item draws
            // the picture, not this transfer.
            None
        } else if let Some(data) = lazy_data.filter(|_| matches!(rect.psm, psm::CT32 | psm::CT24 | psm::CT16 | psm::CT16S) && rect.w > 0 && rect.h > 0)
            .filter(|_| LocalMemory::pages_covered(rect.psm, rect.bp, rect.bw.max(1), rect.x, rect.y, rect.w, rect.h).iter().any(|&p| self.frame_pages[p % crate::mem::PAGES]))
        {
            // A lazy upload: its pixels from its own data, in transfer
            // order (what memory will hold there). Backends may read the
            // frame buffer's memory at the frame's end (new targets, movie
            // refiltering): memory catches up then.
            self.mem_wanted = true;
            let bpp = psm::transfer_bpp(rect.psm) as usize / 8;
            let n = (rect.w * rect.h) as usize;
            let mut px = Vec::with_capacity(n);
            for i in 0..n {
                let b = &data[(i * bpp).min(data.len())..((i + 1) * bpp).min(data.len())];
                let mut w = [0u8; 4];
                w[..b.len()].copy_from_slice(b);
                px.push(tex::fb_to_rgba(rect.psm, u32::from_le_bytes(w)));
            }
            Some(Arc::new(px))
        } else if matches!(rect.psm, psm::CT32 | psm::CT24 | psm::CT16 | psm::CT16S)
            && rect.w > 0
            && rect.h > 0
            && LocalMemory::pages_covered(rect.psm, rect.bp, rect.bw.max(1), rect.x, rect.y, rect.w, rect.h)
                .iter()
                .any(|&p| self.frame_pages[p % crate::mem::PAGES])
        {
            self.flush_mem_why("upload to frame pages");
            let mut px = Vec::with_capacity((rect.w * rect.h) as usize);
            for y in 0..rect.h {
                for x in 0..rect.w {
                    let raw = self.mem.read_pixel(
                        rect.psm,
                        rect.bp,
                        rect.bw,
                        (rect.x + x) % 2048,
                        (rect.y + y) % 2048,
                    );
                    px.push(tex::fb_to_rgba(rect.psm, raw));
                }
            }
            Some(Arc::new(px))
        } else {
            None
        };
        self.commands.push(Command::MemWrite { rect, pixels });
    }

    // ---- CLUT -------------------------------------------------------------

    fn clut_load(&mut self, t: Tex0) {
        self.clut_from.write(t);
        if !psm::is_palettized(t.psm()) {
            return;
        }
        let load = match t.cld() {
            1 => true,
            2 => {
                self.cbp0 = t.cbp();
                true
            }
            3 => {
                self.cbp1 = t.cbp();
                true
            }
            4 => {
                let l = self.cbp0 != t.cbp();
                self.cbp0 = t.cbp();
                l
            }
            5 => {
                let l = self.cbp1 != t.cbp();
                self.cbp1 = t.cbp();
                l
            }
            _ => false,
        };
        if !load {
            return;
        }
        // CBP, CPSM, CSM, CSA; the palette's width (T8 or T4); TEXCLUT for
        // CSM2; memory as it is.
        let lkey = (t.0 >> 37 & 0xff_ffff, t.psm(), if t.csm() == 1 { self.env.texclut.0 } else { 0 }, self.mem.write_count());
        if self.last_clut_load == Some((lkey, self.clut_gen)) {
            return;
        }
        let eight = matches!(t.psm(), psm::T8 | psm::T8H);
        let n = if eight { 256 } else { 16 };
        let cpsm = if t.cpsm() == psm::CT32 || t.cpsm() == psm::CT24 {
            psm::CT32
        } else {
            t.cpsm()
        };
        // The palette's rectangle, read from the texture store's copy when
        // it holds it.
        let rpsm = if t.csm() == 1 { psm::CT16 } else { cpsm };
        let (sx, sy, sw, sh, sbw) = if t.csm() == 0 {
            if eight {
                (0, 0, 16, 16, 1)
            } else {
                (0, 0, 8, 2, 1)
            }
        } else {
            let c = self.env.texclut;
            (c.cou() * 16, c.cov(), n, 1, c.cbw().max(1))
        };
        let src = self.store.find(rpsm, t.cbp(), sbw, sx, sy, sw, sh, &self.mem);
        if src.is_none() {
            self.flush_mem_rect(rpsm, t.cbp(), sbw, sx, sy, sw, sh, "palette not in store");
            self.mem_wanted = true;
        }
        crate::store::count_clut(src.is_some());
        if src.is_none() && crate::store::logging() && crate::store::stats().clut_fallback <= 100 {
            eprintln!("tex-store: palette from GS memory: cbp {:#x} cpsm {:#x} csm {} psm {:#x} frame page {}", t.cbp(), t.cpsm(), t.csm(), t.psm(),
                LocalMemory::pages_covered(rpsm, t.cbp(), sbw, sx, sy, sw, sh).iter().any(|&p| self.frame_pages[p % crate::mem::PAGES]));
        }
        let mut changed = false;
        for i in 0..n {
            let (x, y, bw) = if t.csm() == 0 {
                if eight {
                    // CSM1 stores T8 palettes with index bits 3 and 4 swapped.
                    let j = (i & 0xe7) | ((i & 0x08) << 1) | ((i & 0x10) >> 1);
                    (j % 16, j / 16, 1)
                } else {
                    (i % 8, i / 8, 1)
                }
            } else {
                let c = self.env.texclut;
                (c.cou() * 16 + i, c.cov(), c.cbw().max(1))
            };
            let v = match &src {
                Some(s) => s.read(x, y),
                None => self.mem.read_pixel(rpsm, t.cbp(), bw, x, y),
            };
            if cpsm == psm::CT32 && t.csm() == 0 {
                let off = if eight { 0 } else { (t.csa() & 15) * 16 };
                let k = (off + i) as usize & 255;
                changed |= self.clut[k] != v as u16 || self.clut[k + 256] != (v >> 16) as u16;
                self.clut[k] = v as u16;
                self.clut[k + 256] = (v >> 16) as u16;
            } else {
                let off = if eight { 0 } else { t.csa() * 16 };
                changed |= self.clut[(off + i) as usize & 511] != v as u16;
                self.clut[(off + i) as usize & 511] = v as u16;
            }
        }
        // A load of the colours the buffer already holds changes nothing
        // (`clut_gen` keys the texture memos).
        if changed {
            self.clut_serial += 1;
            self.clut_gen = self.clut_serial;
        }
        self.last_clut_load = Some((lkey, self.clut_gen));
    }

    /// `texture_and_palette` for a mark's texture, memoised.
    #[allow(clippy::type_complexity)]
    fn mark_texture(&mut self, c: &Context) -> (Option<Arc<TexRef>>, u64, Option<Arc<[u32; 256]>>) {
        let key = (c.tex0.0, self.env.texa.0, self.clut_gen, self.mem.write_count());
        if let Some(v) = self.mark_tex.get(&key) {
            return v.clone();
        }
        let v = self.texture_and_palette(c, true);
        if self.mark_tex.len() >= 4096 {
            self.mark_tex.clear();
        self.last_clut_load = None;
        }
        self.mark_tex.insert(key, v.clone());
        v
    }

    /// The texture and palette a primitive with context `c` draws with.
    #[allow(clippy::type_complexity)]
    fn texture_and_palette(
        &mut self,
        c: &Context,
        tme: bool,
    ) -> (Option<Arc<TexRef>>, u64, Option<Arc<[u32; 256]>>) {
        let (texture, clut_hash) = if tme {
            let (t, h) = self.texture_for(c.tex0, self.env.texa);
            (Some(t), h)
        } else {
            (None, 0)
        };
        let palette = if tme && psm::is_palettized(c.tex0.psm()) {
            let raw = self.current_palette(c.tex0);
            let mut pal = [0u32; 256];
            for (o, &v) in pal.iter_mut().zip(raw.iter()) {
                *o = if c.tex0.cpsm() == psm::CT32 || c.tex0.cpsm() == psm::CT24 {
                    v
                } else {
                    tex::expand16(v, self.env.texa)
                };
            }
            Some(Arc::new(pal))
        } else {
            None
        };
        (texture, clut_hash, palette)
    }

    fn current_palette(&self, t: Tex0) -> [u32; 256] {
        let eight = matches!(t.psm(), psm::T8 | psm::T8H);
        let mut pal = [0u32; 256];
        let n = if eight { 256 } else { 16 };
        for (i, slot) in pal.iter_mut().enumerate().take(n) {
            *slot = if t.cpsm() == psm::CT32 || t.cpsm() == psm::CT24 {
                let off = if eight {
                    0
                } else {
                    (t.csa() as usize & 15) * 16
                };
                let k = (off + i) & 255;
                self.clut[k] as u32 | (self.clut[k + 256] as u32) << 16
            } else {
                let off = if eight { 0 } else { t.csa() as usize * 16 };
                self.clut[(off + i) & 511] as u32
            };
        }
        pal
    }

    fn texture_for(&mut self, t: Tex0, texa: Texa) -> (Arc<TexRef>, u64) {
        let pal = if psm::is_palettized(t.psm()) {
            Some(self.current_palette(t))
        } else {
            None
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        // Fields that change the decoded texels.
        (t.tbp0(), t.tbw(), t.psm(), t.tw(), t.th()).hash(&mut h);
        if pal.is_some() || matches!(t.psm(), psm::CT24 | psm::CT16 | psm::CT16S) {
            (t.cpsm(), texa.0).hash(&mut h);
        }
        let clut_hash = if let Some(p) = &pal {
            let mut ch = std::collections::hash_map::DefaultHasher::new();
            p.hash(&mut ch);
            ch.finish()
        } else {
            0
        };
        clut_hash.hash(&mut h);
        let pages = LocalMemory::pages_covered(
            t.psm(),
            t.tbp0(),
            t.tbw().max(1),
            0,
            0,
            t.width(),
            t.height(),
        );
        for &page in &pages {
            (page, self.mem.page_gen(page)).hash(&mut h);
        }
        let key = h.finish();
        if let Some(tx) = self.tex_cache.get(&key) {
            let tx = tx.clone();
            self.list_lazy(&tx);
            return (tx, clut_hash);
        }
        // Bounded by count and by decoded size (a texture rewritten every
        // frame leaves its old entries behind until the cache is cleared).
        if self.tex_cache.len() > 1024 || self.tex_cache_bytes > TEX_CACHE_BYTES {
            self.tex_dying.extend(self.tex_cache.drain().map(|(_, t)| t));
            self.tex_cache_bytes = 0;
        }
        // A few freed with each one added, so they never pile up.
        self.tex_dying.truncate(self.tex_dying.len().saturating_sub(4));
        self.decodes += 1;
        let src = self.store.find(t.psm(), t.tbp0(), t.tbw(), 0, 0, t.width(), t.height(), &self.mem);
        // Decoded when a backend first asks (see `TexRef`).
        let target = src.is_none() && pages.iter().any(|&p| self.frame_pages[p % crate::mem::PAGES]);
        // Decoded from memory: it must hold every upload over it (not a
        // render target: backends sample their own picture of it).
        if src.is_none() && !target {
            self.flush_mem_rect(t.psm(), t.tbp0(), t.tbw(), 0, 0, t.width(), t.height(), "texture not in store");
            self.mem_wanted = true;
        }
        let mut tx = TexRef::new(t, texa, pal, pages, src);
        tx.target = target;
        let tx = Arc::new(tx);
        if crate::store::checking() {
            tx.check_against(&self.mem);
        }
        self.tex_cache_bytes += (t.width() * t.height()) as usize * 4;
        self.tex_cache.insert(key, tx.clone());
        self.list_lazy(&tx);
        (tx, clut_hash)
    }

    /// Before memory in `pages` changes: decodes every texture a draw not
    /// yet handed to a backend still holds over those pages, so it keeps
    /// the texels it was issued with. Ones nobody holds any more are
    /// dropped (their cache key names the old page generations, so they
    /// could never be found again).
    fn settle_textures(&mut self, pages: &[usize]) {
        let mut hit = [0u64; crate::mem::PAGES / 64];
        for &p in pages {
            hit[(p % crate::mem::PAGES) / 64] |= 1 << (p % 64);
        }
        let touches = |t: &TexRef| {
            t.pages
                .iter()
                .any(|&p| hit[(p % crate::mem::PAGES) / 64] >> (p % 64) & 1 != 0)
        };
        self.last_tex = None;
        self.mark_tex.clear();
        self.last_clut_load = None;
        let mut freed = 0;
        self.tex_cache.retain(|_, t| {
            let stale = !t.is_decoded() && touches(t);
            if stale {
                freed += (t.width * t.height) as usize * 4;
            }
            !stale
        });
        self.tex_cache_bytes -= freed.min(self.tex_cache_bytes);
        let mem = &self.mem;
        // A render target is sampled from the renderer's own picture of
        // it: with uploads kept off memory (native items), its texels are
        // not read out of GS memory before the write (`SOR_TARGET_SETTLE=1`:
        // they are, as before).
        let skip_targets = self.lazy_mem && !target_settle();
        self.lazy.retain(|w| {
            let Some(t) = w.upgrade() else { return false };
            if t.is_decoded() {
                return false;
            }
            if !touches(&t) {
                return true;
            }
            if skip_targets && t.target {
                return false;
            }
            // Held elsewhere than here: by a draw a backend has yet to see,
            // or by the cache (memory it reads is unchanged).
            if Arc::strong_count(&t) > 1 {
                t.get(mem);
            }
            false
        });
    }

    fn list_lazy(&mut self, t: &Arc<TexRef>) {
        use std::sync::atomic::Ordering::Relaxed;
        if !t.is_decoded() && t.listed.swap(self.lazy_epoch, Relaxed) != self.lazy_epoch {
            self.lazy.push(Arc::downgrade(t));
        }
    }

    /// Stops looking after the textures of draws already taken: whoever
    /// took them now decodes them from a copy of memory made at the same
    /// point (see `sor-gfx`'s pipeline). Textures drawn with again later
    /// are looked after again from then on.
    pub fn detach_textures(&mut self) {
        self.lazy.clear();
        self.lazy_epoch += 1;
        self.last_tex = None;
        self.mark_tex.clear();
        self.last_clut_load = None;
    }

    /// Decodes every texture still waiting (before memory is replaced).
    pub fn settle_all_textures(&mut self) {
        let mem = &self.mem;
        for t in self.lazy.drain(..).filter_map(|w| w.upgrade()) {
            t.get(mem);
        }
    }

    // ---- vertices and primitives -----------------------------------------

    fn vertex(&mut self, x: u32, y: u32, z: u32, kick: bool) {
        let a = self.attrs();
        let c = self.env.ctx[a.ctxt()];
        let ox = c.xyoffset.ofx() as i32;
        let mut oy = c.xyoffset.ofy() as i32;
        if self.stable_fields && self.priv_regs.interlaced() {
            // Whole lines only: drops the per-field half-line (8/16) shift.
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
            PrimType::Point | PrimType::Line | PrimType::Triangle | PrimType::Sprite => {
                self.queue.clear()
            }
            PrimType::LineStrip => {
                self.queue.remove(0);
            }
            PrimType::TriangleStrip | PrimType::TriangleFan => {
                self.queue.remove(0);
            }
            PrimType::Invalid => {}
        }
    }

    /// Native renderer, skimmed data (see `skim`): a primitive tag
    /// stands for primitives the whole call would have drawn, so note what
    /// they would have (their target pages, texture and context), as a
    /// suppressed primitive does.
    pub(crate) fn gif_tag_start(&mut self, tag: &crate::gif::GifTag) {
        if !self.skim || self.draws_enabled || tag.flg != crate::gif::Flg::Packed {
            return;
        }
        // XYZF2, XYZ2, XYZF3, XYZ3 in the register list: the tag carries
        // vertices.
        if !(0..tag.nreg).any(|i| matches!(tag.reg(i), 0x4 | 0x5 | 0xc | 0xd)) {
            return;
        }
        let a = self.attrs();
        if self.env.prim.prim() == PrimType::Invalid {
            return;
        }
        if let Some((state, texture, palette)) = self.prim_setup(a) {
            self.suppressed_prim(&state, texture, palette);
        }
    }

    /// The state a primitive with attributes `a` draws with, and its
    /// texture (`None` for a setup no GS uses: the primitive is dropped).
    /// Marks the target's pages as frame buffer.
    #[allow(clippy::type_complexity)]
    fn prim_setup(&mut self, a: Prim) -> Option<(DrawState, Option<Arc<TexRef>>, Option<Arc<[u32; 256]>>)> {
        let ci = a.ctxt();
        let c = self.env.ctx[ci];
        let tme = a.tme();
        // Register values no real GS setup uses (a bad pixel format or
        // buffer width): data that is not a GIF stream, such as a packet
        // read out of step. Drawing it would make frame buffers and decode
        // textures out of noise.
        if !valid_setup(&c, tme) {
            return None;
        }
        if self.frame_marked != (c.frame.0, c.scissor.0) {
            self.frame_marked = (c.frame.0, c.scissor.0);
            let fb16 = matches!(c.frame.psm(), psm::CT16 | psm::CT16S | psm::Z16 | psm::Z16S);
            let ph = if fb16 { 64 } else { 32 };
            // Renderers keep at least 512 lines per buffer (sor-render's
            // targets), so uploads there still reach them.
            let rows = (c.scissor.y1() + 1).max(512).div_ceil(ph);
            let n = (c.frame.fbw().max(1) * rows) as usize;
            for k in 0..n {
                self.frame_pages[(c.frame.fbp() as usize + k) % crate::mem::PAGES] = true;
            }
        }
        let key = (c.tex0.0, self.env.texa.0, self.clut_gen, self.mem.write_count());
        let cached = match &self.last_tex {
            Some((k, t, h, p)) if tme && *k == key => Some((t.clone(), *h, p.clone())),
            _ => None,
        };
        let (texture, clut_hash, palette) = if let Some((t, h, p)) = cached {
            (Some(t), h, p)
        } else {
            let t0 = self.prof.is_some().then(std::time::Instant::now);
            let (texture, clut_hash, palette) = self.texture_and_palette(&c, tme);
            if let (Some(t0), Some(p)) = (t0, self.prof.as_mut()) {
                p[3] += t0.elapsed().as_nanos() as u64;
            }
            if let Some(t) = &texture {
                self.last_tex = Some((key, t.clone(), clut_hash, palette.clone()));
            }
            (texture, clut_hash, palette)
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
        Some((state, texture, palette))
    }

    fn emit(&mut self, pt: PrimType, a: Prim, v: &[QVert]) {
        let Some((state, texture, palette)) = self.prim_setup(a) else {
            self.dropped += 1;
            self.invalid += 1;
            return;
        };
        if !self.draws_enabled {
            self.suppressed += 1;
            self.suppressed_prim(&state, texture, palette);
            return;
        }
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
                // Sprites are never perspective: divide once per corner.
                let (s0, t0, s1, t1) = if a.fst() {
                    (a0.s, a0.t, b0.s, b0.t)
                } else {
                    let q0 = if a0.q == 0.0 { 1.0 } else { a0.q };
                    let q1 = if b0.q == 0.0 { 1.0 } else { b0.q };
                    (a0.s / q0, a0.t / q0, b0.s / q1, b0.t / q1)
                };
                let corner = |x: f32, y: f32, s: f32, t: f32| Vertex {
                    x,
                    y,
                    z: b0.z,
                    rgba: b0.rgba,
                    s,
                    t,
                    q: 1.0,
                    fog: b0.fog,
                };
                let p00 = corner(a0.x, a0.y, s0, t0);
                let p10 = corner(b0.x, a0.y, s1, t0);
                let p01 = corner(a0.x, b0.y, s0, t1);
                let p11 = corner(b0.x, b0.y, s1, t1);
                (DrawKind::Sprites, vec![p00, p10, p01, p10, p11, p01])
            }
            PrimType::Line | PrimType::LineStrip => {
                let (p, q) = (mk(&v[0]), mk(&v[1]));
                let dx = q.x - p.x;
                let dy = q.y - p.y;
                let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                let (nx, ny) = (-dy / len * 0.5, dx / len * 0.5);
                let off = |w: Vertex, sx: f32| Vertex {
                    x: w.x + nx * sx,
                    y: w.y + ny * sx,
                    ..w
                };
                let (a1, a2, b1, b2) = (off(p, 1.0), off(p, -1.0), off(q, 1.0), off(q, -1.0));
                (DrawKind::Lines, vec![a1, b1, a2, b1, b2, a2])
            }
            PrimType::Point => {
                let p = mk(&v[0]);
                let at = |x: f32, y: f32| Vertex { x, y, ..p };
                let (x0, y0, x1, y1) = (p.x, p.y, p.x + 1.0, p.y + 1.0);
                (
                    DrawKind::Points,
                    vec![
                        at(x0, y0),
                        at(x1, y0),
                        at(x0, y1),
                        at(x1, y0),
                        at(x1, y1),
                        at(x0, y1),
                    ],
                )
            }
            PrimType::Invalid => return,
        };
        // Merge with the previous draw when nothing changed.
        if let Some(Command::Draw(d)) = self.commands.last_mut() {
            let same_tex = match (&d.texture, &texture) {
                (Some(x), Some(y)) => Arc::ptr_eq(x, y) || x == y,
                (None, None) => true,
                _ => false,
            };
            if d.state == state && d.kind == kind && same_tex && d.path == self.cur_path {
                d.vertices.extend_from_slice(&out);
                return;
            }
        }
        self.draws_made += 1;
        self.commands.push(Command::Draw(Draw {
            state,
            vertices: out,
            kind,
            texture,
            palette,
            path: self.cur_path,
        }));
    }

    /// Where a native item's VU1 program would have run, had its data not
    /// skipped VU1 (`sor_native::declared`): the item takes the target, depth
    /// buffer and texture the register-only packets before it set, as it
    /// would from the primitives the program would have sent.
    /// A native item that named its textures (`sor_native::declared`):
    /// resolves them here, at its mark, from the registers as they stand
    /// and the palettes in memory, so none of the item's own packets need
    /// to reach the GS model. Call right after [`Gs::mark_native`]. The
    /// CLUT buffer is left as it was (palettes are loaded aside).
    pub fn resolve_declared(&mut self, tex0s: &[u64], own_sampler: bool, env_tex: bool, regs: &[(bool, u8, u64, u64)], regs_before: Option<usize>) {
        let Some(i) = self.native_at else { return };
        let c0 = self.env.ctx[0];
        let (texa, fogcol, path) = (self.env.texa, self.env.fogcol, self.cur_path);
        if let Some(Command::Native { ctx, .. }) = self.commands.get_mut(i) {
            ctx.frame = c0.frame;
            ctx.zbuf = c0.zbuf;
            ctx.scissor = c0.scissor;
            ctx.texa = texa;
            ctx.fogcol = fogcol;
            ctx.path = path;
            ctx.own_state = own_sampler;
        }
        self.native_fresh = false;
        // The textures the context names at the mark, with the palette
        // buffer as it is (2D lists draw with them until they write TEX0).
        if env_tex {
            for k in 0..2 {
                let c = self.env.ctx[k];
                if c.tex0.0 == 0 || !valid_setup(&c, true) {
                    continue;
                }
                let (texture, clut_hash, palette) = self.mark_texture(&c);
                if let (Some(Command::Native { ctx, .. }), Some(tx)) = (self.commands.get_mut(i), texture) {
                    let clut_from = self.clut_from.of(c.tex0);
                    if !ctx.textures.iter().any(|n| n.tex0 == c.tex0 && n.clut_hash == clut_hash) {
                        ctx.textures.push(crate::draw::NativeTex { tex0: c.tex0, tex1: c.tex1, clamp: c.clamp, clut_hash, texture: tx, palette, clut_from });
                    }
                }
            }
        }
        // A 2D list's register writes, in order: the context leaves the
        // list as the GS would, each TEX0 write resolving its texture.
        let mut target = None;
        for (n, &(packed, reg, lo, hi)) in regs.iter().enumerate() {
            if regs_before == Some(n) {
                target = Some(self.env.ctx[0]);
            }
            let mut q = [0u8; 16];
            q[..8].copy_from_slice(&lo.to_le_bytes());
            q[8..].copy_from_slice(&hi.to_le_bytes());
            if packed {
                self.write_packed(reg, &q);
            } else {
                self.write_reg(reg, lo);
            }
            let r = if packed && reg == 0xe { (hi & 0xff) as u8 } else { reg };
            if r == 0x06 || r == 0x07 {
                let c = self.env.ctx[(r - 0x06) as usize];
                if !valid_setup(&c, true) {
                    continue;
                }
                let (texture, clut_hash, palette) = self.mark_texture(&c);
                if let (Some(Command::Native { ctx, .. }), Some(tx)) = (self.commands.get_mut(i), texture) {
                    let clut_from = self.clut_from.of(c.tex0);
                    if !ctx.textures.iter().any(|n| n.tex0 == c.tex0 && n.clut_hash == clut_hash) {
                        ctx.textures.push(crate::draw::NativeTex { tex0: c.tex0, tex1: c.tex1, clamp: c.clamp, clut_hash, texture: tx, palette, clut_from });
                    }
                }
            }
        }
        // Frame clear/copy packets set their own target: the item draws
        // into the context as it is at their sprite.
        if regs_before.is_some() {
            let c = target.unwrap_or(self.env.ctx[0]);
            if let Some(Command::Native { ctx, .. }) = self.commands.get_mut(i) {
                ctx.frame = c.frame;
                ctx.zbuf = c.zbuf;
                ctx.scissor = c.scissor;
            }
        }
        let saved = (self.clut, self.cbp0, self.cbp1, self.clut_gen, self.clut_from.clone());
        for &t in tex0s {
            let mut c = c0;
            // Levels and characters: CLD 1, load the palette this texture
            // names (as each part's TEX0 write loads its own). 2D lists:
            // their TEX0 writes in order with their own CLD, as the GS
            // takes them (the buffer then stays as the list leaves it).
            let tex0 = if env_tex { Tex0(t) } else { Tex0((t & !(7u64 << 61)) | (1u64 << 61)) };
            c.tex0 = tex0;
            if !valid_setup(&c, true) {
                continue;
            }
            self.clut_load(tex0);
            let (texture, clut_hash, palette) = self.mark_texture(&c);
            if let (Some(Command::Native { ctx, .. }), Some(tx)) = (self.commands.get_mut(i), texture) {
                let clut_from = self.clut_from.of(tex0);
                if !ctx.textures.iter().any(|n| n.tex0 == Tex0(t) && n.clut_hash == clut_hash) {
                    ctx.textures.push(crate::draw::NativeTex { tex0: Tex0(t), tex1: c.tex1, clamp: c.clamp, clut_hash, texture: tx, palette, clut_from });
                }
            }
        }
        if !env_tex {
            (self.clut, self.cbp0, self.cbp1, self.clut_gen, self.clut_from) = saved;
        }
    }

    pub fn virtual_kick(&mut self) {
        let Some(i) = self.native_at else { return };
        let a = if self.env.prmodecont { self.env.prim } else { Prim((self.env.prim.0 & 7) | (self.env.prmode.0 & !7)) };
        let c = self.env.ctx[a.ctxt()];
        let (texa, fogcol, path) = (self.env.texa, self.env.fogcol, self.cur_path);
        if self.native_fresh {
            if let Some(Command::Native { ctx, .. }) = self.commands.get_mut(i) {
                ctx.frame = c.frame;
                ctx.zbuf = c.zbuf;
                ctx.scissor = c.scissor;
                ctx.texa = texa;
                ctx.fogcol = fogcol;
                ctx.path = path;
            }
            self.native_fresh = false;
        }
        if !a.tme() || !valid_setup(&c, true) {
            return;
        }
        // The calls of one item mostly share a texture: nothing to do when
        // neither it nor memory nor the CLUT changed since the last one.
        let key = (i, c.tex0.0, c.tex1.0, c.clamp.0, texa.0, self.clut_gen, self.upload_bytes);
        if self.last_virtual == Some(key) {
            return;
        }
        self.last_virtual = Some(key);
        let (texture, clut_hash, palette) = self.texture_and_palette(&c, true);
        if let (Some(Command::Native { ctx, .. }), Some(t)) = (self.commands.get_mut(i), texture) {
            if !ctx.textures.iter().any(|n| n.tex0 == c.tex0 && n.clut_hash == clut_hash) {
                ctx.textures.push(crate::draw::NativeTex {
                    tex0: c.tex0,
                    tex1: c.tex1,
                    clamp: c.clamp,
                    clut_hash,
                    texture: t,
                    palette,
                    clut_from: self.clut_from.of(c.tex0),
                });
            }
        }
    }

    /// A primitive not drawn because a native item replaces it.
    fn suppressed_prim(&mut self, state: &DrawState, texture: Option<Arc<TexRef>>, palette: Option<Arc<[u32; 256]>>) {
        {
            // The item drawn in these primitives' place samples what they
            // would have: keep their textures on its mark.
            // The replaced packets set their own target and depth state
            // (a model's first-trans packet writes FRAME, ZBUF, ...): the
            // item draws with what their first primitive used, not with
            // what the draw before the mark left, which may have had depth
            // writes off (things then showed through native trees and walls).
            if self.native_fresh {
                if let Some(Command::Native { ctx, .. }) = self.native_at.and_then(|i| self.commands.get_mut(i)) {
                    ctx.frame = state.frame;
                    ctx.zbuf = state.zbuf;
                    ctx.scissor = state.scissor;
                    ctx.texa = state.texa;
                    ctx.fogcol = state.fogcol;
                    ctx.path = self.cur_path;
                }
                self.native_fresh = false;
            }
            if let (Some(i), Some(t)) = (self.native_at, texture) {
                if let Some(Command::Native { ctx, .. }) = self.commands.get_mut(i) {
                    let seen = ctx.textures.iter().any(|n| {
                        n.tex0 == state.tex0 && n.clut_hash == state.clut_hash
                    });
                    if !seen {
                        ctx.textures.push(crate::draw::NativeTex {
                            tex0: state.tex0,
                            tex1: state.tex1,
                            clamp: state.clamp,
                            clut_hash: state.clut_hash,
                            texture: t,
                            palette,
                            clut_from: self.clut_from.of(state.tex0),
                        });
                    }
                }
            }
        }
    }
}

/// Whether a context's buffers and texture use formats and widths the GS
/// accepts.
fn valid_setup(c: &Context, tme: bool) -> bool {
    let fb_psm = matches!(
        c.frame.psm(),
        psm::CT32 | psm::CT24 | psm::CT16 | psm::CT16S | psm::Z32 | psm::Z24 | psm::Z16 | psm::Z16S
    );
    let fbw = c.frame.fbw();
    // Only checked when depth is written; a masked one is never touched.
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
    fb_psm && fbw <= 32 && z_psm && tex_ok
}

/// Decoded texture memory kept by the cache before it is cleared.
const TEX_CACHE_BYTES: usize = 256 << 20;

/// Fast hash of a decoded texture's size and texels.

#[cfg(test)]
mod tests {
    use super::*;

    fn qw(lo: u64, hi: u64) -> Vec<u8> {
        let mut v = lo.to_le_bytes().to_vec();
        v.extend_from_slice(&hi.to_le_bytes());
        v
    }

    #[test]
    fn packed_sprite_makes_two_triangles() {
        let mut gs = Gs::new();
        let mut pkt = Vec::new();
        // GIF tag: NLOOP=1, EOP, PRE, PRIM=sprite, PACKED, NREG=3: RGBAQ, XYZ2, XYZ2.
        let tag_lo = 1u64 | (1 << 15) | (1 << 46) | (6u64 << 47) | (3u64 << 60);
        let regs = 0x1 | (0x5 << 4) | (0x5 << 8);
        pkt.extend(qw(tag_lo, regs));
        pkt.extend(qw(0x0000_0040_0000_0080, 0x0000_0080_0000_0020)); // RGBA 80,40,20,80
        pkt.extend(qw((16u64 << 4) | ((8u64 << 4) << 32), 0)); // (16, 8)
        pkt.extend(qw((48u64 << 4) | ((40u64 << 4) << 32), 0)); // (48, 40)
        gs.feed_path(3, &pkt);
        let cmds = gs.take_commands();
        assert_eq!(cmds.len(), 1);
        let Command::Draw(d) = &cmds[0] else { panic!() };
        assert_eq!(d.kind, DrawKind::Sprites);
        assert_eq!(d.vertices.len(), 6);
        assert_eq!(d.vertices[0].x, 16.0);
        assert_eq!(d.vertices[4].y, 40.0);
        assert_eq!(d.vertices[0].rgba, [0x80, 0x40, 0x20, 0x80]);
    }

    #[test]
    fn image_transfer_lands_in_memory() {
        let mut gs = Gs::new();
        gs.write_reg(BITBLTBUF, 1u64 << 48);
        gs.write_reg(TRXPOS, 0);
        gs.write_reg(TRXREG, 4 | (1u64 << 32));
        gs.write_reg(TRXDIR, 0);
        // IMAGE tag, 1 qword = 4 CT32 pixels.
        let mut pkt = qw(1 | (1 << 15) | (2u64 << 58), 0);
        pkt.extend(qw(0x2222_2222_1111_1111, 0x4444_4444_3333_3333));
        gs.feed_path(3, &pkt);
        assert_eq!(gs.mem.read_pixel(psm::CT32, 0, 1, 2, 0), 0x3333_3333);
        assert!(matches!(
            gs.take_commands().last(),
            Some(Command::MemWrite { .. })
        ));
    }

    /// Uploads of several formats and sizes, split over chunks, some
    /// repeated: lazy mode must end with the same memory bytes, and its
    /// textures must read the same texels.
    #[test]
    fn lazy_uploads_match_memory_writes() {
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut ups = Vec::new();
        for i in 0..60u64 {
            let p = [psm::CT32, psm::CT16, psm::T8, psm::T4, psm::CT24][(rnd() % 5) as usize];
            let (w, h) = (8 << (rnd() % 4), 4 << (rnd() % 4));
            let bp = (rnd() % 64) as u32 * 32;
            let bytes = (w * h * u64::from(psm::transfer_bpp(p))).div_ceil(8);
            let qws = bytes.div_ceil(16);
            let data: Vec<u8> = (0..qws * 16).map(|_| rnd() as u8).collect();
            let repeat = i > 0 && rnd() % 4 == 0;
            if repeat {
                let last: &(u8, u64, u64, u32, Vec<u8>) = &ups[ups.len() - 1];
                ups.push(last.clone());
            } else {
                ups.push((p, w, h, bp, data));
            }
        }
        let run = |lazy: bool| {
            let mut gs = Gs::new();
            gs.set_lazy_mem(lazy);
            for (p, w, h, bp, data) in &ups {
                gs.write_reg(BITBLTBUF, (u64::from(*bp) << 32) | (4u64 << 48) | (u64::from(*p) << 56));
                gs.write_reg(TRXPOS, 0);
                gs.write_reg(TRXREG, w | (h << 32));
                gs.write_reg(TRXDIR, 0);
                // In two IMAGE packets when it is long enough.
                let qws = data.len() / 16;
                let cut = if qws > 1 { qws / 2 } else { qws };
                for (a, b) in [(0, cut), (cut, qws)] {
                    if b > a {
                        let mut pkt = qw((b - a) as u64 | (1 << 15) | (2u64 << 58), 0);
                        pkt.extend_from_slice(&data[a * 16..b * 16]);
                        gs.feed_path(3, &pkt);
                    }
                }
            }
            let bytes = gs.mem_bytes_now().into_owned();
            gs.flush_mem();
            assert_eq!(bytes, gs.mem.bytes, "flush writes what mem_bytes_now showed");
            (bytes, gs.lazy_stats)
        };
        let (eager, s0) = run(false);
        let (lazy, s1) = run(true);
        assert_eq!(s0[0], 0);
        assert!(s1[0] > 0, "lazy uploads held back");
        assert!(eager == lazy, "same memory bytes");
    }

    #[test]
    fn strip_shares_vertices() {
        let mut gs = Gs::new();
        gs.write_reg(PRIM, 4 | (1 << 3));
        for i in 0..5u64 {
            gs.write_reg(XYZ2, ((i * 16) << 4) | (((i % 2) * 16) << 4 << 16));
        }
        let cmds = gs.take_commands();
        let Command::Draw(d) = &cmds[0] else { panic!() };
        assert_eq!(d.vertices.len(), 9);
    }
}


fn regcount_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SOR_GS_REGCOUNT").is_some())
}

/// Debug: register writes by [owned?][register] (SOR_GS_REGCOUNT).
pub static REGCOUNT: [[std::sync::atomic::AtomicU64; 256]; 2] = [const { [const { std::sync::atomic::AtomicU64::new(0) }; 256] }; 2];

fn lazy_why() -> bool {
    static E: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *E.get_or_init(|| std::env::var_os("SOR_LAZY_WHY").is_some())
}

/// `SOR_TARGET_SETTLE=1`: render-target textures are still decoded from GS
/// memory before an upload writes over them.
fn target_settle() -> bool {
    static E: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *E.get_or_init(|| std::env::var("SOR_TARGET_SETTLE").is_ok_and(|v| v.trim() == "1"))
}

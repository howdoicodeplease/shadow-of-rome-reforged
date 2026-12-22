//! VIF1: turns a packet stream into VU1 memory writes, program starts and
//! PATH2 GIF data.

use std::collections::HashMap;

use crate::mem::VuMem;
use crate::programs::{self, Call, Kind, Native, ProgramTable, VuState};

/// What a VIF1 packet produced, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    /// GIF data sent by a VU1 program (`XGKICK`, PATH1).
    Path1(Vec<u8>),
    /// GIF data from `DIRECT`/`DIRECTHL` (PATH2).
    Path2(Vec<u8>),
    /// GIF data of a program call whose output a native renderer item
    /// replaces, cut down to the state it leaves behind (see
    /// [`Vif1::skim`]): its register writes and its last vertices, not its
    /// geometry. Feed it with draws off, as a PATH1 kick, telling the GS
    /// that every primitive tag in it stands for primitives it would have
    /// drawn (`Gs::skim`).
    Skim(Vec<u8>),
    /// A program start for microcode with no native port. `hash` names the
    /// code (see [`ProgramTable`]); `entry` is `None` for `MSCNT`.
    Unsupported { hash: u64, entry: Option<u32> },
}

/// One program call as `Vif1::trace` records it, for checking the native
/// ports against the original microcode.
#[derive(Clone)]
pub struct Traced {
    /// `MSCAL` start in instruction slots (absolute), `None` for `MSCNT`.
    pub entry: Option<u32>,
    pub top: u32,
    pub itop: u32,
    pub kind: Option<Kind>,
    /// Micro and data memory as the call found them.
    pub micro: Vec<u8>,
    pub mem: VuMem,
    /// The GIF packets the native port kicked.
    pub kicks: Vec<Vec<u8>>,
}

/// VIF1 registers plus the VU1 memory and the native program state.
pub struct Vif1 {
    /// VU1 program runs so far (each call that executed a program).
    pub runs: u64,
    pub mem: VuMem,
    pub table: ProgramTable,
    cl: u32,
    wl: u32,
    mode: u32,
    mask: u32,
    row: [u32; 4],
    col: [u32; 4],
    base: u32,
    offset: u32,
    tops: u32,
    dbf: bool,
    itops: u32,
    /// Micro memory as the MPGs filled it (16 KB).
    micro: Vec<u8>,
    /// Byte ranges of micro memory as the MPGs wrote them, sorted. The
    /// game keeps several programs resident at different addresses, and
    /// uploads a long one as several MPGs.
    chunks: Vec<(usize, usize)>,
    /// Programs recognised so far, by start address (bytes): end, code
    /// hash and native port. Kept while their code is unchanged (a native
    /// instance carries VU registers between calls).
    progs: HashMap<usize, Resident>,
    /// Start of the program last called (for `MSCNT`).
    current: Option<usize>,
    state: VuState,
    /// Hashes of programs that ran without a native port (deduplicated).
    pub unsupported: Vec<u64>,
    /// PC option: widescreen. 3D is drawn with a 4/3 wider view squeezed
    /// into the 4:3 frame buffer, for a picture presented at 16:9 (see
    /// `widen`). Off is the PS2 output, bit for bit.
    pub widescreen: bool,
    /// With `widescreen`: the horizontal squeeze, 4:3 over the picture's
    /// shape (0.75 for 16:9, 0.5625 for 21:9, 0.375 for 32:9). See
    /// [`squeeze_for`].
    pub squeeze: f32,
    /// PC option: field of view, as a share of the game's (1 = as the game
    /// draws it; 1.2 shows a fifth more each way). Applied with the same
    /// matrix rewrite, so only the picture changes, not the game's camera.
    pub fov: f32,
    /// Debugging: record every native call in `traced`.
    pub trace: bool,
    pub traced: Vec<Traced>,
    /// Native renderer: run program calls on data a native item replaces
    /// on their last few vertices only (on by default; `SOR_PS2_SKIM=0`
    /// runs them whole). Everything the call leaves behind for later calls
    /// and later GS draws (VU registers, clip flags, the batch-to-batch
    /// carry of strips, the GS vertex queue and vertex registers, every
    /// register write) comes out as the whole call leaves it; only the
    /// replaced geometry is not computed, and VU memory past the batch
    /// input keeps stale output.
    pub skim: bool,
    /// Free data (see [`Vif1::feed_owned_free`]) unpacks nothing at all,
    /// not even its absolute blocks: set when free items carry their own
    /// state and their GS output is dropped (`sor_native::declared::
    /// at_mark`), so nothing reads those blocks.
    pub free_unpacks_none: bool,
    /// No VU1 at all (native renderer with every item carrying its own
    /// state, `sor_native::declared::vu1_off`): no UNPACK is done and no
    /// program runs; an owned call leaves an empty `Path2` output (its
    /// owner's place in the stream), a kept call nothing. Microcode
    /// uploads (MPG) are still taken, so turning this off again later
    /// finds the programs in place.
    pub programs_off: bool,
    /// With `programs_off`: how many program calls no item owns may still
    /// be skipped (as many as a checked frame made without drawing). A
    /// packet with more of them than are left is run in full.
    pub kept_calls_ok: u64,
    /// Program calls no item owns, counted until taken.
    pub kept_calls: u64,
    /// Testing (`SOR_PS2_SKIM_CHECK`): check each batch size the packet
    /// scan predicted for a skimmed call's successor.
    skim_check: bool,
    /// Vertices an owned call that ends a run still computes
    /// (`SOR_PS2_SKIM_KEEP`, default [`SKIM_KEEP`]). 0 works for every
    /// native item (the primitive tags alone carry the target, textures
    /// and context), but the run's last vertex registers (RGBAQ, Q, FOG)
    /// then differ for a later GS-path draw that inherits them: pictures
    /// stayed identical in the suite, command lists did not.
    keep_last: u32,
    scanned: u64,
    expect_batch: Option<u32>,
    /// Tests: always take the general UNPACK path.
    #[doc(hidden)]
    pub slow_unpack: bool,
    /// Profiling (`SOR_VU1_PROF`): time per program kind and ownership.
    pub prof: Option<Box<Prof>>,
}

/// Work counters per program kind (see `Vif1::prof`).
#[derive(Default, Debug)]
pub struct Prof {
    /// (kind, owned, MSCAL) -> (calls, ns, kicked bytes)
    pub calls: HashMap<(Option<Kind>, bool, bool), (u64, u64, u64)>,
    /// [kept, owned] -> (unpacks, ns)
    pub unpack: [(u64, u64); 2],
}

impl Prof {
    pub fn report(&self) -> String {
        let mut v: Vec<_> = self.calls.iter().collect();
        v.sort_by_key(|(_, x)| std::cmp::Reverse(x.1));
        let mut s = format!(
            "unpack kept {} {:.2}ms owned {} {:.2}ms\n",
            self.unpack[0].0,
            self.unpack[0].1 as f64 / 1e6,
            self.unpack[1].0,
            self.unpack[1].1 as f64 / 1e6
        );
        for ((k, o, e), (n, ns, b)) in v {
            s += &format!("  {k:?} owned={o} mscal={e}: {n} calls {:.2}ms {b} bytes\n", *ns as f64 / 1e6);
        }
        s
    }
}

/// A program call found by `Vif1::scan_calls`.
struct ScannedCall {
    /// Byte offset of the MSCAL/MSCNT in the packet.
    at: usize,
    mscnt: bool,
    /// Vertices in the batch the call will find, when known.
    batch: Option<u32>,
    /// TOP the call will run on.
    tops: u32,
    /// The program it runs is known (not uploaded in this packet) and
    /// skimmable.
    skimmable: bool,
}

/// Payload bytes of an UNPACK (`cmd`, NUM `num`) under CL/WL `cl`/`wl`.
fn unpack_bytes(cmd: u32, num: u32, cl: u32, wl: u32) -> usize {
    let vn = (cmd >> 2) & 3;
    let vl = cmd & 3;
    let n = if num == 0 { 256 } else { num };
    let (cl1, wl1) = (cl.max(1), wl.max(1));
    let elems = if cl1 >= wl1 { n } else { (0..n).filter(|k| k % wl1 < cl1).count() as u32 };
    let vbits = if vl == 3 { 16 } else { (32 >> vl) * (vn + 1) };
    (elems as usize * vbits as usize).div_ceil(32) * 4
}

/// VU1 work in a VIF1 packet, without doing it: the byte offset of each
/// program start (`MSCAL`/`MSCALF`/`MSCNT`, `true`) and each `UNPACK`
/// (`false`), for tools that put VU1 work down to who sent it.
pub fn vu1_work(data: &[u8], cl: u32, wl: u32) -> Vec<(usize, bool)> {
    let w = |i: usize| -> u32 { data.get(i..i + 4).map_or(0, |s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])) };
    let (mut cl, mut wl) = (cl, wl);
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 4 <= data.len() {
        let at = i;
        let code = w(i);
        i += 4;
        let cmd = (code >> 24) & 0x7f;
        let num = (code >> 16) & 0xff;
        let imm = code & 0xffff;
        match cmd {
            0x01 => {
                cl = imm & 0xff;
                wl = (imm >> 8) & 0xff;
            }
            0x14 | 0x15 | 0x17 => out.push((at, true)),
            0x20 => i += 4,
            0x30 | 0x31 => i += 16,
            0x4a => i += if num == 0 { 256 } else { num } as usize * 8,
            0x50 | 0x51 => {
                i = (i + 15) & !15;
                i += if imm == 0 { 65536 } else { imm } as usize * 16;
            }
            c if c & 0x60 == 0x60 => {
                out.push((at, false));
                i += unpack_bytes(c, num, cl, wl);
            }
            _ => {}
        }
    }
    out
}

/// A program found in micro memory (see `Vif1::progs`).
struct Resident {
    end: usize,
    hash: u64,
    native: Option<Box<dyn Native>>,
    /// An MPG wrote into it since it was recognised.
    stale: bool,
}

/// VU1 micro memory size.
const MICRO_BYTES: usize = 16 * 1024;

impl std::fmt::Debug for Vif1 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vif1")
            .field("tops", &self.tops)
            .field("itops", &self.itops)
            .finish_non_exhaustive()
    }
}

impl Vif1 {
    /// `STCYCL` as it stands (CL, WL).
    pub fn cycle(&self) -> (u32, u32) {
        (self.cl, self.wl)
    }

    pub fn new(table: ProgramTable) -> Self {
        Vif1 {
            mem: VuMem::new(),
            table,
            cl: 1,
            wl: 1,
            mode: 0,
            mask: 0,
            row: [0; 4],
            col: [0; 4],
            base: 0,
            offset: 0,
            tops: 0,
            dbf: false,
            itops: 0,
            micro: vec![0; MICRO_BYTES],
            chunks: Vec::new(),
            progs: HashMap::new(),
            current: None,
            state: VuState::default(),
            unsupported: Vec::new(),
            trace: false,
            traced: Vec::new(),
            prof: std::env::var_os("SOR_VU1_PROF").map(|_| Box::default()),
            skim: std::env::var("SOR_PS2_SKIM").map_or(true, |v| v != "0"),
            slow_unpack: false,
            skim_check: std::env::var_os("SOR_PS2_SKIM_CHECK").is_some(),
            free_unpacks_none: false,
            programs_off: false,
            kept_calls_ok: 0,
            kept_calls: 0,
            runs: 0,
            keep_last: std::env::var("SOR_PS2_SKIM_KEEP").ok().and_then(|v| v.parse().ok()).unwrap_or(SKIM_KEEP),
            scanned: 0,
            expect_batch: None,
            widescreen: false,
            squeeze: WIDE,
            fov: 1.0,
        }
    }

    /// The kind of the program now resident, if it is known.
    pub fn loaded_kind(&self) -> Option<Kind> {
        let r = self.progs.get(&self.current?)?;
        self.table.kind(r.hash)
    }

    /// Runs one VIF1 packet (the bytes the VIF receives).
    pub fn feed(&mut self, data: &[u8]) -> Vec<Output> {
        self.feed_at(data).into_iter().map(|(_, o)| o).collect()
    }

    /// As [`Vif1::feed`], with the byte offset in `data` of the VIFcode
    /// that produced each output (`MSCAL`/`MSCNT` for a kick, `DIRECT` for
    /// PATH2), so the native renderer can tell which outputs belong to
    /// packets it replaces.
    pub fn feed_at(&mut self, data: &[u8]) -> Vec<(usize, Output)> {
        self.feed_owned(data, &mut |_| false)
    }

    /// As [`Vif1::feed_at`]; `owned(offset)` says whether the VIFcode at
    /// that byte offset belongs to data a native renderer item replaces.
    /// Owned program calls of the common kinds run on their last vertices
    /// only (see [`Vif1::skim`]) and come out as [`Output::Skim`].
    pub fn feed_owned(&mut self, data: &[u8], owned: &mut dyn FnMut(usize) -> bool) -> Vec<(usize, Output)> {
        self.feed_owned_free(data, owned, &mut |_| false)
    }

    /// As [`Vif1::feed_owned`]; data for which `free` is true (an item that
    /// needs no VU1 run of it, `sor_native::declared`) is not unpacked and
    /// its programs do not run: each skipped call leaves an empty `Path2`
    /// output, so its owner still gets its place in the stream.
    pub fn feed_owned_free(
        &mut self,
        data: &[u8],
        owned: &mut dyn FnMut(usize) -> bool,
        free: &mut dyn FnMut(usize) -> bool,
    ) -> Vec<(usize, Output)> {
        let mut out = Vec::new();
        let mut tagged = Vec::new();
        let w = |i: usize| -> u32 {
            data.get(i..i + 4)
                .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
                .unwrap_or(0)
        };
        // Program calls in this packet (for skimming: a call followed by
        // another of the same run needs none of its own end state).
        let mut calls = if self.skim || self.programs_off { self.scan_calls(data) } else { Vec::new() };
        if self.programs_off {
            let kept = calls.iter().filter(|c| !owned(c.at)).count() as u64;
            // Something is drawn again that was not there when VU1 was
            // turned off (the ground, back from a full-screen menu).
            self.programs_off = kept <= self.kept_calls_ok;
            self.kept_calls_ok = self.kept_calls_ok.saturating_sub(kept);
            if !self.skim {
                calls.clear();
            }
        }
        let mut next_call = 0usize;
        let mut i = 0usize;
        while i + 4 <= data.len() {
            let code_at = i;
            let first = out.len();
            let code = w(i);
            i += 4;
            let cmd = (code >> 24) & 0x7f;
            let num = (code >> 16) & 0xff;
            let imm = code & 0xffff;
            match cmd {
                0x00 | 0x06 | 0x07 | 0x10 | 0x11 | 0x13 => {}
                0x01 => {
                    self.cl = imm & 0xff;
                    self.wl = (imm >> 8) & 0xff;
                }
                0x02 => {
                    self.offset = imm & 0x3ff;
                    self.dbf = false;
                    self.tops = self.base;
                }
                0x03 => self.base = imm & 0x3ff,
                0x04 => self.itops = imm & 0x3ff,
                0x05 => self.mode = imm & 3,
                0x14 | 0x15 | 0x17 => {
                    let o = owned(code_at);
                    self.kept_calls += u64::from(!o);
                    // Skimmed to one vertex when the next call continues
                    // this one (MSCNT) on owned data with a batch of at
                    // least SKIM_KEEP vertices: that call alone then makes
                    // every bit of state the run leaves.
                    while next_call < calls.len() && calls[next_call].at <= code_at {
                        next_call += 1;
                    }
                    let keep = match calls.get(next_call) {
                        _ if o && self.keep_last == 0 => 0,
                        Some(c) if o && c.mscnt && c.batch.is_some_and(|n| n >= SKIM_KEEP) && owned(c.at) => 0,
                        _ => self.keep_last,
                    };
                    let entry = (cmd != 0x17).then_some(imm);
                    if self.programs_off {
                        if o {
                            out.push(Output::Path2(Vec::new()));
                        }
                    } else if o && free(code_at) {
                        self.skip_call(entry, &mut out);
                    } else {
                        self.call(entry, &mut out, o, keep);
                    }
                    if self.skim_check && keep == 0 {
                        // Checked when the next call starts.
                        self.expect_batch = calls.get(next_call).and_then(|c| c.batch);
                    }
                }
                0x20 => {
                    self.mask = w(i);
                    i += 4;
                }
                0x30 => {
                    self.row = [w(i), w(i + 4), w(i + 8), w(i + 12)];
                    i += 16;
                }
                0x31 => {
                    self.col = [w(i), w(i + 4), w(i + 8), w(i + 12)];
                    i += 16;
                }
                0x4a => {
                    let n = if num == 0 { 256 } else { num } as usize * 8;
                    let code = data.get(i..(i + n).min(data.len())).unwrap_or(&[]);
                    i += n;
                    // Programs over 256 instructions arrive as several MPGs.
                    let at = (imm as usize & 0x7ff) * 8;
                    let end = (at + code.len()).min(MICRO_BYTES);
                    self.micro[at..end].copy_from_slice(&code[..end - at]);
                    if end > at {
                        self.uploaded(at, end);
                    }
                }
                0x50 | 0x51 => {
                    i = (i + 15) & !15;
                    let n = if imm == 0 { 65536 } else { imm } as usize * 16;
                    let d = data.get(i..(i + n).min(data.len())).unwrap_or(&[]).to_vec();
                    i += n;
                    out.push(Output::Path2(d));
                }
                c if c & 0x60 == 0x60 => {
                    // Batches (TOPS-relative) of a free call are never
                    // read; the absolute blocks (headers, A+D blocks of
                    // model[12]/[13]) are small and kept.
                    if self.programs_off || ((imm & 0x8000 != 0 || self.free_unpacks_none) && free(code_at)) {
                        i += unpack_bytes(c, num, self.cl, self.wl);
                        continue;
                    }
                    // The batch of an owned call that computes no vertex
                    // (see below): only its tag is read, so only the tag
                    // is unpacked.
                    if self.skim && imm & 0x8000 != 0 {
                        let k = calls.partition_point(|c| c.at <= code_at);
                        let middle = calls.get(k).is_some_and(|c| {
                            c.batch.is_some()
                                && c.skimmable
                                && c.tops == self.tops
                                && owned(code_at)
                                && owned(c.at)
                                && (self.keep_last == 0
                                    || calls.get(k + 1).is_some_and(|n| {
                                        n.mscnt && n.batch.is_some_and(|b| b >= SKIM_KEEP) && owned(n.at)
                                    }))
                        });
                        if middle {
                            if imm & 0x3ff == 0 {
                                self.unpack(c, 1, imm, &data[i..]);
                            }
                            i += unpack_bytes(c, num, self.cl, self.wl);
                            continue;
                        }
                    }
                    let t0 = self.prof.is_some().then(std::time::Instant::now);
                    i += self.unpack(c, num, imm, &data[i..]);
                    if let (Some(t0), Some(p)) = (t0, self.prof.as_mut()) {
                        let o = owned(code_at);
                        p.unpack[o as usize].0 += 1;
                        p.unpack[o as usize].1 += t0.elapsed().as_nanos() as u64;
                    }
                }
                _ => {}
            }
            tagged.extend(out.drain(first..).map(|o| (code_at, o)));
        }
        tagged
    }

    /// The program calls in a VIF1 packet, without running anything: where
    /// each is, whether it is an MSCNT, and the vertex count of the batch
    /// it will find at TOP, when an UNPACK of whole 32-bit words wrote the
    /// batch's tag in this packet.
    fn scan_calls(&mut self, data: &[u8]) -> Vec<ScannedCall> {
        let w = |i: usize| -> u32 {
            data.get(i..i + 4)
                .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
                .unwrap_or(0)
        };
        let (mut cl, mut wl) = (self.cl, self.wl);
        let (mut base, mut offset, mut tops, mut dbf) = (self.base, self.offset, self.tops, self.dbf);
        let mut mode = self.mode;
        let mut tag_at: Option<(u32, u32)> = None;
        let mut out = Vec::new();
        // The program each call runs, when known without running anything
        // (an MPG in the packet makes every later call unknown).
        let mut cur = self.current;
        let mut mpg = false;
        let mut i = 0usize;
        while i + 4 <= data.len() {
            let at = i;
            let code = w(i);
            i += 4;
            let cmd = (code >> 24) & 0x7f;
            let num = (code >> 16) & 0xff;
            let imm = code & 0xffff;
            match cmd {
                0x01 => {
                    cl = imm & 0xff;
                    wl = (imm >> 8) & 0xff;
                }
                0x02 => {
                    offset = imm & 0x3ff;
                    dbf = false;
                    tops = base;
                }
                0x03 => base = imm & 0x3ff,
                0x05 => mode = imm & 3,
                0x14 | 0x15 | 0x17 => {
                    let batch = tag_at.filter(|&(t, _)| t == tops).map(|(_, n)| n);
                    if cmd != 0x17 {
                        let e = imm as usize * 8;
                        cur = self.progs.iter().find(|(&s, r)| s <= e && e < r.end && !r.stale).map(|(&s, _)| s);
                    }
                    let skimmable = !mpg
                        && cur
                            .and_then(|s| self.progs.get(&s))
                            .is_some_and(|r| r.native.is_some() && self.table.kind(r.hash).is_some_and(skimmable));
                    out.push(ScannedCall { at, mscnt: cmd == 0x17, batch, tops, skimmable });
                    tag_at = None;
                    dbf = !dbf;
                    tops = if dbf { base + offset } else { base };
                }
                0x20 => i += 4,
                0x30 | 0x31 => i += 16,
                0x4a => {
                    i += if num == 0 { 256 } else { num } as usize * 8;
                    mpg = true;
                }
                0x50 | 0x51 => {
                    i = (i + 15) & !15;
                    i += if imm == 0 { 65536 } else { imm } as usize * 16;
                }
                c if c & 0x60 == 0x60 => {
                    let vn = (c >> 2) & 3;
                    let vl = c & 3;
                    let n = if num == 0 { 256 } else { num };
                    let (cl1, wl1) = (cl.max(1), wl.max(1));
                    let elems = if cl1 >= wl1 { n } else { (0..n).filter(|k| k % wl1 < cl1).count() as u32 };
                    let vbits = if vl == 3 { 16 } else { (32 >> vl) * (vn + 1) };
                    let masked = c & 0x10 != 0;
                    let rel = imm & 0x8000 != 0;
                    // The batch's tag: the first qword at TOP, from plain
                    // 32-bit words.
                    if rel && imm & 0x3ff == 0 && vl == 0 && !masked && mode == 0 && n > 0 && (cl1 >= wl1 || cl1 > 0) {
                        tag_at = Some((tops, w(i) & 0x7fff));
                    }
                    i += (elems as usize * vbits as usize).div_ceil(32) * 4;
                }
                _ => {}
            }
        }
        if self.skim_check {
            self.scanned += out.iter().filter(|c| c.batch.is_some()).count() as u64;
        }
        out
    }

    /// Records an MPG upload of `at..end` (bytes).
    fn uploaded(&mut self, at: usize, end: usize) {
        self.chunks.retain(|&(s, e)| e <= at || s >= end);
        let i = self.chunks.partition_point(|&(s, _)| s < at);
        self.chunks.insert(i, (at, end));
        for (&s, r) in self.progs.iter_mut() {
            if r.end > at && s < end {
                r.stale = true;
            }
        }
    }

    /// Finds the program holding instruction address `entry` (bytes): the
    /// span of consecutive uploads around it whose code is a known program,
    /// else the whole contiguous run. Returns (start, end, hash).
    fn locate(&self, entry: usize) -> Option<(usize, usize, u64)> {
        let k = self
            .chunks
            .iter()
            .position(|&(s, e)| s <= entry && entry < e)?;
        // The contiguous run of chunks around k.
        let (mut a, mut b) = (k, k);
        while a > 0 && self.chunks[a - 1].1 == self.chunks[a].0 {
            a -= 1;
        }
        while b + 1 < self.chunks.len() && self.chunks[b].1 == self.chunks[b + 1].0 {
            b += 1;
        }
        // Nearest start first, shortest span first.
        for i in (a..=k).rev() {
            for j in k..=b {
                let (s, e) = (self.chunks[i].0, self.chunks[j].1);
                let h = programs::hash_code(&self.micro[s..e]);
                if self.table.kind(h).is_some() {
                    return Some((s, e, h));
                }
            }
        }
        let (s, e) = (self.chunks[a].0, self.chunks[b].1);
        Some((s, e, programs::hash_code(&self.micro[s..e])))
    }

    /// The program a call runs: its start address and entry relative to it
    /// (ports know their entries for a program uploaded at 0).
    fn resolve(&mut self, entry: Option<u32>) -> Option<(usize, Option<u32>)> {
        let Some(e) = entry else {
            return self.current.map(|s| (s, None));
        };
        let at = e as usize * 8;
        // A program already known and not written over since.
        let known = self
            .progs
            .iter()
            .find(|(&s, r)| s <= at && at < r.end)
            .map(|(&s, r)| (s, r.stale));
        if let Some((s, false)) = known {
            return Some((s, Some(e - (s / 8) as u32)));
        }
        let (s, end, hash) = self.locate(at)?;
        // Uploaded again unchanged: keep the instance.
        if let Some(r) = self.progs.get_mut(&s) {
            if r.hash == hash && r.end == end {
                r.stale = false;
                return Some((s, Some(e - (s / 8) as u32)));
            }
        }
        self.progs.retain(|&ps, r| r.end <= s || ps >= end);
        let native = self.table.kind(hash).map(programs::make);
        self.progs.insert(
            s,
            Resident {
                end,
                hash,
                native,
                stale: false,
            },
        );
        Some((s, Some(e - (s / 8) as u32)))
    }

    /// A call not run (`feed_owned_free`): only the double buffer moves on.
    /// An owned call whose data needs no VU1 run: the buffers flip as the
    /// call would leave them and the GS model gets one empty path-2 packet
    /// per pass the call would have kicked (it then resolves the pass's
    /// texture from its registers). `MSCAL` (header load) kicks nothing in
    /// any program: a kick there would resolve whatever texture the
    /// registers still hold from the item before. The two-pass specular
    /// programs (model[12]/[13]) set each pass's registers from the A+D
    /// blocks the packet unpacked to VU 0x1ae/0x1b5: those go to the GS as
    /// they are.
    fn skip_call(&mut self, entry: Option<u32>, out: &mut Vec<Output>) {
        let resolved = self.resolve(entry);
        self.current = resolved.map(|(s, _)| s);
        self.dbf = !self.dbf;
        self.tops = if self.dbf { self.base + self.offset } else { self.base };
        let Some((start, None)) = resolved else { return };
        let kind = self.progs.get(&start).and_then(|r| self.table.kind(r.hash));
        if matches!(kind, Some(Kind::Model12 | Kind::Model13)) {
            for env in [0x1ae_u32, 0x1b5] {
                let mut b = Vec::with_capacity(7 * 16);
                for k in 0..7 {
                    for w in self.mem.q(env + k) {
                        b.extend_from_slice(&w.to_le_bytes());
                    }
                }
                out.push(Output::Path2(b));
                out.push(Output::Path2(Vec::new()));
            }
        } else {
            out.push(Output::Path2(Vec::new()));
        }
    }

    fn call(&mut self, entry: Option<u32>, out: &mut Vec<Output>, owned: bool, keep: u32) {
        let resolved = self.resolve(entry);
        self.current = resolved.map(|(s, _)| s);
        let top = self.tops;
        let itop = self.itops;
        self.dbf = !self.dbf;
        self.tops = if self.dbf {
            self.base + self.offset
        } else {
            self.base
        };
        let Some((start, entry)) = resolved else {
            out.push(Output::Unsupported { hash: 0, entry });
            return;
        };
        let Some(r) = self.progs.get_mut(&start) else {
            out.push(Output::Unsupported { hash: 0, entry });
            return;
        };
        match (r.hash, r.native.as_mut()) {
            (hash, Some(p)) => {
                let mut kicks = Vec::new();
                let kind = self.table.kind(hash);
                // model[16] draws into the shadow map with the light's
                // matrices, which must stay as the receiver expects them.
                let kx = if self.widescreen { self.squeeze } else { 1.0 } / self.fov.max(0.1);
                let ky = 1.0 / self.fov.max(0.1);
                let changes = kx != 1.0 || ky != 1.0;
                let saved = (changes && kind != Some(Kind::Model16))
                    .then(|| widen(&mut self.mem, kind, kx, ky));
                let before = self.trace.then(|| self.mem.clone());
                let t0 = self.prof.is_some().then(std::time::Instant::now);
                let skim = owned && self.skim && entry.is_none() && kind.is_some_and(skimmable);
                if let Some(want) = self.expect_batch.take() {
                    let n = self.mem.lane(top, 0) & 0x7fff;
                    if n != want {
                        eprintln!("vu1 skim: batch of {n} vertices, scan said {want}");
                    }
                }
                let restore = if skim { cut_batch(&mut self.mem, top, keep) } else { None };
                self.runs += 1;
                p.call(
                    &mut self.mem,
                    &mut self.state,
                    Call { entry, top, itop },
                    &mut kicks,
                );
                if let Some((at, cut_tag, saved)) = restore {
                    // The tag slot stays as the call left it if it wrote
                    // there (the clipping versions do).
                    let skip = usize::from(self.mem.q(at) != cut_tag);
                    for (k, q) in saved.into_iter().enumerate().skip(skip) {
                        self.mem.set_q(at + k as u32, q);
                    }
                }
                if let (Some(t0), Some(pr)) = (t0, self.prof.as_mut()) {
                    let e = pr.calls.entry((kind, owned, entry.is_some())).or_default();
                    e.0 += 1;
                    e.1 += t0.elapsed().as_nanos() as u64;
                    e.2 += kicks.iter().map(|k| k.len() as u64).sum::<u64>();
                }
                if let Some(mem) = before {
                    self.traced.push(Traced {
                        entry: entry.map(|e| e + (start / 8) as u32),
                        top,
                        itop,
                        kind,
                        micro: self.micro.clone(),
                        mem,
                        kicks: kicks.clone(),
                    });
                }
                if let Some(saved) = saved {
                    for (a, q) in saved {
                        self.mem.set_q(a, q);
                    }
                }
                if skim {
                    out.extend(kicks.into_iter().map(Output::Skim));
                } else {
                    out.extend(kicks.into_iter().map(Output::Path1));
                }
            }
            (hash, None) => {
                if !self.unsupported.contains(&hash) {
                    self.unsupported.push(hash);
                }
                out.push(Output::Unsupported { hash, entry });
            }
        }
    }

    /// The rest of a 32-bit UNPACK whose payload ends early, from element
    /// `from` (bytes past the end read as zero, as the general path does).
    #[allow(clippy::too_many_arguments)]
    fn unpack_rest(&mut self, from: u32, n: u32, addr: u32, cl: u32, wl: u32, comps: u32, _usn: bool, mut at: usize, data: &[u8]) -> usize {
        for i in from..n {
            let dst = (addr + (i / wl) * cl + i % wl) & 0x3ff;
            let b = |k: usize| data.get(k).copied().unwrap_or(0);
            let word = |c: usize| u32::from_le_bytes([b(at + 4 * c), b(at + 4 * c + 1), b(at + 4 * c + 2), b(at + 4 * c + 3)]);
            if comps == 1 {
                self.mem.set_q(dst, [word(0); 4]);
            } else {
                for c in 0..comps as usize {
                    self.mem.set_lane(dst, c, word(c));
                }
            }
            at += 4 * comps as usize;
        }
        (at * 8).div_ceil(32) * 4
    }

    /// One UNPACK; returns the number of payload bytes it consumed.
    fn unpack(&mut self, cmd: u32, num: u32, imm: u32, data: &[u8]) -> usize {
        let vn = (cmd >> 2) & 3;
        let vl = cmd & 3;
        let masked = cmd & 0x10 != 0;
        let usn = imm & 0x4000 != 0;
        let mut addr = imm & 0x3ff;
        if imm & 0x8000 != 0 {
            addr += self.tops;
        }
        let n = if num == 0 { 256 } else { num };
        let (cl, wl) = (self.cl.max(1), self.wl.max(1));
        let comps = vn + 1;
        // Bits per vector: V4-5 packs a whole vector into 16 bits.
        let vbits = if vl == 3 { 16 } else { (32 >> vl) * comps };
        let mut bitpos = 0usize;
        let rd = |pos: usize, bits: u32| -> u32 {
            let byte = pos / 8;
            let mut v = 0u64;
            for k in 0..8 {
                v |= u64::from(*data.get(byte + k).unwrap_or(&0)) << (8 * k);
            }
            let v = (v >> (pos % 8)) as u32;
            if bits == 32 {
                v
            } else {
                v & ((1 << bits) - 1)
            }
        };
        if !masked && self.mode == 0 && vl != 3 && !self.slow_unpack {
            // The common case, without the mask/row/column machinery: the
            // same writes, components read straight from the bytes.
            let bytes = (4 >> vl) as usize;
            let mut at = 0usize;
            // Whole 32-bit vectors written in order: copy them.
            if vl == 0 && cl >= wl {
                let comps = comps as usize;
                let stride = 4 * comps;
                for i in 0..n {
                    let dst = (addr + (i / wl) * cl + i % wl) & 0x3ff;
                    let Some(src) = data.get(at..at + stride) else { break };
                    let word = |c: usize| u32::from_le_bytes([src[4 * c], src[4 * c + 1], src[4 * c + 2], src[4 * c + 3]]);
                    if comps == 4 {
                        self.mem.set_q(dst, [word(0), word(1), word(2), word(3)]);
                    } else if comps == 1 {
                        self.mem.set_q(dst, [word(0); 4]);
                    } else {
                        for c in 0..comps {
                            self.mem.set_lane(dst, c, word(c));
                        }
                    }
                    at += stride;
                }
                if at == n as usize * stride {
                    return (at * 8).div_ceil(32) * 4;
                }
                // Short data: finish element by element (zero-filled reads).
                let done = at / stride;
                return self.unpack_rest(done as u32, n, addr, cl, wl, comps as u32, usn, at, data);
            }
            for i in 0..n {
                let (dst, from_data) = if cl >= wl {
                    (addr + (i / wl) * cl + i % wl, true)
                } else {
                    (addr + i, i % wl < cl)
                };
                if !from_data {
                    continue;
                }
                let comp = |c: usize| -> u32 {
                    let o = at + c * bytes;
                    // Past the end reads as zero bytes, as the general path.
                    let b = |k: usize| data.get(o + k).copied().unwrap_or(0);
                    match (bytes, usn) {
                        (4, _) => u32::from_le_bytes([b(0), b(1), b(2), b(3)]),
                        (2, true) => u32::from(u16::from_le_bytes([b(0), b(1)])),
                        (2, false) => i16::from_le_bytes([b(0), b(1)]) as i32 as u32,
                        (_, true) => u32::from(b(0)),
                        (_, false) => b(0) as i8 as i32 as u32,
                    }
                };
                let a = dst & 0x3ff;
                if vn == 0 {
                    let v = comp(0);
                    self.mem.set_q(a, [v; 4]);
                } else {
                    for c in 0..comps as usize {
                        self.mem.set_lane(a, c, comp(c));
                    }
                }
                at += bytes * comps as usize;
            }
            return (at * 8).div_ceil(32) * 4;
        }
        for i in 0..n {
            // Destination and cycle position.
            let (dst, cyc, from_data) = if cl >= wl {
                (addr + (i / wl) * cl + i % wl, i % wl, true)
            } else {
                (addr + i, i % wl, i % wl < cl)
            };
            let mut vals = [0u32; 4];
            let mut have = [false; 4];
            if from_data {
                if vl == 3 {
                    let v = rd(bitpos, 16);
                    vals = [
                        (v & 31) << 3,
                        ((v >> 5) & 31) << 3,
                        ((v >> 10) & 31) << 3,
                        ((v >> 15) & 1) << 7,
                    ];
                    have = [true; 4];
                } else {
                    let bits = 32 >> vl;
                    for c in 0..comps as usize {
                        let raw = rd(bitpos + c * bits as usize, bits);
                        vals[c] = match (bits, usn) {
                            (32, _) => raw,
                            (_, true) => raw,
                            (16, false) => raw as u16 as i16 as i32 as u32,
                            (_, false) => raw as u8 as i8 as i32 as u32,
                        };
                        have[c] = true;
                    }
                    if vn == 0 {
                        vals = [vals[0]; 4];
                        have = [true; 4];
                    }
                }
                bitpos += vbits as usize;
            }
            let r = cyc.min(3) as usize;
            for (l, &val) in vals.iter().enumerate() {
                let m = if masked {
                    (self.mask >> (r * 8 + l * 2)) & 3
                } else {
                    0
                };
                let v = match m {
                    0 if have[l] => match self.mode {
                        1 => val.wrapping_add(self.row[l]),
                        2 => {
                            self.row[l] = val.wrapping_add(self.row[l]);
                            self.row[l]
                        }
                        _ => val,
                    },
                    0 => continue,
                    1 => self.row[l],
                    2 => self.col[r],
                    _ => continue,
                };
                self.mem.set_lane(dst & 0x3ff, l, v);
            }
        }
        // Payload is padded to a whole word.
        bitpos.div_ceil(32) * 4
    }
}

/// Vertices a skimmed call still runs: enough that everything it leaves
/// behind is exact. A vertex's clip/ADC result and back-face test look at
/// the two before it, the clip flag register holds the last four, and the
/// next batch continues the strip from the last two outputs (and the GS
/// queue holds the last two), so the last four vertices, run in order,
/// leave the state the whole batch would.
pub const SKIM_KEEP: u32 = 4;

/// Programs whose batch is a GIF tag at TOP followed by four input
/// qwords per vertex, with no state that depends on vertices before the
/// last [`SKIM_KEEP`] (the model, stage, blood and effect families).
pub fn skimmable(k: Kind) -> bool {
    !matches!(k, Kind::Particles | Kind::Water | Kind::Stage22)
}

/// Cuts the batch at `top` to its last `keep` vertices (moved to
/// the front, the tag's NLOOP set to match). Returns what to put back
/// afterwards (where, the cut tag, and the original tag and inputs), or `None` when the batch is
/// short enough already.
fn cut_batch(mem: &mut VuMem, top: u32, keep: u32) -> Option<(u32, [u32; 4], Vec<[u32; 4]>)> {
    let mut tag = mem.q(top);
    let n = tag[0] & 0x7fff;
    if n <= keep {
        return None;
    }
    let len = 1 + 4 * n;
    let saved: Vec<[u32; 4]> = (0..len).map(|k| mem.q(top + k)).collect();
    let from = 1 + 4 * (n - keep);
    for k in 0..4 * keep {
        mem.set_q(top + 1 + k, saved[(from + k) as usize]);
    }
    tag[0] = (tag[0] & !0x7fff) | keep;
    mem.set_q(top, tag);
    Some((top, tag, saved))
}

/// Screen centre in GS window coordinates (pixels): the game centres its
/// 512-pixel frame on 2048 (XYOFFSET 1792).
const SCREEN_CX: f32 = 2048.0;
/// Screen centre, vertically (the game's view-screen matrix uses 2048).
const SCREEN_CY: f32 = 2048.0;
/// Horizontal squeeze for 16:9 from 4:3.
const WIDE: f32 = 0.75;

/// The squeeze that shows a 4:3 frame buffer at `aspect` (width over
/// height): 4:3 / aspect, kept between 32:9 and 4:3.
pub fn squeeze_for(aspect: f32) -> f32 {
    if !aspect.is_finite() || aspect <= 0.0 {
        return WIDE;
    }
    ((4.0 / 3.0) / aspect).clamp(0.375, 1.0)
}

/// Widescreen: rewrites the matrices the programs read so 3D covers a
/// 1/`wide` times wider view, squeezed horizontally about the screen centre; the picture
/// is then shown 16:9 wide, which undoes the squeeze. Returns the original
/// qwords so they can be put back after the run (the VU memory the game
/// fills stays as the game wrote it).
///
/// - Wc (0x3f0): clip x scaled by 3/4, so culling and clipping keep what is
///   inside the wider view.
/// - Ws (0x3f4): `x' = 3/4 x + 1/4 cx w`.
/// - V (0x102, clipping programs only): clip space to screen, rebuilt as
///   `squeeze ∘ V ∘ (clip x scale)⁻¹` so clipped pieces land where the
///   strip does.
fn widen(mem: &mut VuMem, kind: Option<Kind>, wide: f32, tall: f32) -> Vec<(u32, [u32; 4])> {
    use sor_ps2::Ps2F32;
    let f = |x: f32| Ps2F32::from_f32_bits(x);
    let mut saved = Vec::with_capacity(12);
    let mut patch = |mem: &mut VuMem, a: u32, g: &dyn Fn([Ps2F32; 4]) -> [Ps2F32; 4]| {
        let q = mem.q(a);
        saved.push((a, q));
        mem.set_q(a, g(q.map(Ps2F32::from_bits)).map(Ps2F32::to_bits));
    };
    let squeeze = |c: [Ps2F32; 4]| {
        let x = c[0] * f(wide) + c[3] * f((1.0 - wide) * SCREEN_CX);
        let y = if tall == 1.0 {
            c[1]
        } else {
            c[1] * f(tall) + c[3] * f((1.0 - tall) * SCREEN_CY)
        };
        [x, y, c[2], c[3]]
    };
    for c in 0..4 {
        patch(mem, 0x3f0 + c, &|q| {
            let y = if tall == 1.0 { q[1] } else { q[1] * f(tall) };
            [q[0] * f(wide), y, q[2], q[3]]
        });
        patch(mem, 0x3f4 + c, &squeeze);
    }
    let clips = matches!(
        kind,
        Some(
            Kind::Model3
                | Kind::Model4
                | Kind::Model13
                | Kind::Stage4
                | Kind::Stage5
                | Kind::Stage6
                | Kind::Stage7
                | Kind::BloodClip
        )
    );
    if clips {
        patch(mem, 0x102, &|q| {
            let s = squeeze(q);
            [
                s[0] / f(wide),
                s[1] / f(wide),
                s[2] / f(wide),
                s[3] / f(wide),
            ]
        });
        // Column 1 multiplies clip y, which the clip matrix scaled with a
        // changed field of view: divided back out, like column 0's x.
        patch(mem, 0x103, &|q| {
            let s = squeeze(q);
            if tall == 1.0 {
                return s;
            }
            [s[0] / f(tall), s[1] / f(tall), s[2] / f(tall), s[3] / f(tall)]
        });
        for c in 2..4 {
            patch(mem, 0x102 + c, &squeeze);
        }
    }
    saved
}

#[cfg(test)]
mod tests {
    use super::*;

    /// VIF1 MPG of `code` at instruction address `at`.
    fn mpg(at: u32, code: &[u8]) -> Vec<u8> {
        let n = (code.len() / 8) as u32;
        let mut p = (0x4a << 24 | (n & 0xff) << 16 | at).to_le_bytes().to_vec();
        p.extend_from_slice(code);
        p
    }

    fn mscal(at: u32) -> Vec<u8> {
        (0x14u32 << 24 | at).to_le_bytes().to_vec()
    }

    fn code(seed: u8, instrs: usize) -> Vec<u8> {
        (0..instrs * 8)
            .map(|i| (i as u8).wrapping_mul(7) ^ seed)
            .collect()
    }

    fn hashes(out: &[Output]) -> Vec<(u64, Option<u32>)> {
        out.iter()
            .filter_map(|o| match o {
                Output::Unsupported { hash, entry } => Some((*hash, *entry)),
                _ => None,
            })
            .collect()
    }

    /// Two programs resident at once, called by entry address: each is
    /// named by its own code, with the entry relative to its start.
    #[test]
    fn programs_at_several_addresses() {
        let (a, b) = (code(1, 32), code(2, 16));
        let mut v = Vif1::new(ProgramTable::new());
        let mut p = mpg(0, &a);
        p.extend(mpg(0x40, &b));
        p.extend(mscal(0x44));
        p.extend(mscal(0x2));
        let out = v.feed(&p);
        assert_eq!(
            hashes(&out),
            vec![
                (programs::hash_code(&b), Some(4)),
                (programs::hash_code(&a), Some(2))
            ]
        );
    }

    /// A long program sent as two MPGs next to another program: the known
    /// span is found.
    #[test]
    fn split_upload_is_one_program() {
        let (a, b1, b2) = (code(1, 32), code(3, 16), code(4, 16));
        let whole: Vec<u8> = b1.iter().chain(&b2).copied().collect();
        let mut t = ProgramTable::new();
        t.insert_hash(programs::hash_code(&whole), Kind::Model3);
        let mut v = Vif1::new(t);
        let mut p = mpg(0, &a);
        p.extend(mpg(0x20, &b1));
        p.extend(mpg(0x30, &b2));
        v.feed(&p);
        let w = programs::hash_code(&whole);
        assert_eq!(v.locate(0x38 * 8), Some((0x20 * 8, 0x40 * 8, w)));
        assert_eq!(v.locate(0x20 * 8), Some((0x20 * 8, 0x40 * 8, w)));
        // Not known: the whole contiguous run.
        let all: Vec<u8> = a.iter().chain(&whole).copied().collect();
        assert_eq!(v.locate(0), Some((0, 0x40 * 8, programs::hash_code(&all))));
    }
}

// ---- snapshot saves ----

const SNAP_MAGIC: &[u8; 4] = b"VU11";

impl Vif1 {
    /// VIF1 registers, VU1 data and micro memory, for
    /// [`Vif1::load_state`]. Native programs are found again from micro
    /// memory on their next call; the VU registers they carry between
    /// calls start from zero.
    pub fn save_state(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(64 * 1024);
        b.extend_from_slice(SNAP_MAGIC);
        let mut u = |v: u32| b.extend_from_slice(&v.to_le_bytes());
        for v in [self.cl, self.wl, self.mode, self.mask] {
            u(v);
        }
        for v in self.row.iter().chain(self.col.iter()) {
            u(*v);
        }
        for v in [self.base, self.offset, self.tops, self.dbf as u32, self.itops, self.state.clip] {
            u(v);
        }
        u(self.current.map_or(u32::MAX, |c| c as u32));
        u(self.chunks.len() as u32);
        for &(s, e) in &self.chunks {
            u(s as u32);
            u(e as u32);
        }
        for a in 0..crate::mem::QWORDS as u32 {
            for w in self.mem.q(a) {
                u(w);
            }
        }
        b.extend_from_slice(&self.micro);
        b
    }

    /// Restores state written by [`Vif1::save_state`]; keeps the program
    /// table and the PC options.
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        let mut at = 0usize;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let s = data.get(at..at + n).ok_or("VU1 state truncated")?;
            at += n;
            Ok(s)
        };
        if take(4)? != SNAP_MAGIC {
            return Err("not a VU1 state".into());
        }
        let mut words = Vec::new();
        let fixed = 4 + 8 + 6 + 1 + 1;
        for _ in 0..fixed {
            words.push(u32::from_le_bytes(take(4)?.try_into().map_err(|_| "VU1 state")?));
        }
        let n = words[fixed - 1] as usize;
        if n > MICRO_BYTES {
            return Err("VU1 state: chunks".into());
        }
        let mut chunks = Vec::with_capacity(n);
        for _ in 0..n {
            let s = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "VU1 state")?) as usize;
            let e = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "VU1 state")?) as usize;
            chunks.push((s, e));
        }
        let mut vumem = crate::mem::VuMem::new();
        for a in 0..crate::mem::QWORDS as u32 {
            let mut q = [0u32; 4];
            for w in &mut q {
                *w = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "VU1 state")?);
            }
            vumem.set_q(a, q);
        }
        let micro = take(MICRO_BYTES)?.to_vec();
        let w = &words;
        self.cl = w[0];
        self.wl = w[1];
        self.mode = w[2];
        self.mask = w[3];
        self.row.copy_from_slice(&w[4..8]);
        self.col.copy_from_slice(&w[8..12]);
        self.base = w[12];
        self.offset = w[13];
        self.tops = w[14];
        self.dbf = w[15] != 0;
        self.itops = w[16];
        self.state.clip = w[17];
        self.mem = vumem;
        self.micro = micro;
        self.chunks = chunks;
        self.progs.clear();
        self.current = None;
        if w[18] != u32::MAX {
            // Recognise the program a following MSCNT continues.
            let start = w[18] as usize;
            if let Some((s, _)) = self.resolve(Some((start / 8) as u32)) {
                self.current = Some(s);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod unpack_tests {
    use super::*;

    /// Every UNPACK format without a mask, in mode 0, with several
    /// CL/WL settings and sign modes: the fast path writes what the
    /// general one does and consumes as many bytes.
    #[test]
    fn fast_unpack_matches_the_general_path() {
        let mut seed = 0x1234_5678u32;
        let mut data = vec![0u8; 4096];
        for b in data.iter_mut() {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *b = (seed >> 24) as u8;
        }
        for cmd in 0x60..0x70u32 {
            if cmd & 3 == 3 && cmd & 0xc != 0xc {
                continue;
            }
            for (cl, wl) in [(1, 1), (4, 4), (2, 1), (1, 2), (3, 2)] {
                for imm in [0x0010u32, 0x4123, 0x8005] {
                    for (num, cut) in [(1u32, 0usize), (7, 0), (24, 0), (0, 0), (24, 37), (5, 9)] {
                        let len = if cut > 0 { cut } else { ((num.max(1) as usize) * 40).min(data.len()) };
                        let run = |slow: bool| {
                            let mut v = Vif1::new(ProgramTable::new());
                            v.slow_unpack = slow;
                            v.cl = cl;
                            v.wl = wl;
                            v.tops = 0x40;
                            for a in 0..1024 {
                                v.mem.set_q(a, [a, !a, a * 3, 7]);
                            }
                            let used = v.unpack(cmd, num, imm, &data[..len]);
                            (used, (0..1024).map(|a| v.mem.q(a)).collect::<Vec<_>>())
                        };
                        let (a, b) = (run(false), run(true));
                        assert!(a == b, "cmd {cmd:#x} cl {cl} wl {wl} imm {imm:#x} num {num}");
                        if cut == 0 {
                            assert_eq!(a.0, unpack_bytes(cmd, num, cl, wl), "size of cmd {cmd:#x} cl {cl} wl {wl} num {num}");
                        }
                    }
                }
            }
        }
    }
}

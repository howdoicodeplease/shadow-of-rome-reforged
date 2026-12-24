//! EE hardware registers as data: the DMA controller, the GS privileged
//! registers and the few other registers the game and the libraries touch.
//!
//! Nothing is rendered here. A DMA transfer the game starts (by writing a
//! channel's `CHCR` with `STR` set, directly or through `sceDmaSend*`) is
//! carried out at once against guest memory and its payload is captured as
//! a [`DmaPacket`]: the renderer later turns GIF/VIF1 packets into draw
//! intents. Register writes are kept so reads return what the game wrote,
//! and status registers answer as the hardware does once every transfer has
//! finished (the port has no bus timing: a transfer completes when started).

use std::collections::BTreeMap;

use crate::mem::{physical, GuestMem};
use crate::snapshot::{Reader, SnapError, Snapshot, Writer};

/// The ten DMA channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Channel {
    Vif0,
    Vif1,
    Gif,
    FromIpu,
    ToIpu,
    Sif0,
    Sif1,
    Sif2,
    FromSpr,
    ToSpr,
}

impl Channel {
    pub const ALL: [Channel; 10] = [
        Channel::Vif0,
        Channel::Vif1,
        Channel::Gif,
        Channel::FromIpu,
        Channel::ToIpu,
        Channel::Sif0,
        Channel::Sif1,
        Channel::Sif2,
        Channel::FromSpr,
        Channel::ToSpr,
    ];

    /// Base address of the channel's registers.
    pub const fn base(self) -> u32 {
        match self {
            Channel::Vif0 => 0x1000_8000,
            Channel::Vif1 => 0x1000_9000,
            Channel::Gif => 0x1000_a000,
            Channel::FromIpu => 0x1000_b000,
            Channel::ToIpu => 0x1000_b400,
            Channel::Sif0 => 0x1000_c000,
            Channel::Sif1 => 0x1000_c400,
            Channel::Sif2 => 0x1000_c800,
            Channel::FromSpr => 0x1000_d000,
            Channel::ToSpr => 0x1000_d400,
        }
    }

    pub fn from_base(base: u32) -> Option<Channel> {
        Channel::ALL.into_iter().find(|c| c.base() == base)
    }

    fn index(self) -> u8 {
        Channel::ALL.iter().position(|&c| c == self).unwrap_or(0) as u8
    }

    /// Channels whose source-chain mode reads tags from memory.
    fn source_chain(self) -> bool {
        matches!(
            self,
            Channel::Vif0
                | Channel::Vif1
                | Channel::Gif
                | Channel::ToIpu
                | Channel::Sif1
                | Channel::ToSpr
        )
    }
}

/// Register offsets inside a channel.
pub const CHCR: u32 = 0x00;
pub const MADR: u32 = 0x10;
pub const QWC: u32 = 0x20;
pub const TADR: u32 = 0x30;
pub const ASR0: u32 = 0x40;
pub const ASR1: u32 = 0x50;
pub const SADR: u32 = 0x80;

/// `CHCR.STR`: start / busy.
pub const CHCR_STR: u32 = 0x100;
/// `CHCR.TTE`: transfer the tag's upper 64 bits with the data.
pub const CHCR_TTE: u32 = 0x40;
/// `CHCR.TIE`: stop at a tag with its IRQ bit set.
pub const CHCR_TIE: u32 = 0x80;

/// GS privileged register block.
pub const GS_PRIV_BASE: u32 = 0x1200_0000;
pub const GS_CSR: u32 = 0x1200_1000;
/// `CSR.FIELD`: which field is being displayed (odd = 1).
pub const CSR_FIELD: u64 = 1 << 13;
/// `CSR.VSINT` / `CSR.FINISH` event bits (write 1 to clear).
pub const CSR_VSINT: u64 = 1 << 3;
pub const CSR_FINISH: u64 = 1 << 1;

/// INTC status and mask.
pub const I_STAT: u32 = 0x1000_f000;
pub const I_MASK: u32 = 0x1000_f010;
/// DMAC status.
pub const D_STAT: u32 = 0x1000_e010;

/// Upper bound on the tags one chain may walk (a corrupt chain must not
/// hang the port).
pub const MAX_TAGS: usize = 1 << 20;
/// Upper bound on one transfer's payload.
pub const MAX_PAYLOAD: usize = 64 << 20;

/// One finished DMA transfer, as captured data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmaPacket {
    pub channel: Channel,
    /// The bytes the channel delivered to its peripheral, in order (tag
    /// words included when `CHCR.TTE` was set, as the VIF sees them).
    pub data: Vec<u8>,
    /// How the transfer ended.
    pub end: DmaEnd,
    /// Which DMA tag delivered each part of `data` (empty unless
    /// [`Hardware::set_tracking`] is on). The native renderer uses this to
    /// find the packets a hooked draw function wrote.
    pub chunks: Vec<DmaChunk>,
}

/// Bytes `start..end` of a [`DmaPacket`]'s data, delivered because of the
/// tag at `tag_addr` (for a normal-mode transfer, `MADR`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaChunk {
    pub tag_addr: u32,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmaEnd {
    /// Normal end (QWC exhausted, `end`/`refe` tag or `ret` with an empty
    /// stack).
    Done,
    /// Stopped at a tag with its IRQ bit set while `CHCR.TIE` was on.
    TagIrq,
    /// A tag id the channel does not accept, or a runaway chain.
    Fault,
}

/// Hardware register state plus captured output.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hardware {
    /// Last value written to each register (by physical address).
    pub regs: BTreeMap<u32, u64>,
    /// Transfers finished since the last [`Hardware::take_packets`].
    packets: Vec<DmaPacket>,
    /// Every register write in order since the last take (GS privileged and
    /// timer writes are what the presenter reads).
    pub log: Vec<(u32, u64)>,
    /// Native-renderer tracking (off by default): fill
    /// [`DmaPacket::chunks`] and keep the guest ranges DMA writes into
    /// memory (fromSPR), since those are packet writes no guest store makes.
    track: bool,
    dma_writes: Vec<(u32, u32)>,
    /// VIF1 data the native renderer draws from the game's own structures
    /// (see [`Elide`]): not copied into the captured transfer.
    pub elide: Elide,
    /// Where a transfer is gathered before it is stored at its exact size
    /// (empty in between; a chain's length is only known at its end, and
    /// growing a new buffer for each copied it again and again).
    gather: (Vec<u8>, Vec<DmaChunk>),
}

/// Tag addresses whose `ref` payload need not be captured: the packet
/// lines a native item claimed whose data the front end skips anyway (a
/// model's or level's vertex arrays, referenced from the game's mesh data
/// every frame). Such a tag keeps its two VIFcodes in the capture (marks
/// and VIF state as before) with its trailing `UNPACK` made a `NOP`, and
/// its payload is left out. Host-side only: guest memory and registers
/// are untouched, and it compares equal whatever it holds.
#[derive(Clone, Default)]
pub struct Elide {
    /// Sorted, non-overlapping guest ranges (start, end).
    ranges: Vec<(u32, u32)>,
    /// Ranges not in `ranges` yet, as they came: they are only sorted in
    /// when a transfer asks (items add theirs hundreds of times a frame).
    fresh: Vec<(u32, u32)>,
    /// The range the last covered tag was in: a chain's tags follow each
    /// other through memory.
    last: usize,
    /// Payload bytes left out since the last [`Elide::take_bytes`].
    bytes: u64,
    /// Texture sends whose pictures the PC side already holds (the
    /// game's per-frame re-send of an area's textures), by the address of
    /// the send's first tag. See [`Elide::set_direct`].
    direct: std::collections::HashMap<u32, TexSend>,
    /// The image tag of the send whose header was just left out.
    image_next: Option<u32>,
}

/// One texture send as the game built it: a `cnt` tag with the GIF header
/// (where the pixels go, and the IMAGE tag) and, right after it, the tag
/// that brings the pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TexSend {
    /// The header's DMA tag (lower and upper half) and payload.
    pub head: (u64, u64),
    pub gif: [u64; 2 * TexSend::HEAD_QWC as usize],
    /// The pixels' DMA tag.
    pub image: (u64, u64),
}

impl TexSend {
    /// Quadwords of the header, and where the pixels' tag is from its tag.
    pub const HEAD_QWC: u32 = 6;
    pub const IMAGE_TAG: u32 = 16 + Self::HEAD_QWC * 16;

    /// The send whose first tag is at `at`, read through `read`.
    pub fn read(at: u32, mut read: impl FnMut(u32) -> u64) -> TexSend {
        let mut gif = [0; 2 * Self::HEAD_QWC as usize];
        for (i, w) in gif.iter_mut().enumerate() {
            *w = read(at.wrapping_add(16 + 8 * i as u32));
        }
        let mut tag = |a: u32| (read(a), read(a.wrapping_add(8)));
        TexSend { head: tag(at), gif, image: tag(at.wrapping_add(Self::IMAGE_TAG)) }
    }

    /// Whether both tags are what [`Elide`] can leave out: a `cnt` of the
    /// header (so the pixels' tag is the next one read) and a `ref` or
    /// `cnt` of pixels, each a `NOP` and a `DIRECT` of its whole payload.
    fn whole(&self) -> bool {
        let bare = |(lo, hi): (u64, u64)| {
            let qwc = lo as u32 & 0xffff;
            qwc > 0 && hi as u32 == 0 && (hi >> 32) as u32 == 0x5000_0000 | qwc
        };
        let id = |(lo, _): (u64, u64)| lo >> 28 & 7;
        bare(self.head)
            && bare(self.image)
            && id(self.head) == 1
            && self.head.0 & 0xffff == u64::from(Self::HEAD_QWC)
            && matches!(id(self.image), 1..=4)
            // An interrupt could end the chain between the two.
            && self.head.0 >> 31 & 1 == 0
    }
}

impl Elide {
    /// Replaces the ranges (any order, may overlap).
    pub fn set(&mut self, ranges: impl IntoIterator<Item = (u32, u32)>) {
        self.ranges.clear();
        self.fresh.clear();
        self.add(ranges);
    }

    /// Adds ranges (any order, may overlap).
    pub fn add(&mut self, ranges: impl IntoIterator<Item = (u32, u32)>) {
        self.fresh.extend(ranges.into_iter().filter(|r| r.0 < r.1));
    }

    #[cold]
    fn sort_in(&mut self) {
        self.ranges.append(&mut self.fresh);
        self.ranges.sort_unstable();
        self.ranges.dedup_by(|r, l| {
            let joins = r.0 <= l.1;
            if joins {
                l.1 = l.1.max(r.1);
            }
            joins
        });
    }

    /// Replaces the texture sends (by the address of their first tag).
    ///
    /// A send is left out whole or not at all, and only while every word
    /// of its header and of both tags is as it was handed over. The header
    /// tag alone says nothing (it is the same for every texture), and the
    /// game builds other sends in the same memory: pixels that arrive
    /// without their header are read as GIF tags, and fill the GS
    /// registers with noise that stays for the rest of the area.
    pub fn set_direct(&mut self, sends: impl IntoIterator<Item = (u32, TexSend)>) {
        self.direct = sends.into_iter().filter(|(_, s)| s.whole()).collect();
    }

    /// Whether the payload of the tag at `tadr` is left out: the header of
    /// a send that is unchanged in memory, or the pixels after one.
    fn direct_ok(&mut self, tadr: u32, read: impl FnMut(u32) -> u64) -> bool {
        if self.image_next.take() == Some(tadr) {
            return true;
        }
        let Some(want) = self.direct.get(&tadr) else { return false };
        if TexSend::read(tadr, read) != *want {
            return false;
        }
        self.image_next = Some(tadr.wrapping_add(TexSend::IMAGE_TAG));
        true
    }

    pub fn covers(&mut self, addr: u32) -> bool {
        if !self.fresh.is_empty() {
            self.sort_in();
        }
        if self.ranges.get(self.last).is_some_and(|r| r.0 <= addr && addr < r.1) {
            return true;
        }
        let i = self.ranges.partition_point(|r| r.1 <= addr);
        self.last = i;
        self.ranges.get(i).is_some_and(|r| r.0 <= addr)
    }

    pub fn take_bytes(&mut self) -> u64 {
        std::mem::take(&mut self.bytes)
    }
}

impl PartialEq for Elide {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for Elide {}
impl std::fmt::Debug for Elide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Elide({} ranges)", self.ranges.len() + self.fresh.len())
    }
}

/// Whether whole tags of claimed lines are left out of the capture (on;
/// `SOR_DMA_SKIP_OWNED=0`: only their vertex payloads, as before).
pub fn skip_owned() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_DMA_SKIP_OWNED").map_or(true, |v| v.trim() != "0"))
}

/// Tags that carry nothing are left out of the capture;
/// `SOR_DMA_SKIP_EMPTY=0` keeps them.
pub fn skip_empty() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_DMA_SKIP_EMPTY").map_or(true, |v| v.trim() != "0"))
}

/// The tag's upper half with its second VIFcode, an `UNPACK` whose data is
/// exactly the tag's `qwc` quadwords, made a `NOP`; `None` when the codes
/// are anything else (the payload is then captured as usual). The first
/// code must carry no data of its own.
fn elide_codes(hi: u64, qwc: u32) -> Option<u64> {
    let c0 = hi as u32;
    let c1 = (hi >> 32) as u32;
    let cmd0 = (c0 >> 24) & 0x7f;
    // NOP, STCYCL, OFFSET, BASE, ITOP, STMOD, MSKPATH3, MARK, FLUSHE,
    // FLUSH, FLUSHA, MSCAL, MSCALF, MSCNT.
    if !matches!(cmd0, 0x00..=0x07 | 0x10 | 0x11 | 0x13 | 0x14 | 0x15 | 0x17) {
        return None;
    }
    let cmd1 = (c1 >> 24) & 0x7f;
    if cmd1 & 0x60 != 0x60 {
        return None;
    }
    // A STCYCL just before with WL > CL (filling write) changes the size.
    if cmd0 == 0x01 && ((c0 >> 8) & 0xff) > (c0 & 0xff) {
        return None;
    }
    let vn = (cmd1 >> 2) & 3;
    let vl = cmd1 & 3;
    let num = match (c1 >> 16) & 0xff {
        0 => 256,
        n => n,
    };
    // Bits per element: 32, 16, 8, 5 (V4-5 packs a vertex in 16 bits).
    let bits = if vl == 3 { 16 } else { (32 >> vl) * (vn + 1) };
    let bytes = (num * bits).div_ceil(8);
    (bytes.div_ceil(16) == qwc).then_some(hi & 0x0000_0000_ffff_ffff)
}

impl Hardware {
    pub fn new() -> Self {
        Self::default()
    }

    /// Turns native-renderer tracking on or off (see [`DmaPacket::chunks`]).
    pub fn set_tracking(&mut self, on: bool) {
        self.track = on;
        self.dma_writes.clear();
    }

    /// Guest memory ranges `(address, bytes)` written by DMA since the last
    /// call, while tracking is on.
    pub fn take_dma_writes(&mut self) -> Vec<(u32, u32)> {
        std::mem::take(&mut self.dma_writes)
    }

    /// Forgets them.
    #[inline]
    pub fn drop_dma_writes(&mut self) {
        self.dma_writes.clear();
    }

    /// How many DMA writes are waiting for [`Hardware::take_dma_writes`],
    /// and those after the first `from` (the writer map, see
    /// `sor-machine` `writers`).
    pub fn dma_write_count(&self) -> usize {
        self.dma_writes.len()
    }
    pub fn dma_writes_from(&self, from: usize) -> &[(u32, u32)] {
        self.dma_writes.get(from..).unwrap_or(&[])
    }

    fn chunk(&self, chunks: &mut Vec<DmaChunk>, tag_addr: u32, start: usize, end: usize) {
        if self.track && end > start {
            chunks.push(DmaChunk { tag_addr, start, end });
        }
    }

    /// Bytes of the captured transfers waiting for [`Hardware::take_packets`].
    pub fn packets_bytes(&self) -> usize {
        self.packets.iter().map(|p| p.data.len()).sum()
    }

    /// Captured transfers, oldest first.
    pub fn take_packets(&mut self) -> Vec<DmaPacket> {
        std::mem::take(&mut self.packets)
    }

    /// Removes and returns the finished transfers of channel `ch` only
    /// (the IPU's input is consumed by the platform itself).
    pub fn take_channel_packets(&mut self, ch: Channel) -> Vec<DmaPacket> {
        if !self.packets.iter().any(|p| p.channel == ch) {
            return Vec::new();
        }
        let (mine, rest) = std::mem::take(&mut self.packets)
            .into_iter()
            .partition(|p| p.channel == ch);
        self.packets = rest;
        mine
    }

    /// Register writes, oldest first.
    pub fn take_log(&mut self) -> Vec<(u32, u64)> {
        std::mem::take(&mut self.log)
    }

    /// True for addresses this model owns.
    pub fn claims(addr: u32) -> bool {
        matches!(addr, 0x1000_0000..=0x1000_ffff | 0x1200_0000..=0x1200_1fff)
    }

    pub fn reg(&self, addr: u32) -> u64 {
        self.regs.get(&addr).copied().unwrap_or(0)
    }

    /// `CSR` as it reads now, and a copy of another machine's (a machine
    /// beside the game sees the same field of the picture).
    pub fn csr(&self) -> u64 {
        self.reg(GS_CSR)
    }
    pub fn set_csr(&mut self, v: u64) {
        self.regs.insert(GS_CSR, v);
    }

    /// A load from a hardware register.
    pub fn read(&mut self, addr: u32) -> u64 {
        match addr {
            // Every transfer is finished: STR reads clear.
            a if Channel::from_base(a & !0xff).is_some() && a & 0xff == CHCR => {
                self.reg(a) & !u64::from(CHCR_STR)
            }
            // Channel interrupt status: every channel has completed.
            D_STAT => self.reg(D_STAT) | 0x3ff,
            _ => self.reg(addr),
        }
    }

    /// A store to a hardware register. Starting a DMA channel runs it
    /// against `mem` immediately.
    pub fn write(&mut self, mem: &mut dyn GuestMem, addr: u32, v: u64) {
        self.log.push((addr, v));
        match addr {
            GS_CSR => {
                // Event bits are write-1-to-clear; FIELD is read-only.
                let old = self.reg(GS_CSR);
                let events = old & 0x1f & !v;
                self.regs.insert(GS_CSR, (old & !0x1f) | events);
            }
            D_STAT => {
                // Low 16 bits clear on 1, high bits toggle masks.
                let old = self.reg(D_STAT);
                let new = (old & !(v & 0xffff)) ^ (v & 0xffff_0000);
                self.regs.insert(D_STAT, new);
            }
            I_STAT => {
                let old = self.reg(I_STAT);
                self.regs.insert(I_STAT, old & !v);
            }
            I_MASK => {
                let old = self.reg(I_MASK);
                self.regs.insert(I_MASK, old ^ v);
            }
            _ => {
                self.regs.insert(addr, v);
                if addr & 0xff == CHCR && v as u32 & CHCR_STR != 0 {
                    if let Some(ch) = Channel::from_base(addr & !0xff) {
                        self.run_channel(mem, ch);
                    }
                }
            }
        }
    }

    /// VBlank: flip the displayed field and raise the VSync event.
    pub fn vblank(&mut self) {
        let csr = self.reg(GS_CSR) ^ CSR_FIELD;
        self.regs.insert(GS_CSR, csr | CSR_VSINT);
    }

    /// The field `sceGsSyncV` reports: 0 or 1.
    pub fn field(&self) -> u32 {
        u32::from(self.reg(GS_CSR) & CSR_FIELD != 0)
    }

    fn chan_reg(&self, ch: Channel, off: u32) -> u32 {
        self.reg(ch.base() + off) as u32
    }

    fn set_chan_reg(&mut self, ch: Channel, off: u32, v: u32) {
        self.regs.insert(ch.base() + off, u64::from(v));
    }

    /// Runs a started channel to completion and captures its payload.
    pub fn run_channel(&mut self, mem: &mut dyn GuestMem, ch: Channel) {
        let chcr = self.chan_reg(ch, CHCR);
        let mode = (chcr >> 2) & 3;
        let (mut out, mut chunks) = std::mem::take(&mut self.gather);
        let end = if matches!(ch, Channel::FromSpr | Channel::ToSpr) {
            self.run_spr(mem, ch, chcr, mode, &mut out)
        } else if mode == 1 && ch.source_chain() {
            self.run_chain(mem, ch, chcr, &mut out, &mut chunks)
        } else {
            // Normal (and, for the data, interleave) mode: QWC quadwords
            // from MADR.
            let madr = self.chan_reg(ch, MADR);
            let qwc = self.chan_reg(ch, QWC) & 0xffff;
            copy_qw(mem, madr, qwc, &mut out);
            self.chunk(&mut chunks, madr, 0, out.len());
            self.set_chan_reg(ch, MADR, madr.wrapping_add(qwc * 16));
            self.set_chan_reg(ch, QWC, 0);
            DmaEnd::Done
        };
        self.set_chan_reg(ch, CHCR, chcr & !CHCR_STR);
        let stat = self.reg(D_STAT) | (1 << ch.index());
        self.regs.insert(D_STAT, stat);
        // A frame's big list goes out as it is, with a new buffer of its
        // size for the next one; small ones are copied to their size.
        let data = if out.len() >= 1 << 16 && out.len() >= out.capacity() / 2 {
            let room = out.len() + out.len() / 4;
            std::mem::replace(&mut out, Vec::with_capacity(room))
        } else {
            out.as_slice().to_vec()
        };
        self.packets.push(DmaPacket {
            channel: ch,
            data,
            end,
            chunks: chunks.as_slice().to_vec(),
        });
        out.clear();
        chunks.clear();
        self.gather = (out, chunks);
    }

    fn run_chain(
        &mut self,
        mem: &mut dyn GuestMem,
        ch: Channel,
        chcr: u32,
        out: &mut Vec<u8>,
        chunks: &mut Vec<DmaChunk>,
    ) -> DmaEnd {
        let tte = chcr & CHCR_TTE != 0;
        let tie = chcr & CHCR_TIE != 0;
        // A pending QWC is sent from MADR before the first tag.
        let qwc = self.chan_reg(ch, QWC) & 0xffff;
        if qwc > 0 {
            let madr = self.chan_reg(ch, MADR);
            copy_qw(mem, madr, qwc, out);
            self.chunk(chunks, madr, 0, out.len());
            self.set_chan_reg(ch, QWC, 0);
        }
        let mut tadr = self.chan_reg(ch, TADR);
        let mut asp = (chcr >> 4) & 3;
        let mut asr = [self.chan_reg(ch, ASR0), self.chan_reg(ch, ASR1)];
        // Inside a chain called from a left-out line: the call depth it
        // returns to, and the calling tag.
        let mut called: Option<(u32, u32)> = None;
        for _ in 0..MAX_TAGS {
            if out.len() > MAX_PAYLOAD {
                return DmaEnd::Fault;
            }
            let [lo, hi] = mem.read_qw(bus(tadr));
            let qwc = (lo & 0xffff) as u32;
            let id = ((lo >> 28) & 7) as u8;
            let irq = lo >> 31 & 1 != 0;
            // Bit 31 (the tag's bit 63) selects scratchpad: keep it.
            let addr = ((lo >> 32) as u32) & 0x8fff_fff0;
            let chunk_start = out.len();
            // A whole tag of a claimed line (`Elide::skip_owned`): nothing
            // is captured, only an empty chunk where it was (the item's
            // place in the order); the chain is followed as before.
            // So is what such a line calls, whoever owns it: its setup
            // (matrices, constants, program) was in the lines left out, and
            // without it the data draws as noise. The player's shadow map
            // calls the ground parts around them this way, also those no
            // stage item draws this frame.
            let owned = tte && self.track && ch == Channel::Vif1 && skip_owned() && self.elide.covers(tadr);
            let skip = owned || called.is_some();
            let mark = called.filter(|_| !owned).map_or(tadr, |c| c.1);
            // A tag that carries nothing (no data, two NOP VIFcodes without
            // the interrupt bit), such as an empty ordering-table slot:
            // nothing to capture, and no chunk.
            let empty = tte && qwc == 0 && hi == 0 && ch == Channel::Vif1 && matches!(id, 1 | 2 | 3 | 4) && skip_empty();
            if skip {
                self.elide.bytes += 16 + u64::from(qwc) * 16;
            } else if empty {
            } else if tte {
                // The VIF skips the tag's lower half and reads its upper
                // half as two VIFcodes, whose data starts with the next
                // quadword. Zeros (NOPs) stand in for the lower half so the
                // stream stays quadword-aligned and the data follows the
                // codes directly.
                out.extend_from_slice(&[0; 8]);
                out.extend_from_slice(&hi.to_le_bytes());
            }
            let after = tadr.wrapping_add(16);
            let next: Option<u32>;
            match id {
                0 => {
                    // refe
                    if !skip {
                        copy_qw(mem, addr, qwc, out);
                    }
                    next = None;
                }
                1 => {
                    // cnt
                    if !skip && !self.elide_payload(ch, tte, tadr, qwc, hi, out) && !self.elide_direct(mem, ch, tte, tadr, qwc, out) {
                        copy_qw(mem, after, qwc, out);
                    }
                    next = Some(after.wrapping_add(qwc * 16));
                }
                2 => {
                    // next
                    if !skip && !self.elide_payload(ch, tte, tadr, qwc, hi, out) && !self.elide_direct(mem, ch, tte, tadr, qwc, out) {
                        copy_qw(mem, after, qwc, out);
                    }
                    next = Some(addr);
                }
                3 | 4 => {
                    // ref / refs
                    if !skip && !self.elide_payload(ch, tte, tadr, qwc, hi, out) && !self.elide_direct(mem, ch, tte, tadr, qwc, out) {
                        copy_qw(mem, addr, qwc, out);
                    }
                    next = Some(after);
                }
                5 => {
                    // call
                    if !skip {
                        copy_qw(mem, after, qwc, out);
                    }
                    if asp >= 2 {
                        return DmaEnd::Fault;
                    }
                    asr[asp as usize] = after.wrapping_add(qwc * 16);
                    if skip && called.is_none() {
                        called = Some((asp, tadr));
                    }
                    asp += 1;
                    next = Some(addr);
                }
                6 => {
                    // ret
                    if !skip {
                        copy_qw(mem, after, qwc, out);
                    }
                    if asp > 0 {
                        asp -= 1;
                        called = called.filter(|c| c.0 < asp);
                        next = Some(asr[asp as usize]);
                    } else {
                        next = None;
                    }
                }
                _ => {
                    // end
                    if !skip {
                        copy_qw(mem, after, qwc, out);
                    }
                    next = None;
                }
            }
            if skip {
                chunks.push(DmaChunk { tag_addr: mark, start: chunk_start, end: chunk_start });
            } else {
                self.chunk(chunks, tadr, chunk_start, out.len());
            }
            if irq && tie {
                self.finish_chain(ch, tadr, asp, asr);
                return DmaEnd::TagIrq;
            }
            match next {
                Some(n) => tadr = n,
                None => {
                    self.finish_chain(ch, tadr, asp, asr);
                    return DmaEnd::Done;
                }
            }
        }
        DmaEnd::Fault
    }

    /// Leaves out a tag's payload in elided lines when the tag's own
    /// VIFcodes end in an `UNPACK` of exactly that payload (see
    /// [`elide_codes`]): the `UNPACK` becomes a `NOP`. False: capture it.
    fn elide_payload(&mut self, ch: Channel, tte: bool, tadr: u32, qwc: u32, hi: u64, out: &mut [u8]) -> bool {
        if !(tte && self.track && ch == Channel::Vif1 && qwc > 0 && self.elide.covers(tadr)) {
            return false;
        }
        let Some(codes) = elide_codes(hi, qwc) else { return false };
        let at = out.len() - 8;
        out[at..].copy_from_slice(&codes.to_le_bytes());
        self.elide.bytes += u64::from(qwc) * 16;
        true
    }

    /// Leaves out a texture send the PC side already holds (see
    /// [`Elide::set_direct`]): both codes become `NOP`s and its image
    /// data is not captured. False: capture it.
    fn elide_direct(&mut self, mem: &mut dyn GuestMem, ch: Channel, tte: bool, tadr: u32, qwc: u32, out: &mut [u8]) -> bool {
        if !(tte && self.track && ch == Channel::Vif1 && self.elide.direct_ok(tadr, |a| mem.read_u64(bus(a) + (a & 8)))) {
            return false;
        }
        let at = out.len() - 8;
        out[at..].fill(0);
        self.elide.bytes += u64::from(qwc) * 16;
        true
    }

    /// The scratchpad channels move data between main memory and the
    /// 16 KB scratchpad (`SADR`): toSPR from `MADR` (normal, interleave or
    /// source-chain mode) into scratchpad, fromSPR from scratchpad to `MADR`
    /// (normal, interleave or destination-chain mode). The game builds
    /// vertex data in scratchpad and copies it into its VIF packets this
    /// way. The moved bytes are also captured, as for every channel.
    fn run_spr(
        &mut self,
        mem: &mut dyn GuestMem,
        ch: Channel,
        chcr: u32,
        mode: u32,
        out: &mut Vec<u8>,
    ) -> DmaEnd {
        let mut sadr = self.chan_reg(ch, SADR) & SPR_MASK;
        let sqwc = self.reg(D_SQWC) as u32;
        // Interleave: TQWC quadwords moved, SQWC skipped, on the memory side.
        let (skip, take) = if mode == 2 {
            (sqwc & 0xff, (sqwc >> 16) & 0xff)
        } else {
            (0, 0)
        };
        let end = if ch == Channel::ToSpr {
            let end = if mode == 1 {
                // Source chain: tags in memory, payload into scratchpad.
                self.run_chain(mem, ch, chcr, out, &mut Vec::new())
            } else {
                let madr = self.chan_reg(ch, MADR);
                let qwc = self.chan_reg(ch, QWC) & 0xffff;
                let madr = interleave(madr, qwc, skip, take, |a, n| copy_qw(mem, a, n, out));
                self.set_chan_reg(ch, MADR, madr);
                self.set_chan_reg(ch, QWC, 0);
                DmaEnd::Done
            };
            spr_write(mem, &mut sadr, out);
            end
        } else if mode == 1 {
            // Destination chain: tags come from scratchpad and name where
            // the quadwords after them go.
            self.from_spr_chain(mem, ch, chcr, &mut sadr, out)
        } else {
            let madr = self.chan_reg(ch, MADR);
            let qwc = self.chan_reg(ch, QWC) & 0xffff;
            spr_read(mem, &mut sadr, qwc, out);
            let mut at = 0;
            let madr = interleave(madr, qwc, skip, take, |a, n| {
                let len = n as usize * 16;
                mem.write_bytes(bus(a), &out[at..at + len]);
                if self.track {
                    self.dma_writes.push((a, len as u32));
                }
                at += len;
            });
            self.set_chan_reg(ch, MADR, madr);
            self.set_chan_reg(ch, QWC, 0);
            DmaEnd::Done
        };
        self.set_chan_reg(ch, SADR, sadr);
        end
    }

    fn from_spr_chain(
        &mut self,
        mem: &mut dyn GuestMem,
        ch: Channel,
        chcr: u32,
        sadr: &mut u32,
        out: &mut Vec<u8>,
    ) -> DmaEnd {
        let tie = chcr & CHCR_TIE != 0;
        for _ in 0..MAX_TAGS {
            if out.len() > MAX_PAYLOAD {
                return DmaEnd::Fault;
            }
            let mut tag = Vec::with_capacity(16);
            spr_read(mem, sadr, 1, &mut tag);
            let lo = u64::from_le_bytes(tag[..8].try_into().unwrap_or([0; 8]));
            let qwc = (lo & 0xffff) as u32;
            let id = ((lo >> 28) & 7) as u8;
            let irq = lo >> 31 & 1 != 0;
            let addr = ((lo >> 32) as u32) & 0x8fff_fff0;
            let start = out.len();
            spr_read(mem, sadr, qwc, out);
            mem.write_bytes(bus(addr), &out[start..]);
            if self.track {
                self.dma_writes.push((addr, (out.len() - start) as u32));
            }
            self.set_chan_reg(ch, MADR, addr.wrapping_add(qwc * 16));
            if irq && tie {
                return DmaEnd::TagIrq;
            }
            match id {
                0 | 1 => {}
                7 => return DmaEnd::Done,
                _ => return DmaEnd::Fault,
            }
        }
        DmaEnd::Fault
    }

    fn finish_chain(&mut self, ch: Channel, tadr: u32, asp: u32, asr: [u32; 2]) {
        self.set_chan_reg(ch, TADR, tadr);
        self.set_chan_reg(ch, ASR0, asr[0]);
        self.set_chan_reg(ch, ASR1, asr[1]);
        let chcr = self.chan_reg(ch, CHCR);
        self.set_chan_reg(ch, CHCR, (chcr & !0x30) | (asp << 4));
    }
}

/// `D_SQWC`: interleave skip (bits 0-7) and transfer (bits 16-23) counts.
const D_SQWC: u32 = 0x1000_e030;
/// The port keeps scratchpad at its EE address.
const SPR_BASE: u32 = 0x7000_0000;
const SPR_MASK: u32 = 0x3ff0;

/// Where a DMA address lands in guest memory: bit 31 selects scratchpad.
fn bus(addr: u32) -> u32 {
    if addr & 0x8000_0000 != 0 {
        SPR_BASE | (addr & SPR_MASK)
    } else {
        physical(addr & !0xf)
    }
}

fn copy_qw(mem: &mut dyn GuestMem, addr: u32, qwc: u32, out: &mut Vec<u8>) {
    if qwc == 0 {
        return;
    }
    mem.append_bytes(bus(addr), qwc as usize * 16, out);
}

/// Walks `qwc` quadwords of the memory side from `madr`: all at once, or in
/// blocks of `take` with `skip` quadwords between them (interleave mode).
/// Returns the final `MADR`.
fn interleave(
    mut madr: u32,
    mut qwc: u32,
    skip: u32,
    take: u32,
    mut each: impl FnMut(u32, u32),
) -> u32 {
    if take == 0 {
        each(madr, qwc);
        return madr.wrapping_add(qwc * 16);
    }
    while qwc > 0 {
        let n = qwc.min(take);
        each(madr, n);
        madr = madr.wrapping_add(n * 16);
        qwc -= n;
        if n == take {
            madr = madr.wrapping_add(skip * 16);
        }
    }
    madr
}

/// Reads `qwc` quadwords from scratchpad at `sadr`, wrapping at 16 KB.
fn spr_read(mem: &mut dyn GuestMem, sadr: &mut u32, qwc: u32, out: &mut Vec<u8>) {
    let mut q = [0u8; 16];
    for _ in 0..qwc {
        mem.read_bytes(SPR_BASE | *sadr, &mut q);
        out.extend_from_slice(&q);
        *sadr = (*sadr + 16) & SPR_MASK;
    }
}

/// Writes `data` (whole quadwords) to scratchpad at `sadr`, wrapping at 16 KB.
fn spr_write(mem: &mut dyn GuestMem, sadr: &mut u32, data: &[u8]) {
    for q in data.chunks_exact(16) {
        mem.write_bytes(SPR_BASE | *sadr, q);
        *sadr = (*sadr + 16) & SPR_MASK;
    }
}

const TAG: u32 = u32::from_le_bytes(*b"HWR1");

impl Snapshot for Hardware {
    fn save(&self, w: &mut Writer) {
        w.section(TAG);
        w.len(self.regs.len());
        for (&a, &v) in &self.regs {
            w.u32(a);
            w.u64(v);
        }
        // Captured packets and the log are output, drained every tick:
        // a snapshot is taken between ticks, when both are empty.
    }

    fn load(r: &mut Reader<'_>) -> Result<Self, SnapError> {
        r.section(TAG)?;
        let mut regs = BTreeMap::new();
        for _ in 0..r.len(1 << 16)? {
            let a = r.u32()?;
            regs.insert(a, r.u64()?);
        }
        Ok(Hardware {
            regs,
            packets: Vec::new(),
            log: Vec::new(),
            track: false,
            dma_writes: Vec::new(),
            elide: Elide::default(),
            gather: Default::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elide_codes_only_a_whole_unpack() {
        // STCYCL 1,1 then UNPACK V4-32 x24: 24 qwords.
        let hi = 0x0101u64 | (0x0101u64 << 24) | ((0x6c18_0000u64 | 0x8000) << 32);
        assert_eq!(elide_codes(hi, 24), Some(hi & 0xffff_ffff));
        assert_eq!(elide_codes(hi, 23), None);
        // DIRECT (image data) is never left out.
        assert_eq!(elide_codes(0x5000_0010u64 << 32, 16), None);
        // V3-16 x10: 60 bytes -> 4 qwords.
        assert_eq!(elide_codes(0x6900_0000u64 << 32 | 0x000a_0000u64 << 32, 4), Some(0));
        // Filling write (WL 4 > CL 2) changes the size.
        assert_eq!(elide_codes(0x0100_0402u64 | (0x6c18_0000u64 << 32), 24), None);
        let mut e = Elide::default();
        e.set(vec![(0x200, 0x300), (0x100, 0x180), (0x170, 0x210)]);
        assert!(e.covers(0x100) && e.covers(0x20f) && e.covers(0x2ff));
        assert!(!e.covers(0xff) && !e.covers(0x300));
        // Added later, joining two and standing alone.
        e.add([(0x500, 0x500), (0x400, 0x480), (0x300, 0x320)]);
        e.add([(0x90, 0x100)]);
        assert!(e.covers(0x90) && e.covers(0x31f) && e.covers(0x400));
        assert!(!e.covers(0x320) && !e.covers(0x480) && !e.covers(0x500));
        assert_eq!(e.ranges, vec![(0x90, 0x320), (0x400, 0x480)]);
        e.set([(0x10, 0x20)]);
        assert!(e.covers(0x10) && !e.covers(0x90));
    }
    use crate::mem::PagedMem;

    /// A texture send at `at`: header to `dbp`, `qwc` quadwords of pixels.
    fn tex_send(m: &mut PagedMem, at: u32, dbp: u64, qwc: u64, pixels: u32) {
        m.write_u64(at, 6 | 1 << 28);
        m.write_u64(at + 8, 0x5000_0006 << 32);
        let gif = [0x1000_0000_0000_0004, 0xe, dbp << 32, 0x50, 0, 0x51, 0, 0x52, 0, 0x53, qwc | 2 << 58, 0];
        for (i, w) in gif.into_iter().enumerate() {
            m.write_u64(at + 16 + 8 * i as u32, w);
        }
        m.write_u64(at + 0x70, qwc | 3 << 28 | u64::from(pixels) << 32);
        m.write_u64(at + 0x78, (0x5000_0000 | qwc) << 32);
    }

    /// The game builds a different texture's send where a skipped one was:
    /// both parts must come through, never the pixels without the header.
    #[test]
    fn a_texture_send_is_left_out_whole_or_not_at_all() {
        let run = |change: &dyn Fn(&mut PagedMem)| {
            let mut m = PagedMem::new();
            fill(&mut m, 0x8000, 8, 0xaa);
            fill(&mut m, 0x9000, 8, 0xbb);
            tex_send(&mut m, 0x1000, 0x3000, 8, 0x8000);
            m.write_u64(0x1080, 7 << 28);
            m.write_u64(0x1088, 0);
            let mut hw = Hardware::new();
            hw.set_tracking(true);
            let send = TexSend::read(0x1000, |a| m.read_u64(a));
            hw.elide.set_direct([(0x1000, send)]);
            change(&mut m);
            hw.write(&mut m, 0x1000_9030, 0x1000);
            hw.write(&mut m, 0x1000_9000, 0x145); // chain, TTE, STR
            hw.take_packets().remove(0).data
        };
        // Unchanged: three tags, no payload, no codes.
        assert_eq!(run(&|_| {}), vec![0; 48]);
        let whole = 48 + 6 * 16 + 8 * 16;
        // Other pixels (the header tag reads the same as before).
        let d = run(&|m| tex_send(m, 0x1000, 0x3000, 8, 0x9000));
        assert_eq!((d.len(), d[12..16].to_vec()), (whole, vec![6, 0, 0, 0x50]));
        // The same pixels sent somewhere else.
        assert_eq!(run(&|m| tex_send(m, 0x1000, 0x3100, 8, 0x8000)).len(), whole);
        // A different size.
        assert_eq!(run(&|m| tex_send(m, 0x1000, 0x3000, 4, 0x8000)).len(), whole - 4 * 16);
    }

    fn tag(m: &mut PagedMem, at: u32, id: u64, qwc: u64, addr: u32, irq: bool) {
        let lo = qwc | (id << 28) | (u64::from(irq) << 31) | (u64::from(addr) << 32);
        m.write_u64(at, lo);
        m.write_u64(at + 8, 0x1122_3344_5566_7788);
    }

    fn fill(m: &mut PagedMem, at: u32, qwc: u32, byte: u8) {
        for i in 0..qwc * 16 {
            m.write_u8(at + i, byte);
        }
    }

    #[test]
    fn empty_tags_are_left_out() {
        let mut m = PagedMem::new();
        // next (empty) -> cnt with one qword -> end.
        m.write_u64(0x1000, (2 << 28) | (0x1010u64 << 32));
        m.write_u64(0x1008, 0);
        m.write_u64(0x1010, (1 << 28) | 1);
        m.write_u64(0x1018, 0);
        fill(&mut m, 0x1020, 1, 0xcd);
        m.write_u64(0x1030, 7 << 28);
        m.write_u64(0x1038, 0);
        let mut hw = Hardware::new();
        hw.set_tracking(true);
        hw.write(&mut m, 0x1000_9030, 0x1000);
        hw.write(&mut m, 0x1000_9000, 0x145); // chain, TTE, STR
        let p = hw.take_packets().remove(0);
        // The cnt tag's codes and qword, then the end tag; no empty chunk.
        assert_eq!(p.data.len(), 16 + 16 + 16);
        assert_eq!(p.chunks.first().map(|c| c.tag_addr), Some(0x1010));
    }

    #[test]
    fn what_a_left_out_line_calls_goes_with_it() {
        let mut m = PagedMem::new();
        // A claimed line calls a chain nobody claimed; a kept line follows.
        tag(&mut m, 0x1000, 5, 0, 0x2000, false);
        tag(&mut m, 0x1010, 1, 1, 0, false);
        fill(&mut m, 0x1020, 1, 0xc3);
        // The same chain called from a kept line is captured.
        tag(&mut m, 0x1030, 5, 0, 0x2000, false);
        tag(&mut m, 0x1040, 7, 0, 0, false);
        tag(&mut m, 0x2000, 1, 1, 0, false);
        fill(&mut m, 0x2010, 1, 0xd4);
        tag(&mut m, 0x2020, 6, 0, 0, false);
        let mut hw = Hardware::new();
        hw.set_tracking(true);
        hw.elide.set([(0x1000, 0x1010)]);
        hw.write(&mut m, 0x1000_9030, 0x1000);
        hw.write(&mut m, 0x1000_9000, 0x145); // chain, TTE, STR
        let p = hw.take_packets().remove(0);
        assert_eq!(p.data.iter().filter(|&&b| b == 0xd4).count(), 16);
        assert_eq!(p.data.iter().filter(|&&b| b == 0xc3).count(), 16);
        // The chain's empty chunks carry the calling line's address.
        let left: Vec<u32> = p.chunks.iter().filter(|c| c.start == c.end).map(|c| c.tag_addr).collect();
        assert_eq!(left, [0x1000, 0x1000, 0x1000]);
    }

    #[test]
    fn normal_mode_copies_qwc_and_clears_str() {
        let mut m = PagedMem::new();
        fill(&mut m, 0x10_0000, 2, 0xab);
        let mut hw = Hardware::new();
        hw.write(&mut m, 0x1000_a010, 0x10_0000);
        hw.write(&mut m, 0x1000_a020, 2);
        hw.write(&mut m, 0x1000_a000, 0x101);
        let p = hw.take_packets();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].channel, Channel::Gif);
        assert_eq!(p[0].data, vec![0xab; 32]);
        assert_eq!(hw.read(0x1000_a000) & 0x100, 0);
        assert_eq!(hw.reg(0x1000_a020), 0);
        assert_eq!(hw.reg(0x1000_a010), 0x10_0020);
    }

    #[test]
    fn chain_cnt_next_ref_call_ret_end() {
        let mut m = PagedMem::new();
        // 0x1000: cnt 1 -> data 0x11, next tag at 0x1020
        tag(&mut m, 0x1000, 1, 1, 0, false);
        fill(&mut m, 0x1010, 1, 0x11);
        // 0x1020: call 1 -> data 0x22, sub at 0x2000, return to 0x1040
        tag(&mut m, 0x1020, 5, 1, 0x2000, false);
        fill(&mut m, 0x1030, 1, 0x22);
        // 0x2000: ref 1 -> data at 0x3000 (0x33), next 0x2010
        tag(&mut m, 0x2000, 3, 1, 0x3000, false);
        fill(&mut m, 0x3000, 1, 0x33);
        // 0x2010: ret 0
        tag(&mut m, 0x2010, 6, 0, 0, false);
        // 0x1040: next 1 -> data 0x44, then tag at 0x4000
        tag(&mut m, 0x1040, 2, 1, 0x4000, false);
        fill(&mut m, 0x1050, 1, 0x44);
        // 0x4000: end 1 -> 0x55
        tag(&mut m, 0x4000, 7, 1, 0, false);
        fill(&mut m, 0x4010, 1, 0x55);

        let mut hw = Hardware::new();
        hw.write(&mut m, 0x1000_9030, 0x1000);
        hw.write(&mut m, 0x1000_9000, 0x105); // chain, STR
        let p = hw.take_packets();
        let want: Vec<u8> = [0x11u8, 0x22, 0x33, 0x44, 0x55]
            .iter()
            .flat_map(|&b| [b; 16])
            .collect();
        assert_eq!(p[0].data, want);
        assert_eq!(p[0].end, DmaEnd::Done);
        assert_eq!(hw.reg(0x1000_9030), 0x4000);
    }

    #[test]
    fn tracking_records_the_tag_of_every_chunk() {
        let mut m = PagedMem::new();
        tag(&mut m, 0x1000, 1, 1, 0, false); // cnt -> 0x1010
        fill(&mut m, 0x1010, 1, 0x11);
        tag(&mut m, 0x1020, 3, 2, 0x3000, false); // ref 2 qw at 0x3000
        fill(&mut m, 0x3000, 2, 0x33);
        tag(&mut m, 0x1030, 7, 0, 0, false); // end
        let run = |track: bool, m: &mut PagedMem| {
            let mut hw = Hardware::new();
            hw.set_tracking(track);
            hw.write(m, 0x1000_9030, 0x1000);
            hw.write(m, 0x1000_9000, 0x105);
            hw.take_packets().remove(0)
        };
        let off = run(false, &mut m);
        assert!(off.chunks.is_empty());
        let on = run(true, &mut m);
        assert_eq!(on.data, off.data);
        assert_eq!(
            on.chunks,
            vec![
                DmaChunk { tag_addr: 0x1000, start: 0, end: 16 },
                DmaChunk { tag_addr: 0x1020, start: 16, end: 48 },
            ]
        );
    }

    #[test]
    fn tte_includes_tag_words_and_tie_stops() {
        let mut m = PagedMem::new();
        tag(&mut m, 0x1000, 1, 0, 0, true);
        tag(&mut m, 0x1010, 7, 0, 0, false);
        let mut hw = Hardware::new();
        hw.write(&mut m, 0x1000_9030, 0x1000);
        hw.write(&mut m, 0x1000_9000, 0x1c5); // chain, TTE, TIE, STR
        let p = hw.take_packets();
        assert_eq!(p[0].end, DmaEnd::TagIrq);
        assert_eq!(p[0].data.len(), 16);
        assert_eq!(&p[0].data[..8], &[0; 8]);
        assert_eq!(&p[0].data[8..], &0x1122_3344_5566_7788u64.to_le_bytes());
    }

    #[test]
    fn runaway_chain_faults() {
        let mut m = PagedMem::new();
        tag(&mut m, 0x1000, 2, 0, 0x1000, false); // next -> itself
        let mut hw = Hardware::new();
        hw.write(&mut m, 0x1000_a030, 0x1000);
        hw.write(&mut m, 0x1000_a000, 0x105);
        assert_eq!(hw.take_packets()[0].end, DmaEnd::Fault);
    }

    #[test]
    fn csr_field_flips_and_events_clear() {
        let mut m = PagedMem::new();
        let mut hw = Hardware::new();
        assert_eq!(hw.field(), 0);
        hw.vblank();
        assert_eq!(hw.field(), 1);
        assert_ne!(hw.read(GS_CSR) & CSR_VSINT, 0);
        hw.write(&mut m, GS_CSR, CSR_VSINT);
        assert_eq!(hw.read(GS_CSR) & CSR_VSINT, 0);
        assert_eq!(hw.field(), 1);
    }

    #[test]
    fn snapshot_round_trip() {
        let mut m = PagedMem::new();
        let mut hw = Hardware::new();
        hw.write(&mut m, 0x1200_0070, 0x1234);
        hw.vblank();
        hw.take_log();
        let back = Hardware::from_bytes(&hw.to_bytes()).unwrap();
        assert_eq!(back, hw);
    }

    #[test]
    fn from_spr_copies_scratchpad_into_ram() {
        let mut m = PagedMem::new();
        fill(&mut m, 0x7000_0f00, 2, 0x5a);
        let mut hw = Hardware::new();
        let ch = Channel::FromSpr.base();
        hw.write(&mut m, ch + SADR, 0xf00);
        hw.write(&mut m, ch + MADR, 0x20_0000);
        hw.write(&mut m, ch + QWC, 2);
        hw.write(&mut m, ch + CHCR, 0x100);
        for i in 0..32 {
            assert_eq!(m.read_u8(0x20_0000 + i), 0x5a);
        }
        assert_eq!(hw.reg(ch + SADR), 0xf20);
        assert_eq!(hw.reg(ch + MADR), 0x20_0020);
        assert_eq!(hw.take_packets()[0].data, vec![0x5a; 32]);
    }

    #[test]
    fn to_spr_copies_ram_into_scratchpad_with_interleave() {
        let mut m = PagedMem::new();
        // Blocks of 1 quadword, skipping 2: 0x11 at 0x1000, 0x22 at 0x1030.
        fill(&mut m, 0x1000, 1, 0x11);
        fill(&mut m, 0x1010, 2, 0xee);
        fill(&mut m, 0x1030, 1, 0x22);
        let mut hw = Hardware::new();
        hw.write(&mut m, D_SQWC, (1 << 16) | 2);
        let ch = Channel::ToSpr.base();
        hw.write(&mut m, ch + SADR, 0x3ff0);
        hw.write(&mut m, ch + MADR, 0x1000);
        hw.write(&mut m, ch + QWC, 2);
        hw.write(&mut m, ch + CHCR, 0x108);
        // The second quadword wraps to the start of scratchpad.
        assert_eq!(m.read_u8(0x7000_3ff0), 0x11);
        assert_eq!(m.read_u8(0x7000_0000), 0x22);
        assert_eq!(hw.reg(ch + SADR), 0x10);
    }

    #[test]
    fn chain_tag_with_bit_31_reads_scratchpad() {
        let mut m = PagedMem::new();
        fill(&mut m, 0x7000_0100, 1, 0x77);
        fill(&mut m, 0x0000_0100, 1, 0x99);
        tag(&mut m, 0x1000, 0, 1, 0x8000_0100, false);
        let mut hw = Hardware::new();
        hw.write(&mut m, 0x1000_9030, 0x1000);
        hw.write(&mut m, 0x1000_9000, 0x104);
        assert_eq!(hw.take_packets()[0].data, vec![0x77; 16]);
    }
}

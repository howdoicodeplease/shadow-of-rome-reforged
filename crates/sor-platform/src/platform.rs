//! [`Platform`]: every guarded Sony entry point the game calls, dispatched
//! by its retail address, over one snapshot-able state.
//!
//! The runtime routes a ported function's `Guest::call(addr, ..)` here when
//! `addr` is a platform entry ([`is_entry`]), and its hardware-register
//! loads and stores to [`Platform::hw_read`] / [`Platform::hw_write`]. After
//! each call it asks the kernel which thread runs ([`Kernel::running`]) and
//! drains [`Kernel::take_handler`] (interrupt-context guest calls).

use crate::cdvd::{Cdvd, Disc, CD_COMPLETE, DISK_TYPE_PS2DVD};
use crate::hw::Hardware;
use crate::kernel::{Kernel, ThreadParam};
use crate::hw::Channel;
use crate::libgraph::{self, GsSys, INTC_VBLANK_START};
use crate::mpeg::Mpeg;
use crate::mc::MemoryCards;
use crate::mem::GuestMem;
use crate::pad::Pads;
use crate::printf;
use crate::sif::{IopServices, NoIop, Sif};
use crate::snapshot::{Reader, SnapError, Snapshot, Writer};
use crate::{libdev, libdma};

/// One platform entry: retail address, SDK name, and what this crate does
/// for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub addr: u32,
    pub name: &'static str,
    pub how: How,
}

/// How an entry is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// Ported from the retail code (pure parts) and verified on ee-oracle;
    /// only its kernel/hardware edges are modelled.
    Ported,
    /// Replaced by a model of the service (kernel, IOP, drive, card, pad).
    Hle,
    /// Accepted and answered so the game proceeds, without the service
    /// behind it yet (open work, listed in the ADR).
    Stub,
}

macro_rules! entries {
    ($($addr:literal $name:literal $how:ident,)*) => {
        /// Every entry, sorted by address.
        pub const ENTRIES: &[Entry] = &[$(Entry { addr: $addr, name: $name, how: How::$how },)*];
    };
}

entries! {
    0x1003c8 "sceGsResetGraph" Ported,
    0x100568 "sceGsResetPath" Ported,
    0x100db0 "sceGsPutDrawEnv" Ported,
    0x100e98 "sceGsSetDefDBuff" Ported,
    0x101130 "sceGsSyncV" Ported,
    0x1011c8 "sceGsSyncPath" Ported,
    0x1016c8 "sceGsExecLoadImage" Ported,
    0x101848 "sceGsSyncVCallback" Ported,
    0x101ac8 "sceGsSetDefDBuffDc" Ported,
    0x101f30 "sceDmaReset" Ported,
    0x1022a0 "sceDmaSendN" Ported,
    0x102318 "sceDmaSendI" Ported,
    0x1024d8 "sceDmaSync" Ported,
    0x103ce8 "sceDevVif0Reset" Ported,
    0x108be8 "sceMpegCreate" Hle,
    0x109790 "sceMpegInit" Hle,
    0x109888 "sceMpegGetPicture" Hle,
    0x109928 "sceMpegReset" Hle,
    0x10da80 "sceMpegDemuxPssRing" Hle,
    0x10ea60 "SetAlarm" Hle,
    0x10eae0 "CreateThread" Hle,
    0x10eaf0 "DeleteThread" Hle,
    0x10eb30 "TerminateThread" Hle,
    0x10eb70 "ChangeThreadPriority" Hle,
    0x10ebd0 "GetThreadId" Hle,
    0x10ec00 "SleepThread" Hle,
    0x10ec10 "WakeupThread" Hle,
    0x10ec50 "SuspendThread" Hle,
    0x10ec70 "ResumeThread" Hle,
    0x10ece0 "CreateSema" Hle,
    0x10ecf0 "DeleteSema" Hle,
    0x10ed00 "SignalSema" Hle,
    0x10ed10 "iSignalSema" Hle,
    0x10ed20 "WaitSema" Hle,
    0x10ed30 "PollSema" Hle,
    0x10ef60 "FlushCache" Hle,
    0x10f080 "sceSifDmaStat" Hle,
    0x10f090 "isceSifDmaStat" Hle,
    0x10f0a0 "sceSifSetDma" Hle,
    0x10f0b0 "isceSifSetDma" Hle,
    0x10f5d8 "SyncDCache" Hle,
    0x10f658 "iSyncDCache" Hle,
    0x10f7c0 "DisableIntc" Hle,
    0x10fba8 "iWakeupThread" Hle,
    0x10fe20 "StartThread" Hle,
    0x1122a0 "sceSifInitRpc" Hle,
    0x112a48 "sceSifBindRpc" Hle,
    0x112c28 "sceSifCallRpc" Hle,
    0x113318 "sceSifRpcLoop" Hle,
    0x114068 "sceOpen" Hle,
    0x1142f8 "sceClose" Hle,
    0x114470 "sceLseek" Hle,
    0x1146b0 "sceRead" Hle,
    0x116f90 "sceSifInitIopHeap" Hle,
    0x117018 "sceSifAllocIopHeap" Hle,
    0x117ee0 "sceSifLoadModule" Hle,
    0x1183c0 "sceSifSyncIop" Hle,
    0x118410 "sceSifRebootIop" Hle,
    0x119458 "Exit" Hle,
    0x120190 "sceCdSearchFile" Hle,
    0x1203a0 "sceCdSync" Hle,
    0x1206b8 "sceCdInit" Hle,
    0x120bb8 "sceCdDiskReady" Hle,
    0x120dd8 "sceCdRead" Hle,
    0x121050 "sceCdGetDiskType" Hle,
    0x121078 "sceCdGetError" Hle,
    0x121110 "sceCdMmode" Hle,
    0x121208 "sceMcInit" Hle,
    0x121618 "sceMcOpen" Hle,
    0x121740 "sceMcMkdir" Hle,
    0x121778 "sceMcClose" Hle,
    0x121838 "sceMcSeek" Hle,
    0x1219c8 "sceMcRead" Hle,
    0x121ae0 "sceMcWrite" Hle,
    0x121c58 "sceMcSync" Hle,
    0x121d78 "sceMcGetInfo" Hle,
    0x121f68 "sceMcGetDir" Hle,
    0x122148 "sceMcChdir" Hle,
    0x122288 "sceMcFormat" Hle,
    0x126f60 "printf" Hle,
    0x127190 "sprintf" Hle,
    0x274ed8 "scePadInit" Hle,
    0x2752e0 "scePadPortOpen" Hle,
    0x275630 "scePadRead" Hle,
    0x2756e8 "scePadGetState" Hle,
    0x275890 "scePadGetReqState" Hle,
    0x275b58 "scePadInfoMode" Hle,
    0x275c90 "scePadSetMainMode" Hle,
    0x275d48 "scePadSetActDirect" Hle,
    0x275e08 "scePadSetActAlign" Hle,
    0x276048 "scePadInfoPressMode" Hle,
    0x2760a8 "scePadEnterPressMode" Hle,
}

/// True for a platform entry address.
pub fn is_entry(addr: u32) -> bool {
    entry(addr).is_some()
}

pub fn entry(addr: u32) -> Option<&'static Entry> {
    // Asked for every game call, and nearly every one misses: a bit per
    // (addr / 4) mod 4096 turns those away before the search.
    const FILTER: [u64; 64] = {
        let mut f = [0u64; 64];
        let mut i = 0;
        while i < ENTRIES.len() {
            let k = (ENTRIES[i].addr >> 2) & 4095;
            f[(k >> 6) as usize] |= 1 << (k & 63);
            i += 1;
        }
        f
    };
    let k = (addr >> 2) & 4095;
    if FILTER[(k >> 6) as usize] & (1 << (k & 63)) == 0 {
        return None;
    }
    ENTRIES
        .binary_search_by_key(&addr, |e| e.addr)
        .ok()
        .map(|i| &ENTRIES[i])
}

/// Ways a call can leave the normal flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The game called `Exit` with this status.
    Exit(i32),
}

/// The whole platform: kernel, hardware, drive, cards, pads, IOP.
pub struct Platform {
    pub kernel: Kernel,
    pub hw: Hardware,
    pub gs: GsSys,
    pub cdvd: Cdvd,
    pub mc: MemoryCards,
    pub pads: Pads,
    pub sif: Sif,
    /// `printf` output, oldest first (drained by the host).
    pub log: Vec<Vec<u8>>,
    pub event: Option<Event>,
    /// The player's disc image (not state: re-attached after a load).
    pub disc: Option<Box<dyn Disc + Send>>,
    /// The IOP-side services (not state of the console: the audio layer).
    pub iop: Box<dyn IopServices + Send>,
    /// libmpeg and the IPU (movie playback; host state, not saved).
    pub mpeg: Mpeg,
}

impl std::fmt::Debug for Platform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Platform")
            .field("kernel", &self.kernel)
            .field("cdvd", &self.cdvd)
            .field("pads", &self.pads)
            .field("sif", &self.sif)
            .field("disc", &self.disc.is_some())
            .finish_non_exhaustive()
    }
}

/// Integer argument `i` (missing arguments read as 0, as registers the
/// caller did not set would hold whatever; ported callers always pass the
/// declared ones).
fn arg(a: &[u64], i: usize) -> u64 {
    a.get(i).copied().unwrap_or(0)
}
fn u(a: &[u64], i: usize) -> u32 {
    arg(a, i) as u32
}
fn s(a: &[u64], i: usize) -> i32 {
    arg(a, i) as i32
}
/// Sign-extends a 32-bit result into `$v0`.
fn ret(v: i32) -> u64 {
    v as i64 as u64
}

impl Platform {
    /// A console at power-on with `gp` as the game's `$gp`.
    pub fn new(gp: u32) -> Self {
        Platform {
            kernel: Kernel::new(gp),
            hw: Hardware::new(),
            gs: GsSys::new(),
            cdvd: Cdvd::new(),
            mc: MemoryCards::new(),
            pads: Pads::new(),
            sif: Sif::new(),
            log: Vec::new(),
            event: None,
            disc: None,
            iop: Box::new(NoIop),
            mpeg: Mpeg::new(),
        }
    }

    /// A hardware-register load.
    pub fn hw_read(&mut self, addr: u32) -> u64 {
        self.hw.read(addr)
    }

    /// A hardware-register store.
    pub fn hw_write(&mut self, mem: &mut dyn GuestMem, addr: u32, v: u64) {
        self.hw.write(mem, addr, v);
        // What reaches the IPU is the movie's video stream.
        for p in self.hw.take_channel_packets(Channel::ToIpu) {
            self.mpeg.ipu_dma(&p.data);
        }
    }

    /// One VBlank (call once per sim tick, between ticks): VSync handlers
    /// registered through INTC are queued, then time moves and waiters
    /// wake.
    pub fn vblank(&mut self) {
        self.iop.vblank(&mut self.sif.iop_ram);
        self.hw.vblank();
        if self.kernel.intc_mask & (1 << INTC_VBLANK_START) != 0 {
            let handlers: Vec<u32> = self.gs.handlers_for(INTC_VBLANK_START).collect();
            for h in handlers {
                self.kernel.queue_handler(h, vec![INTC_VBLANK_START]);
            }
        }
        self.kernel.vblank();
    }

    /// Answers a call to platform entry `addr`. `None` when `addr` is not a
    /// platform entry. Integer arguments in EABI order (a0-a3, t0-t3, then
    /// stack slots).
    pub fn call(&mut self, mem: &mut dyn GuestMem, addr: u32, a: &[u64]) -> Option<u64> {
        let k = &mut self.kernel;
        let v: u64 = match addr {
            // ---- libgraph / libdma (ported) ----
            0x1003c8 => {
                libgraph::sce_gs_reset_graph(
                    mem,
                    &mut self.hw,
                    k,
                    &mut self.gs,
                    arg(a, 0) as i16,
                    arg(a, 1) as i16,
                    arg(a, 2) as i16,
                    arg(a, 3) as i16,
                );
                0
            }
            0x100568 => {
                libgraph::sce_gs_reset_path(mem, &mut self.hw);
                0
            }
            0x100db0 => ret(libgraph::sce_gs_put_draw_env(mem, &mut self.hw, u(a, 0))),
            0x100e98 => {
                libgraph::sce_gs_set_def_dbuff(
                    mem,
                    &mut self.hw,
                    &mut self.gs,
                    u(a, 0),
                    arg(a, 1) as i16,
                    arg(a, 2) as i16,
                    arg(a, 3) as i16,
                    arg(a, 4) as i16,
                    arg(a, 5) as i16,
                    arg(a, 6) as i16,
                );
                0
            }
            0x101130 => ret(libgraph::sce_gs_sync_v(
                mem,
                &mut self.hw,
                k,
                &mut self.gs,
                s(a, 0),
            )),
            0x1011c8 => ret(libgraph::sce_gs_sync_path(
                mem,
                &mut self.hw,
                s(a, 0),
                arg(a, 1) as u16,
            )),
            0x1016c8 => ret(libgraph::sce_gs_exec_load_image(
                mem,
                &mut self.hw,
                u(a, 0),
                u(a, 1),
            )),
            0x101848 => {
                ret(
                    libgraph::sce_gs_sync_v_callback(mem, &mut self.hw, k, &mut self.gs, u(a, 0))
                        as i32,
                )
            }
            0x101ac8 => {
                libgraph::sce_gs_set_def_dbuff_dc(
                    mem,
                    &mut self.hw,
                    &mut self.gs,
                    u(a, 0),
                    arg(a, 1) as i16,
                    arg(a, 2) as i16,
                    arg(a, 3) as i16,
                    arg(a, 4) as i16,
                    arg(a, 5) as i16,
                    arg(a, 6) as i16,
                );
                0
            }
            0x101f30 => ret(libdma::sce_dma_reset(mem, &mut self.hw, s(a, 0))),
            0x1022a0 => {
                libdma::sce_dma_send_n(mem, &mut self.hw, u(a, 0), u(a, 1), s(a, 2));
                0
            }
            0x102318 => {
                libdma::sce_dma_send_i(mem, &mut self.hw, u(a, 0), u(a, 1), s(a, 2));
                0
            }
            0x1024d8 => ret(libdma::sce_dma_sync(
                mem,
                &mut self.hw,
                u(a, 0),
                s(a, 1),
                s(a, 2),
            )),
            0x103ce8 => {
                libdev::sce_dev_vif0_reset(mem, &mut self.hw);
                0
            }

            // ---- libmpeg (movie playback, see `mpeg`) ----
            // GetPicture and DemuxPssRing call guest callbacks, so the
            // runtime drives them through `Mpeg::picture_step` and
            // `Mpeg::demux_step`; answered here only without a runtime.
            // The unguarded libmpeg routines (IsEnd, Delete, AddCallback,
            // AddStrCallback) reach `Mpeg::call` from the runtime too.
            0x109888 => ret(-1),
            0x10da80 => arg(a, 2) & 0xffff_ffff,
            0x108be8 | 0x109790 | 0x109928 => self.mpeg.call(mem, addr, a).unwrap_or(0),

            // ---- kernel ----
            0x10ea60 => ret(k.set_alarm(arg(a, 0) as u16, u(a, 1), u(a, 2))),
            0x10eae0 => {
                let p = ThreadParam::read(mem, u(a, 0));
                ret(k.create_thread(p))
            }
            0x10eaf0 => ret(k.delete_thread(s(a, 0))),
            0x10eb30 => ret(k.terminate_thread(s(a, 0))),
            0x10eb70 => ret(k.change_priority(s(a, 0), s(a, 1))),
            0x10ebd0 => ret(k.get_thread_id()),
            0x10ec00 => ret(k.sleep_thread()),
            0x10ec10 | 0x10fba8 => ret(k.wakeup_thread(s(a, 0))),
            0x10ec50 => ret(k.suspend_thread(s(a, 0))),
            0x10ec70 => ret(k.resume_thread(s(a, 0))),
            0x10ece0 => ret(k.create_sema(mem, u(a, 0))),
            0x10ecf0 => ret(k.delete_sema(s(a, 0))),
            0x10ed00 | 0x10ed10 => ret(k.signal_sema(s(a, 0))),
            0x10ed20 => ret(k.wait_sema(s(a, 0))),
            0x10ed30 => ret(k.poll_sema(s(a, 0))),
            0x10ef60 | 0x10f5d8 | 0x10f658 => 0, // caches: nothing to flush
            0x10f7c0 => ret(k.disable_intc(u(a, 0))),
            0x10fe20 => ret(k.start_thread(s(a, 0), u(a, 1))),
            0x119458 => {
                self.event = Some(Event::Exit(s(a, 0)));
                0
            }

            // ---- SIF / IOP ----
            0x10f080 | 0x10f090 => ret(self.sif.dma_stat(u(a, 0))),
            0x10f0a0 | 0x10f0b0 => ret(self.sif.set_dma(mem, u(a, 0), s(a, 1)) as i32),
            0x1122a0 | 0x116f90 => 0,
            0x112a48 => ret(self.sif.bind_rpc(mem, u(a, 0), u(a, 1))),
            0x112c28 => ret(self.sif.call_rpc(
                mem,
                k,
                &mut *self.iop,
                u(a, 0),
                u(a, 1),
                u(a, 2),
                u(a, 3),
                s(a, 4),
                u(a, 5),
                s(a, 6),
                u(a, 7),
                u(a, 8),
            )),
            0x113318 => {
                k.rpc_loop();
                0
            }
            0x117018 => ret(self.sif.alloc_iop_heap(u(a, 0)) as i32),
            0x117ee0 => ret(self.sif.load_module(mem, u(a, 0), s(a, 1), u(a, 2))),
            0x1183c0 | 0x118410 => 1, // sceSifSyncIop, sceSifRebootIop: done

            // ---- host I/O on cdrom0: ----
            0x114068 => {
                let d: Option<&mut dyn Disc> = match self.disc.as_mut() {
                    Some(b) => Some(b.as_mut()),
                    None => None,
                };
                ret(self.cdvd.open(d, mem, u(a, 0)))
            }
            0x1142f8 => ret(self.cdvd.close(s(a, 0))),
            0x114470 => ret(self.cdvd.lseek(s(a, 0), s(a, 1), s(a, 2))),
            0x1146b0 => {
                let d: Option<&mut dyn Disc> = match self.disc.as_mut() {
                    Some(b) => Some(b.as_mut()),
                    None => None,
                };
                ret(self.cdvd.read_file(d, mem, s(a, 0), u(a, 1), s(a, 2)))
            }

            // ---- libcdvd ----
            0x120190 => {
                let d: Option<&mut dyn Disc> = match self.disc.as_mut() {
                    Some(b) => Some(b.as_mut()),
                    None => None,
                };
                ret(self.cdvd.search_file(d, mem, u(a, 0), u(a, 1)))
            }
            0x1203a0 => 0, // sceCdSync: idle
            0x1206b8 => 1, // sceCdInit
            0x120bb8 => ret(CD_COMPLETE),
            0x120dd8 => {
                let d: Option<&mut dyn Disc> = match self.disc.as_mut() {
                    Some(b) => Some(b.as_mut()),
                    None => None,
                };
                ret(self.cdvd.read(d, mem, u(a, 0), u(a, 1), u(a, 2)))
            }
            0x121050 => ret(if self.disc.is_some() {
                DISK_TYPE_PS2DVD
            } else {
                0
            }),
            0x121078 => ret(self.cdvd.error),
            0x121110 => {
                self.cdvd.media_mode = s(a, 0);
                1
            }

            // ---- libmc ----
            0x121208 => ret(self.mc.init()),
            0x121618 => ret(self.mc.open(mem, s(a, 0), s(a, 1), u(a, 2), u(a, 3))),
            0x121740 => ret(self.mc.mkdir(mem, s(a, 0), s(a, 1), u(a, 2))),
            0x121778 => ret(self.mc.close(s(a, 0))),
            0x121838 => ret(self.mc.seek(s(a, 0), s(a, 1), s(a, 2))),
            0x1219c8 => ret(self.mc.read(mem, s(a, 0), u(a, 1), s(a, 2))),
            0x121ae0 => ret(self.mc.write(mem, s(a, 0), u(a, 1), s(a, 2))),
            0x121c58 => ret(self.mc.sync(mem, s(a, 0), u(a, 1), u(a, 2))),
            0x121d78 => ret(self
                .mc
                .get_info(mem, s(a, 0), s(a, 1), u(a, 2), u(a, 3), u(a, 4))),
            0x121f68 => {
                ret(self
                    .mc
                    .get_dir(mem, s(a, 0), s(a, 1), u(a, 2), u(a, 3), s(a, 4), u(a, 5)))
            }
            0x122148 => ret(self.mc.chdir(mem, s(a, 0), s(a, 1), u(a, 2), u(a, 3))),
            0x122288 => ret(self.mc.format(s(a, 0), s(a, 1))),

            // ---- newlib ----
            0x126f60 => {
                let (text, n) = printf::printf(mem, u(a, 0), a.get(1..).unwrap_or(&[]));
                self.log.push(text);
                ret(n)
            }
            0x127190 => ret(printf::sprintf(
                mem,
                u(a, 0),
                u(a, 1),
                a.get(2..).unwrap_or(&[]),
            )),

            // ---- libpad ----
            0x274ed8 => ret(self.pads.init()),
            0x2752e0 => ret(self.pads.port_open(s(a, 0), s(a, 1), u(a, 2))),
            0x275630 => ret(self.pads.read(mem, s(a, 0), s(a, 1), u(a, 2))),
            0x2756e8 => ret(self.pads.get_state(s(a, 0), s(a, 1))),
            0x275890 => ret(self.pads.get_req_state(s(a, 0), s(a, 1))),
            0x275b58 => ret(self.pads.info_mode(s(a, 0), s(a, 1), s(a, 2), s(a, 3))),
            0x275c90 => ret(self.pads.set_main_mode(s(a, 0), s(a, 1), s(a, 2), s(a, 3))),
            0x275d48 => ret(self.pads.set_act_direct(mem, s(a, 0), s(a, 1), u(a, 2))),
            0x275e08 => ret(self.pads.set_act_align(s(a, 0), s(a, 1))),
            0x276048 => ret(self.pads.info_press_mode(s(a, 0), s(a, 1))),
            0x2760a8 => ret(self.pads.enter_press_mode(s(a, 0), s(a, 1))),
            _ => return None,
        };
        Some(v)
    }
}

const TAG: u32 = u32::from_le_bytes(*b"PLT1");

/// Platform state without host attachments (disc, IOP services).
impl Platform {
    /// Saves every piece of platform state. Take it between ticks, after
    /// the host drained the outputs (packets, IOP commands, log).
    pub fn save_state(&self, w: &mut Writer) {
        w.section(TAG);
        self.kernel.save(w);
        self.hw.save(w);
        self.gs.save(w);
        self.cdvd.save(w);
        self.mc.save(w);
        self.pads.save(w);
        self.sif.save(w);
        match self.event {
            Some(Event::Exit(c)) => {
                w.bool(true);
                w.i32(c);
            }
            None => w.bool(false),
        }
    }

    /// Restores state saved by [`Platform::save_state`], keeping this
    /// platform's disc and IOP services.
    pub fn load_state(&mut self, r: &mut Reader<'_>) -> Result<(), SnapError> {
        let parts = Parts::read(r)?;
        parts.apply(self);
        Ok(())
    }

    /// Whether a save state that leaves the memory cards out can be taken
    /// now (see [`Platform::load_state_keep_cards`]).
    pub fn cards_idle(&self) -> bool {
        !self.mc.busy()
    }

    /// Restores a save state like [`Platform::load_state`] but keeps the
    /// memory cards' contents as they are now, so loading an auto or manual
    /// save never rolls back the game's own card saves (ADR 0006, save
    /// kinds). The state must have been taken while
    /// [`Platform::cards_idle`] was true; otherwise nothing changes and an
    /// error is returned.
    pub fn load_state_keep_cards(&mut self, r: &mut Reader<'_>) -> Result<(), SnapError> {
        let mut parts = Parts::read(r)?;
        if parts.mc.busy() {
            return Err(SnapError::Invalid(
                "save state taken while a memory card was busy",
            ));
        }
        parts.mc.cards = std::mem::take(&mut self.mc.cards);
        parts.mc.keep_dirty_from(&self.mc);
        parts.apply(self);
        Ok(())
    }
}

/// Every piece of a save state, read in full before any is applied, so a
/// failed load leaves the platform untouched.
struct Parts {
    kernel: Kernel,
    hw: Hardware,
    gs: GsSys,
    cdvd: Cdvd,
    mc: MemoryCards,
    pads: Pads,
    sif: Sif,
    event: Option<Event>,
}

impl Parts {
    fn read(r: &mut Reader<'_>) -> Result<Self, SnapError> {
        r.section(TAG)?;
        let kernel = Kernel::load(r)?;
        let hw = Hardware::load(r)?;
        let gs = GsSys::load(r)?;
        let cdvd = Cdvd::load(r)?;
        let mc = MemoryCards::load(r)?;
        let pads = Pads::load(r)?;
        let sif = Sif::load(r)?;
        let event = if r.bool()? {
            Some(Event::Exit(r.i32()?))
        } else {
            None
        };
        Ok(Parts {
            kernel,
            hw,
            gs,
            cdvd,
            mc,
            pads,
            sif,
            event,
        })
    }

    fn apply(self, p: &mut Platform) {
        p.kernel = self.kernel;
        p.hw = self.hw;
        p.gs = self.gs;
        p.cdvd = self.cdvd;
        p.mc = self.mc;
        p.pads = self.pads;
        p.sif = self.sif;
        p.event = self.event;
        // A save state is only taken with no movie open: a movie playing
        // when it is loaded is over (its stream would otherwise stay open
        // for good, and no snapshot or rewind point could be taken again).
        p.mpeg.close_all();
        p.log.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cdvd::build_test_iso;
    use crate::mc::Card;
    use crate::mem::{read_cstr, write_cstr, PagedMem};

    #[test]
    fn table_sorted_unique_and_dispatched() {
        assert!(ENTRIES.windows(2).all(|w| w[0].addr < w[1].addr));
        let mut p = Platform::new(0x4b_8a70);
        let mut m = PagedMem::new();
        for e in ENTRIES {
            // Exit and the blocking calls are fine to make here: they only
            // change kernel state.
            let args = [0x10_0000u64, 0, 0, 0, 0, 0, 0, 0, 0];
            assert!(
                p.call(&mut m, e.addr, &args).is_some(),
                "{} not dispatched",
                e.name
            );
        }
        assert!(p.call(&mut m, 0x12c530, &[]).is_none(), "game function");
        assert!(is_entry(0x10ed20));
        assert_eq!(entry(0x10ed20).unwrap().name, "WaitSema");
    }

    #[test]
    fn task_thread_round_trip_through_dispatch() {
        let mut p = Platform::new(0x4b_8a70);
        let mut m = PagedMem::new();
        // ChangeThreadPriority(GetThreadId(), 1)
        let me = p.call(&mut m, 0x10ebd0, &[]).unwrap();
        p.call(&mut m, 0x10eb70, &[me, 1]).unwrap();
        // CreateSema({0, 1, 0})
        m.write_u32(0x1004, 1);
        let sema = p.call(&mut m, 0x10ece0, &[0x1000]).unwrap();
        // classTASK::execute + manager: CreateThread + StartThread
        m.write_u32(0x2004, 0x1405c0);
        m.write_u32(0x2014, 0x20);
        let tid = p.call(&mut m, 0x10eae0, &[0x2000]).unwrap();
        p.call(&mut m, 0x10fe20, &[tid, 0]).unwrap();
        assert_eq!(p.kernel.running(), MAIN);
        p.call(&mut m, 0x10ed20, &[sema]).unwrap(); // WaitSema
        assert_eq!(p.kernel.running() as u64, tid);
    }
    const MAIN: i32 = crate::kernel::MAIN_THREAD;

    #[test]
    fn vsync_callback_runs_at_vblank() {
        let mut p = Platform::new(0x4b_8a70);
        let mut m = PagedMem::new();
        p.call(&mut m, 0x101848, &[0x1e8f50]).unwrap();
        p.vblank();
        let h = p.kernel.take_handler().unwrap();
        assert_eq!((h.addr, h.args), (0x1e8f50, vec![INTC_VBLANK_START]));
        p.call(&mut m, 0x101848, &[0]).unwrap();
        p.vblank();
        assert!(p.kernel.take_handler().is_none());
    }

    #[test]
    fn disc_and_card_through_dispatch() {
        let mut p = Platform::new(0);
        p.disc = Some(Box::new(build_test_iso(&[("\\DATA\\A.BIN", b"abc")])));
        p.mc.insert(0, Some(Card::formatted()));
        let mut m = PagedMem::new();
        write_cstr(&mut m, 0x100, b"\\DATA\\A.BIN;1");
        assert_eq!(p.call(&mut m, 0x120190, &[0x200, 0x100]), Some(1));
        let lsn = m.read_u32(0x200);
        assert_eq!(
            p.call(&mut m, 0x120dd8, &[u64::from(lsn), 1, 0x1000, 0]),
            Some(1)
        );
        assert_eq!(p.call(&mut m, 0x1203a0, &[1]), Some(0));
        let mut b = [0; 3];
        m.read_bytes(0x1000, &mut b);
        assert_eq!(&b, b"abc");
        write_cstr(&mut m, 0x100, b"BESLES-%05d");
        assert_eq!(p.call(&mut m, 0x127190, &[0x300, 0x100, 52950]), Some(12));
        assert_eq!(read_cstr(&mut m, 0x300), b"BESLES-52950");
        p.call(&mut m, 0x121d78, &[0, 0, 0x400, 0x404, 0x408])
            .unwrap();
        assert_eq!(p.call(&mut m, 0x121c58, &[0, 0x500, 0x504]), Some(1));
    }

    #[test]
    fn save_and_load_state() {
        let mut p = Platform::new(0x4b_8a70);
        let mut m = PagedMem::new();
        m.write_u32(0x1004, 1);
        p.call(&mut m, 0x10ece0, &[0x1000]).unwrap();
        p.call(&mut m, 0x101848, &[0x1e8f50]).unwrap();
        p.pads.port_open(0, 0, 0x5000);
        p.mc.insert(1, Some(Card::formatted()));
        p.vblank();
        let _ = p.kernel.take_handler();
        let mut w = Writer::new();
        p.save_state(&mut w);
        let mut q = Platform::new(0);
        q.load_state(&mut Reader::new(&w.buf)).unwrap();
        let mut w2 = Writer::new();
        q.save_state(&mut w2);
        assert_eq!(w.buf, w2.buf);
        assert_eq!(q.kernel, p.kernel);
    }

    #[test]
    fn keep_cards_load_keeps_newer_card_saves() {
        let mut p = Platform::new(0);
        let mut m = PagedMem::new();
        p.mc.insert(0, Some(Card::formatted()));
        let mut w = Writer::new();
        assert!(p.cards_idle());
        p.save_state(&mut w);
        // The game saves to the card after the snapshot was taken.
        write_cstr(&mut m, 0x100, b"/BESLES-52950");
        assert_eq!(p.mc.mkdir(&mut m, 0, 0, 0x100), 0);
        assert!(!p.cards_idle());
        assert_eq!(p.mc.sync(&mut m, 0, 0x200, 0x204), 1);
        assert!(p.cards_idle());
        let after = p.mc.cards.clone();
        assert_ne!(after[0], Platform::new(0).mc.cards[0]);
        p.load_state_keep_cards(&mut Reader::new(&w.buf)).unwrap();
        assert_eq!(p.mc.cards, after);
        // A full load rolls the card back with everything else.
        p.load_state(&mut Reader::new(&w.buf)).unwrap();
        assert_ne!(p.mc.cards, after);
    }

    #[test]
    fn keep_cards_load_refuses_a_busy_snapshot() {
        let mut p = Platform::new(0);
        let mut m = PagedMem::new();
        p.mc.insert(0, Some(Card::formatted()));
        write_cstr(&mut m, 0x100, b"/BESLES-52950");
        p.mc.mkdir(&mut m, 0, 0, 0x100);
        let mut w = Writer::new();
        p.save_state(&mut w);
        let mut q = Platform::new(7);
        let before = q.kernel.clone();
        assert!(q.load_state_keep_cards(&mut Reader::new(&w.buf)).is_err());
        assert_eq!(q.kernel, before);
    }
}

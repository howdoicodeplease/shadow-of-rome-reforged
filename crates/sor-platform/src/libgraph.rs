//! `libgraph`: the Sony GS library, ported from the copy linked into the
//! retail ELF (0x1003c8..0x101da8).
//!
//! The library's state block (interlace, output mode, field/frame mode, GS
//! revision, VSync callback and its handler id) stays in guest RAM at
//! [`GS_STATE`], where the original's `0x100558` returns it from. The
//! environment builders (`sceGsSetDefDBuff*` and their helpers) only write
//! guest memory and are ported instruction for instruction, including the
//! fields they read back and OR into (`PRMODECONT`, `COLCLAMP`, `DTHE`).
//!
//! Three things are replaced rather than ported:
//!
//! * **Kernel calls** (`GsPutIMR`, `SetGsCrt`, `AddIntcHandler`,
//!   `RemoveIntcHandler`, `_EnableIntc`, `_DisableIntc`,
//!   `_GetGsDxDyOffset`) go to [`GsSys`], a small model of what the kernel
//!   keeps for them, and to [`Kernel`] for the INTC mask. `DI`/`EI` and
//!   `sync` are no-ops.
//! * **Waiting.** `sceGsSyncPath`, `sceGsPutDrawEnv` and
//!   `sceGsExecLoadImage` spin on status registers with a 2^24 iteration
//!   limit. The hardware model finishes every transfer when it starts, so
//!   the port tests each status once: idle goes on, busy takes the
//!   original's timeout result (-1) at once, without its debug print.
//!   `sceGsSyncV` waits for a real VBlank on the console; see
//!   [`sce_gs_sync_v`] for how that is modelled.
//! * **VU state.** The `ctc2` writes that reset VU1 (`sceGsResetPath`) and
//!   the `cfc2` read of `VPU_STAT` (`sceGsSyncPath`) have no register
//!   address; there is no VU1 in the port, so it is never running.

use crate::hw::{Channel, Hardware, CHCR, CHCR_STR, GS_CSR, I_STAT, MADR, QWC};
use crate::kernel::Kernel;
use crate::mem::GuestMem;
use crate::snapshot::{Reader, SnapError, Snapshot, Writer};

/// The library's state block (what 0x100558 returns): `short interlace`
/// +0, `short omode` +2, `short ffmode` +4, `u_short version` +6,
/// VSync callback +8, its INTC handler id +0xc.
pub const GS_STATE: u32 = 0x0041_f590;
/// Two quadwords `sceGsResetPath` pushes into the VIF1 FIFO.
pub const VIF1_INIT: u32 = 0x0041_f5a0;

/// `VIF1_STAT`, `VIF1_FBRST`, `VIF1_ERR`, the VIF1 FIFO.
pub const VIF1_STAT: u32 = 0x1000_3c00;
pub const VIF1_FBRST: u32 = 0x1000_3c10;
pub const VIF1_ERR: u32 = 0x1000_3c20;
pub const VIF1_FIFO: u32 = 0x1000_5000;
/// `GIF_CTRL` (bit 0 = reset) and `GIF_STAT`.
pub const GIF_CTRL: u32 = 0x1000_3000;
pub const GIF_STAT: u32 = 0x1000_3020;

/// INTC cause of VBlank start.
pub const INTC_VBLANK_START: u32 = 2;
/// Output modes `sceGsResetGraph` takes.
pub const OMODE_NTSC: i16 = 2;
pub const OMODE_PAL: i16 = 3;
pub const OMODE_DTV_480P: i16 = 0x50;

/// What `rom0:ROMVER` holds on a late PAL console. The library reads the
/// build date from it to decide whether the kernel has `_GetGsDxDyOffset`.
pub const DEFAULT_ROMVER: &[u8] = b"0190EC20030623\n";

/// A kernel call made through [`GsSys`], for the trace in [`GsSys::log`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysCall {
    /// Syscall 113.
    GsPutImr(u64),
    /// Syscall 2.
    SetGsCrt {
        interlace: u32,
        omode: u32,
        ffmode: u32,
    },
    /// Syscall 16.
    AddIntcHandler { cause: u32, func: u32, next: i32 },
    /// Syscall 17.
    RemoveIntcHandler { cause: u32, id: i32 },
    /// Syscall 20.
    EnableIntc(u32),
    /// Syscall 21.
    DisableIntc(u32),
    /// Syscall 128.
    GetGsDxDyOffset(i32),
    /// The calling thread blocked until the next VBlank.
    WaitVBlank,
}

/// An interrupt handler registered with `AddIntcHandler`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntcHandler {
    pub id: i32,
    pub cause: u32,
    pub func: u32,
}

/// The kernel state behind the syscalls libgraph makes: the GS interrupt
/// mask, the video mode, registered INTC handlers and the console facts
/// the library asks for. The platform owns one and snapshots it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GsSys {
    /// GS `IMR` as last set with `GsPutIMR`.
    pub imr: u64,
    /// Arguments of the last `SetGsCrt` (interlace, omode, ffmode).
    pub crt: Option<(u32, u32, u32)>,
    /// Handlers in registration order.
    pub handlers: Vec<IntcHandler>,
    next_handler: i32,
    /// Contents of `rom0:ROMVER`; `None` when the file cannot be opened.
    pub romver: Option<Vec<u8>>,
    /// What `_GetGsDxDyOffset` reports (the user's screen adjustment in
    /// the console's configuration): dx, dy, dw, dh.
    pub dxdy: [i32; 4],
    /// Every call in order since the last [`GsSys::take_log`]. Output, not
    /// state: drained by the platform, left out of snapshots.
    pub log: Vec<SysCall>,
}

impl Default for GsSys {
    fn default() -> Self {
        GsSys {
            imr: 0,
            crt: None,
            handlers: Vec::new(),
            next_handler: 0,
            romver: Some(DEFAULT_ROMVER.to_vec()),
            dxdy: [0; 4],
            log: Vec::new(),
        }
    }
}

impl GsSys {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn take_log(&mut self) -> Vec<SysCall> {
        std::mem::take(&mut self.log)
    }

    /// Handlers registered for `cause`, in the order the kernel calls them.
    pub fn handlers_for(&self, cause: u32) -> impl Iterator<Item = u32> + '_ {
        self.handlers
            .iter()
            .filter(move |h| h.cause == cause)
            .map(|h| h.func)
    }

    /// `GsPutIMR(imr)`: returns the previous mask.
    pub fn gs_put_imr(&mut self, imr: u64) -> u64 {
        self.log.push(SysCall::GsPutImr(imr));
        std::mem::replace(&mut self.imr, imr)
    }

    /// `SetGsCrt(interlace, omode, ffmode)`.
    pub fn set_gs_crt(&mut self, interlace: u32, omode: u32, ffmode: u32) {
        self.log.push(SysCall::SetGsCrt {
            interlace,
            omode,
            ffmode,
        });
        self.crt = Some((interlace, omode, ffmode));
    }

    /// `AddIntcHandler(cause, func, next)`: returns the handler id.
    pub fn add_intc_handler(&mut self, cause: u32, func: u32, next: i32) -> i32 {
        self.log.push(SysCall::AddIntcHandler { cause, func, next });
        let id = self.next_handler;
        self.next_handler = self.next_handler.wrapping_add(1) & 0x7fff_ffff;
        self.handlers.push(IntcHandler { id, cause, func });
        id
    }

    /// `RemoveIntcHandler(cause, id)`: the number of handlers left for the
    /// cause, or -1 when there was no such handler.
    pub fn remove_intc_handler(&mut self, cause: u32, id: i32) -> i32 {
        self.log.push(SysCall::RemoveIntcHandler { cause, id });
        let before = self.handlers.len();
        self.handlers.retain(|h| !(h.cause == cause && h.id == id));
        if self.handlers.len() == before {
            return -1;
        }
        self.handlers_for(cause).count() as i32
    }

    /// `EnableIntc(cause)`.
    pub fn enable_intc(&mut self, kernel: &mut Kernel, cause: u32) -> i32 {
        self.log.push(SysCall::EnableIntc(cause));
        kernel.enable_intc(cause)
    }

    /// `DisableIntc(cause)`.
    pub fn disable_intc(&mut self, kernel: &mut Kernel, cause: u32) -> i32 {
        self.log.push(SysCall::DisableIntc(cause));
        kernel.disable_intc(cause)
    }

    /// `_GetGsDxDyOffset(mode, &dx, &dy, &dw, &dh)`.
    pub fn gs_dxdy_offset(&mut self, mode: i32) -> [i32; 4] {
        self.log.push(SysCall::GetGsDxDyOffset(mode));
        self.dxdy
    }

    /// Blocks the running thread until the next VBlank.
    pub fn wait_vblank(&mut self, kernel: &mut Kernel) {
        self.log.push(SysCall::WaitVBlank);
        kernel.wait_vblank();
    }
}

const TAG: u32 = u32::from_le_bytes(*b"GSY1");

impl Snapshot for GsSys {
    fn save(&self, w: &mut Writer) {
        w.section(TAG);
        w.u64(self.imr);
        w.bool(self.crt.is_some());
        let (a, b, c) = self.crt.unwrap_or((0, 0, 0));
        w.u32(a);
        w.u32(b);
        w.u32(c);
        w.len(self.handlers.len());
        for h in &self.handlers {
            w.i32(h.id);
            w.u32(h.cause);
            w.u32(h.func);
        }
        w.i32(self.next_handler);
        w.bool(self.romver.is_some());
        w.bytes(self.romver.as_deref().unwrap_or(&[]));
        for v in self.dxdy {
            w.i32(v);
        }
    }

    fn load(r: &mut Reader<'_>) -> Result<Self, SnapError> {
        r.section(TAG)?;
        let imr = r.u64()?;
        let has_crt = r.bool()?;
        let crt = (r.u32()?, r.u32()?, r.u32()?);
        let mut handlers = Vec::new();
        for _ in 0..r.len(1 << 12)? {
            handlers.push(IntcHandler {
                id: r.i32()?,
                cause: r.u32()?,
                func: r.u32()?,
            });
        }
        let next_handler = r.i32()?;
        let has_rom = r.bool()?;
        let rom = r.bytes()?;
        let mut dxdy = [0; 4];
        for v in &mut dxdy {
            *v = r.i32()?;
        }
        Ok(GsSys {
            imr,
            crt: has_crt.then_some(crt),
            handlers,
            next_handler,
            romver: has_rom.then_some(rom),
            dxdy,
            log: Vec::new(),
        })
    }
}

// ---- reset ---------------------------------------------------------------

/// 0x1003c8 `sceGsResetGraph(mode, inter, omode, ffmode)`.
///
/// * `mode == 0`: resets the GS (`CSR = 0x200`), records the modes and the
///   GS revision in the state block, masks every GS interrupt, drops a
///   registered VSync callback and sets the video mode.
/// * `mode == 1`: flushes the GS drawing (`CSR = 0x100`).
/// * `mode == 5`: records the modes and sets the video mode, no reset.
/// * anything else: nothing.
#[allow(clippy::too_many_arguments)]
pub fn sce_gs_reset_graph(
    mem: &mut dyn GuestMem,
    hw: &mut Hardware,
    kernel: &mut Kernel,
    sys: &mut GsSys,
    mode: i16,
    inter: i16,
    omode: i16,
    ffmode: i16,
) {
    let s = GS_STATE;
    match mode {
        0 => {
            hw.write(mem, GS_CSR, 0x200);
            mem.write_u16(s, inter as u16);
            let csr = hw.read(GS_CSR);
            mem.write_u16(s + 2, omode as u16);
            mem.write_u16(s + 6, ((csr >> 16) & 0xff) as u16);
            sys.gs_put_imr(0xff00);
            let callback = mem.read_u32(s + 8);
            mem.write_u16(s + 4, u16::from(ffmode != 0));
            if callback != 0 {
                sys.disable_intc(kernel, INTC_VBLANK_START);
                let id = mem.read_u32(s + 12) as i32;
                sys.remove_intc_handler(INTC_VBLANK_START, id);
                mem.write_u32(s + 12, 0);
                mem.write_u32(s + 8, 0);
            }
        }
        1 => {
            hw.write(mem, GS_CSR, 0x100);
            return;
        }
        5 => {
            let csr = hw.read(GS_CSR);
            mem.write_u16(s + 4, u16::from(ffmode != 0));
            mem.write_u16(s, inter as u16);
            mem.write_u16(s + 2, omode as u16);
            mem.write_u16(s + 6, ((csr >> 16) & 0xff) as u16);
        }
        _ => return,
    }
    sys.set_gs_crt(
        (inter as u32) & 1,
        (omode as u32) & 0xff,
        (ffmode as u32) & 1,
    );
}

/// 0x100568 `sceGsResetPath()`: resets VIF1 (`FBRST = 1`, `ERR = 2`), VU1
/// and the GIF, and pushes the two initial VIF code quadwords at
/// [`VIF1_INIT`] into the VIF1 FIFO.
///
/// A 128-bit FIFO store is passed to the hardware model as two 64-bit
/// writes, low half at the FIFO address and high half at +8. The VU1 reset
/// (`ctc2` to `FBRST`, bit 9) has no register address and is dropped.
pub fn sce_gs_reset_path(mem: &mut dyn GuestMem, hw: &mut Hardware) {
    hw.write(mem, VIF1_FBRST, 1);
    hw.write(mem, VIF1_ERR, 2);
    push_fifo(mem, hw, VIF1_FIFO, VIF1_INIT);
    push_fifo(mem, hw, VIF1_FIFO, VIF1_INIT + 16);
    hw.write(mem, GIF_CTRL, 1);
}

/// `lq` from RAM, `sq` to a FIFO register.
pub(crate) fn push_fifo(mem: &mut dyn GuestMem, hw: &mut Hardware, fifo: u32, src: u32) {
    let lo = mem.read_u64(src);
    let hi = mem.read_u64(src + 8);
    hw.write(mem, fifo, lo);
    hw.write(mem, fifo + 8, hi);
}

// ---- environments --------------------------------------------------------

/// 0x1005d0: reads `rom0:ROMVER` and tells whether the ROM is newer than
/// 2001-06-08 (those have `_GetGsDxDyOffset`). -1 when the file cannot be
/// opened, which callers treat as "yes".
///
/// The original reads one byte at a time into an uninitialised 256-byte
/// stack buffer until it stores a NUL (a read at end of file stores
/// nothing, so this relies on the stack holding a zero there), then runs
/// `atoi` on the nine bytes before that point. The port takes the file to
/// be followed by a NUL, and a file shorter than nine bytes to hold no
/// date.
fn rom_has_dxdy_offset(sys: &GsSys) -> i32 {
    let Some(rom) = &sys.romver else {
        return -1;
    };
    let n = rom.iter().take(256).take_while(|&&b| b != 0).count();
    let date = if n >= 9 { atoi(&rom[n - 9..n]) } else { 0 };
    i32::from(date > 20_010_608)
}

/// The C library's `atoi` (0x122a48, `strtol` base 10 truncated to `int`).
fn atoi(s: &[u8]) -> i32 {
    let mut it = s
        .iter()
        .copied()
        .skip_while(|b| matches!(b, b' ' | 0x09..=0x0d))
        .peekable();
    let neg = match it.peek() {
        Some(b'-') => {
            it.next();
            true
        }
        Some(b'+') => {
            it.next();
            false
        }
        _ => false,
    };
    let mut v: i64 = 0;
    for b in it {
        if !b.is_ascii_digit() {
            break;
        }
        v = v.wrapping_mul(10).wrapping_add(i64::from(b - b'0'));
    }
    (if neg { v.wrapping_neg() } else { v }) as i32
}

/// The quotient R5900 `div` leaves in `lo`. The library guards the divide
/// with a `break` for a zero divisor (a crash on the console); the port
/// carries on with the value the instruction itself would produce.
fn div32(a: i32, b: i32) -> i32 {
    if b == 0 {
        if a >= 0 {
            -1
        } else {
            1
        }
    } else {
        a.wrapping_div(b)
    }
}

/// 0x100680 (`sceGsSetDefDispEnv` body): fills a `sceGsDispEnv` (PMODE,
/// SMODE2, DISPFB, DISPLAY, BGCOLOR; 40 bytes) for the output mode in the
/// state block. An unsupported output mode leaves DISPLAY untouched (the
/// original prints a message).
#[allow(clippy::too_many_arguments)]
fn set_def_disp_env(
    mem: &mut dyn GuestMem,
    sys: &mut GsSys,
    disp: u32,
    psm: i16,
    w: i16,
    h: i16,
    dx: i16,
    dy: i16,
) {
    let s = GS_STATE;
    let (w, h, dx, dy) = (i32::from(w), i32::from(h), i32::from(dx), i32::from(dy));
    let omode_raw = mem.read_u16(s + 2);
    let tv = u32::from(omode_raw).wrapping_sub(2) < 2;
    // NTSC and PAL use fixed positions; every other mode asks the kernel
    // for the user's screen offset when the ROM is new enough to know.
    let off = if !tv && rom_has_dxdy_offset(sys) != 0 {
        sys.gs_dxdy_offset(i32::from(omode_raw as i16))
    } else {
        [0; 4]
    };
    let omode = mem.read_u16(s + 2) as i16;
    let inter = mem.read_u16(s) as i16;
    mem.write_u64(disp, 102);
    let smode2: u64 = if inter == 0 {
        2
    } else if mem.read_u16(s + 4) as i16 != 0 {
        3
    } else {
        1
    };
    mem.write_u64(disp + 8, smode2);
    let fbw = (((w + 63) >> 6) & 0x3f) as u64;
    mem.write_u64(disp + 16, (((psm & 0xf) as u64) << 15) | (fbw << 9));

    // TV modes: (DX base, DY base interlaced, DY base non-interlaced).
    let tv_base = match omode {
        OMODE_NTSC => Some((636i64, 50, 25)),
        OMODE_PAL => Some((656i64, 72, 36)),
        _ => None,
    };
    let sx = |v: i32| v as i64 as u64;
    let display = if let Some((x0, y_inter, y_non)) = tv_base {
        let q = div32(w + 2559, w);
        let magh = sx(q.wrapping_sub(1)) << 23;
        let dw = sx(q.wrapping_mul(w).wrapping_sub(1)) << 32;
        let dxv =
            (i64::from(dx.wrapping_mul(q)).wrapping_add(i64::from(off[0]) + x0) as u64) & 0xfff;
        if inter == 1 {
            let dyv = (sx(dy.wrapping_add(off[1]).wrapping_add(y_inter)) & 0xfff) << 12;
            let ffmode = mem.read_u16(s + 4) as i16;
            let lines = if ffmode == 0 { h - 1 } else { (h << 1) - 1 };
            Some(magh | dw | dxv | (sx(lines) << 44) | dyv)
        } else {
            let dyv = (sx(dy.wrapping_add(off[1]).wrapping_add(y_non)) & 0xfff) << 12;
            Some(magh | dw | dxv | (sx(h - 1) << 44) | dyv)
        }
    } else if omode == OMODE_DTV_480P {
        let c = 720 - w;
        let centre = ((c.wrapping_add((c as u32 >> 31) as i32)) >> 1) << 1;
        let dxv =
            (i64::from(centre) + i64::from(off[0]) + (i64::from(dx << 1) + 232)) as u64 & 0xfff;
        let dw = sx((w << 1) - 1) << 32;
        let dyv = (sx(dy.wrapping_add(off[1]).wrapping_add(35)) & 0xfff) << 12;
        Some((sx(h - 1) << 44) | dw | dxv | 0x80_0000 | dyv)
    } else {
        None
    };
    if let Some(d) = display {
        mem.write_u64(disp + 24, d);
    }
    mem.write_u64(disp + 32, 0);
}

/// 0x1009f8: the size of one frame buffer in 2048-pixel pages times 32
/// (the unit of `FBP`/`ZBP`), doubled unless the display is interlaced in
/// field mode. Result as the original truncates it, to 16 bits.
fn buffer_pages(mem: &mut dyn GuestMem, psm: i16, w: i16, h: i16) -> i16 {
    let (w, h) = (i32::from(w), i32::from(h));
    // Division by 64 / 32 rounding the page count up, toward zero for
    // negative sizes.
    let ceil_shift = |v: i32, sh: u32| {
        let bias = (1 << sh) - 1;
        let n = if v + bias > -1 {
            v + bias
        } else {
            v + 2 * bias
        };
        n >> sh
    };
    let cols = ceil_shift(w, 6);
    let rows = if psm & 2 != 0 {
        ceil_shift(h, 6)
    } else {
        ceil_shift(h, 5)
    };
    let modes = mem.read_u64(GS_STATE) & 0x0000_ffff_0000_ffff;
    let n = cols.wrapping_mul(rows);
    if modes == 1 {
        n as i16
    } else {
        (n << 1) as i16
    }
}

/// Body shared by 0x100ac0 (context 1) and 0x1018e8 (context 2): fills a
/// `sceGsDrawEnv1`/`2` (eight A+D pairs: FRAME, ZBUF, XYOFFSET, SCISSOR,
/// PRMODECONT, COLCLAMP, DTHE, TEST). Returns the pair count.
#[allow(clippy::too_many_arguments)]
fn set_def_draw_env(
    mem: &mut dyn GuestMem,
    draw: u32,
    psm: i16,
    w: i16,
    h: i16,
    ztest: i16,
    zpsm: i16,
    context2: bool,
) -> i32 {
    let (wi, hi) = (i32::from(w), i32::from(h));
    let ctx = u64::from(context2);
    // Context 1 rounds the buffer width up to 64 pixels; context 2 does not.
    let fbw = if context2 { wi >> 6 } else { (wi + 63) >> 6 };
    let frame = (((fbw & 0x3f) as u64) << 16) | (((psm & 0xf) as u64) << 24);
    mem.write_u64(draw + 8, 0x4c + ctx);
    mem.write_u64(draw, frame);
    mem.write_u64(draw + 24, 0x4e + ctx);
    let pages = i64::from(buffer_pages(mem, psm, w, h)) as u64;
    let mut zbuf = pages | (((zpsm & 0xf) as u64) << 24);
    if ztest == 0 {
        zbuf |= 1 << 32;
    }
    mem.write_u64(draw + 16, zbuf);
    let ofy = 2048u64.wrapping_sub(i64::from((hi >> 1) as i16) as u64);
    let ofx = 2048u64.wrapping_sub(i64::from((wi >> 1) as i16) as u64);
    let xyoffset = (ofx << 4) | (ofy << 36);
    let scissor = (((wi - 1) as i64 as u64) << 16) | (((hi - 1) as i64 as u64) << 48);
    let prmodecont = mem.read_u64(draw + 64) | 1;
    let colclamp = mem.read_u64(draw + 80) | 1;
    mem.write_u64(draw + 40, 0x18 + ctx);
    mem.write_u64(draw + 32, xyoffset);
    mem.write_u64(draw + 56, 0x40 + ctx);
    mem.write_u64(draw + 48, scissor);
    mem.write_u64(draw + 72, 0x1a);
    mem.write_u64(draw + 64, prmodecont);
    mem.write_u64(draw + 88, 0x46);
    mem.write_u64(draw + 80, colclamp);
    mem.write_u64(draw + 104, 0x45);
    let dthe = mem.read_u64(draw + 96);
    let dthe = if psm & 2 != 0 { dthe | 1 } else { dthe & !1 };
    mem.write_u64(draw + 96, dthe);
    mem.write_u64(draw + 120, 0x47 + ctx);
    mem.write_u64(draw + 112, test_reg(ztest));
    8
}

/// `TEST` for a Z test method: method 0 becomes "always" with Z writes on.
fn test_reg(ztest: i16) -> u64 {
    if ztest != 0 {
        (((ztest & 3) as u64) << 17) | 0x1_0000
    } else {
        0x3_0000
    }
}

/// 0x100ca8 (`sceGsSetDefClear` body): six A+D pairs that clear a `w` x
/// `h` rectangle at (`x`, `y`) with a sprite: TEST (always), PRIM, RGBAQ,
/// two XYZ2, TEST (restored). Returns the pair count.
#[allow(clippy::too_many_arguments)]
fn set_def_clear(
    mem: &mut dyn GuestMem,
    p: u32,
    ztest: i16,
    x: i16,
    y: i16,
    w: i16,
    h: i16,
    rgba: [u8; 4],
    z: u32,
) -> i32 {
    let (x, y, w, h) = (i32::from(x), i32::from(y), i32::from(w), i32::from(h));
    let sx = |v: i32| v as i64 as u64;
    let zq = u64::from(z) << 32;
    let [r, g, b, a] = rgba.map(u64::from);
    let rgbaq = r | (0xfe00u64 << 46) | (b << 16) | (g << 8) | (a << 24);
    let xyz0 = sx(x << 4) | (sx(y << 4) << 16) | zq;
    let xyz1 = sx(x.wrapping_add(w) << 4) | (sx(y.wrapping_add(h) << 4) << 16) | zq;
    mem.write_u64(p + 16, 6);
    mem.write_u64(p + 40, 1);
    mem.write_u64(p + 32, rgbaq);
    mem.write_u64(p + 48, xyz0);
    mem.write_u64(p + 72, 5);
    mem.write_u64(p + 64, xyz1);
    mem.write_u64(p + 88, 0x47);
    mem.write_u64(p + 8, 0x47);
    mem.write_u64(p, 0x3_0000);
    mem.write_u64(p + 24, 0);
    mem.write_u64(p + 56, 5);
    mem.write_u64(p + 80, test_reg(ztest));
    6
}

/// A 128-bit `sq` of zero. On the R5900 `sq` ignores the low four address
/// bits, so for a pointer that is not 16-byte aligned the store lands on
/// the quadword containing its first byte.
fn clear_qword(mem: &mut dyn GuestMem, addr: u32) {
    mem.write_u64(addr & !0xf, 0);
    mem.write_u64((addr & !0xf) + 8, 0);
}

/// Patches the GIF tag in front of a draw environment (cleared before by
/// [`clear_qword`]) field by field, as the original does: NLOOP, EOP,
/// NREG = 1, REGS = A+D.
fn patch_env_giftag(mem: &mut dyn GuestMem, tag: u32, nloop: u64) {
    let lo = mem.read_u64(tag);
    let hi = mem.read_u64(tag + 8);
    let lo = (lo & !0x7fff) | nloop | 0x8000;
    let lo = (lo & (u64::MAX >> 4)) | (1 << 60);
    mem.write_u64(tag, lo);
    mem.write_u64(tag + 8, (hi & !0xf) | 0xe);
}

/// True when the second buffer of a double buffer starts half way: frame
/// mode interlace, or a non-interlaced display.
fn second_buffer_offset(mem: &mut dyn GuestMem) -> bool {
    let modes = mem.read_u64(GS_STATE) & 0x0000_ffff_0000_ffff;
    modes == 0x1_0000_0001 || mem.read_u16(GS_STATE) as i16 == 0
}

fn set_fbp(mem: &mut dyn GuestMem, addr: u32, fbp: u64) {
    let v = mem.read_u64(addr);
    mem.write_u64(addr, (v & !0x1ff) | fbp);
}

/// 0x100e98 `sceGsSetDefDBuff(db, psm, w, h, ztest, zpsm, clear)`: fills a
/// `sceGsDBuff` (0x210 bytes): two display environments (+0, +0x28), GIF
/// tag + draw environment + clear packet for buffer 0 (+0x50, +0x60,
/// +0xe0) and for buffer 1 (+0x140, +0x150, +0x1d0).
#[allow(clippy::too_many_arguments)]
pub fn sce_gs_set_def_dbuff(
    mem: &mut dyn GuestMem,
    _hw: &mut Hardware,
    sys: &mut GsSys,
    db: u32,
    psm: i16,
    w: i16,
    h: i16,
    ztest: i16,
    zpsm: i16,
    clear: i16,
) {
    set_def_disp_env(mem, sys, db, psm, w, h, 0, 0);
    set_def_disp_env(mem, sys, db + 40, psm, w, h, 0, 0);
    set_def_draw_env(mem, db + 96, psm, w, h, ztest, zpsm, false);
    set_def_draw_env(mem, db + 336, psm, w, h, ztest, zpsm, false);
    if clear != 0 {
        let x = (2048 - (i32::from(w) >> 1)) as i16;
        let y = (2048 - (i32::from(h) >> 1)) as i16;
        set_def_clear(mem, db + 224, ztest, x, y, w, h, [0; 4], 0);
        set_def_clear(mem, db + 464, ztest, x, y, w, h, [0; 4], 0);
    }
    let nloop = if clear != 0 { 14 } else { 8 };
    clear_qword(mem, db + 80);
    clear_qword(mem, db + 320);
    patch_env_giftag(mem, db + 80, nloop);
    patch_env_giftag(mem, db + 320, nloop);
    let pages = i32::from(buffer_pages(mem, psm, w, h));
    if second_buffer_offset(mem) {
        let fbp = ((pages >> 1) & 0x1ff) as u64;
        set_fbp(mem, db + 96, fbp);
        set_fbp(mem, db + 56, fbp);
    }
}

/// 0x101ac8 `sceGsSetDefDBuffDc(db, psm, w, h, ztest, zpsm, clear)`: the
/// two-context variant, a `sceGsDBuffDc` (0x330 bytes): display
/// environments (+0, +0x28), then per buffer a GIF tag, a context 1 and a
/// context 2 draw environment and a clear packet (+0x50, +0x60, +0xe0,
/// +0x160 and +0x1c0, +0x1d0, +0x250, +0x2d0).
#[allow(clippy::too_many_arguments)]
pub fn sce_gs_set_def_dbuff_dc(
    mem: &mut dyn GuestMem,
    _hw: &mut Hardware,
    sys: &mut GsSys,
    db: u32,
    psm: i16,
    w: i16,
    h: i16,
    ztest: i16,
    zpsm: i16,
    clear: i16,
) {
    set_def_disp_env(mem, sys, db, psm, w, h, 0, 0);
    set_def_disp_env(mem, sys, db + 40, psm, w, h, 0, 0);
    set_def_draw_env(mem, db + 96, psm, w, h, ztest, zpsm, false);
    set_def_draw_env(mem, db + 224, psm, w, h, ztest, zpsm, true);
    set_def_draw_env(mem, db + 464, psm, w, h, ztest, zpsm, false);
    set_def_draw_env(mem, db + 592, psm, w, h, ztest, zpsm, true);
    if clear != 0 {
        let x = (2048 - (i32::from(w) >> 1)) as i16;
        let y = (2048 - (i32::from(h) >> 1)) as i16;
        set_def_clear(mem, db + 352, ztest, x, y, w, h, [0; 4], 0);
        set_def_clear(mem, db + 720, ztest, x, y, w, h, [0; 4], 0);
    }
    let nloop = if clear != 0 { 22 } else { 16 };
    clear_qword(mem, db + 80);
    clear_qword(mem, db + 448);
    patch_env_giftag(mem, db + 80, nloop);
    patch_env_giftag(mem, db + 448, nloop);
    let pages = i32::from(buffer_pages(mem, psm, w, h));
    if second_buffer_offset(mem) {
        let fbp = ((pages >> 1) & 0x1ff) as u64;
        set_fbp(mem, db + 224, fbp);
        set_fbp(mem, db + 56, fbp);
        set_fbp(mem, db + 96, fbp);
    }
}

// ---- GIF transfers -------------------------------------------------------

/// The GIF channel's `MADR` for a pointer: scratchpad pointers get the SPR
/// bit, everything else is reduced to its physical address.
fn gif_madr(addr: u32) -> u32 {
    if addr & 0x7000_0000 == 0x7000_0000 {
        (addr & 0x0fff_ffff) | 0x8000_0000
    } else {
        addr & 0x0fff_ffff
    }
}

fn gif_busy(hw: &mut Hardware) -> bool {
    hw.read(Channel::Gif.base() + CHCR) as u32 & CHCR_STR != 0
}

fn gif_send(mem: &mut dyn GuestMem, hw: &mut Hardware, addr: u32, qwc: u32) {
    let gif = Channel::Gif.base();
    hw.write(mem, gif + QWC, u64::from(qwc));
    hw.write(mem, gif + MADR, u64::from(gif_madr(addr)));
    hw.write(mem, gif + CHCR, 0x101);
}

/// 0x100db0 `sceGsPutDrawEnv(giftag)`: sends the GIF tag at `giftag` and
/// the `NLOOP` quadwords after it over the GIF channel. Returns 0, or -1
/// when the channel never went idle (see the module comment).
pub fn sce_gs_put_draw_env(mem: &mut dyn GuestMem, hw: &mut Hardware, giftag: u32) -> i32 {
    if gif_busy(hw) {
        return -1;
    }
    let nloop = (mem.read_u64(giftag) & 0x7fff) as u32;
    gif_send(mem, hw, giftag, nloop + 1);
    0
}

/// 0x1016c8 `sceGsExecLoadImage(lp, srcaddr)`: sends the six-quadword
/// header at `lp` (BITBLTBUF, TRXPOS, TRXREG, TRXDIR and the IMAGE tag),
/// then the image data at `srcaddr`, whose length is the IMAGE tag's
/// `NLOOP` (at `lp + 0x50`). Returns 0, or -1 on a channel that never
/// went idle.
pub fn sce_gs_exec_load_image(
    mem: &mut dyn GuestMem,
    hw: &mut Hardware,
    lp: u32,
    srcaddr: u32,
) -> i32 {
    if gif_busy(hw) {
        return -1;
    }
    gif_send(mem, hw, lp, 6);
    if gif_busy(hw) {
        return -1;
    }
    let qwc = (mem.read_u64(lp.wrapping_add(80)) & 0x7fff) as u32;
    gif_send(mem, hw, srcaddr, qwc);
    0
}

/// 0x1011c8 `sceGsSyncPath(mode, timeout)`.
///
/// `mode == 0` waits until VIF1's and the GIF's DMA channels, VIF1 itself,
/// VU1 and the GIF are all idle and returns 0; here each is tested once,
/// in the original's order, and a busy one gives the original's timeout
/// result, -1. Any other mode polls and returns a bit mask: 1 VIF1 DMA,
/// 2 GIF DMA, 4 VIF1, 8 VU1, 0x10 GIF. VU1 is never running in the port.
/// The original ignores `timeout` too.
pub fn sce_gs_sync_path(
    _mem: &mut dyn GuestMem,
    hw: &mut Hardware,
    mode: i32,
    _timeout: u16,
) -> i32 {
    const VPU_STAT: u32 = 0;
    let vif1_dma = |hw: &mut Hardware| hw.read(Channel::Vif1.base() + CHCR) as u32 & CHCR_STR != 0;
    let vif1 = |hw: &mut Hardware| hw.read(VIF1_STAT) as u32 & 0x1f00_0003 != 0;
    let vu1 = VPU_STAT & 0x100 != 0;
    let gif = |hw: &mut Hardware| hw.read(GIF_STAT) as u32 & 0xc00 != 0;
    if mode == 0 {
        if vif1_dma(hw) || gif_busy(hw) || vif1(hw) || vu1 || gif(hw) {
            return -1;
        }
        return 0;
    }
    let mut r = i32::from(vif1_dma(hw));
    if gif_busy(hw) {
        r |= 2;
    }
    if vif1(hw) {
        r |= 4;
    }
    if vu1 {
        r |= 8;
    }
    if gif(hw) {
        r |= 0x10;
    }
    r
}

// ---- VSync ---------------------------------------------------------------

/// 0x101130 `sceGsSyncV(mode)`: waits for the next VBlank and returns the
/// field then being displayed when the display is interlaced, 1 when it
/// is not. The original ignores `mode` too.
///
/// On the console the library acknowledges a pending VBlank interrupt
/// (`I_STAT = 4`), then either polls `I_STAT` (no VSync callback
/// registered) or has the kernel's VBlank handler set a flag and latch
/// `CSR` for it (`SetVSyncFlag`, when one is), acknowledges again and
/// reads the field from `CSR` bit 13.
///
/// Here the first acknowledge is issued, the running thread is blocked
/// until the next VBlank ([`Kernel::wait_vblank`]; the caller must switch
/// threads when this returns) and the result is computed up front: the
/// hardware model flips `CSR.FIELD` at every VBlank, so the field the
/// original would read after waking is the opposite of the current one.
/// `SetVSyncFlag` and the second acknowledge are dropped (nothing in the
/// model raises `I_STAT`).
pub fn sce_gs_sync_v(
    mem: &mut dyn GuestMem,
    hw: &mut Hardware,
    kernel: &mut Kernel,
    sys: &mut GsSys,
    _mode: i32,
) -> i32 {
    hw.write(mem, I_STAT, 4);
    sys.wait_vblank(kernel);
    if mem.read_u16(GS_STATE) as i16 == 1 {
        (hw.field() ^ 1) as i32
    } else {
        1
    }
}

/// 0x101848 `sceGsSyncVCallback(func)`: installs `func` as the VBlank
/// start interrupt handler (0 removes it) and returns the previous one.
/// The callback and its handler id live in the state block, as in the
/// original; the handler itself is registered with [`GsSys`], which the
/// platform asks at VBlank ([`GsSys::handlers_for`]).
pub fn sce_gs_sync_v_callback(
    mem: &mut dyn GuestMem,
    _hw: &mut Hardware,
    kernel: &mut Kernel,
    sys: &mut GsSys,
    func: u32,
) -> u32 {
    let s = GS_STATE;
    let old = mem.read_u32(s + 8);
    if func == 0 {
        sys.disable_intc(kernel, INTC_VBLANK_START);
        let id = mem.read_u32(s + 12) as i32;
        sys.remove_intc_handler(INTC_VBLANK_START, id);
        mem.write_u32(s + 8, 0);
        mem.write_u32(s + 12, 0);
        return old;
    }
    if old != 0 {
        sys.disable_intc(kernel, INTC_VBLANK_START);
        let id = mem.read_u32(s + 12) as i32;
        sys.remove_intc_handler(INTC_VBLANK_START, id);
    }
    mem.write_u32(s + 8, func);
    let id = sys.add_intc_handler(INTC_VBLANK_START, func, -1);
    mem.write_u32(s + 12, id as u32);
    sys.enable_intc(kernel, INTC_VBLANK_START);
    old
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mem::PagedMem;

    fn state(m: &mut PagedMem, inter: i16, omode: i16, ff: i16) {
        m.write_u16(GS_STATE, inter as u16);
        m.write_u16(GS_STATE + 2, omode as u16);
        m.write_u16(GS_STATE + 4, ff as u16);
    }

    #[test]
    fn atoi_matches_c() {
        assert_eq!(atoi(b"20030623\n"), 20_030_623);
        assert_eq!(atoi(b"  -12x"), -12);
        assert_eq!(atoi(b"+7"), 7);
        assert_eq!(atoi(b"C20030623"), 0);
        assert_eq!(atoi(b""), 0);
    }

    #[test]
    fn rom_date_gate() {
        let mut sys = GsSys::new();
        assert_eq!(rom_has_dxdy_offset(&sys), 1);
        sys.romver = Some(b"0100EC20000727\n".to_vec());
        assert_eq!(rom_has_dxdy_offset(&sys), 0);
        sys.romver = Some(b"0120EC20010608\n".to_vec());
        assert_eq!(rom_has_dxdy_offset(&sys), 0);
        sys.romver = Some(b"short\n".to_vec());
        assert_eq!(rom_has_dxdy_offset(&sys), 0);
        sys.romver = None;
        assert_eq!(rom_has_dxdy_offset(&sys), -1);
    }

    #[test]
    fn pal_interlaced_frame_display_env() {
        let mut m = PagedMem::new();
        state(&mut m, 1, OMODE_PAL, 1);
        let mut sys = GsSys::new();
        set_def_disp_env(&mut m, &mut sys, 0x1000, 0, 512, 224, 0, 0);
        assert_eq!(m.read_u64(0x1000), 0x66);
        assert_eq!(m.read_u64(0x1008), 3);
        assert_eq!(m.read_u64(0x1010), 8 << 9);
        // MAGH 4 (5x), DW 2559, DX 656, DY 72, DH 447.
        let want = (4u64 << 23) | (2559 << 32) | 656 | (72 << 12) | (447 << 44);
        assert_eq!(m.read_u64(0x1018), want);
        assert!(sys.log.is_empty());
    }

    #[test]
    fn screen_offset_moves_the_progressive_display() {
        let mut m = PagedMem::new();
        state(&mut m, 0, OMODE_DTV_480P, 1);
        let mut sys = GsSys::new();
        sys.dxdy = [-8, 3, 0, 0];
        set_def_disp_env(&mut m, &mut sys, 0x1000, 0, 640, 480, 0, 0);
        let d = m.read_u64(0x1018);
        assert_eq!(d & 0xfff, 80 + 232 - 8);
        assert_eq!((d >> 12) & 0x7ff, 35 + 3);
        assert_eq!((d >> 23) & 0xf, 1);
        assert_eq!((d >> 32) & 0xfff, 1279);
        assert_eq!((d >> 44) & 0x7ff, 479);
        assert_eq!(sys.take_log(), vec![SysCall::GetGsDxDyOffset(0x50)]);
        // An old ROM is never asked.
        sys.romver = Some(b"0100JC20000117\n".to_vec());
        set_def_disp_env(&mut m, &mut sys, 0x1000, 0, 640, 480, 0, 0);
        assert_eq!(m.read_u64(0x1018) & 0xfff, 80 + 232);
        assert!(sys.log.is_empty());
        // NTSC and PAL never ask either.
        sys.romver = Some(DEFAULT_ROMVER.to_vec());
        state(&mut m, 1, OMODE_NTSC, 0);
        set_def_disp_env(&mut m, &mut sys, 0x1000, 0, 640, 224, 0, 0);
        let d = m.read_u64(0x1018);
        assert_eq!(
            (d & 0xfff, (d >> 12) & 0x7ff, (d >> 44) & 0x7ff),
            (636, 50, 223)
        );
        assert!(sys.log.is_empty());
    }

    #[test]
    fn unsupported_mode_leaves_display() {
        let mut m = PagedMem::new();
        state(&mut m, 1, 0x1a, 1);
        m.write_u64(0x1018, 0x1234);
        m.write_u64(0x1020, 0x5678);
        set_def_disp_env(&mut m, &mut GsSys::new(), 0x1000, 0, 640, 480, 0, 0);
        assert_eq!(m.read_u64(0x1018), 0x1234);
        assert_eq!(m.read_u64(0x1020), 0);
    }

    #[test]
    fn buffer_pages_field_and_frame() {
        let mut m = PagedMem::new();
        state(&mut m, 1, OMODE_PAL, 0);
        assert_eq!(buffer_pages(&mut m, 0, 512, 224), 8 * 7);
        state(&mut m, 1, OMODE_PAL, 1);
        assert_eq!(buffer_pages(&mut m, 0, 512, 224), 8 * 7 * 2);
        assert_eq!(buffer_pages(&mut m, 2, 512, 224), 8 * 4 * 2);
    }

    #[test]
    fn dbuff_game_arguments() {
        // c_vram init: sceGsSetDefDBuff(&db, 0, 512, 224, 2, 49, 1).
        let mut m = PagedMem::new();
        state(&mut m, 1, OMODE_PAL, 1);
        let db = 0x10_0000;
        sce_gs_set_def_dbuff(
            &mut m,
            &mut Hardware::new(),
            &mut GsSys::new(),
            db,
            0,
            512,
            224,
            2,
            49,
            1,
        );
        // GIF tags: NLOOP 14, EOP, NREG 1, A+D.
        assert_eq!(m.read_u64(db + 80), 0x1000_0000_0000_800e);
        assert_eq!(m.read_u64(db + 88), 0xe);
        assert_eq!(m.read_u64(db + 320), 0x1000_0000_0000_800e);
        // FRAME_1 of buffer 0 and DISPFB of display 1 point at page 56.
        assert_eq!(m.read_u64(db + 96), (8 << 16) | 56);
        assert_eq!(m.read_u64(db + 56) & 0x1ff, 56);
        assert_eq!(m.read_u64(db + 336), 8 << 16);
        // ZBUF_1: page 112, PSMZ16 (49 & 0xf = 1), Z writes on.
        assert_eq!(m.read_u64(db + 112), 112 | (1 << 24));
        // XYOFFSET centres the buffer on 2048.
        assert_eq!(
            m.read_u64(db + 128),
            ((2048 - 256) << 4) | ((2048 - 112) << 36)
        );
        assert_eq!(m.read_u64(db + 144), (511 << 16) | (223 << 48));
        // TEST: ZTE, ZTST 2 (gequal).
        assert_eq!(m.read_u64(db + 208), (2 << 17) | 0x1_0000);
        // Clear sprite from the top-left corner to the bottom-right one.
        assert_eq!(
            m.read_u64(db + 224 + 48),
            ((2048 - 256) << 4) | ((2048 - 112) << 20)
        );
        assert_eq!(
            m.read_u64(db + 224 + 64),
            ((2048 + 256) << 4) | ((2048 + 112) << 20)
        );
        assert_eq!(m.read_u64(db + 224 + 32), 0x3f80_0000_0000_0000);
    }

    #[test]
    fn dbuff_dc_layout() {
        let mut m = PagedMem::new();
        state(&mut m, 1, OMODE_NTSC, 1);
        let db = 0x10_0000;
        sce_gs_set_def_dbuff_dc(
            &mut m,
            &mut Hardware::new(),
            &mut GsSys::new(),
            db,
            0,
            640,
            224,
            0,
            0,
            0,
        );
        assert_eq!(m.read_u64(db + 80) & 0xffff, 0x8010);
        assert_eq!(m.read_u64(db + 448) & 0xffff, 0x8010);
        assert_eq!(m.read_u64(db + 96 + 8), 0x4c);
        assert_eq!(m.read_u64(db + 224 + 8), 0x4d);
        assert_eq!(m.read_u64(db + 464 + 8), 0x4c);
        assert_eq!(m.read_u64(db + 592 + 8), 0x4d);
        assert_eq!(m.read_u64(db + 224 + 120), 0x48);
        // No clear packet was written.
        assert_eq!(m.read_u64(db + 352), 0);
        // Z test off: ZMSK set.
        assert_ne!(m.read_u64(db + 96 + 16) & (1 << 32), 0);
    }

    #[test]
    fn reset_graph_records_modes_and_drops_callback() {
        let mut m = PagedMem::new();
        let mut hw = Hardware::new();
        let mut k = Kernel::new(0);
        let mut sys = GsSys::new();
        assert_eq!(
            sce_gs_sync_v_callback(&mut m, &mut hw, &mut k, &mut sys, 0x1e_8f50),
            0
        );
        assert_eq!(
            sys.handlers_for(INTC_VBLANK_START).collect::<Vec<_>>(),
            vec![0x1e_8f50]
        );
        assert_ne!(k.intc_mask & 4, 0);
        sys.take_log();
        sce_gs_reset_graph(&mut m, &mut hw, &mut k, &mut sys, 0, 1, 3, 1);
        assert_eq!(m.read_u16(GS_STATE), 1);
        assert_eq!(m.read_u16(GS_STATE + 2), 3);
        assert_eq!(m.read_u16(GS_STATE + 4), 1);
        assert_eq!(m.read_u32(GS_STATE + 8), 0);
        assert_eq!(hw.take_log(), vec![(GS_CSR, 0x200)]);
        assert_eq!(
            sys.take_log(),
            vec![
                SysCall::GsPutImr(0xff00),
                SysCall::DisableIntc(2),
                SysCall::RemoveIntcHandler { cause: 2, id: 0 },
                SysCall::SetGsCrt {
                    interlace: 1,
                    omode: 3,
                    ffmode: 1
                },
            ]
        );
        assert_eq!(sys.handlers_for(INTC_VBLANK_START).count(), 0);
        assert_eq!(k.intc_mask & 4, 0);
        // Flush only touches CSR.
        sce_gs_reset_graph(&mut m, &mut hw, &mut k, &mut sys, 1, 0, 0, 0);
        assert_eq!(hw.take_log(), vec![(GS_CSR, 0x100)]);
        assert!(sys.log.is_empty());
    }

    #[test]
    fn sync_v_callback_returns_previous() {
        let mut m = PagedMem::new();
        let mut hw = Hardware::new();
        let mut k = Kernel::new(0);
        let mut sys = GsSys::new();
        assert_eq!(
            sce_gs_sync_v_callback(&mut m, &mut hw, &mut k, &mut sys, 0x100),
            0
        );
        assert_eq!(
            sce_gs_sync_v_callback(&mut m, &mut hw, &mut k, &mut sys, 0x200),
            0x100
        );
        assert_eq!(sys.handlers_for(2).collect::<Vec<_>>(), vec![0x200]);
        assert_eq!(m.read_u32(GS_STATE + 12), 1);
        assert_eq!(
            sce_gs_sync_v_callback(&mut m, &mut hw, &mut k, &mut sys, 0),
            0x200
        );
        assert_eq!(sys.handlers_for(2).count(), 0);
        assert_eq!(m.read_u32(GS_STATE + 8), 0);
    }

    #[test]
    fn sync_v_blocks_and_reports_the_next_field() {
        let mut m = PagedMem::new();
        let mut hw = Hardware::new();
        let mut k = Kernel::new(0);
        let mut sys = GsSys::new();
        state(&mut m, 1, OMODE_PAL, 1);
        let got = sce_gs_sync_v(&mut m, &mut hw, &mut k, &mut sys, 0);
        assert!(k.idle(), "the caller waits for VBlank");
        hw.vblank();
        k.vblank();
        assert!(!k.idle());
        assert_eq!(got as u32, hw.field());
        let got = sce_gs_sync_v(&mut m, &mut hw, &mut k, &mut sys, 0);
        hw.vblank();
        k.vblank();
        assert_eq!(got as u32, hw.field());
        // Non-interlaced: always 1.
        state(&mut m, 0, OMODE_PAL, 1);
        assert_eq!(sce_gs_sync_v(&mut m, &mut hw, &mut k, &mut sys, 0), 1);
    }

    #[test]
    fn put_draw_env_and_load_image_send_over_gif() {
        let mut m = PagedMem::new();
        let mut hw = Hardware::new();
        m.write_u64(0x7000_0100, 0x8003);
        assert_eq!(sce_gs_put_draw_env(&mut m, &mut hw, 0x7000_0100), 0);
        let gif = Channel::Gif.base();
        assert_eq!(
            hw.take_log(),
            vec![
                (gif + QWC, 4),
                (gif + MADR, 0x8000_0100),
                (gif + CHCR, 0x101)
            ]
        );
        assert_eq!(hw.take_packets()[0].data.len(), 64);
        m.write_u64(0x2010_0050, 0x0800_0000_0000_8002);
        assert_eq!(
            sce_gs_exec_load_image(&mut m, &mut hw, 0x2010_0000, 0x0020_0000),
            0
        );
        let p = hw.take_packets();
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].data.len(), 96);
        assert_eq!(p[1].data.len(), 32);
        assert_eq!(hw.take_log()[1], (gif + MADR, 0x0010_0000));
    }

    #[test]
    fn sync_path_idle_and_status_bits() {
        let mut m = PagedMem::new();
        let mut hw = Hardware::new();
        assert_eq!(sce_gs_sync_path(&mut m, &mut hw, 0, 0), 0);
        assert_eq!(sce_gs_sync_path(&mut m, &mut hw, 1, 0), 0);
        hw.regs.insert(GIF_STAT, 0x400);
        hw.regs.insert(VIF1_STAT, 0x0100_0000);
        assert_eq!(sce_gs_sync_path(&mut m, &mut hw, 1, 0), 0x14);
        assert_eq!(sce_gs_sync_path(&mut m, &mut hw, 0, 0), -1);
    }

    #[test]
    fn reset_path_pushes_init_words() {
        let mut m = PagedMem::new();
        let mut hw = Hardware::new();
        for i in 0..4 {
            m.write_u64(VIF1_INIT + i * 8, 0x1111 * (u64::from(i) + 1));
        }
        sce_gs_reset_path(&mut m, &mut hw);
        assert_eq!(
            hw.take_log(),
            vec![
                (VIF1_FBRST, 1),
                (VIF1_ERR, 2),
                (VIF1_FIFO, 0x1111),
                (VIF1_FIFO + 8, 0x2222),
                (VIF1_FIFO, 0x3333),
                (VIF1_FIFO + 8, 0x4444),
                (GIF_CTRL, 1),
            ]
        );
    }

    #[test]
    fn gs_sys_snapshot_round_trip() {
        let mut sys = GsSys::new();
        sys.gs_put_imr(0xff00);
        sys.set_gs_crt(1, 3, 1);
        sys.add_intc_handler(2, 0x1e_8f50, -1);
        sys.dxdy = [1, -2, 3, -4];
        sys.take_log();
        assert_eq!(GsSys::from_bytes(&sys.to_bytes()).unwrap(), sys);
        sys.romver = None;
        sys.crt = None;
        assert_eq!(GsSys::from_bytes(&sys.to_bytes()).unwrap(), sys);
    }
}

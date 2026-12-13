//! `libdma`: the Sony DMA controller library, ported from the copy linked
//! into the retail ELF (0x101db0..0x1025f0).
//!
//! A `sceDmaChan *` is the address of a channel's register block
//! (`0x1000_8000` for VIF0, `0x1000_a000` for GIF...), so every field access
//! of the original is a hardware register access here and goes through
//! [`Hardware::read`] / [`Hardware::write`]. The library's own statics (the
//! channel table at [`CHAN_TABLE`], the last environment at [`ENV_COPY`])
//! stay in guest RAM at their retail addresses.
//!
//! What is *not* ported instruction for instruction is waiting. The
//! original spins on `CHCR.STR` for up to 2^24 iterations (0x101db0) and
//! then prints `libdma: sync timeout` and force-stops the channel
//! (0x102548). The hardware model finishes a transfer when it is started,
//! so the port tests `STR` once: clear means "transfer done" (the only
//! case the model produces), set means the original would have run into
//! its timeout, and the port takes that path at once without spinning.
//! `DI`/`EI` around the force-stop are no-ops.

use crate::hw::{Hardware, ASR0, ASR1, CHCR, CHCR_STR, D_STAT, MADR, QWC, SADR, TADR};
use crate::mem::GuestMem;

/// `D_CTRL`: DMAC control (bit 0 = DMA enable).
pub const D_CTRL: u32 = 0x1000_e000;
/// `D_PCR`: priority control.
pub const D_PCR: u32 = 0x1000_e020;
/// `D_SQWC`: interleave skip / transfer quadword counts.
pub const D_SQWC: u32 = 0x1000_e030;
/// `D_RBSR`: MFIFO ring buffer size mask.
pub const D_RBSR: u32 = 0x1000_e040;
/// `D_RBOR`: MFIFO ring buffer address.
pub const D_RBOR: u32 = 0x1000_e050;
/// `D_ENABLER` / `D_ENABLEW`: DMAC hold state (bit 16 = all channels held).
pub const D_ENABLER: u32 = 0x1000_f520;
pub const D_ENABLEW: u32 = 0x1000_f590;

/// `sceDmaChan *` for each channel, ten words (retail `.data`).
pub const CHAN_TABLE: u32 = 0x0041_f5d0;
/// Ten words: non-zero when `sceDmaReset` clears that channel (retail
/// `.rodata`; the three SIF channels are left alone).
pub const CHAN_RESET: u32 = 0x0049_6880;
/// `sceDmaEnv` field to `D_CTRL` bit tables, ten bytes used of each.
pub const STS_TABLE: u32 = 0x0049_68a8;
pub const STD_TABLE: u32 = 0x0049_68b8;
pub const MFD_TABLE: u32 = 0x0049_68c8;
/// The library's copy of the last `sceDmaEnv` (20 bytes of `.bss`).
pub const ENV_COPY: u32 = 0x004b_21e0;
/// Size of `sceDmaEnv`: sts, std, mfd, rcycle (bytes), express, notify,
/// sqwc, tqwc (halves), rbadr, rbmsk (words).
pub const ENV_SIZE: usize = 20;

/// A 32-bit load from wherever `addr` lives: a hardware register or RAM.
pub(crate) fn rd32(mem: &mut dyn GuestMem, hw: &mut Hardware, addr: u32) -> u32 {
    if Hardware::claims(addr) {
        hw.read(addr) as u32
    } else {
        mem.read_u32(addr)
    }
}

/// A 32-bit store to wherever `addr` lives.
pub(crate) fn wr32(mem: &mut dyn GuestMem, hw: &mut Hardware, addr: u32, v: u32) {
    if Hardware::claims(addr) {
        hw.write(mem, addr, u64::from(v));
    } else {
        mem.write_u32(addr, v);
    }
}

/// 0x101ea8: a scratchpad pointer (`0x7xxx_xxxx`) becomes a DMA address
/// with the SPR bit; any other pointer is used as it is.
pub(crate) fn dma_addr(addr: u32) -> u32 {
    if addr >> 28 == 7 {
        (addr & 0x0fff_ffff) | 0x8000_0000
    } else {
        addr
    }
}

/// 0x102548: force-stops a channel. Holds the DMAC through `D_ENABLEW`
/// (unless it is held already), clears `STR`, restores the hold state.
/// Returns the `CHCR` value found.
fn dma_abort(mem: &mut dyn GuestMem, hw: &mut Hardware, d: u32) -> u32 {
    let hold = rd32(mem, hw, D_ENABLER);
    if hold & 0x1_0000 == 0 {
        wr32(mem, hw, D_ENABLEW, hold | 0x1_0000);
    }
    let chcr = rd32(mem, hw, d.wrapping_add(CHCR));
    wr32(mem, hw, d.wrapping_add(CHCR), chcr & !CHCR_STR);
    wr32(mem, hw, D_ENABLEW, hold);
    chcr
}

/// 0x101db0: waits for the channel to stop. See the module comment: one
/// test instead of the original's loop; a busy channel takes the timeout
/// path (message dropped, channel force-stopped) immediately.
pub(crate) fn dma_wait(mem: &mut dyn GuestMem, hw: &mut Hardware, d: u32) {
    if rd32(mem, hw, d.wrapping_add(CHCR)) & CHCR_STR != 0 {
        dma_abort(mem, hw, d);
    }
}

/// 0x101f30 `sceDmaReset(mode)`: clears every non-SIF channel, acknowledges
/// and masks all DMAC interrupts, applies the default environment and, for
/// `mode == 1`, enables the DMAC. Returns the previous enable bit.
pub fn sce_dma_reset(mem: &mut dyn GuestMem, hw: &mut Hardware, mode: i32) -> i32 {
    let was = rd32(mem, hw, D_CTRL) & 1;
    for i in 0..10u32 {
        if mem.read_u32(CHAN_RESET + i * 4) == 0 {
            continue;
        }
        let d = mem.read_u32(CHAN_TABLE + i * 4);
        for off in [SADR, CHCR, TADR, MADR, ASR1, ASR0] {
            wr32(mem, hw, d.wrapping_add(off), 0);
        }
    }
    wr32(mem, hw, D_STAT, 0xff1f);
    let stat = rd32(mem, hw, D_STAT);
    wr32(mem, hw, D_STAT, stat & 0xff1f_0000);
    // The original builds a zeroed sceDmaEnv on its stack.
    put_env(mem, hw, &[0; ENV_SIZE]);
    if mode == 1 {
        let ctrl = rd32(mem, hw, D_CTRL);
        wr32(mem, hw, D_CTRL, ctrl | 1);
    }
    was as i32
}

/// 0x102010 `sceDmaPutEnv(env)`: programs `D_CTRL`, `D_PCR`, `D_SQWC`,
/// `D_RBOR` and `D_RBSR` from the environment at `env` and remembers it.
/// Returns 0, or -1..-4 for the first out-of-range field (nothing written).
pub fn sce_dma_put_env(mem: &mut dyn GuestMem, hw: &mut Hardware, env: u32) -> i32 {
    let mut e = [0u8; ENV_SIZE];
    mem.read_bytes(env, &mut e);
    put_env(mem, hw, &e)
}

fn put_env(mem: &mut dyn GuestMem, hw: &mut Hardware, e: &[u8; ENV_SIZE]) -> i32 {
    // The original also loads D_PCR, D_SQWC, D_RBOR and D_RBSR here and
    // drops the values; register loads have no side effect in the model.
    let mut ctrl = rd32(mem, hw, D_CTRL);
    let (sts, std, mfd, rcycle) = (e[0], e[1], e[2], e[3]);
    if sts >= 10 {
        return -1;
    }
    if std >= 10 {
        return -2;
    }
    if mfd >= 10 {
        return -3;
    }
    if rcycle >= 7 {
        return -4;
    }
    let sts_bits = u32::from(mem.read_u8(STS_TABLE + u32::from(sts)));
    let std_bits = u32::from(mem.read_u8(STD_TABLE + u32::from(std)));
    let mfd_bits = u32::from(mem.read_u8(MFD_TABLE + u32::from(mfd)));
    ctrl = (ctrl & 0xffff_ffcf) | (sts_bits << 4);
    ctrl = (ctrl & 0xffff_ff3f) | (std_bits << 6);
    ctrl = (ctrl & 0xffff_fff3) | (mfd_bits << 2);
    if rcycle != 0 {
        ctrl |= 2;
        ctrl = (ctrl & 0xffff_fcff) | ((u32::from(rcycle) - 1) << 8);
    } else {
        ctrl &= 0xffff_fffd;
    }
    let half = |i: usize| u32::from(u16::from_le_bytes([e[i], e[i + 1]]));
    let word = |i: usize| u32::from_le_bytes([e[i], e[i + 1], e[i + 2], e[i + 3]]);
    wr32(mem, hw, D_CTRL, ctrl);
    wr32(mem, hw, D_PCR, (half(4) << 16) | half(6));
    wr32(mem, hw, D_SQWC, (half(10) << 16) | half(8));
    wr32(mem, hw, D_RBOR, word(12));
    wr32(mem, hw, D_RBSR, word(16));
    mem.write_bytes(ENV_COPY, e);
    0
}

/// Common body of the `sceDmaSend*` family: wait, set `MADR` (unless the
/// register reads all ones), `QWC`, then start with `CHCR = (CHCR & ~0xc)
/// | start`.
fn send(mem: &mut dyn GuestMem, hw: &mut Hardware, d: u32, addr: u32, qwc: u32, start: u32) {
    let madr = dma_addr(addr);
    dma_wait(mem, hw, d);
    if rd32(mem, hw, d.wrapping_add(MADR)) != 0xffff_ffff {
        wr32(mem, hw, d.wrapping_add(MADR), madr);
    }
    let chcr = rd32(mem, hw, d.wrapping_add(CHCR));
    wr32(mem, hw, d.wrapping_add(QWC), qwc);
    wr32(mem, hw, d.wrapping_add(CHCR), (chcr & !0xc) | start);
}

/// 0x1022a0 `sceDmaSendN(d, addr, qwc)`: normal-mode transfer of `qwc`
/// quadwords from `addr`.
pub fn sce_dma_send_n(mem: &mut dyn GuestMem, hw: &mut Hardware, d: u32, addr: u32, qwc: i32) {
    send(mem, hw, d, addr, qwc as u32, 0x101);
}

/// 0x102318 `sceDmaSendI(d, addr, qwc)`: interleave-mode transfer.
pub fn sce_dma_send_i(mem: &mut dyn GuestMem, hw: &mut Hardware, d: u32, addr: u32, qwc: i32) {
    send(mem, hw, d, addr, qwc as u32, 0x109);
}

/// 0x1024d8 `sceDmaSync(d, mode, timeout)`: `mode == 1` polls (returns the
/// `STR` bit); any other mode waits for the channel and returns 0. The
/// original ignores `timeout` too.
pub fn sce_dma_sync(
    mem: &mut dyn GuestMem,
    hw: &mut Hardware,
    d: u32,
    mode: i32,
    _timeout: i32,
) -> i32 {
    if mode == 1 {
        return ((rd32(mem, hw, d.wrapping_add(CHCR)) >> 8) & 1) as i32;
    }
    dma_wait(mem, hw, d);
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hw::Channel;
    use crate::mem::PagedMem;

    /// The retail tables `sceDmaReset` reads, rebuilt from what they hold.
    fn statics(m: &mut PagedMem) {
        for (i, ch) in Channel::ALL.iter().enumerate() {
            m.write_u32(CHAN_TABLE + i as u32 * 4, ch.base());
            let sif = matches!(ch, Channel::Sif0 | Channel::Sif1 | Channel::Sif2);
            m.write_u32(CHAN_RESET + i as u32 * 4, u32::from(!sif));
        }
    }

    #[test]
    fn scratchpad_addresses_get_the_spr_bit() {
        assert_eq!(dma_addr(0x7000_0120), 0x8000_0120);
        assert_eq!(dma_addr(0x0012_3450), 0x0012_3450);
        assert_eq!(dma_addr(0x2012_3450), 0x2012_3450);
    }

    #[test]
    fn reset_clears_channels_but_not_sif_and_enables() {
        let mut m = PagedMem::new();
        statics(&mut m);
        let mut hw = Hardware::new();
        for ch in Channel::ALL {
            hw.regs.insert(ch.base() + TADR, 0x1234);
        }
        assert_eq!(sce_dma_reset(&mut m, &mut hw, 1), 0);
        assert_eq!(hw.reg(Channel::Gif.base() + TADR), 0);
        assert_eq!(hw.reg(Channel::Sif1.base() + TADR), 0x1234);
        assert_eq!(hw.reg(D_CTRL) & 1, 1);
        assert_eq!(sce_dma_reset(&mut m, &mut hw, 0), 1);
        assert_eq!(hw.reg(D_CTRL) & 1, 1, "mode 0 leaves the enable bit");
    }

    #[test]
    fn put_env_rejects_bad_fields_without_writing() {
        let mut m = PagedMem::new();
        let mut hw = Hardware::new();
        for (field, want) in [(0u32, -1), (1, -2), (2, -3)] {
            let mut env = PagedMem::new();
            env.write_u8(0x1000 + field, 10);
            assert_eq!(sce_dma_put_env(&mut env, &mut hw, 0x1000), want);
        }
        m.write_u8(0x1003, 7);
        assert_eq!(sce_dma_put_env(&mut m, &mut hw, 0x1000), -4);
        assert!(hw.log.is_empty());
    }

    #[test]
    fn send_n_runs_the_transfer_and_sync_reports_idle() {
        let mut m = PagedMem::new();
        for i in 0..32 {
            m.write_u8(0x7000_0100 + i, i as u8);
        }
        let mut hw = Hardware::new();
        let gif = Channel::Gif.base();
        sce_dma_send_n(&mut m, &mut hw, gif, 0x7000_0100, 2);
        let p = hw.take_packets();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].data, (0..32).collect::<Vec<u8>>());
        assert_eq!(
            hw.take_log(),
            vec![
                (gif + MADR, 0x8000_0100),
                (gif + QWC, 2),
                (gif + CHCR, 0x101)
            ]
        );
        assert_eq!(sce_dma_sync(&mut m, &mut hw, gif, 1, 0), 0);
        assert_eq!(sce_dma_sync(&mut m, &mut hw, gif, 0, 0), 0);
    }

    #[test]
    fn send_i_uses_interleave_mode_and_keeps_other_bits() {
        let mut m = PagedMem::new();
        let mut hw = Hardware::new();
        let ch = Channel::ToSpr.base();
        hw.regs.insert(ch + CHCR, 0x44);
        sce_dma_send_i(&mut m, &mut hw, ch, 0x10_0000, 1);
        assert_eq!(hw.take_log().last(), Some(&(ch + CHCR, 0x149)));
    }

    #[test]
    fn busy_channel_in_ram_is_force_stopped() {
        // A sceDmaChan that is plain RAM keeps STR set: the original times
        // out and force-stops it.
        let mut m = PagedMem::new();
        let mut hw = Hardware::new();
        m.write_u32(0x2000, 0x105);
        assert_eq!(sce_dma_sync(&mut m, &mut hw, 0x2000, 1, 0), 1);
        assert_eq!(sce_dma_sync(&mut m, &mut hw, 0x2000, 0, 0), 0);
        assert_eq!(m.read_u32(0x2000), 0x005);
        assert_eq!(hw.take_log(), vec![(D_ENABLEW, 0x1_0000), (D_ENABLEW, 0)]);
    }
}

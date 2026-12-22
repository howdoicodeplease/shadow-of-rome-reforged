//! The IOP side: SIF RPC, SIF DMA, IOP heap and module loading.
//!
//! The game's sound driver (`cpsnd_e`, the `CpCall_IOPSndDriver*` family)
//! and the movie/stream code talk to IOP modules through SIF RPC and SIF
//! DMA. Nothing runs on an IOP here: every RPC call and every EE-to-IOP
//! transfer becomes an [`IopCommand`] for the engine's audio layer, and the
//! IOP memory the game addresses is modelled ([`Sif::iop_ram`]) so that a
//! later command referring to an IOP address can be resolved. Replies are
//! produced by an [`IopServices`] implementation (the audio crate's job);
//! the default answers every call with an untouched receive buffer.

use std::collections::VecDeque;

use crate::kernel::Kernel;
use crate::mem::{read_cstr, GuestMem, PagedMem};
use crate::snapshot::{Reader, SnapError, Snapshot, Writer};

/// Offsets in `sceSifClientData`.
pub const CLIENT_COMMAND: u32 = 16;
pub const CLIENT_BUFF: u32 = 20;
pub const CLIENT_CBUFF: u32 = 24;
pub const CLIENT_END_FUNC: u32 = 28;
pub const CLIENT_END_PARAM: u32 = 32;
pub const CLIENT_SERVE: u32 = 36;

/// Where the platform pretends IOP server records live (any non-zero value
/// tells `sceSifBindRpc`'s caller the bind succeeded; the EE never
/// dereferences it).
pub const FAKE_SERVE_BASE: u32 = 0x001f_0000;
/// Start of the IOP heap `sceSifAllocIopHeap` hands out.
pub const IOP_HEAP_BASE: u32 = 0x0010_0000;
/// Size of IOP RAM.
pub const IOP_RAM: u32 = 0x0020_0000;

/// One thing the EE sent to the IOP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IopCommand {
    /// `sceSifCallRpc` to server `rpc_id`, function `fno`, with the bytes
    /// of the send buffer.
    Rpc {
        rpc_id: u32,
        fno: u32,
        mode: u32,
        data: Vec<u8>,
    },
    /// `sceSifSetDma`: bytes copied to IOP address `iop_addr`.
    Dma { iop_addr: u32, data: Vec<u8> },
    /// `sceSifLoadModule`.
    LoadModule { path: Vec<u8>, args: Vec<u8> },
}

/// Answers RPC calls in place of the IOP modules.
pub trait IopServices {
    /// Fills `recv` (at most the caller's receive size) for a call.
    fn rpc(&mut self, rpc_id: u32, fno: u32, send: &[u8], recv: &mut [u8], iop_ram: &mut PagedMem);
    /// Once per sim tick, after the frame's RPC calls (the modules' own
    /// timers and mixing run here).
    fn vblank(&mut self, _iop_ram: &mut PagedMem) {}
    /// Saves the services' state (snapshot saves). The default has none.
    fn save_state(&self, _w: &mut crate::snapshot::Writer) {}
    /// Restores state written by [`IopServices::save_state`].
    fn load_state(&mut self, _r: &mut crate::snapshot::Reader<'_>) -> Result<(), crate::snapshot::SnapError> {
        Ok(())
    }
}

/// The default: no IOP behaviour, receive buffers left as they were.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoIop;

impl IopServices for NoIop {
    fn rpc(&mut self, _: u32, _: u32, _: &[u8], _: &mut [u8], _: &mut PagedMem) {}
}

#[derive(Default, Clone)]
pub struct Sif {
    /// IOP main memory, as far as the EE wrote it.
    pub iop_ram: PagedMem,
    heap_top: u32,
    next_dma_id: u32,
    next_module: i32,
    binds: u32,
    commands: VecDeque<IopCommand>,
}

impl std::fmt::Debug for Sif {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sif")
            .field("heap_top", &self.heap_top)
            .field("next_dma_id", &self.next_dma_id)
            .field("next_module", &self.next_module)
            .field("binds", &self.binds)
            .field("commands", &self.commands.len())
            .finish()
    }
}

impl Sif {
    pub fn new() -> Self {
        Sif {
            heap_top: IOP_HEAP_BASE,
            next_dma_id: 1,
            next_module: 0x10,
            ..Sif::default()
        }
    }

    /// Keeps a command for the host, dropping the oldest past
    /// [`Sif::MAX_COMMANDS`] (nothing may drain them during a run).
    fn record(&mut self, c: IopCommand) {
        if self.commands.len() >= Self::MAX_COMMANDS {
            self.commands.pop_front();
        }
        self.commands.push_back(c);
    }

    /// Commands kept at most (the newest).
    pub const MAX_COMMANDS: usize = 256;

    /// Commands since the last call, oldest first (at most the newest
    /// [`Sif::MAX_COMMANDS`]).
    pub fn take_commands(&mut self) -> Vec<IopCommand> {
        self.commands.drain(..).collect()
    }

    /// `sceSifBindRpc(client, rpc_number, mode)`: 0; marks the client bound.
    pub fn bind_rpc(&mut self, m: &mut dyn GuestMem, client: u32, rpc_number: u32) -> i32 {
        self.binds += 1;
        m.write_u32(client.wrapping_add(CLIENT_COMMAND), rpc_number);
        m.write_u32(
            client.wrapping_add(CLIENT_SERVE),
            FAKE_SERVE_BASE + (self.binds & 0xffff) * 0x40,
        );
        0
    }

    /// `sceSifCallRpc(client, fno, mode, send, ssize, recv, rsize, end_func,
    /// end_param)`: 0. A completion callback is queued as an interrupt-
    /// context handler call.
    #[allow(clippy::too_many_arguments)]
    pub fn call_rpc(
        &mut self,
        m: &mut dyn GuestMem,
        kernel: &mut Kernel,
        iop: &mut dyn IopServices,
        client: u32,
        fno: u32,
        mode: u32,
        send: u32,
        ssize: i32,
        recv: u32,
        rsize: i32,
        end_func: u32,
        end_param: u32,
    ) -> i32 {
        let rpc_id = m.read_u32(client.wrapping_add(CLIENT_COMMAND));
        let mut data = vec![0; ssize.clamp(0, 1 << 20) as usize];
        if send != 0 {
            m.read_bytes(send, &mut data);
        }
        let mut reply = vec![0; rsize.clamp(0, 1 << 20) as usize];
        if recv != 0 {
            m.read_bytes(recv, &mut reply);
        }
        let t0 = crate::hle_stats::on().then(std::time::Instant::now);
        iop.rpc(rpc_id, fno, &data, &mut reply, &mut self.iop_ram);
        if let Some(t0) = t0 {
            crate::hle_stats::rpc(rpc_id, fno, t0.elapsed());
        }
        if recv != 0 {
            m.write_bytes(recv, &reply);
        }
        m.write_u32(client.wrapping_add(CLIENT_END_FUNC), end_func);
        m.write_u32(client.wrapping_add(CLIENT_END_PARAM), end_param);
        self.record(IopCommand::Rpc {
            rpc_id,
            fno,
            mode,
            data,
        });
        if end_func != 0 {
            kernel.queue_handler(end_func, vec![end_param]);
        }
        0
    }

    /// `sceSifSetDma(transfers, count)`: a transfer id (never 0). Each
    /// `sceSifDmaData` is data +0, addr +4, size +8, mode +12.
    pub fn set_dma(&mut self, m: &mut dyn GuestMem, list: u32, count: i32) -> u32 {
        for k in 0..count.clamp(0, 32) as u32 {
            let e = list.wrapping_add(k * 16);
            let src = m.read_u32(e);
            let dst = m.read_u32(e.wrapping_add(4)) & (IOP_RAM - 1);
            let size = m.read_u32(e.wrapping_add(8)).min(IOP_RAM);
            let mut data = vec![0; size as usize];
            m.read_bytes(src, &mut data);
            self.iop_ram.write_bytes(dst, &data);
            self.record(IopCommand::Dma {
                iop_addr: dst,
                data,
            });
        }
        let id = self.next_dma_id;
        self.next_dma_id = self.next_dma_id.wrapping_add(1).max(1);
        id
    }

    /// `sceSifDmaStat(id)`: negative, the transfer has finished.
    pub fn dma_stat(&self, _id: u32) -> i32 {
        -1
    }

    /// `sceSifAllocIopHeap(size)`: an IOP address, 0 when full.
    pub fn alloc_iop_heap(&mut self, size: u32) -> u32 {
        let size = size.div_ceil(16) * 16;
        if self.heap_top.saturating_add(size) > IOP_RAM {
            return 0;
        }
        let a = self.heap_top;
        self.heap_top += size;
        a
    }

    /// `sceSifLoadModule(path, arg_len, args)`: a module id.
    pub fn load_module(&mut self, m: &mut dyn GuestMem, path: u32, arg_len: i32, args: u32) -> i32 {
        let path = read_cstr(m, path);
        let mut a = vec![0; arg_len.clamp(0, 4096) as usize];
        if args != 0 {
            m.read_bytes(args, &mut a);
        }
        self.record(IopCommand::LoadModule { path, args: a });
        let id = self.next_module;
        self.next_module += 1;
        id
    }
}

const TAG: u32 = u32::from_le_bytes(*b"SIF1");

impl Snapshot for Sif {
    fn save(&self, w: &mut Writer) {
        w.section(TAG);
        // IOP RAM: only the pages ever written.
        let pages: Vec<_> = self.iop_ram.pages().collect();
        w.len(pages.len());
        for (p, data) in pages {
            w.u32(p);
            w.buf.extend_from_slice(data);
        }
        w.u32(self.heap_top);
        w.u32(self.next_dma_id);
        w.i32(self.next_module);
        w.u32(self.binds);
    }

    fn load(r: &mut Reader<'_>) -> Result<Self, SnapError> {
        r.section(TAG)?;
        let mut s = Sif::new();
        for _ in 0..r.len((IOP_RAM >> 12) as usize)? {
            let p = r.u32()?;
            let data = r.slice(4096)?;
            s.iop_ram.set_page(p, data);
        }
        s.heap_top = r.u32()?;
        s.next_dma_id = r.u32()?;
        s.next_module = r.i32()?;
        s.binds = r.u32()?;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mem::write_cstr;

    struct Echo;
    impl IopServices for Echo {
        fn rpc(&mut self, rpc_id: u32, fno: u32, send: &[u8], recv: &mut [u8], _: &mut PagedMem) {
            if let Some(b) = recv.first_mut() {
                *b = (rpc_id as u8) ^ (fno as u8) ^ send.first().copied().unwrap_or(0);
            }
        }
    }

    #[test]
    fn bind_marks_client_served() {
        let mut m = PagedMem::new();
        let mut sif = Sif::new();
        assert_eq!(sif.bind_rpc(&mut m, 0x4c_91d0, 0x7777_7777), 0);
        assert_eq!(m.read_u32(0x4c_91d0 + CLIENT_COMMAND), 0x7777_7777);
        assert_ne!(m.read_u32(0x4c_91d0 + CLIENT_SERVE), 0);
    }

    #[test]
    fn call_rpc_records_and_queues_callback() {
        let mut m = PagedMem::new();
        let mut k = Kernel::new(0x4b_8a70);
        let mut sif = Sif::new();
        sif.bind_rpc(&mut m, 0x1000, 0x1234);
        m.write_bytes(0x2000, &[5, 6, 7]);
        let r = sif.call_rpc(
            &mut m, &mut k, &mut Echo, 0x1000, 3, 0, 0x2000, 3, 0x3000, 16, 0x1480f0, 0x99,
        );
        assert_eq!(r, 0);
        assert_eq!(m.read_u8(0x3000), 0x34 ^ 3 ^ 5);
        assert_eq!(
            sif.take_commands(),
            vec![IopCommand::Rpc {
                rpc_id: 0x1234,
                fno: 3,
                mode: 0,
                data: vec![5, 6, 7]
            }]
        );
        let h = k.take_handler().unwrap();
        assert_eq!((h.addr, h.args), (0x1480f0, vec![0x99]));
    }

    #[test]
    fn set_dma_copies_into_iop_ram() {
        let mut m = PagedMem::new();
        let mut sif = Sif::new();
        m.write_bytes(0x5000, b"wavedata");
        m.write_u32(0x100, 0x5000);
        m.write_u32(0x104, 0x12_0000);
        m.write_u32(0x108, 8);
        let id = sif.set_dma(&mut m, 0x100, 1);
        assert_ne!(id, 0);
        assert!(sif.dma_stat(id) < 0);
        let mut b = [0; 8];
        sif.iop_ram.read_bytes(0x12_0000, &mut b);
        assert_eq!(&b, b"wavedata");
    }

    #[test]
    fn heap_and_modules() {
        let mut m = PagedMem::new();
        let mut sif = Sif::new();
        assert_eq!(sif.alloc_iop_heap(4608), IOP_HEAP_BASE);
        assert_eq!(sif.alloc_iop_heap(1), IOP_HEAP_BASE + 4608);
        assert_eq!(sif.alloc_iop_heap(IOP_RAM), 0);
        write_cstr(&mut m, 0x100, b"cdrom0:\\MODULES\\SNDDRV.IRX;1");
        assert_eq!(sif.load_module(&mut m, 0x100, 0, 0), 0x10);
        assert_eq!(sif.load_module(&mut m, 0x100, 0, 0), 0x11);
    }

    #[test]
    fn snapshot_round_trip() {
        let mut m = PagedMem::new();
        let mut sif = Sif::new();
        m.write_u32(0x104, 0x1000);
        m.write_u32(0x108, 4);
        m.write_u32(0x100, 0x200);
        m.write_u32(0x200, 0xdead_beef);
        sif.set_dma(&mut m, 0x100, 1);
        sif.alloc_iop_heap(64);
        sif.take_commands();
        let bytes = sif.to_bytes();
        let back = Sif::from_bytes(&bytes).unwrap();
        assert_eq!(back.to_bytes(), bytes);
        let mut r = back.iop_ram.clone();
        assert_eq!(r.read_u32(0x1000), 0xdead_beef);
    }
}

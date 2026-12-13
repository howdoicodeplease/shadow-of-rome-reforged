//! Hardware registers on both sides.
//!
//! A function that touches the EE's hardware registers (`0x1000_0000..
//! 0x1000_ffff`, the GS's `0x1200_0000..0x1200_1fff`) runs against the
//! platform's register and DMA model, `sor_platform::hw::Hardware`: the
//! original through `ee_oracle::Io`, the port through its guest. Each side
//! drives its own fresh model, and a case compares the ordered register
//! writes and the DMA transfers they started, besides memory.

use std::cell::RefCell;
use std::rc::Rc;

use ee_oracle::{Io, Memory};
use sor_platform::hw::{DmaPacket, Hardware};
use sor_platform::GuestMem;

/// True for an access of `size` bytes that lies in the model's windows.
pub fn claims(addr: u32, size: u32) -> bool {
    Hardware::claims(addr) && Hardware::claims(addr.wrapping_add(size - 1))
}

fn mask(size: u32) -> u64 {
    if size >= 8 {
        u64::MAX
    } else {
        (1u64 << (8 * size)) - 1
    }
}

/// A load of `size` bytes from the model (16 bytes: two 64-bit halves).
pub fn read(hw: &mut Hardware, addr: u32, size: u32) -> u128 {
    if size == 16 {
        u128::from(hw.read(addr)) | u128::from(hw.read(addr + 8)) << 64
    } else {
        u128::from(hw.read(addr) & mask(size))
    }
}

/// A store of `size` bytes to the model.
pub fn write(hw: &mut Hardware, mem: &mut dyn GuestMem, addr: u32, size: u32, v: u128) {
    if size == 16 {
        hw.write(mem, addr, v as u64);
        hw.write(mem, addr + 8, (v >> 64) as u64);
    } else {
        hw.write(mem, addr, v as u64 & mask(size));
    }
}

/// What a run did to the hardware.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HwTrace {
    pub writes: Vec<(u32, u64)>,
    pub packets: Vec<DmaPacket>,
}

impl HwTrace {
    pub fn take(hw: &mut Hardware) -> HwTrace {
        HwTrace {
            writes: hw.take_log(),
            packets: hw.take_packets(),
        }
    }
}

/// The original's side: the model as an `ee_oracle` device.
#[derive(Debug, Default)]
pub struct OracleHw {
    pub hw: Hardware,
}

impl OracleHw {
    pub fn attach(mem: &mut Memory) -> Rc<RefCell<OracleHw>> {
        let dev = Rc::new(RefCell::new(OracleHw::default()));
        mem.io = Some(dev.clone());
        dev
    }
}

/// The oracle's memory as the model's DMA sees it. A byte outside memory
/// reads as zero and is not written, the same on the port's side. So does a
/// byte in the stack band: where a function keeps its locals is frame
/// layout, which a port does not reproduce (stack stores are not compared
/// either).
struct OracleMem<'a>(&'a mut Memory);

impl GuestMem for OracleMem<'_> {
    fn read_u8(&mut self, addr: u32) -> u8 {
        if ee_oracle::is_stack(addr) {
            return 0;
        }
        self.0.read(addr, 1).map_or(0, |v| v as u8)
    }
    fn write_u8(&mut self, addr: u32, v: u8) {
        let _ = self.0.write(addr, 1, u128::from(v));
    }
}

impl Io for OracleHw {
    fn claims(&self, addr: u32, size: u32) -> bool {
        claims(addr, size)
    }
    fn read(&mut self, addr: u32, size: u32) -> u128 {
        read(&mut self.hw, addr, size)
    }
    fn write(&mut self, mem: &mut Memory, addr: u32, size: u32, value: u128) {
        write(&mut self.hw, &mut OracleMem(mem), addr, size, value);
    }
}

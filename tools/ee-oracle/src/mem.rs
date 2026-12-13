//! Guest memory: 32 MB main RAM (with its kernel and uncached mirrors), the
//! 16 KB scratchpad, and any extra regions the ELF asks for. Any other access
//! is reported as a fault, so a function touching hardware registers is
//! flagged rather than silently given made-up values, unless a caller has
//! attached a device model with [`Memory::io`] (off by default).

use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemFault {
    pub addr: u32,
    pub size: u32,
    pub access: Access,
    /// True when the address was mapped but not aligned to `size`.
    pub misaligned: bool,
}

/// One store made during a call, in program order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Write {
    pub addr: u32,
    pub size: u8,
    pub value: u128,
}

/// A device model for address ranges that are not memory (hardware
/// registers). Attached with [`Memory::io`]; while one is attached, loads
/// and stores it claims go to it instead of faulting, and its stores are
/// not added to [`Memory::log`] (the model keeps its own record).
pub trait Io {
    /// True for an access this model handles.
    fn claims(&self, addr: u32, size: u32) -> bool;
    /// A load of `size` bytes.
    fn read(&mut self, addr: u32, size: u32) -> u128;
    /// A store of the low `size` bytes of `value`. `mem` is the rest of
    /// memory, for a store that starts a transfer (DMA).
    fn write(&mut self, mem: &mut Memory, addr: u32, size: u32, value: u128);
}

pub const RAM_SIZE: u32 = 32 * 1024 * 1024;
pub const SPR_BASE: u32 = 0x7000_0000;
pub const SPR_SIZE: u32 = 16 * 1024;

#[derive(Clone)]
struct Region {
    base: u32,
    data: Vec<u8>,
}

#[derive(Clone)]
pub struct Memory {
    ram: Vec<u8>,
    spr: Vec<u8>,
    extra: Vec<Region>,
    /// When `Some`, every store is appended here.
    pub log: Option<Vec<Write>>,
    /// Device model for hardware addresses. `None` (the default): such an
    /// access faults.
    pub io: Option<Rc<RefCell<dyn Io>>>,
}

impl Default for Memory {
    fn default() -> Self {
        Self::new()
    }
}

enum Loc {
    Ram(usize),
    Spr(usize),
    Extra(usize, usize),
}

impl Memory {
    pub fn new() -> Self {
        Memory {
            ram: vec![0; RAM_SIZE as usize],
            spr: vec![0; SPR_SIZE as usize],
            extra: Vec::new(),
            log: None,
            io: None,
        }
    }

    /// Map an additional zero-filled region outside main RAM.
    pub fn map_extra(&mut self, base: u32, size: u32) {
        self.extra.push(Region {
            base,
            data: vec![0; size as usize],
        });
    }

    fn locate(&self, addr: u32, size: u32) -> Option<Loc> {
        if (SPR_BASE..SPR_BASE + SPR_SIZE).contains(&addr) {
            let o = (addr - SPR_BASE) as usize;
            return (o + size as usize <= SPR_SIZE as usize).then_some(Loc::Spr(o));
        }
        // kuseg, kseg0 (0x8...), kseg1 (0xA...) and the EE's uncached
        // mirrors (0x2..., 0x3...) all alias the first 32 MB.
        let phys = match addr >> 28 {
            0x0 | 0x2 | 0x3 | 0x8 | 0x9 | 0xA | 0xB => addr & 0x0FFF_FFFF,
            _ => u32::MAX,
        };
        if phys < RAM_SIZE && phys + size <= RAM_SIZE {
            return Some(Loc::Ram(phys as usize));
        }
        for (i, r) in self.extra.iter().enumerate() {
            if addr >= r.base && (addr - r.base) as usize + size as usize <= r.data.len() {
                return Some(Loc::Extra(i, (addr - r.base) as usize));
            }
        }
        None
    }

    fn slice(&self, addr: u32, size: u32, access: Access) -> Result<&[u8], MemFault> {
        if addr % size != 0 {
            return Err(MemFault {
                addr,
                size,
                access,
                misaligned: true,
            });
        }
        let n = size as usize;
        match self.locate(addr, size) {
            Some(Loc::Ram(o)) => Ok(&self.ram[o..o + n]),
            Some(Loc::Spr(o)) => Ok(&self.spr[o..o + n]),
            Some(Loc::Extra(i, o)) => Ok(&self.extra[i].data[o..o + n]),
            None => Err(MemFault {
                addr,
                size,
                access,
                misaligned: false,
            }),
        }
    }

    fn slice_mut(&mut self, addr: u32, size: u32) -> Result<&mut [u8], MemFault> {
        if addr % size != 0 {
            return Err(MemFault {
                addr,
                size,
                access: Access::Write,
                misaligned: true,
            });
        }
        let n = size as usize;
        match self.locate(addr, size) {
            Some(Loc::Ram(o)) => Ok(&mut self.ram[o..o + n]),
            Some(Loc::Spr(o)) => Ok(&mut self.spr[o..o + n]),
            Some(Loc::Extra(i, o)) => Ok(&mut self.extra[i].data[o..o + n]),
            None => Err(MemFault {
                addr,
                size,
                access: Access::Write,
                misaligned: false,
            }),
        }
    }

    /// Little-endian read of 1, 2, 4, 8 or 16 bytes.
    pub fn read(&self, addr: u32, size: u32) -> Result<u128, MemFault> {
        // A device that is busy (its own transfer reading memory) claims
        // nothing.
        if let Some(io) = &self.io {
            if addr % size == 0 && io.try_borrow().is_ok_and(|d| d.claims(addr, size)) {
                return Ok(io.borrow_mut().read(addr, size));
            }
        }
        let s = self.slice(addr, size, Access::Read)?;
        let mut b = [0u8; 16];
        b[..s.len()].copy_from_slice(s);
        Ok(u128::from_le_bytes(b))
    }

    /// Little-endian write of the low `size` bytes of `value`.
    pub fn write(&mut self, addr: u32, size: u32, value: u128) -> Result<(), MemFault> {
        if let Some(io) = self.io.clone() {
            if addr % size == 0 && io.try_borrow().is_ok_and(|d| d.claims(addr, size)) {
                io.borrow_mut().write(self, addr, size, value);
                return Ok(());
            }
        }
        let s = self.slice_mut(addr, size)?;
        let b = value.to_le_bytes();
        s.copy_from_slice(&b[..size as usize]);
        if let Some(log) = &mut self.log {
            log.push(Write {
                addr,
                size: size as u8,
                value,
            });
        }
        Ok(())
    }

    pub fn read_u32(&self, addr: u32) -> Result<u32, MemFault> {
        self.read(addr, 4).map(|v| v as u32)
    }

    pub fn write_u32(&mut self, addr: u32, v: u32) -> Result<(), MemFault> {
        self.write(addr, 4, v as u128)
    }

    /// Bulk copy without logging, for loading and test setup.
    pub fn load_bytes(&mut self, addr: u32, bytes: &[u8]) -> Result<(), MemFault> {
        let log = self.log.take();
        let mut r = Ok(());
        for (i, &b) in bytes.iter().enumerate() {
            if let Err(e) = self.write(addr + i as u32, 1, b as u128) {
                r = Err(e);
                break;
            }
        }
        self.log = log;
        r
    }

    pub fn read_bytes(&self, addr: u32, len: u32) -> Result<Vec<u8>, MemFault> {
        (0..len)
            .map(|i| self.read(addr + i, 1).map(|v| v as u8))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrors_alias_ram() {
        let mut m = Memory::new();
        m.write_u32(0x0010_0000, 0xDEAD_BEEF).unwrap();
        assert_eq!(m.read_u32(0x2010_0000).unwrap(), 0xDEAD_BEEF);
        assert_eq!(m.read_u32(0x8010_0000).unwrap(), 0xDEAD_BEEF);
    }

    #[test]
    fn hardware_and_misaligned_fault() {
        let m = Memory::new();
        assert!(m.read_u32(0x1000_0000).is_err()); // EE hardware registers
        let e = m.read_u32(0x0010_0002).unwrap_err();
        assert!(e.misaligned);
    }

    #[test]
    fn write_log() {
        let mut m = Memory::new();
        m.log = Some(Vec::new());
        m.write(0x7000_0010, 16, 0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10)
            .unwrap();
        assert_eq!(m.read(0x7000_0018, 8).unwrap(), 0x0102_0304_0506_0708);
        assert_eq!(m.log.as_ref().unwrap().len(), 1);
    }

    /// A device that records stores and answers loads with 0x77.
    #[derive(Default)]
    struct Regs(Vec<(u32, u32, u128)>);

    impl Io for Regs {
        fn claims(&self, addr: u32, _: u32) -> bool {
            (0x1000_0000..0x1001_0000).contains(&addr)
        }
        fn read(&mut self, _: u32, _: u32) -> u128 {
            0x77
        }
        fn write(&mut self, mem: &mut Memory, addr: u32, size: u32, value: u128) {
            self.0.push((addr, size, value));
            // A "transfer": copy the value to RAM.
            mem.write(0x100, 4, value).unwrap();
        }
    }

    #[test]
    fn io_handles_its_range_only_when_attached() {
        let mut m = Memory::new();
        assert!(m.read(0x1000_0010, 4).is_err());
        let regs = Rc::new(RefCell::new(Regs::default()));
        m.io = Some(regs.clone());
        m.log = Some(Vec::new());
        assert_eq!(m.read(0x1000_0010, 4).unwrap(), 0x77);
        m.write(0x1000_0020, 4, 5).unwrap();
        assert_eq!(regs.borrow().0, [(0x1000_0020, 4, 5)]);
        assert_eq!(m.read_u32(0x100).unwrap(), 5);
        // The register store is the model's; the RAM store is logged.
        assert_eq!(m.log.as_ref().unwrap().len(), 1);
        assert!(m.read(0x1001_0000, 4).is_err(), "outside the claimed range");
        m.io = None;
        assert!(m.write(0x1000_0020, 4, 5).is_err());
    }
}

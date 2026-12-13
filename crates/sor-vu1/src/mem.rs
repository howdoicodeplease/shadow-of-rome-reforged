//! VU1 data memory: 1024 quadwords of four 32-bit lanes.

use sor_ps2::Ps2F32;

pub const QWORDS: usize = 1024;

#[derive(Clone)]
pub struct VuMem {
    words: Box<[u32; QWORDS * 4]>,
}

impl Default for VuMem {
    fn default() -> Self {
        VuMem {
            words: Box::new([0; QWORDS * 4]),
        }
    }
}

impl std::fmt::Debug for VuMem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VuMem")
    }
}

impl VuMem {
    pub fn new() -> Self {
        Self::default()
    }

    /// Quadword `addr` (wraps at 1024, like the VU).
    pub fn q(&self, addr: u32) -> [u32; 4] {
        let i = (addr as usize % QWORDS) * 4;
        [
            self.words[i],
            self.words[i + 1],
            self.words[i + 2],
            self.words[i + 3],
        ]
    }

    pub fn set_q(&mut self, addr: u32, v: [u32; 4]) {
        let i = (addr as usize % QWORDS) * 4;
        self.words[i..i + 4].copy_from_slice(&v);
    }

    pub fn lane(&self, addr: u32, lane: usize) -> u32 {
        self.words[(addr as usize % QWORDS) * 4 + lane]
    }

    pub fn set_lane(&mut self, addr: u32, lane: usize, v: u32) {
        self.words[(addr as usize % QWORDS) * 4 + lane] = v;
    }

    /// Quadword `addr` as VU floats.
    pub fn f(&self, addr: u32) -> [Ps2F32; 4] {
        self.q(addr).map(Ps2F32::from_bits)
    }

    /// Four consecutive quadwords as matrix columns.
    pub fn mat(&self, addr: u32) -> [[Ps2F32; 4]; 4] {
        [
            self.f(addr),
            self.f(addr + 1),
            self.f(addr + 2),
            self.f(addr + 3),
        ]
    }
}

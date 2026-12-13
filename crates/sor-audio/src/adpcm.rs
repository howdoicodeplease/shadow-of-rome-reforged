//! SPU2 ADPCM ("VAG") decoding.
//!
//! A block is 16 bytes: a header byte (predictor filter in the high
//! nibble, shift in the low nibble), a flag byte (loop start/end/repeat),
//! then 28 four-bit samples, low nibble first.

/// Predictor coefficients (in 1/64), as the SPU2 uses them.
const FILTERS: [(i32, i32); 5] = [(0, 0), (60, 0), (115, -52), (98, -55), (122, -60)];

/// Bytes in a block.
pub const BLOCK: usize = 16;
/// Samples in a block.
pub const SAMPLES: usize = 28;

/// Flag bits in the second byte of a block.
pub const FLAG_END: u8 = 1;
pub const FLAG_REPEAT: u8 = 2;
pub const FLAG_START: u8 = 4;

/// The decoder history of one voice or channel.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Adpcm {
    s1: i32,
    s2: i32,
}

impl Adpcm {
    pub fn new() -> Self {
        Self::default()
    }

    /// Decodes one 16-byte block into 28 samples.
    pub fn block(&mut self, b: &[u8], out: &mut [i16; SAMPLES]) {
        let mut shift = u32::from(b[0] & 0x0f);
        if shift > 12 {
            // The SPU2 treats shifts 13-15 as 9.
            shift = 9;
        }
        let filter = usize::from(b[0] >> 4);
        let (f0, f1) = FILTERS.get(filter).copied().unwrap_or((0, 0));
        for (j, o) in out.iter_mut().enumerate() {
            let byte = b[2 + j / 2];
            let nib = if j & 1 == 1 { byte >> 4 } else { byte & 0x0f };
            // Sign-extend the nibble into the top of a 16-bit value.
            let raw = i32::from(((u16::from(nib) << 12) as i16) >> shift);
            let v = (raw + ((self.s1 * f0 + self.s2 * f1 + 32) >> 6)).clamp(-32768, 32767);
            self.s2 = self.s1;
            self.s1 = v;
            *o = v as i16;
        }
    }

    /// Decodes whole blocks of `data` (a trailing partial block is ignored).
    pub fn decode(&mut self, data: &[u8], out: &mut Vec<i16>) {
        let mut tmp = [0i16; SAMPLES];
        for b in data.chunks_exact(BLOCK) {
            self.block(b, &mut tmp);
            out.extend_from_slice(&tmp);
        }
    }
}

impl Adpcm {
    pub(crate) fn save(&self, w: &mut sor_platform::Writer) {
        w.i32(self.s1);
        w.i32(self.s2);
    }
    pub(crate) fn load(r: &mut sor_platform::Reader<'_>) -> Result<Self, sor_platform::SnapError> {
        Ok(Adpcm { s1: r.i32()?, s2: r.i32()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_block() {
        let mut d = Adpcm::new();
        let mut out = [1i16; SAMPLES];
        d.block(&[0; 16], &mut out);
        assert_eq!(out, [0; SAMPLES]);
    }

    #[test]
    fn shift_and_sign() {
        // Filter 0, shift 12: nibble n decodes to n (sign-extended).
        let mut b = [0u8; 16];
        b[0] = 0x0c;
        b[2] = 0x71; // samples 1, 7
        b[3] = 0x8f; // samples -1, -8
        let mut out = [0i16; SAMPLES];
        Adpcm::new().block(&b, &mut out);
        assert_eq!(&out[..4], &[1, 7, -1, -8]);
    }

    #[test]
    fn predictor_carries_between_blocks() {
        let mut b = [0u8; 16];
        b[0] = 0x00; // filter 0, shift 0: last nibble 1 -> 4096
        b[15] = 0x10;
        let mut d = Adpcm::new();
        let mut out = [0i16; SAMPLES];
        d.block(&b, &mut out);
        assert_eq!(out[27], 4096);
        // Filter 1 (60/64 of the last sample), all-zero nibbles: decays.
        let mut c = [0u8; 16];
        c[0] = 0x10;
        d.block(&c, &mut out);
        assert_eq!(out[0], ((4096 * 60 + 32) >> 6) as i16);
    }
}

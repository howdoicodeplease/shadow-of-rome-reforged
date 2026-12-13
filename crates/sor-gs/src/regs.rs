//! GS register addresses and field decoding (GS User's Manual, ch. 7).

/// Extracts `len` bits starting at `lo`.
#[inline]
pub const fn bits(v: u64, lo: u32, len: u32) -> u64 {
    (v >> lo) & ((1u64 << len) - 1)
}

// General-purpose register addresses.
pub const PRIM: u8 = 0x00;
pub const RGBAQ: u8 = 0x01;
pub const ST: u8 = 0x02;
pub const UV: u8 = 0x03;
pub const XYZF2: u8 = 0x04;
pub const XYZ2: u8 = 0x05;
pub const TEX0_1: u8 = 0x06;
pub const TEX0_2: u8 = 0x07;
pub const CLAMP_1: u8 = 0x08;
pub const CLAMP_2: u8 = 0x09;
pub const FOG: u8 = 0x0a;
pub const XYZF3: u8 = 0x0c;
pub const XYZ3: u8 = 0x0d;
pub const TEX1_1: u8 = 0x14;
pub const TEX1_2: u8 = 0x15;
pub const TEX2_1: u8 = 0x16;
pub const TEX2_2: u8 = 0x17;
pub const XYOFFSET_1: u8 = 0x18;
pub const XYOFFSET_2: u8 = 0x19;
pub const PRMODECONT: u8 = 0x1a;
pub const PRMODE: u8 = 0x1b;
pub const TEXCLUT: u8 = 0x1c;
pub const SCANMSK: u8 = 0x22;
pub const MIPTBP1_1: u8 = 0x34;
pub const MIPTBP1_2: u8 = 0x35;
pub const MIPTBP2_1: u8 = 0x36;
pub const MIPTBP2_2: u8 = 0x37;
pub const TEXA: u8 = 0x3b;
pub const FOGCOL: u8 = 0x3d;
pub const TEXFLUSH: u8 = 0x3f;
pub const SCISSOR_1: u8 = 0x40;
pub const SCISSOR_2: u8 = 0x41;
pub const ALPHA_1: u8 = 0x42;
pub const ALPHA_2: u8 = 0x43;
pub const DIMX: u8 = 0x44;
pub const DTHE: u8 = 0x45;
pub const COLCLAMP: u8 = 0x46;
pub const TEST_1: u8 = 0x47;
pub const TEST_2: u8 = 0x48;
pub const PABE: u8 = 0x49;
pub const FBA_1: u8 = 0x4a;
pub const FBA_2: u8 = 0x4b;
pub const FRAME_1: u8 = 0x4c;
pub const FRAME_2: u8 = 0x4d;
pub const ZBUF_1: u8 = 0x4e;
pub const ZBUF_2: u8 = 0x4f;
pub const BITBLTBUF: u8 = 0x50;
pub const TRXPOS: u8 = 0x51;
pub const TRXREG: u8 = 0x52;
pub const TRXDIR: u8 = 0x53;
pub const HWREG: u8 = 0x54;
pub const SIGNAL: u8 = 0x60;
pub const FINISH: u8 = 0x61;
pub const LABEL: u8 = 0x62;

/// Pixel storage formats.
pub mod psm {
    pub const CT32: u8 = 0x00;
    pub const CT24: u8 = 0x01;
    pub const CT16: u8 = 0x02;
    pub const CT16S: u8 = 0x0a;
    pub const T8: u8 = 0x13;
    pub const T4: u8 = 0x14;
    pub const T8H: u8 = 0x1b;
    pub const T4HL: u8 = 0x24;
    pub const T4HH: u8 = 0x2c;
    pub const Z32: u8 = 0x30;
    pub const Z24: u8 = 0x31;
    pub const Z16: u8 = 0x32;
    pub const Z16S: u8 = 0x3a;

    /// Bits per pixel as stored in a transfer.
    pub const fn transfer_bpp(p: u8) -> u32 {
        match p {
            CT32 | Z32 => 32,
            CT24 | Z24 => 24,
            CT16 | CT16S | Z16 | Z16S => 16,
            T8 | T8H => 8,
            T4 | T4HL | T4HH => 4,
            _ => 32,
        }
    }

    pub const fn is_palettized(p: u8) -> bool {
        matches!(p, T8 | T4 | T8H | T4HL | T4HH)
    }

    pub const fn is_16bit(p: u8) -> bool {
        matches!(p, CT16 | CT16S | Z16 | Z16S)
    }
}

/// Primitive types (`PRIM.PRIM`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrimType {
    Point,
    Line,
    LineStrip,
    Triangle,
    TriangleStrip,
    TriangleFan,
    Sprite,
    Invalid,
}

impl PrimType {
    pub fn from_bits(v: u64) -> Self {
        match v & 7 {
            0 => PrimType::Point,
            1 => PrimType::Line,
            2 => PrimType::LineStrip,
            3 => PrimType::Triangle,
            4 => PrimType::TriangleStrip,
            5 => PrimType::TriangleFan,
            6 => PrimType::Sprite,
            _ => PrimType::Invalid,
        }
    }
}

/// `PRIM` (also the attribute half of `PRMODE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Prim(pub u64);
impl Prim {
    pub fn prim(self) -> PrimType {
        PrimType::from_bits(self.0)
    }
    pub fn iip(self) -> bool {
        bits(self.0, 3, 1) != 0
    }
    pub fn tme(self) -> bool {
        bits(self.0, 4, 1) != 0
    }
    pub fn fge(self) -> bool {
        bits(self.0, 5, 1) != 0
    }
    pub fn abe(self) -> bool {
        bits(self.0, 6, 1) != 0
    }
    pub fn aa1(self) -> bool {
        bits(self.0, 7, 1) != 0
    }
    pub fn fst(self) -> bool {
        bits(self.0, 8, 1) != 0
    }
    pub fn ctxt(self) -> usize {
        bits(self.0, 9, 1) as usize
    }
    pub fn fix(self) -> bool {
        bits(self.0, 10, 1) != 0
    }
}

/// `TEX0_n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Tex0(pub u64);
impl Tex0 {
    pub fn tbp0(self) -> u32 {
        bits(self.0, 0, 14) as u32
    }
    pub fn tbw(self) -> u32 {
        bits(self.0, 14, 6) as u32
    }
    pub fn psm(self) -> u8 {
        bits(self.0, 20, 6) as u8
    }
    pub fn tw(self) -> u32 {
        bits(self.0, 26, 4) as u32
    }
    pub fn th(self) -> u32 {
        bits(self.0, 30, 4) as u32
    }
    pub fn tcc(self) -> bool {
        bits(self.0, 34, 1) != 0
    }
    pub fn tfx(self) -> u32 {
        bits(self.0, 35, 2) as u32
    }
    pub fn cbp(self) -> u32 {
        bits(self.0, 37, 14) as u32
    }
    pub fn cpsm(self) -> u8 {
        bits(self.0, 51, 4) as u8
    }
    pub fn csm(self) -> u32 {
        bits(self.0, 55, 1) as u32
    }
    pub fn csa(self) -> u32 {
        bits(self.0, 56, 5) as u32
    }
    pub fn cld(self) -> u32 {
        bits(self.0, 61, 3) as u32
    }
    /// Texture width in texels (`TW` is capped at 10 by the hardware).
    pub fn width(self) -> u32 {
        1 << self.tw().min(10)
    }
    pub fn height(self) -> u32 {
        1 << self.th().min(10)
    }
}

/// `TEX1_n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Tex1(pub u64);
impl Tex1 {
    pub fn lcm(self) -> bool {
        bits(self.0, 0, 1) != 0
    }
    pub fn mxl(self) -> u32 {
        bits(self.0, 2, 3) as u32
    }
    pub fn mmag(self) -> bool {
        bits(self.0, 5, 1) != 0
    }
    pub fn mmin(self) -> u32 {
        bits(self.0, 6, 3) as u32
    }
    pub fn mtba(self) -> bool {
        bits(self.0, 9, 1) != 0
    }
    pub fn l(self) -> u32 {
        bits(self.0, 19, 2) as u32
    }
    pub fn k(self) -> i32 {
        ((bits(self.0, 32, 12) as i32) << 20) >> 20
    }
}

/// `CLAMP_n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Clamp(pub u64);
impl Clamp {
    pub fn wms(self) -> u32 {
        bits(self.0, 0, 2) as u32
    }
    pub fn wmt(self) -> u32 {
        bits(self.0, 2, 2) as u32
    }
    pub fn minu(self) -> u32 {
        bits(self.0, 4, 10) as u32
    }
    pub fn maxu(self) -> u32 {
        bits(self.0, 14, 10) as u32
    }
    pub fn minv(self) -> u32 {
        bits(self.0, 24, 10) as u32
    }
    pub fn maxv(self) -> u32 {
        bits(self.0, 34, 10) as u32
    }
}

/// `XYOFFSET_n`, in 12.4 fixed point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct XyOffset(pub u64);
impl XyOffset {
    pub fn ofx(self) -> u32 {
        bits(self.0, 0, 16) as u32
    }
    pub fn ofy(self) -> u32 {
        bits(self.0, 32, 16) as u32
    }
}

/// `SCISSOR_n`, inclusive pixel bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Scissor(pub u64);
impl Scissor {
    pub fn x0(self) -> u32 {
        bits(self.0, 0, 11) as u32
    }
    pub fn x1(self) -> u32 {
        bits(self.0, 16, 11) as u32
    }
    pub fn y0(self) -> u32 {
        bits(self.0, 32, 11) as u32
    }
    pub fn y1(self) -> u32 {
        bits(self.0, 48, 11) as u32
    }
}

/// `ALPHA_n`: `((A - B) * C >> 7) + D`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Alpha(pub u64);
impl Alpha {
    /// 0 = Cs, 1 = Cd, 2 = 0.
    pub fn a(self) -> u32 {
        bits(self.0, 0, 2) as u32
    }
    pub fn b(self) -> u32 {
        bits(self.0, 2, 2) as u32
    }
    /// 0 = As, 1 = Ad, 2 = FIX.
    pub fn c(self) -> u32 {
        bits(self.0, 4, 2) as u32
    }
    pub fn d(self) -> u32 {
        bits(self.0, 6, 2) as u32
    }
    pub fn fix(self) -> u32 {
        bits(self.0, 32, 8) as u32
    }
}

/// `TEST_n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Test(pub u64);
impl Test {
    pub fn ate(self) -> bool {
        bits(self.0, 0, 1) != 0
    }
    /// 0 NEVER, 1 ALWAYS, 2 LESS, 3 LEQUAL, 4 EQUAL, 5 GEQUAL, 6 GREATER, 7 NOTEQUAL.
    pub fn atst(self) -> u32 {
        bits(self.0, 1, 3) as u32
    }
    pub fn aref(self) -> u32 {
        bits(self.0, 4, 8) as u32
    }
    /// 0 KEEP, 1 FB_ONLY, 2 ZB_ONLY, 3 RGB_ONLY.
    pub fn afail(self) -> u32 {
        bits(self.0, 12, 2) as u32
    }
    pub fn date(self) -> bool {
        bits(self.0, 14, 1) != 0
    }
    pub fn datm(self) -> bool {
        bits(self.0, 15, 1) != 0
    }
    pub fn zte(self) -> bool {
        bits(self.0, 16, 1) != 0
    }
    /// 0 NEVER, 1 ALWAYS, 2 GEQUAL, 3 GREATER.
    pub fn ztst(self) -> u32 {
        bits(self.0, 17, 2) as u32
    }
}

/// `FRAME_n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Frame(pub u64);
impl Frame {
    /// Base pointer in units of 2048 words (one page).
    pub fn fbp(self) -> u32 {
        bits(self.0, 0, 9) as u32
    }
    /// Width in units of 64 pixels.
    pub fn fbw(self) -> u32 {
        bits(self.0, 16, 6) as u32
    }
    pub fn psm(self) -> u8 {
        bits(self.0, 24, 6) as u8
    }
    pub fn fbmsk(self) -> u32 {
        bits(self.0, 32, 32) as u32
    }
}

/// `ZBUF_n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Zbuf(pub u64);
impl Zbuf {
    pub fn zbp(self) -> u32 {
        bits(self.0, 0, 9) as u32
    }
    /// Stored as the low 4 bits; the real format is `0x30 | psm`.
    pub fn psm(self) -> u8 {
        0x30 | bits(self.0, 24, 4) as u8
    }
    pub fn zmsk(self) -> bool {
        bits(self.0, 32, 1) != 0
    }
}

/// `TEXA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Texa(pub u64);
impl Texa {
    pub fn ta0(self) -> u32 {
        bits(self.0, 0, 8) as u32
    }
    pub fn aem(self) -> bool {
        bits(self.0, 15, 1) != 0
    }
    pub fn ta1(self) -> u32 {
        bits(self.0, 32, 8) as u32
    }
}

/// `TEXCLUT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TexClut(pub u64);
impl TexClut {
    pub fn cbw(self) -> u32 {
        bits(self.0, 0, 6) as u32
    }
    pub fn cou(self) -> u32 {
        bits(self.0, 6, 6) as u32
    }
    pub fn cov(self) -> u32 {
        bits(self.0, 12, 10) as u32
    }
}

/// `BITBLTBUF`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct BitBltBuf(pub u64);
impl BitBltBuf {
    pub fn sbp(self) -> u32 {
        bits(self.0, 0, 14) as u32
    }
    pub fn sbw(self) -> u32 {
        bits(self.0, 16, 6) as u32
    }
    pub fn spsm(self) -> u8 {
        bits(self.0, 24, 6) as u8
    }
    pub fn dbp(self) -> u32 {
        bits(self.0, 32, 14) as u32
    }
    pub fn dbw(self) -> u32 {
        bits(self.0, 48, 6) as u32
    }
    pub fn dpsm(self) -> u8 {
        bits(self.0, 56, 6) as u8
    }
}

/// `TRXPOS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TrxPos(pub u64);
impl TrxPos {
    pub fn ssax(self) -> u32 {
        bits(self.0, 0, 11) as u32
    }
    pub fn ssay(self) -> u32 {
        bits(self.0, 16, 11) as u32
    }
    pub fn dsax(self) -> u32 {
        bits(self.0, 32, 11) as u32
    }
    pub fn dsay(self) -> u32 {
        bits(self.0, 48, 11) as u32
    }
    pub fn dir(self) -> u32 {
        bits(self.0, 59, 2) as u32
    }
}

/// `TRXREG`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TrxReg(pub u64);
impl TrxReg {
    pub fn rrw(self) -> u32 {
        bits(self.0, 0, 12) as u32
    }
    pub fn rrh(self) -> u32 {
        bits(self.0, 32, 12) as u32
    }
}

/// The GS privileged registers that decide what is shown on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PrivRegs {
    pub pmode: u64,
    pub smode1: u64,
    pub smode2: u64,
    pub dispfb: [u64; 2],
    pub display: [u64; 2],
    pub bgcolor: u64,
    pub csr: u64,
}

/// One read-out circuit, decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayCircuit {
    /// Frame buffer base in pages (same unit as `FRAME.FBP`).
    pub fbp: u32,
    /// Width in units of 64 pixels.
    pub fbw: u32,
    pub psm: u8,
    /// Top-left of the read-out rectangle in the frame buffer, in pixels.
    pub dbx: u32,
    pub dby: u32,
    /// Size of the read-out rectangle in frame-buffer pixels.
    pub width: u32,
    pub height: u32,
    /// Position on the TV raster in VCK units / lines (used to align the two
    /// circuits).
    pub dx: u32,
    pub dy: u32,
}

impl PrivRegs {
    /// Reads the registers from a 0x2000-byte block laid out as the GS
    /// privileged register space (0x12000000.. and 0x12001000..).
    pub fn from_block(b: &[u8]) -> Self {
        let q = |off: usize| -> u64 {
            b.get(off..off + 8)
                .map(|s| u64::from_le_bytes(s.try_into().unwrap_or([0; 8])))
                .unwrap_or(0)
        };
        PrivRegs {
            pmode: q(0x00),
            smode1: q(0x10),
            smode2: q(0x20),
            dispfb: [q(0x70), q(0x90)],
            display: [q(0x80), q(0xa0)],
            bgcolor: q(0xe0),
            csr: q(0x1000),
        }
    }

    pub fn en(&self, i: usize) -> bool {
        bits(self.pmode, i as u32, 1) != 0
    }

    /// `SMODE2.INT` and `FFMD`: in interlaced field mode each field is a
    /// separate half-height picture, so the frame buffer holds half the
    /// lines of the display area.
    pub fn interlaced(&self) -> bool {
        bits(self.smode2, 0, 1) != 0
    }

    pub fn field_mode(&self) -> bool {
        bits(self.smode2, 0, 1) != 0 && bits(self.smode2, 1, 1) != 0
    }

    pub fn circuit(&self, i: usize) -> DisplayCircuit {
        let fb = self.dispfb[i];
        let d = self.display[i];
        let magh = bits(d, 23, 4) as u32 + 1;
        let magv = bits(d, 27, 2) as u32 + 1;
        let dw = bits(d, 32, 12) as u32 + 1;
        let dh = bits(d, 44, 11) as u32 + 1;
        let mut height = dh / magv;
        if self.field_mode() {
            height /= 2;
        }
        DisplayCircuit {
            fbp: bits(fb, 0, 9) as u32,
            fbw: bits(fb, 9, 6) as u32,
            psm: bits(fb, 15, 5) as u8,
            dbx: bits(fb, 32, 11) as u32,
            dby: bits(fb, 43, 11) as u32,
            width: dw / magh,
            height,
            dx: bits(d, 0, 12) as u32 / magh,
            dy: bits(d, 12, 11) as u32,
        }
    }

    /// `PMODE.MMOD`: 1 = blend with circuit 1's own alpha, 0 = `PMODE.ALP`.
    pub fn mmod(&self) -> bool {
        bits(self.pmode, 5, 1) != 0
    }
    pub fn slbg(&self) -> bool {
        bits(self.pmode, 7, 1) != 0
    }
    pub fn alp(&self) -> u32 {
        bits(self.pmode, 8, 8) as u32
    }
    pub fn bg_rgb(&self) -> [u8; 3] {
        [
            self.bgcolor as u8,
            (self.bgcolor >> 8) as u8,
            (self.bgcolor >> 16) as u8,
        ]
    }
}

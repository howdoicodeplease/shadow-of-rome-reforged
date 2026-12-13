//! The probe's test cases: which operations it runs and on what inputs.
//!
//! Generation is deterministic (fixed seed, no host floats), so the importer
//! can rebuild exactly the table the ELF was built from and check it by hash.

/// Which hardware unit runs an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    Fpu,
    Vu0,
}

macro_rules! ops {
    ($($v:ident => $name:literal, $unit:ident;)*) => {
        /// One probed instruction.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Op { $($v,)* }

        impl Op {
            pub const ALL: &'static [Op] = &[$(Op::$v,)*];

            /// Mnemonic as used in vector files.
            pub fn name(self) -> &'static str {
                match self { $(Op::$v => $name,)* }
            }

            pub fn unit(self) -> Unit {
                match self { $(Op::$v => Unit::$unit,)* }
            }

            pub fn from_name(s: &str) -> Option<Op> {
                match s { $($name => Some(Op::$v),)* _ => None }
            }
        }
    };
}

ops! {
    Add => "add.s", Fpu;
    Sub => "sub.s", Fpu;
    Mul => "mul.s", Fpu;
    Div => "div.s", Fpu;
    Sqrt => "sqrt.s", Fpu;
    Rsqrt => "rsqrt.s", Fpu;
    Adda => "adda.s", Fpu;
    Suba => "suba.s", Fpu;
    Mula => "mula.s", Fpu;
    Madd => "madd.s", Fpu;
    Msub => "msub.s", Fpu;
    Madda => "madda.s", Fpu;
    Msuba => "msuba.s", Fpu;
    Max => "max.s", Fpu;
    Min => "min.s", Fpu;
    CvtWS => "cvt.w.s", Fpu;
    CvtSW => "cvt.s.w", Fpu;
    VAdd => "vadd", Vu0;
    VSub => "vsub", Vu0;
    VMul => "vmul", Vu0;
    VMadd => "vmadd", Vu0;
    VMsub => "vmsub", Vu0;
    VMax => "vmax", Vu0;
    VMini => "vmini", Vu0;
    VAdda => "vadda", Vu0;
    VSuba => "vsuba", Vu0;
    VMula => "vmula", Vu0;
    VMadda => "vmadda", Vu0;
    VMsuba => "vmsuba", Vu0;
    VOpmula => "vopmula", Vu0;
    VOpmsub => "vopmsub", Vu0;
    VDiv => "vdiv", Vu0;
    VSqrt => "vsqrt", Vu0;
    VRsqrt => "vrsqrt", Vu0;
    VFtoi0 => "vftoi0", Vu0;
    VFtoi4 => "vftoi4", Vu0;
    VFtoi12 => "vftoi12", Vu0;
    VFtoi15 => "vftoi15", Vu0;
    VItof0 => "vitof0", Vu0;
    VItof4 => "vitof4", Vu0;
    VItof12 => "vitof12", Vu0;
    VItof15 => "vitof15", Vu0;
}

/// Operand shape, which decides the targeted inputs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    AddLike,
    MulLike,
    DivLike,
    SqrtLike,
    MaddLike,
    Compare,
    FloatToInt,
    IntToFloat,
}

impl Op {
    fn kind(self) -> Kind {
        use Op::*;
        match self {
            Add | Sub | Adda | Suba | VAdd | VSub | VAdda | VSuba => Kind::AddLike,
            Mul | Mula | VMul | VMula | VOpmula => Kind::MulLike,
            Div | Rsqrt | VDiv | VRsqrt => Kind::DivLike,
            Sqrt | VSqrt => Kind::SqrtLike,
            Madd | Msub | Madda | Msuba | VMadd | VMsub | VMadda | VMsuba | VOpmsub => {
                Kind::MaddLike
            }
            Max | Min | VMax | VMini => Kind::Compare,
            CvtWS | VFtoi0 | VFtoi4 | VFtoi12 | VFtoi15 => Kind::FloatToInt,
            CvtSW | VItof0 | VItof4 | VItof12 | VItof15 => Kind::IntToFloat,
        }
    }
}

/// Number of input and output words per case.
pub const FPU_IN: usize = 4;
pub const FPU_OUT: usize = 3;
pub const VU_IN: usize = 16;
pub const VU_OUT: usize = 12;

/// One probe case.
///
/// FPU: inputs `[a (fs), b (ft), c (ACC before), d (fd before)]`, outputs
/// `[fd, ACC after, ACC before]`.
///
/// VU0: inputs are four vectors `A (fs), B (ft), C (ACC), D (fd before)`,
/// x first; outputs are `fd, ACC after, ACC before`, 4 lanes each. For
/// VDIV/VSQRT/VRSQRT, fd lane i holds Q from lane i of the inputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    pub op: Op,
    pub input: Vec<u32>,
}

impl Case {
    /// Words the case occupies in the result buffer (FPU slots are padded
    /// to 16 bytes).
    pub fn slot_words(&self) -> usize {
        match self.op.unit() {
            Unit::Fpu => 4,
            Unit::Vu0 => VU_OUT,
        }
    }

    pub fn out_len(&self) -> usize {
        match self.op.unit() {
            Unit::Fpu => FPU_OUT,
            Unit::Vu0 => VU_OUT,
        }
    }
}

/// A named case table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    /// Every op, full volume. What you run in PCSX2 or on hardware.
    Full,
    /// Only the ops `ee-oracle` executes the same way as the model, small
    /// volume (self-test). min/max are left out because `sor-ps2` and
    /// `ee-oracle` order -0/+0 and denormal patterns differently (the oracle
    /// follows hardware); the other VU ops left out are ones the oracle does
    /// not implement.
    Oracle,
}

impl Set {
    pub fn name(self) -> &'static str {
        match self {
            Set::Full => "full",
            Set::Oracle => "oracle",
        }
    }
    pub fn from_name(s: &str) -> Option<Set> {
        match s {
            "full" => Some(Set::Full),
            "oracle" => Some(Set::Oracle),
            _ => None,
        }
    }
    fn ops(self) -> Vec<Op> {
        match self {
            Set::Full => Op::ALL.to_vec(),
            Set::Oracle => Op::ALL
                .iter()
                .copied()
                .filter(|o| {
                    !matches!(
                        o,
                        Op::Max | Op::Min | Op::VMax | Op::VMini | Op::VSuba | Op::VMsuba
                    )
                })
                .collect(),
        }
    }
    /// (random cases per op, keep every n-th edge pair)
    fn volume(self) -> (usize, usize) {
        match self {
            Set::Full => (640, 1),
            Set::Oracle => (24, 9),
        }
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n
    }
    /// Random float bits with a biased exponent in `lo..=hi`.
    fn float(&mut self, lo: u32, hi: u32) -> u32 {
        let e = lo + self.below(hi - lo + 1);
        (self.next() & 0x807F_FFFF) | (e << 23)
    }
    /// Random mantissa pattern biased towards long runs of ones/zeros, which
    /// is where guard-bit and rounding behaviour shows.
    fn mant(&mut self) -> u32 {
        match self.below(4) {
            0 => self.next() & 0x7F_FFFF,
            1 => 0x7F_FFFF,
            2 => 0x7F_FFFF >> self.below(24),
            _ => (0x7F_FFFF << self.below(23)) & 0x7F_FFFF,
        }
    }
}

/// Special values every op is tried on.
pub const EDGES: &[u32] = &[
    0x0000_0000, // +0
    0x8000_0000, // -0
    0x3F80_0000, // 1
    0xBF80_0000, // -1
    0x4000_0000, // 2
    0x3F00_0000, // 0.5
    0x4040_0000, // 3
    0x3FFF_FFFF, // 2 - ulp
    0x3F80_0001, // 1 + ulp
    0x3F7F_FFFF, // 1 - ulp/2
    0x3EAA_AAAB, // ~1/3
    0x4049_0FDB, // ~pi
    0x4B00_0000, // 2^23
    0x3380_0000, // 2^-24
    0x0080_0000, // smallest normal
    0x0080_0001,
    0x8080_0000,
    0x0000_0001, // denormal pattern
    0x007F_FFFF, // largest denormal pattern
    0x7F7F_FFFF, // IEEE max
    0x7F80_0000, // IEEE inf pattern
    0x7F80_0001, // IEEE NaN pattern
    0x7FFF_FFFF, // PS2 max
    0xFFFF_FFFF, // PS2 min
    0x5F80_0000, // 2^64
    0x1F80_0000, // 2^-64
];

/// Integer inputs for int-to-float conversions.
const INT_EDGES: &[u32] = &[
    0,
    1,
    0xFFFF_FFFF,
    5,
    0xFFFF,
    0x0100_0000,
    0x0100_0001,
    0x00FF_FFFF,
    0x7FFF_FFFF,
    0x8000_0000,
    0x8000_0001,
    0x3F80_0000,
    0xFFFF_FF80,
    0x7FFF_FF80,
    16,
    17,
    0x7FFF,
    0x8000,
];

/// One scalar triple `(a, b, c)`: fs, ft and ACC.
type Triple = [u32; 3];

fn scalar_cases(op: Op, set: Set, rng: &mut Rng) -> Vec<Triple> {
    let (n_random, edge_step) = set.volume();
    let mut out: Vec<Triple> = Vec::new();
    let kind = op.kind();
    let accs = [
        0x0000_0000,
        0x8000_0000,
        0x3F80_0000,
        0xBF80_0000,
        0x3FFF_FFFF,
        0x7FFF_FFFF,
    ];

    // Edge pairs.
    let mut k = 0usize;
    match kind {
        Kind::SqrtLike | Kind::FloatToInt => {
            for &x in EDGES {
                out.push([x, x, 0]);
            }
        }
        Kind::IntToFloat => {
            for &x in INT_EDGES {
                out.push([x, x, 0]);
            }
        }
        _ => {
            for &a in EDGES {
                for &b in EDGES {
                    k += 1;
                    if k % edge_step != 0 {
                        continue;
                    }
                    let c = if kind == Kind::MaddLike {
                        accs[k % accs.len()]
                    } else {
                        0
                    };
                    out.push([a, b, c]);
                }
            }
        }
    }

    let n_targeted = n_random;
    let sign = |rng: &mut Rng| if rng.below(2) == 0 { 0 } else { 0x8000_0000 };
    for i in 0..n_targeted {
        let t: Triple = match kind {
            Kind::AddLike => {
                // Exponent gaps 0..=40 with ragged mantissas, both signs:
                // this is what tells guard-bit models apart.
                let gap = (i % 41) as u32;
                let ea = 100 + rng.below(50);
                let a = sign(rng) | (ea << 23) | rng.mant();
                let b = sign(rng) | (ea.saturating_sub(gap).max(1) << 23) | rng.mant();
                if rng.below(2) == 0 {
                    [a, b, 0]
                } else {
                    [b, a, 0]
                }
            }
            Kind::MulLike => {
                // Hardware mul is not commutative: emit pairs in both orders.
                let a = sign(rng) | (rng.float(110, 140) & 0x7FFF_FFFF);
                let b = sign(rng) | (0x3F80_0000 | rng.mant());
                if i % 2 == 0 {
                    [a, b, 0]
                } else {
                    let prev = out.last().copied().unwrap_or([a, b, 0]);
                    [prev[1], prev[0], 0]
                }
            }
            Kind::DivLike => {
                let a = sign(rng) | (rng.float(110, 140) & 0x7FFF_FFFF);
                let b = (rng.float(110, 140) & 0x7FFF_FFFF) | sign(rng);
                if i % 4 == 0 {
                    [0x3F80_0000, b, 0]
                } else {
                    [a, b, 0]
                }
            }
            Kind::SqrtLike => {
                let x = (rng.below(2) << 31) | ((120 + rng.below(16)) << 23) | rng.mant();
                [x, x, 0]
            }
            Kind::MaddLike => {
                let a = sign(rng) | (rng.float(115, 135) & 0x7FFF_FFFF);
                let b = sign(rng) | (0x3F80_0000 | rng.mant());
                // ACC close to the product so cancellation and alignment
                // both happen.
                let c = sign(rng) | (rng.float(115, 140) & 0x7FFF_FFFF);
                [a, b, c]
            }
            Kind::Compare => {
                let a = rng.next();
                let b = if rng.below(2) == 0 {
                    a ^ 0x8000_0000
                } else {
                    rng.next()
                };
                [a, b, 0]
            }
            Kind::FloatToInt => {
                let x = sign(rng) | ((110 + rng.below(50)) << 23) | rng.mant();
                [x, x, 0]
            }
            Kind::IntToFloat => {
                let x = rng.next() >> rng.below(32);
                let x = if rng.below(2) == 0 {
                    x
                } else {
                    x.wrapping_neg()
                };
                [x, x, 0]
            }
        };
        out.push(t);
    }

    // Fully random bit patterns, any exponent.
    for _ in 0..n_random / 4 {
        out.push([rng.next(), rng.next(), rng.next()]);
    }
    out
}

/// Sentinel written to the destination before each op, so lanes or
/// registers an op must not touch are visible.
pub const SENTINEL: u32 = 0x7FBA_DBAD;

/// Build the case table for a set.
pub fn generate(set: Set) -> Vec<Case> {
    let mut rng = Rng(0x5EED_F00D_CAFE_0001);
    let mut cases = Vec::new();
    for op in set.ops() {
        let triples = scalar_cases(op, set, &mut rng);
        match op.unit() {
            Unit::Fpu => {
                for t in triples {
                    cases.push(Case {
                        op,
                        input: vec![t[0], t[1], t[2], SENTINEL],
                    });
                }
            }
            Unit::Vu0 => {
                // Pack four scalar cases into the four lanes.
                for chunk in triples.chunks(4) {
                    let mut input = vec![0u32; VU_IN];
                    for lane in 0..4 {
                        let t = chunk[lane % chunk.len()];
                        input[lane] = t[0];
                        input[4 + lane] = t[1];
                        input[8 + lane] = t[2];
                        input[12 + lane] = SENTINEL ^ lane as u32;
                    }
                    cases.push(Case { op, input });
                }
            }
        }
    }
    cases
}

/// FNV-1a 64 over the op names and inputs: identifies a case table.
pub fn table_hash(cases: &[Case]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |b: u8| {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    };
    for c in cases {
        for b in c.op.name().bytes() {
            feed(b);
        }
        feed(0);
        for w in &c.input {
            for b in w.to_le_bytes() {
                feed(b);
            }
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_named() {
        let a = generate(Set::Full);
        let b = generate(Set::Full);
        assert_eq!(table_hash(&a), table_hash(&b));
        for op in Op::ALL {
            assert_eq!(Op::from_name(op.name()), Some(*op));
            assert!(a.iter().any(|c| c.op == *op), "{op:?} has no cases");
        }
        let o = generate(Set::Oracle);
        assert!(o.len() < a.len() / 10);
    }
}

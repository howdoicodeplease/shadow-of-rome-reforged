//! Test inputs: argument values and the memory behind pointer arguments.
//!
//! Every case is derived from a seed, so a failure is reproduced by running
//! the same port with the same seed and case number.

use ee_oracle::SCRATCH_BASE;
use sor_ps2::Ps2F32;

use crate::respond::RESPONSE_BASE;
use crate::sig::{Arg, Field, Fill, Pointee, Signature, ARENA_SIZE};

/// xorshift64*: small, fast, deterministic.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15 | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// True with probability 1/n.
    pub fn one_in(&mut self, n: u32) -> bool {
        self.next_u32() % n == 0
    }

    pub fn below(&mut self, n: u32) -> u32 {
        self.next_u32() % n
    }
}

/// Float bit patterns that matter on the EE: zeros of both signs, denormal
/// patterns (read as zero), exponent-255 patterns (ordinary large numbers
/// on the PS2), the largest magnitudes, and a few plain values.
pub const SPECIAL_FLOATS: [u32; 16] = [
    0x0000_0000,
    0x8000_0000,
    0x0000_0001,
    0x807F_FFFF,
    0x0080_0000,
    0x3F80_0000,
    0xBF80_0000,
    0x3F00_0000,
    0x7F7F_FFFF,
    0x7F80_0000,
    0x7FFF_FFFF,
    0xFFFF_FFFF,
    0x2000_0000,
    0x5F00_0000,
    0x4040_0000,
    0x4049_0FDB,
];

/// Integer edge values, truncated to the argument's width.
const SPECIAL_INTS: [u64; 12] = [
    0,
    1,
    u64::MAX,
    2,
    0x7F,
    0x80,
    0xFF,
    0x7FFF,
    0x8000,
    0xFFFF,
    0x7FFF_FFFF,
    0x8000_0000,
];

/// A float bit pattern: mostly game-scale values (exponents around 1.0),
/// some edge cases, some arbitrary bits.
pub fn float_bits(r: &mut Rng) -> u32 {
    match r.below(8) {
        0 | 1 => SPECIAL_FLOATS[r.below(SPECIAL_FLOATS.len() as u32) as usize],
        2 => r.next_u32(),
        _ => (r.next_u32() & 0x807F_FFFF) | ((118 + r.below(20)) << 23),
    }
}

/// An integer of `bits` width, extended to 64 bits the way the EE holds it
/// in a register: 32-bit values sign-extended whatever their C type,
/// narrower values sign- or zero-extended by their type.
pub fn int_value(r: &mut Rng, bits: u8, signed: bool) -> u64 {
    let raw = match r.below(3) {
        0 => SPECIAL_INTS[r.below(SPECIAL_INTS.len() as u32) as usize],
        1 => u64::from(r.below(64)),
        _ => r.next_u64(),
    };
    extend(raw, bits, signed)
}

/// Truncate to `bits` and extend to 64 the way a register holds it.
pub fn extend(v: u64, bits: u8, signed: bool) -> u64 {
    match bits {
        64 => v,
        32 => v as u32 as i32 as i64 as u64,
        b => {
            let shift = 64 - u32::from(b);
            if signed {
                (((v << shift) as i64) >> shift) as u64
            } else {
                (v << shift) >> shift
            }
        }
    }
}

/// One word of a mixed arena.
fn mixed_word(r: &mut Rng) -> u32 {
    match r.below(6) {
        0 | 1 => float_bits(r),
        2 | 3 => r.below(16),
        4 => 0,
        _ => r.next_u32(),
    }
}

/// Bytes to place in memory before a call.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Region {
    pub addr: u32,
    pub bytes: Vec<u8>,
    /// Where it comes from: the argument's index in `Signature::args`,
    /// then the offset of each pointer member followed to reach it. A
    /// global's own word, or an object a global points to, starts with
    /// [`GLOBAL_ROOT`] and the global's address.
    pub path: Vec<u32>,
}

/// First element of a [`Region::path`] that starts at a global.
pub const GLOBAL_ROOT: u32 = u32::MAX;

/// One generated case.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Case {
    /// Integer arguments in EABI order (a0-a3, t0-t3, then stack slots).
    pub ints: Vec<u64>,
    /// Float arguments in f12-f19 order.
    pub floats: Vec<Ps2F32>,
    /// Arena contents written before the call.
    pub memory: Vec<Region>,
    /// True when every pointer argument points at the same arena.
    pub aliased: bool,
}

/// Base of the arena for pointer argument number `i`, when no earlier
/// pointer argument's pointee is larger than [`ARENA_SIZE`].
pub fn arena(i: usize) -> u32 {
    SCRATCH_BASE + ARENA_SIZE * i as u32
}

/// Address space an arena of `size` bytes takes.
fn span(size: u32) -> u32 {
    size.max(1).next_multiple_of(ARENA_SIZE)
}

/// Hands out arenas upward from a base, below the call stack.
struct Bump(u32);

impl Bump {
    fn take(&mut self, size: u32) -> u32 {
        let base = self.0;
        self.0 += span(size);
        assert!(
            self.0 <= RESPONSE_BASE,
            "test arenas ran into the responder's arenas"
        );
        base
    }
}

/// The bytes of one pointee, with its fields applied; nested pointees are
/// placed from `bump` and added to `memory`.
fn build(
    r: &mut Rng,
    p: &Pointee,
    zero: bool,
    bump: &mut Bump,
    memory: &mut Vec<Region>,
    path: &[u32],
) -> Vec<u8> {
    let mut bytes = if zero {
        vec![0; p.size as usize]
    } else {
        fill(r, p)
    };
    apply_fields(r, p, &mut bytes, zero);
    for f in p.fields {
        let Some(t) = f.target else { continue };
        let addr = if t.nullable && !zero && r.one_in(16) {
            0
        } else {
            let base = bump.take(t.size);
            let mut inner_path = path.to_vec();
            inner_path.push(f.offset);
            let inner = build(r, t, zero, bump, memory, &inner_path);
            memory.push(Region {
                addr: base,
                bytes: inner,
                path: inner_path,
            });
            base
        };
        let o = f.offset as usize;
        bytes[o..o + 4].copy_from_slice(&addr.to_le_bytes());
    }
    bytes
}

fn fill(r: &mut Rng, p: &Pointee) -> Vec<u8> {
    let mut out = Vec::with_capacity(p.size as usize);
    while out.len() < p.size as usize {
        let w = match p.fill {
            Fill::Floats => float_bits(r),
            Fill::Mixed => mixed_word(r),
            Fill::Bytes => r.next_u32(),
            Fill::Zeros => 0,
        };
        out.extend_from_slice(&w.to_le_bytes());
    }
    out.truncate(p.size as usize);
    out
}

/// A value for an integer field: from its set of choices when it has one
/// (the first in case 0), else from its range.
fn field_value(r: &mut Rng, f: &Field, zero: bool) -> i64 {
    if !f.choices.is_empty() {
        let i = if zero {
            0
        } else {
            r.below(f.choices.len() as u32) as usize
        };
        return i64::from(f.choices[i]);
    }
    let span = (f.hi - f.lo) as u64 + 1;
    match (zero, r.below(4)) {
        (true, _) => 0i64.clamp(f.lo, f.hi),
        (false, 0) => f.lo,
        (false, 1) => f.hi,
        _ => f.lo + (r.next_u64() % span) as i64,
    }
}

/// Hold the constrained fields to their ranges.
fn apply_fields(r: &mut Rng, p: &Pointee, bytes: &mut [u8], zero: bool) {
    for f in p.fields.iter().filter(|f| f.target.is_none()) {
        let v = field_value(r, f, zero);
        let o = f.offset as usize;
        bytes[o..o + f.size as usize].copy_from_slice(&v.to_le_bytes()[..f.size as usize]);
    }
}

/// Generate case number `index` for a signature. Case 0 is all zeros (with
/// valid pointers). One case in eight passes the same pointer for every
/// pointer argument, when there are two or more and `allow_alias` is set:
/// many game functions take an output pointer that may equal an input.
pub fn generate(sig: &Signature, seed: u64, index: u64, allow_alias: bool) -> Case {
    let mut r = Rng::new(seed ^ index.wrapping_mul(0xD134_2543_DE82_EF95));
    let zero = index == 0;
    let n_ptrs = sig.args.iter().filter(|a| matches!(a, Arg::Ptr(_))).count();
    let aliased = allow_alias && n_ptrs >= 2 && !zero && r.one_in(8);
    let mut case = Case {
        ints: Vec::new(),
        floats: Vec::new(),
        memory: Vec::new(),
        aliased,
    };
    // Top-level arenas first, in argument order, so that small pointees
    // sit at `arena(i)`; nested pointees follow them.
    let mut slots = Vec::new();
    for a in &sig.args {
        if let Arg::Ptr(p) = a {
            match slots.last_mut() {
                Some(s) if aliased => *s = p.size.max(*s),
                _ => slots.push(p.size),
            }
        }
    }
    let mut bump = Bump(SCRATCH_BASE);
    let bases: Vec<u32> = slots.iter().map(|&s| bump.take(s)).collect();
    let mut ptr_no = 0usize;
    for (arg_index, a) in sig.args.iter().enumerate() {
        match *a {
            Arg::Int { bits, signed } => {
                let v = if zero {
                    0
                } else {
                    int_value(&mut r, bits, signed)
                };
                case.ints.push(v);
            }
            Arg::Range { lo, hi } => {
                let span = (i64::from(hi) - i64::from(lo)) as u64 + 1;
                let v = match (zero, r.below(4)) {
                    (true, _) => i64::from(lo.max(0).min(hi)),
                    (false, 0) => i64::from(lo),
                    (false, 1) => i64::from(hi),
                    _ => i64::from(lo) + (r.next_u64() % span) as i64,
                };
                case.ints.push(v as u64);
            }
            Arg::Float => {
                let b = if zero { 0 } else { float_bits(&mut r) };
                // Registers hold raw bits; the interpreter reads denormal
                // patterns as zero, exactly like `from_bits`.
                case.floats.push(Ps2F32::from_bits(b));
            }
            Arg::FRange { lo, hi } => {
                let (lo, hi) = (f32::from_bits(lo), f32::from_bits(hi));
                let v = match (zero, r.below(4)) {
                    (true, _) => 0f32.clamp(lo, hi),
                    (false, 0) => lo,
                    (false, 1) => hi,
                    _ => {
                        let u = (r.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
                        (f64::from(lo) + u * (f64::from(hi) - f64::from(lo))) as f32
                    }
                };
                case.floats.push(Ps2F32::from_bits(v.to_bits()));
            }
            Arg::Ptr(p) => {
                let slot = if aliased { 0 } else { ptr_no };
                ptr_no += 1;
                let base = bases[slot];
                if p.nullable && !zero && r.one_in(16) {
                    case.ints.push(0);
                    continue;
                }
                let path = vec![arg_index as u32];
                let bytes = build(&mut r, &p, zero, &mut bump, &mut case.memory, &path);
                // With aliasing, the arena is shared: keep the largest fill.
                match case.memory.iter_mut().find(|m| m.addr == base) {
                    Some(m) if m.bytes.len() < bytes.len() => {
                        m.bytes = bytes;
                        m.path = path;
                    }
                    Some(_) => {}
                    None => case.memory.push(Region {
                        addr: base,
                        bytes,
                        path,
                    }),
                }
                case.ints.push(u64::from(base));
            }
        }
    }
    for g in &sig.globals {
        let bytes = match g.target {
            Some(t) => {
                let addr = if t.nullable && !zero && r.one_in(16) {
                    0
                } else {
                    let base = bump.take(t.size);
                    let path = vec![GLOBAL_ROOT, g.offset];
                    let inner = build(&mut r, t, zero, &mut bump, &mut case.memory, &path);
                    case.memory.push(Region {
                        addr: base,
                        bytes: inner,
                        path,
                    });
                    base
                };
                addr.to_le_bytes().to_vec()
            }
            None => field_value(&mut r, g, zero).to_le_bytes()[..g.size as usize].to_vec(),
        };
        case.memory.push(Region {
            addr: g.offset,
            bytes,
            path: vec![GLOBAL_ROOT],
        });
    }
    case
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sig::Ret;

    fn sig(args: Vec<Arg>) -> Signature {
        Signature::new(Ret::Void, args)
    }

    #[test]
    fn deterministic_and_typed() {
        let s = sig(vec![Arg::f32s(3), Arg::INT, Arg::Float, Arg::U8]);
        let a = generate(&s, 7, 5, true);
        assert_eq!(a, generate(&s, 7, 5, true));
        assert_ne!(a, generate(&s, 7, 6, true));
        assert_eq!(a.ints.len(), 3);
        assert_eq!(a.floats.len(), 1);
        assert_eq!(a.ints[0], u64::from(arena(0)));
        assert!(a.ints[2] <= 0xFF);
        assert_eq!(a.memory[0].bytes.len(), 12);
    }

    #[test]
    fn float_ranges_stay_in_range() {
        let s = sig(vec![Arg::FRange {
            lo: 0.25f32.to_bits(),
            hi: 1f32.to_bits(),
        }]);
        let got: Vec<f32> = (1..500)
            .map(|i| f32::from_bits(generate(&s, 3, i, true).floats[0].to_bits()))
            .collect();
        assert!(got.iter().all(|v| (0.25..=1.0).contains(v)), "{got:?}");
        assert!(got.contains(&0.25) && got.contains(&1.0));
        assert!(got.iter().any(|&v| v > 0.25 && v < 1.0));
    }

    #[test]
    fn case_zero_is_zero() {
        let s = sig(vec![Arg::f32s(2), Arg::INT, Arg::Float]);
        let c = generate(&s, 1, 0, true);
        assert_eq!(c.ints[1], 0);
        assert!(c.floats[0].is_zero());
        assert!(c.memory[0].bytes.iter().all(|&b| b == 0));
    }

    #[test]
    fn aliasing_happens_sometimes() {
        let s = sig(vec![Arg::f32s(3), Arg::f32s(4)]);
        let cases: Vec<Case> = (0..400).map(|i| generate(&s, 3, i, true)).collect();
        let n = cases.iter().filter(|c| c.aliased).count();
        assert!(n > 10 && n < 120, "{n}");
        let c = cases.iter().find(|c| c.aliased).unwrap();
        assert_eq!(c.ints[0], c.ints[1]);
        assert_eq!(c.memory.len(), 1);
        assert_eq!(c.memory[0].bytes.len(), 16);
        assert!((0..400).all(|i| !generate(&s, 3, i, false).aliased));
    }

    #[test]
    fn ranges_and_bools_stay_in_domain() {
        let s = sig(vec![Arg::Range { lo: -3, hi: 5 }, Arg::BOOL]);
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..500 {
            let c = generate(&s, 9, i, true);
            let v = c.ints[0] as i64;
            assert!((-3..=5).contains(&v), "{v}");
            assert!(c.ints[1] <= 1);
            seen.insert(v);
        }
        assert_eq!(seen.len(), 9);
    }

    #[test]
    fn field_ranges_hold() {
        let (s, _) = crate::sig::parse_decl("void(data[0x20]*{0x16:i16=-2..5})").unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..300 {
            let c = generate(&s, 4, i, true);
            let b = &c.memory[0].bytes;
            let v = i16::from_le_bytes([b[0x16], b[0x17]]);
            assert!((-2..=5).contains(&v), "{v}");
            seen.insert(v);
        }
        assert_eq!(seen.len(), 8);
    }

    #[test]
    fn nested_pointers_get_their_own_arenas() {
        let (s, _) = crate::sig::parse_decl(
            "void(data[0x10]*{0x4:ptr=zero[0x2000]*{0x1ffc:ptr=data[0x20]*{0x0:u8=1..1}}}, f32[2]*)",
        )
        .unwrap();
        for i in 0..50 {
            let c = generate(&s, 5, i, false);
            let word = |addr: u32, off: usize| {
                let m = c.memory.iter().find(|m| m.addr == addr).unwrap();
                u32::from_le_bytes(m.bytes[off..off + 4].try_into().unwrap())
            };
            let outer = c.ints[0] as u32;
            assert_eq!(outer, arena(0));
            assert_eq!(c.ints[1] as u32, arena(1), "second argument stays put");
            let mid = word(outer, 4);
            assert!(mid >= arena(2) && mid % ARENA_SIZE == 0, "{mid:#x}");
            let m = c.memory.iter().find(|m| m.addr == mid).unwrap();
            assert_eq!(m.bytes.len(), 0x2000);
            let inner = word(mid, 0x1ffc);
            assert!(inner >= mid + 0x2000, "{inner:#x}");
            assert_eq!(word(inner, 0) & 0xFF, 1);
        }
    }

    #[test]
    fn large_pointees_push_later_arenas_up() {
        let (s, _) = crate::sig::parse_decl("void(zero[0x10600]*, f32[1]*)").unwrap();
        let c = generate(&s, 1, 3, false);
        assert_eq!(c.ints[0] as u32, arena(0));
        assert_eq!(c.ints[1] as u32, arena(0) + 0x11000);
        assert_eq!(c.memory[0].bytes.len(), 0x10600);
    }

    #[test]
    fn register_extension() {
        assert_eq!(extend(0x8000_0000, 32, false), 0xFFFF_FFFF_8000_0000);
        assert_eq!(extend(0x1FF, 8, false), 0xFF);
        assert_eq!(extend(0x80, 8, true), u64::MAX - 0x7F);
        assert_eq!(extend(0x8000, 16, true), 0xFFFF_FFFF_FFFF_8000);
    }
}

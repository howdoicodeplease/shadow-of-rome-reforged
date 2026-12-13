//! `sdk-check <ELF> [cases] [addr...]`: runs every routine in
//! `sor_sim::sdk::LIBRARY` against the original on ee-oracle with random
//! inputs, and compares the return value and every byte either side
//! stored. Exits non-zero on any mismatch.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;

use ee_oracle::{is_stack, Args, Machine, Memory};
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

/// Test data lives here (main RAM, clear of the ELF and the oracle stack).
const BUF: u32 = 0x0100_0000;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn byte_text(&mut self) -> u8 {
        // Mostly printable, some zeros, some high bytes.
        match self.below(10) {
            0 => 0,
            1 => self.next() as u8,
            _ => b'A' + self.below(26) as u8,
        }
    }
}

/// A port's view of an oracle memory image, logging stores.
struct MemGuest {
    mem: Memory,
    written: BTreeSet<u32>,
    bad: Option<String>,
}

impl MemGuest {
    fn rd(&mut self, addr: u32, size: u32) -> u128 {
        match self.mem.read(addr, size) {
            Ok(v) => v,
            Err(e) => {
                self.bad.get_or_insert(format!("port read fault {e:?}"));
                0
            }
        }
    }
    fn wr(&mut self, addr: u32, size: u32, v: u128) {
        for i in 0..size {
            self.written.insert(addr + i);
        }
        if let Err(e) = self.mem.write(addr, size, v) {
            self.bad.get_or_insert(format!("port write fault {e:?}"));
        }
    }
}

impl Guest for MemGuest {
    fn read_u8(&mut self, a: u32) -> u8 { self.rd(a, 1) as u8 }
    fn read_u16(&mut self, a: u32) -> u16 { self.rd(a, 2) as u16 }
    fn read_u32(&mut self, a: u32) -> u32 { self.rd(a, 4) as u32 }
    fn read_u64(&mut self, a: u32) -> u64 { self.rd(a, 8) as u64 }
    fn read_u128(&mut self, a: u32) -> u128 { self.rd(a, 16) }
    fn write_u8(&mut self, a: u32, v: u8) { self.wr(a, 1, v.into()) }
    fn write_u16(&mut self, a: u32, v: u16) { self.wr(a, 2, v.into()) }
    fn write_u32(&mut self, a: u32, v: u32) { self.wr(a, 4, v.into()) }
    fn write_u64(&mut self, a: u32, v: u64) { self.wr(a, 8, v.into()) }
    fn write_u128(&mut self, a: u32, v: u128) { self.wr(a, 16, v) }
    fn call(&mut self, addr: u32, _i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
        self.bad.get_or_insert(format!("port called {addr:#x}"));
        (0, Ps2F32::ZERO)
    }
}

/// What each routine returns, for the comparison.
#[derive(Clone, Copy, PartialEq)]
enum Ret {
    Void,
    Int,
    Float,
    /// Both `$v0` and `$f0`.
    IntFloat,
}

/// Inputs for one case: fills memory, returns the arguments.
type Gen = fn(&mut Rng, &mut Memory) -> Args;

fn fill_text(r: &mut Rng, m: &mut Memory, at: u32, len: u32) {
    for i in 0..len {
        let b = if i + 1 == len { 0 } else { r.byte_text() };
        m.write(at + i, 1, b.into()).expect("buf");
    }
}

fn gen_memset(r: &mut Rng, _m: &mut Memory) -> Args {
    let dst = BUF + r.below(64) as u32;
    Args::ints(&[dst.into(), r.next() & 0x1ff, r.below(200)])
}
fn gen_two_strings(r: &mut Rng, m: &mut Memory) -> Args {
    let (d, s) = (BUF + r.below(32) as u32, BUF + 0x1000 + r.below(32) as u32);
    let (ld, ls) = (1 + r.below(40) as u32, 1 + r.below(80) as u32);
    fill_text(r, m, d, ld);
    fill_text(r, m, s, ls);
    Args::ints(&[d.into(), s.into()])
}
fn gen_strchr(r: &mut Rng, m: &mut Memory) -> Args {
    let s = BUF + r.below(32) as u32;
    let n = 1 + r.below(80) as u32;
    fill_text(r, m, s, n);
    let c = if r.below(4) == 0 { 0 } else { u64::from(b'A') + r.below(26) };
    Args::ints(&[s.into(), c | (r.next() & 0xff00)])
}
fn gen_vifpk(r: &mut Rng, m: &mut Memory) -> Args {
    let pk = BUF + 16 * r.below(4) as u32;
    let base = BUF + 0x1000 + 16 * r.below(8) as u32;
    let cur = base + 4 * r.below(64) as u32;
    let tag = if r.below(3) == 0 { 0 } else { base + 16 * r.below(4) as u32 };
    for (o, v) in [(0, cur), (4, base), (8, tag)] {
        m.write(pk + o, 4, v.into()).expect("pk");
    }
    for i in 0..0x80u32 {
        m.write(base + 4 * i, 4, (r.next() as u32).into()).expect("data");
    }
    Args::ints(&[pk.into(), r.next(), r.next()])
}
fn gen_matrix(r: &mut Rng, m: &mut Memory) -> Args {
    let dst = BUF + 16 * r.below(8) as u32;
    for i in 0..32u32 {
        m.write(BUF + 4 * i, 4, (r.next() as u32).into()).expect("m");
    }
    Args::ints(&[dst.into()])
}

fn gen_rpc(r: &mut Rng, m: &mut Memory) -> Args {
    // A few nodes in a list (or none), the new node, and a server record.
    let node = |i: u32| BUF + 0x100 * i;
    for i in 0..16u32 {
        for w in 0..0x18u32 {
            m.write(node(i) + 4 * w, 4, (r.next() as u32).into()).expect("n");
        }
    }
    let len = r.below(4) as u32;
    let link = |m: &mut Memory, head: u32, next: u32| {
        let mut at = head;
        for i in 0..len {
            m.write(at, 4, node(8 + i).into()).expect("l");
            at = node(8 + i) + next;
        }
        m.write(at, 4, 0).expect("l");
    };
    link(m, 0x004b_4b80 + 0x28, 0x14);
    link(m, node(2) + 8, 0x38);
    if r.below(3) == 0 {
        m.write(node(1) + 0x18, 4, (r.below(3) as u32).into()).expect("id");
        m.write(node(0) + 4, 4, (r.below(3) as u32).into()).expect("id");
    }
    let server = if r.below(5) == 0 { 0 } else { node(1) };
    m.write(node(0), 4, server.into()).expect("cd");
    Args::ints(&[node(0).into(), r.next(), r.next() as u32 as u64, r.next() as u32 as u64, r.next() as u32 as u64, r.next() as u32 as u64, node(2).into()])
}
/// A float argument: any bit pattern, or a value of ordinary size.
fn rand_f32(r: &mut Rng) -> Ps2F32 {
    let sign = (r.below(2) as u32) << 31;
    let mant = r.next() as u32 & 0x007f_ffff;
    let exp = match r.below(10) {
        0..=2 => r.below(256) as u32,
        3..=5 => 100 + r.below(40) as u32,
        6..=8 => 118 + r.below(12) as u32,
        _ => return Ps2F32::from_bits(r.next() as u32),
    };
    Ps2F32::from_bits(sign | exp << 23 | mant)
}
fn gen_f1(r: &mut Rng, _m: &mut Memory) -> Args {
    Args { int: Vec::new(), float: vec![rand_f32(r)] }
}
fn gen_f2(r: &mut Rng, _m: &mut Memory) -> Args {
    Args { int: Vec::new(), float: vec![rand_f32(r), rand_f32(r)] }
}
/// A double's bit pattern: special classes, ordinary magnitudes, anything.
fn rand_f64(r: &mut Rng) -> u64 {
    let sign = r.below(2) << 63;
    let mant = r.next() & ((1 << 52) - 1);
    let exp = match r.below(16) {
        0 => 0,
        1 => 0x7ff,
        2..=3 => r.below(0x800),
        4..=12 => 0x3ff - 40 + r.below(80),
        13 => if r.below(2) == 0 { 1 + r.below(80) } else { 0x7fe - r.below(80) },
        _ => return r.next(),
    };
    let mant = if r.below(8) == 0 { mant & !((1 << r.below(53)) - 1) } else { mant };
    sign | exp << 52 | mant
}
fn gen_d1(r: &mut Rng, _m: &mut Memory) -> Args {
    Args::ints(&[rand_f64(r)])
}
fn gen_d2(r: &mut Rng, _m: &mut Memory) -> Args {
    let a = rand_f64(r);
    let b = match r.below(6) {
        // Same exponent (cancellation), or the same value.
        0 => (a & !((1u64 << 52) - 1)) | (r.next() & ((1 << 52) - 1)) ^ (r.below(2) << 63),
        1 => a ^ (r.below(2) << 63),
        _ => rand_f64(r),
    };
    Args::ints(&[a, b])
}
/// A 32-bit int, sign-extended as the EE holds it.
fn gen_i1(r: &mut Rng, _m: &mut Memory) -> Args {
    let v = match r.below(4) {
        0 => [0u32, 1, 0xffff_ffff, 0x8000_0000, 0x7fff_ffff][r.below(5) as usize],
        1 => r.below(1000) as u32,
        _ => r.next() as u32,
    };
    Args::ints(&[v as i32 as i64 as u64])
}
fn gen_u64(r: &mut Rng, _m: &mut Memory) -> Args {
    let v = match r.below(4) {
        0 => r.next() >> r.below(64),
        1 => (r.next() as u32 as i32 as i64) as u64,
        _ => r.next(),
    };
    Args::ints(&[v])
}
/// A float lane: mostly ordinary values of moderate size, with zeros,
/// denormal and exponent-255 patterns, the extremes and raw random bits
/// mixed in.
fn vu_lane(r: &mut Rng) -> u32 {
    const SPECIAL: [u32; 12] = [
        0, 0x8000_0000, 0x3f80_0000, 0xbf80_0000, 0x7f7f_ffff, 0xff7f_ffff,
        0x7fff_ffff, 0xffff_ffff, 0x0000_0001, 0x807f_ffff, 0x7f80_0000, 0x0080_0000,
    ];
    match r.below(20) {
        0..=1 => SPECIAL[r.below(SPECIAL.len() as u64) as usize],
        2..=3 => r.next() as u32,
        4..=5 => Ps2F32::from_i32(r.below(201) as i32 - 100).to_bits(),
        6 => {
            // Large exponents, to reach overflow and clamping.
            let e = 200 + r.below(55) as u32;
            ((r.below(2) as u32) << 31) | (e << 23) | (r.next() as u32 & 0x7f_ffff)
        }
        _ => {
            let e = 117 + r.below(20) as u32; // about 2^-10 .. 2^9
            ((r.below(2) as u32) << 31) | (e << 23) | (r.next() as u32 & 0x7f_ffff)
        }
    }
}

/// An angle: mostly within one turn either way, sometimes anything.
fn rand_angle(r: &mut Rng) -> u32 {
    if r.below(8) == 0 {
        return vu_lane(r);
    }
    let x = Ps2F32::from_i32(r.below(2_000_001) as i32 - 1_000_000);
    (x * Ps2F32::from_bits(0x3653_bd3c)).to_bits() // * pi / 1e6 (about)
}

/// Fills BUF .. BUF+0x200 with float lanes and returns `n` quadword
/// pointers into it (aliasing allowed, an occasional misaligned one).
fn quad_ptrs(r: &mut Rng, m: &mut Memory, n: usize) -> Vec<u64> {
    for i in 0..0x80u32 {
        m.write(BUF + 4 * i, 4, vu_lane(r).into()).expect("buf");
    }
    (0..n)
        .map(|_| {
            let mut p = BUF + 16 * r.below(16) as u32;
            if r.below(16) == 0 {
                p += 4 * (1 + r.below(3) as u32);
            }
            u64::from(p)
        })
        .collect()
}

fn floats(r: &mut Rng, n: usize, angle: bool) -> Vec<Ps2F32> {
    (0..n)
        .map(|_| Ps2F32::from_bits(if angle { rand_angle(r) } else { vu_lane(r) }))
        .collect()
}

fn gen_vu_p2(r: &mut Rng, m: &mut Memory) -> Args {
    Args::ints(&quad_ptrs(r, m, 2))
}
fn gen_vu_p3(r: &mut Rng, m: &mut Memory) -> Args {
    Args::ints(&quad_ptrs(r, m, 3))
}
fn gen_vu_p4(r: &mut Rng, m: &mut Memory) -> Args {
    Args::ints(&quad_ptrs(r, m, 4))
}
fn gen_vu_p2f1(r: &mut Rng, m: &mut Memory) -> Args {
    Args { int: quad_ptrs(r, m, 2), float: floats(r, 1, false) }
}
fn gen_vu_p2f2(r: &mut Rng, m: &mut Memory) -> Args {
    let int = quad_ptrs(r, m, 2);
    let mut float = floats(r, 2, false);
    if r.below(2) == 0 && float[1].ps2_lt(float[0]) {
        float.swap(0, 1);
    }
    Args { int, float }
}
fn gen_vu_p3f1(r: &mut Rng, m: &mut Memory) -> Args {
    let int = quad_ptrs(r, m, 3);
    let t = if r.below(2) == 0 {
        // Interpolation factors are usually within 0..1.
        Ps2F32::from_i32(r.below(1025) as i32) * Ps2F32::from_bits(0x3a80_0000)
    } else {
        Ps2F32::from_bits(vu_lane(r))
    };
    Args { int, float: vec![t] }
}
fn gen_vu_rot(r: &mut Rng, m: &mut Memory) -> Args {
    Args { int: quad_ptrs(r, m, 2), float: floats(r, 1, true) }
}
fn gen_vu_word3(r: &mut Rng, m: &mut Memory) -> Args {
    let mut p = quad_ptrs(r, m, 2);
    for x in &mut p {
        *x = BUF as u64 + 4 * r.below(0x70);
    }
    Args::ints(&p)
}
fn gen_vu_rtp(r: &mut Rng, m: &mut Memory) -> Args {
    let mut int = quad_ptrs(r, m, 3);
    int.push(match r.below(4) {
        0 => 0,
        1 => 1,
        2 => r.next(),
        _ => r.next() << 32,
    });
    Args::ints(&int)
}
fn gen_vu_view(r: &mut Rng, m: &mut Memory) -> Args {
    let mut int = quad_ptrs(r, m, 1);
    int.resize(8, 0);
    int.push(u64::from(vu_lane(r)) | (r.next() & 0xffff_ffff_0000_0000));
    Args { int, float: floats(r, 8, false) }
}


/// A packet record (`pCurrent`, `pBase`, `pDmaTag`, `pVifCode`,
/// `numlen`, `pGifTag`) over a buffer of random words, with the open
/// pointers somewhere before the current one.
fn pk_record(r: &mut Rng, m: &mut Memory) -> u32 {
    let pk = BUF + 32 * r.below(4) as u32;
    let base = BUF + 0x1000;
    let cur = base + 0x100 + 4 * r.below(64) as u32;
    let tag = if r.below(4) == 0 { 0 } else { base + 16 * r.below(16) as u32 };
    let code = cur - 4 - 4 * r.below(48) as u32;
    let bits = [8u32, 16, 24, 32, 48, 64, 96, 128][r.below(8) as usize];
    let numlen = ((r.below(256) as u32) << 16) | bits * (1 + r.below(4) as u32);
    let gif = cur - 16 - 16 * r.below(8) as u32;
    let gif = gif & !15;
    for (o, v) in [(0, cur), (4, base), (8, tag), (0xc, code), (0x10, numlen), (0x14, gif)] {
        m.write(pk + o, 4, v.into()).expect("pk");
    }
    for i in 0..0x100u32 {
        m.write(base + 4 * i, 4, (r.next() as u32).into()).expect("data");
    }
    pk
}

/// A small argument most of the time, a random register sometimes.
fn small(r: &mut Rng, n: u64) -> u64 {
    match r.below(8) {
        0 => r.next(),
        1 => r.next() as u32 as u64,
        _ => r.below(n),
    }
}

fn gen_pk_args(r: &mut Rng, m: &mut Memory) -> Args {
    let pk = pk_record(r, m);
    let mut a = vec![u64::from(pk)];
    a.extend((0..5).map(|_| r.next()));
    Args::ints(&a)
}
fn gen_pk_unpack(r: &mut Rng, m: &mut Memory) -> Args {
    let pk = pk_record(r, m);
    let (cl, wl) = (small(r, 257), small(r, 257));
    Args::ints(&[pk.into(), r.next(), r.next(), cl, wl])
}
fn gen_pk_irq(r: &mut Rng, m: &mut Memory) -> Args {
    let pk = pk_record(r, m);
    Args::ints(&[pk.into(), if r.below(2) == 0 { 0 } else { r.next() }])
}
fn gen_pk_reserve(r: &mut Rng, m: &mut Memory) -> Args {
    let pk = pk_record(r, m);
    Args::ints(&[pk.into(), r.below(32)])
}
fn gen_pk_align(r: &mut Rng, m: &mut Memory) -> Args {
    let pk = pk_record(r, m);
    Args::ints(&[pk.into(), r.below(6), r.below(8)])
}
fn gen_pk_gif_close(r: &mut Rng, m: &mut Memory) -> Args {
    let pk = pk_record(r, m);
    // A tag with any FLG and NREG at pGifTag.
    let gif = m.read(pk + 0x14, 4).expect("pk") as u32;
    m.write(gif, 8, u128::from(r.next())).expect("tag");
    Args::ints(&[pk.into()])
}
fn gen_pk_data_n(r: &mut Rng, m: &mut Memory) -> Args {
    let pk = pk_record(r, m);
    let src = BUF + 0x2000 + 8 * r.below(32) as u32;
    for i in 0..0x80u32 {
        m.write(BUF + 0x2000 + 4 * i, 4, (r.next() as u32).into()).expect("src");
    }
    Args::ints(&[pk.into(), src.into(), r.below(9)])
}
fn gen_movie_image(r: &mut Rng, m: &mut Memory) -> Args {
    let pk = pk_record(r, m);
    let qwc = match r.below(4) {
        0 => r.below(0x18000),
        1 => 0x7fff * (1 + r.below(2)),
        _ => r.below(0x400),
    };
    let mut a = vec![pk.into(), r.next(), r.next(), r.next(), (BUF + 0x4000 + 16 * r.below(64) as u32).into(), qwc];
    a.extend((0..4).map(|_| r.next()));
    Args::ints(&a)
}
fn gen_dma_chan(r: &mut Rng, _m: &mut Memory) -> Args {
    Args::ints(&[small(r, 14)])
}
fn gen_load_image(r: &mut Rng, m: &mut Memory) -> Args {
    let lp = BUF + 16 * r.below(8) as u32;
    for i in 0..0x40u32 {
        m.write(BUF + 4 * i, 4, (r.next() as u32).into()).expect("lp");
    }
    let psm = match r.below(4) {
        0 => r.next() & 0xffff,
        _ => [0u64, 1, 2, 0xa, 0x13, 0x14, 0x1b, 0x24, 0x2c, 0x30, 0x31, 0x32, 0x3a, 0x3b][r.below(14) as usize],
    };
    let wh = |r: &mut Rng| if r.below(8) == 0 { (r.below(257) as i64).wrapping_neg() as u64 } else { r.below(257) };
    // A negative width with a small height: the original prints "too
    // big" through a syscall for more than 0x7fff quadwords, which the
    // oracle cannot run, so only sizes below that are drawn.
    let (w, h) = (wh(r), r.below(257));
    Args::ints(&[lp.into(), r.next(), r.next(), psm, r.next(), r.next(), w, h])
}

/// `powf` inputs in the range the game uses: x mostly in (0, 4), y in
/// (-4, 4), sometimes a negative x with an integer y.
fn gen_pow(r: &mut Rng, _m: &mut Memory) -> Args {
    let f = |r: &mut Rng, lo: u64, n: u64| ((lo + r.below(n)) << 23 | (r.next() & 0x7f_ffff)) as u32;
    let mut x = f(r, 110, 19);
    let mut y = f(r, 115, 14) | ((r.below(2) as u32) << 31);
    if r.below(4) == 0 {
        x |= 0x8000_0000;
        y = (Ps2F32::from_i32(r.below(9) as i32 - 4)).to_bits();
    }
    Args { int: Vec::new(), float: vec![Ps2F32::from_bits(x), Ps2F32::from_bits(y)] }
}
/// Two strings that often agree up to case, with some high bytes.
fn gen_casecmp(r: &mut Rng, m: &mut Memory) -> Args {
    let (a, b) = (BUF + r.below(32) as u32, BUF + 0x1000 + r.below(32) as u32);
    let n = 1 + r.below(40) as u32;
    for i in 0..n {
        let mut c = if i + 1 == n { 0 } else { r.byte_text() };
        if r.below(12) == 0 {
            c = 0x80 | r.next() as u8;
        }
        let d = match r.below(10) {
            0 => r.byte_text(),
            1..=4 if c.is_ascii_alphabetic() => c ^ 0x20,
            _ => c,
        };
        m.write(a + i, 1, c.into()).expect("s1");
        m.write(b + i, 1, d.into()).expect("s2");
    }
    Args::ints(&[a.into(), b.into()])
}
/// `rand`'s state: a random 64-bit seed in `_impure_ptr->_rand_next`.
fn gen_rand(r: &mut Rng, m: &mut Memory) -> Args {
    let reent = m.read(0x0042_2e48, 4).expect("impure") as u32;
    m.write(reent + 0xa8, 8, u128::from(r.next())).expect("seed");
    Args::ints(&[])
}
/// `scalbn` inputs: a double and an exponent step, mostly small, sometimes
/// past the overflow and underflow limits.
fn gen_scalbn(r: &mut Rng, _m: &mut Memory) -> Args {
    let n: i32 = match r.below(4) {
        0 => r.next() as u32 as i32,
        1 => r.below(4400) as i32 - 2200,
        _ => r.below(130) as i32 - 65,
    };
    Args::ints(&[rand_f64(r), n as i64 as u64])
}
/// Two 64-bit ints of mixed widths and signs; the divisor is never 0.
fn gen_di2(r: &mut Rng, _m: &mut Memory) -> Args {
    let w = |r: &mut Rng| {
        let v = match r.below(4) {
            0 => r.next() >> r.below(64),
            1 => r.below(70000),
            2 => [i64::MIN as u64, i64::MAX as u64, u64::MAX, 1 << 32, 0xffff_ffff][r.below(5) as usize],
            _ => r.next(),
        };
        if r.below(3) == 0 { v.wrapping_neg() } else { v }
    };
    let a = w(r);
    let mut b = w(r);
    if b == 0 {
        b = 7;
    }
    Args::ints(&[a, b])
}
fn gen_none(_r: &mut Rng, _m: &mut Memory) -> Args {
    Args::ints(&[])
}

/// libmpeg entries, answered by the platform (`sor_platform::mpeg`), not ports.
const STUBS: &[u32] = &[0x1099a8, 0x109a00, 0x10de80];

/// Routines whose second argument is a 128-bit value.
const WIDE_A1: &[u32] = &[0x102b10, 0x102c98];

fn table() -> Vec<(u32, Ret, Gen)> {
    vec![
        (0x100230, Ret::Int, gen_i1),
        (0x1014e0, Ret::Int, gen_load_image),
        (0x101f08, Ret::Int, gen_dma_chan),
        (0x1025f8, Ret::Void, gen_vifpk),
        (0x102608, Ret::Int, gen_vifpk),
        (0x102618, Ret::Int, gen_vifpk),
        (0x102670, Ret::Int, gen_vifpk),
        (0x102688, Ret::Int, gen_vifpk),
        (0x1026b0, Ret::Void, gen_vifpk),
        (0x1026c0, Ret::Int, gen_vifpk),
        (0x1026d0, Ret::Int, gen_vifpk),
        (0x102728, Ret::Int, gen_pk_args),
        (0x102780, Ret::Int, gen_pk_args),
        (0x1027f0, Ret::Int, gen_pk_args),
        (0x102888, Ret::Int, gen_pk_args),
        (0x1028f8, Ret::Int, gen_pk_args),
        (0x102950, Ret::Int, gen_pk_args),
        (0x1029a8, Ret::Int, gen_pk_unpack),
        (0x102a38, Ret::Int, gen_pk_args),
        (0x102a88, Ret::Int, gen_pk_irq),
        (0x102ae0, Ret::Int, gen_pk_args),
        (0x102b10, Ret::Int, gen_pk_args),
        (0x102b28, Ret::Int, gen_pk_gif_close),
        (0x102bd0, Ret::Int, gen_pk_reserve),
        (0x102be8, Ret::Int, gen_pk_align),
        (0x102c68, Ret::Int, gen_pk_args),
        (0x102c80, Ret::Int, gen_pk_args),
        (0x102c98, Ret::Int, gen_pk_args),
        (0x102ce8, Ret::Int, gen_pk_args),
        (0x102d18, Ret::Void, gen_movie_image),
        (0x102f00, Ret::Int, gen_pk_irq),
        (0x102f58, Ret::Int, gen_pk_args),
        (0x102f88, Ret::Void, gen_pk_data_n),
        (0x103000, Ret::Void, gen_vu_p3),
        (0x103030, Ret::Void, gen_vu_p3),
        (0x103078, Ret::Void, gen_vu_p3),
        (0x103098, Ret::IntFloat, gen_vu_p2),
        (0x1030c0, Ret::Void, gen_vu_p2),
        (0x103100, Ret::Void, gen_vu_p2),
        (0x103148, Ret::Void, gen_vu_p2),
        (0x1031b8, Ret::Void, gen_vu_p2f1),
        (0x1031f8, Ret::Void, gen_vu_p3f1),
        (0x103220, Ret::Void, gen_vu_p3),
        (0x103238, Ret::Void, gen_vu_p3),
        (0x103250, Ret::Void, gen_vu_p3),
        (0x103268, Ret::Void, gen_vu_p2f1),
        (0x103280, Ret::Void, gen_vu_p3),
        (0x1032f8, Ret::Void, gen_vu_p2),
        (0x103328, Ret::Void, gen_matrix),
        (0x1033c8, Ret::Void, gen_vu_rot),
        (0x103470, Ret::Void, gen_vu_rot),
        (0x103518, Ret::Void, gen_vu_rot),
        (0x103610, Ret::Void, gen_vu_p2f2),
        (0x103638, Ret::Void, gen_vu_p4),
        (0x103810, Ret::Void, gen_vu_view),
        (0x103b00, Ret::Void, gen_vu_rtp),
        (0x103b48, Ret::Void, gen_vu_word3),
        (0x103b68, Ret::Void, gen_vu_p3f1),
        (0x103b98, Ret::Void, gen_vu_p2f1),
        (0x112e28, Ret::Int, gen_rpc),
        (0x112e68, Ret::Void, gen_rpc),
        (0x112f00, Ret::Void, gen_rpc),
        (0x113e00, Ret::Int, gen_none),
        (0x117670, Ret::Int, gen_none),
        (0x11eb58, Ret::Int, gen_d1),
        (0x11ecb8, Ret::Int, gen_d1),
        (0x11ef58, Ret::Int, gen_scalbn),
        (0x11f140, Ret::Float, gen_f1),
        (0x11f410, Ret::Float, gen_f1),
        (0x11f4e8, Ret::Float, gen_f1),
        (0x11f6b0, Ret::Float, gen_f1),
        (0x11f798, Ret::Float, gen_f1),
        (0x11f810, Ret::Int, gen_d1),
        (0x11f828, Ret::Float, gen_f1),
        (0x11f840, Ret::Float, gen_f2),
        (0x11f858, Ret::Float, gen_f1),
        (0x11f870, Ret::Float, gen_pow),
        (0x125d58, Ret::Int, gen_memset),
        (0x126fe8, Ret::Int, gen_rand),
        (0x127390, Ret::Int, gen_casecmp),
        (0x127468, Ret::Int, gen_two_strings),
        (0x127598, Ret::Int, gen_strchr),
        (0x127870, Ret::Int, gen_two_strings),
        (0x129ae0, Ret::Int, gen_di2),
        (0x129b58, Ret::Int, gen_di2),
        (0x12b368, Ret::Int, gen_u64),
        (0x12b410, Ret::Float, gen_u64),
        (0x12b880, Ret::Int, gen_f1),
        (0x12bcb8, Ret::Int, gen_d2),
        (0x12bd10, Ret::Int, gen_d2),
        (0x12bd78, Ret::Int, gen_d2),
        (0x12c000, Ret::Int, gen_d2),
        (0x12c260, Ret::Int, gen_d2),
        (0x12c2b0, Ret::Int, gen_i1),
        (0x12c368, Ret::Int, gen_d1),
        (0x12c438, Ret::Float, gen_d1),
    ]
}

fn main() -> std::process::ExitCode {
    let a: Vec<String> = std::env::args().collect();
    let Some(elf) = a.get(1) else {
        eprintln!("usage: sdk-check <ELF> [cases] [hex addr...]");
        return std::process::ExitCode::from(2);
    };
    let cases: u64 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(1000);
    let only: Vec<u32> = a.iter().skip(3).filter_map(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok()).collect();
    let base = Machine::from_elf_bytes(&std::fs::read(elf).expect("read ELF")).expect("load ELF");
    let mut failed = 0;
    let gens = table();
    for p in sor_sim::sdk::LIBRARY {
        if !only.is_empty() && !only.contains(&p.addr) {
            continue;
        }
        if STUBS.contains(&p.addr) {
            println!("{:#08x} {:<24} stub (not compared)", p.addr, p.name);
            continue;
        }
        let Some(&(_, ret, gen)) = gens.iter().find(|g| g.0 == p.addr) else {
            println!("{:#08x} {:<24} NO GENERATOR", p.addr, p.name);
            failed += 1;
            continue;
        };
        let mut rng = Rng(0x5eed_f00d_2005_0001 ^ u64::from(p.addr));
        let mut pass = 0;
        let mut first: Option<String> = None;
        for case in 0..cases {
            let mut o = base.clone();
            let args = gen(&mut rng, &mut o.mem);
            let mut g = MemGuest { mem: o.mem.clone(), written: BTreeSet::new(), bad: None };
            let (pv, pf) = (p.run)(&mut g, &args.int, &args.float);
            // A 128-bit second argument travels as int[1] (low) and int[2]
            // (high) to the port, and whole in $a1 to the original.
            let oargs = if WIDE_A1.contains(&p.addr) {
                let hi = args.int.get(2).copied().unwrap_or(0);
                o.cpu.gpr[5] = (o.cpu.gpr[5] & u128::from(u64::MAX)) | (u128::from(hi) << 64);
                let mut int = args.int.clone();
                int.remove(2);
                Args { int, float: args.float.clone() }
            } else {
                Args { int: args.int.clone(), float: args.float.clone() }
            };
            let out = match o.call(p.addr, &oargs, 5_000_000) {
                Ok(out) => out,
                Err(t) => {
                    first.get_or_insert(format!("case {case}: original trapped {t:?}"));
                    continue;
                }
            };
            let mut why = g.bad.clone();
            match ret {
                Ret::Int if out.v0 as u64 != pv => {
                    why.get_or_insert(format!("v0 {:#x} vs port {pv:#x}", out.v0 as u64));
                }
                Ret::IntFloat if out.v0 as u64 != pv => {
                    why.get_or_insert(format!("v0 {:#x} vs port {pv:#x}", out.v0 as u64));
                }
                Ret::Float | Ret::IntFloat if out.f0_bits != pf.to_bits() => {
                    why.get_or_insert(format!("f0 {:#x} vs port {:#x}", out.f0_bits, pf.to_bits()));
                }
                _ => {}
            }
            let mut addrs: BTreeSet<u32> = g.written.clone();
            for w in out.writes.iter().filter(|w| !is_stack(w.addr)) {
                for i in 0..w.size {
                    addrs.insert(w.addr + u32::from(i));
                }
            }
            for &ad in &addrs {
                let x = o.mem.read(ad, 1).unwrap_or(0);
                let y = g.mem.read(ad, 1).unwrap_or(0);
                if x != y {
                    why.get_or_insert(format!("byte {ad:#x}: original {x:#x}, port {y:#x}"));
                    break;
                }
            }
            match why {
                None => pass += 1,
                Some(w) => {
                    first.get_or_insert(format!("case {case} args {:x?}: {w}", args.int));
                }
            }
        }
        let ok = pass == cases;
        println!("{:#08x} {:<24} {pass}/{cases} {}", p.addr, p.name, if ok { "verified" } else { "MISMATCH" });
        if let Some(f) = first {
            println!("    {f}");
        }
        if !ok {
            failed += 1;
        }
    }
    if failed == 0 { std::process::ExitCode::SUCCESS } else { std::process::ExitCode::FAILURE }
}

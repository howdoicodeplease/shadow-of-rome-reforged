//! Function signatures: what kind of value each argument and the result is.
//!
//! A port can declare its arguments in the registry. When it does not,
//! `port-check` takes them from the decomp's `signatures.tsv`
//! (`decomp/build/call-pipeline/signatures.tsv`: address, return kind,
//! comma-separated parameter kinds), which is read from the user's decomp
//! folder at run time and never copied into this repository.

use std::collections::BTreeMap;

/// Where a pointer argument points and what is put there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pointee {
    /// Bytes of initialised data at the pointer (at most [`MAX_POINTEE`]).
    pub size: u32,
    pub fill: Fill,
    /// Sometimes pass a null pointer.
    pub nullable: bool,
    /// Integer fields held to a range (e.g. a jump-table index).
    /// Declarations are parsed once per run, so the fields are leaked into
    /// a static slice to keep `Pointee` small and `Copy`.
    pub fields: &'static [Field],
}

/// A field inside a pointer argument's data: an integer drawn only from
/// `lo..=hi` (both ends included; the ends are drawn more often), or, with
/// `target`, a pointer to a further arena of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    pub offset: u32,
    /// 1, 2 or 4 bytes.
    pub size: u8,
    pub lo: i64,
    pub hi: i64,
    /// A nested pointer: the field holds the address of this pointee.
    pub target: Option<&'static Pointee>,
    /// When not empty: a 4-byte field that holds one of these values (a
    /// vtable, a function pointer), the first in case 0.
    pub choices: &'static [u32],
}

/// Arenas are placed on this alignment; a pointee of this size or less
/// takes one slot.
pub const ARENA_SIZE: u32 = 0x1000;

/// The largest pointee a signature may declare.
pub const MAX_POINTEE: u32 = 0x4_0000;

/// Nested pointers deeper than this are refused.
pub const MAX_NESTING: usize = 4;

/// What an arena is filled with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    /// PS2 floats: game-scale values plus edge cases.
    Floats,
    /// A mix of floats, small integers, zeros and random words: the default
    /// for an untyped pointer to a struct.
    Mixed,
    /// Random bytes.
    Bytes,
    /// All zero: null links, empty lists, cleared flags.
    Zeros,
}

/// One argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arg {
    /// An integer of `bits` width, passed in a register the way the EE
    /// holds it (32-bit values sign-extended to 64).
    Int { bits: u8, signed: bool },
    /// A 32-bit integer drawn only from `lo..=hi` (both ends included):
    /// for arguments whose other values the game never passes.
    Range { lo: i32, hi: i32 },
    /// A float, in f12-f19.
    Float,
    /// A float drawn only from `lo..=hi` (f32 bits of both ends): for
    /// arguments such as a restitution in 0..1, whose overflowing values
    /// the game never passes.
    FRange { lo: u32, hi: u32 },
    /// A guest pointer into a test arena.
    Ptr(Pointee),
}

impl Arg {
    /// A C++ `bool`: only 0 or 1, as every real caller passes.
    pub const BOOL: Arg = Arg::Int {
        bits: 1,
        signed: false,
    };
    pub const INT: Arg = Arg::Int {
        bits: 32,
        signed: true,
    };
    pub const UINT: Arg = Arg::Int {
        bits: 32,
        signed: false,
    };
    pub const U8: Arg = Arg::Int {
        bits: 8,
        signed: false,
    };
    pub const I8: Arg = Arg::Int {
        bits: 8,
        signed: true,
    };
    pub const U16: Arg = Arg::Int {
        bits: 16,
        signed: false,
    };
    pub const I16: Arg = Arg::Int {
        bits: 16,
        signed: true,
    };
    pub const I64: Arg = Arg::Int {
        bits: 64,
        signed: true,
    };
    pub const U64: Arg = Arg::Int {
        bits: 64,
        signed: false,
    };

    /// Pointer to `n` floats.
    pub const fn f32s(n: u32) -> Arg {
        Arg::Ptr(Pointee {
            size: 4 * n,
            fill: Fill::Floats,
            nullable: false,
            fields: &[],
        })
    }

    /// Pointer to `size` bytes of mixed data (a struct of unknown layout).
    pub const fn data(size: u32) -> Arg {
        Arg::Ptr(Pointee {
            size,
            fill: Fill::Mixed,
            nullable: false,
            fields: &[],
        })
    }

    /// Pointer to `size` random bytes.
    pub const fn bytes(size: u32) -> Arg {
        Arg::Ptr(Pointee {
            size,
            fill: Fill::Bytes,
            nullable: false,
            fields: &[],
        })
    }

    /// Pointer to `size` zero bytes.
    pub const fn zeros(size: u32) -> Arg {
        Arg::Ptr(Pointee {
            size,
            fill: Fill::Zeros,
            nullable: false,
            fields: &[],
        })
    }

    /// The default for an untyped `ptr` in `signatures.tsv`.
    pub const PTR: Arg = Arg::data(0x100);

    /// Same pointer, but null in some cases.
    pub const fn or_null(self) -> Arg {
        match self {
            Arg::Ptr(p) => Arg::Ptr(Pointee {
                nullable: true,
                ..p
            }),
            a => a,
        }
    }

    pub fn is_float(self) -> bool {
        matches!(self, Arg::Float | Arg::FRange { .. })
    }
}

/// What the function returns, and so which register is compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ret {
    /// Nothing is compared.
    Void,
    /// The low `bits` of `$v0`.
    Int { bits: u8 },
    /// `$f0`, raw bits.
    Float,
    /// A pointer in `$v0`, compared like a 32-bit int. An isolated callee
    /// that returns one answers with a fresh arena of its own.
    Ptr,
}

impl Ret {
    pub const INT: Ret = Ret::Int { bits: 32 };
    pub const LONG: Ret = Ret::Int { bits: 64 };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub ret: Ret,
    pub args: Vec<Arg>,
    /// Globals set before each case: [`Field`]s whose offset is an
    /// absolute address.
    pub globals: Vec<Field>,
    /// Callees at which a run ends: the call is compared, then both sides
    /// stop (one iteration of a task loop).
    pub stop_at: Vec<u32>,
    /// Start every case from the base RAM image (`port-check run
    /// --base-ram`, a save state's memory with the game's code put back)
    /// instead of the ELF image: globals and the objects they point to are
    /// real game state. Arguments and declared globals go on top as usual.
    pub base_state: bool,
    /// `int{lo..hi}` as the return kind: an isolated callee answers only
    /// values in this range (a count the caller indexes a local array
    /// with, say), never one the real function cannot return.
    pub ret_range: Option<(i32, i32)>,
}

impl Signature {
    pub fn new(ret: Ret, args: Vec<Arg>) -> Signature {
        Signature {
            ret,
            args,
            globals: Vec::new(),
            stop_at: Vec::new(),
            base_state: false,
            ret_range: None,
        }
    }
}

impl Signature {
    /// Number of integer (register or stack) arguments.
    pub fn int_count(&self) -> usize {
        self.args.iter().filter(|a| !a.is_float()).count()
    }

    pub fn float_count(&self) -> usize {
        self.args.iter().filter(|a| a.is_float()).count()
    }

    /// Whether any object the inputs are built from, at any depth, is
    /// zero-filled (`zero[N]*`).
    pub fn uses_zero_fill(&self) -> bool {
        fn pointee(p: &Pointee) -> bool {
            p.fill == Fill::Zeros || fields(p.fields)
        }
        fn fields(fs: &[Field]) -> bool {
            fs.iter().any(|f| f.target.is_some_and(pointee))
        }
        self.args
            .iter()
            .any(|a| matches!(a, Arg::Ptr(p) if pointee(p)))
            || fields(&self.globals)
    }
}

fn kind(word: &str) -> Option<Arg> {
    Some(match word {
        "ptr" => Arg::PTR,
        "int" => Arg::INT,
        "uint" => Arg::UINT,
        "char" => Arg::I8,
        "uchar" => Arg::U8,
        "short" => Arg::I16,
        "ushort" => Arg::U16,
        "long" => Arg::I64,
        "ulong" => Arg::U64,
        "float" => Arg::Float,
        "bool" => Arg::BOOL,
        _ => return None,
    })
}

fn ret_kind(word: &str) -> Option<Ret> {
    Some(match word {
        "void" => Ret::Void,
        "float" => Ret::Float,
        "char" | "uchar" | "bool" => Ret::Int { bits: 8 },
        "short" | "ushort" => Ret::Int { bits: 16 },
        "int" | "uint" => Ret::INT,
        "ptr" => Ret::Ptr,
        "long" | "ulong" => Ret::LONG,
        _ => return None,
    })
}

/// Parse `signatures.tsv`. Lines that do not parse are skipped; the
/// result says how many.
pub fn parse_signatures(text: &str) -> (BTreeMap<u32, Signature>, usize) {
    let mut out = BTreeMap::new();
    let mut skipped = 0;
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let mut cols = line.split('\t');
        let (Some(addr), Some(ret)) = (cols.next(), cols.next()) else {
            skipped += 1;
            continue;
        };
        let params = cols.next().unwrap_or("").trim();
        let addr = addr
            .trim()
            .strip_prefix("0x")
            .and_then(|h| u32::from_str_radix(h, 16).ok());
        let ret = ret_kind(ret.trim());
        let args: Option<Vec<Arg>> = if params.is_empty() || params == "void" {
            Some(Vec::new())
        } else {
            params.split(',').map(|p| kind(p.trim())).collect()
        };
        match (addr, ret, args) {
            (Some(a), Some(ret), Some(args)) => {
                out.insert(a, Signature::new(ret, args));
            }
            _ => skipped += 1,
        }
    }
    (out, skipped)
}

/// A declared signature as text, for tables outside this crate
/// (`sor_sim::port_sigs::SIGNATURES`):
///
/// ```text
/// [noalias] <ret>(<arg>, <arg>, ...)
/// ret:  void int uint char uchar short ushort long ulong float ptr
/// arg:  the same kinds plus bool (0 or 1); int{lo..hi} for an int drawn
///       only from lo..=hi; ptr = 256 bytes of mixed data; or a sized pointer:
///       f32[N]*    N floats             data[N]*   N bytes of mixed data
///       bytes[N]*  N random bytes       zero[N]*   N zero bytes
///       a sized pointer may hold integer fields to a range:
///       data[0x100]*{0x16:u16=0..7, 0x20:i32=-1..1} (offset:type=lo..hi,
///       type u8 i8 u16 i16 u32 i32, both ends included)
///       a 4-byte field may hold one of a set of words (vtables, function
///       pointers): data[0x40]*{0x0:one=0x4b09f0|0x4b0950}
///       a field may instead hold a nested pointer to its own arena:
///       data[0x40]*{0x10:ptr=data[0x80]*{0x4:u8=0..3}?} (offset:ptr=<pointer>)
///       pointees hold 1 to 0x40000 bytes; any pointer may end in `?` to be
///       null sometimes
/// after the arguments, optionally:
///       state{ram}  start each case from the base RAM image given with
///                  `port-check run --base-ram` (real globals and heap)
///       global{0x4a1230:u32=1..1, 0x4a1234:ptr=data[0x40]*}
///                  globals set before each case (address:type=lo..hi or
///                  address:ptr=<pointer>; addresses below 0x1000000)
///       stop{0x12e190}  end the run at a call to one of these callees,
///                  after comparing that call (a task main's loop)
/// ```
///
/// Example: `float(f32[3]*, f32[4]*?, int{0..3}, bool, float)`. Returns the signature
/// and whether pointer aliasing is allowed.
pub fn parse_decl(text: &str) -> Result<(Signature, bool), String> {
    let t = text.trim();
    let (noalias, t) = match t.strip_prefix("noalias ") {
        Some(rest) => (true, rest.trim()),
        None => (false, t),
    };
    let open = t.find('(').ok_or("missing '('")?;
    let mut depth = 0i32;
    let close = t[open..]
        .char_indices()
        .find(|&(_, c)| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            depth == 0
        })
        .map(|(i, _)| open + i)
        .ok_or("missing ')'")?;
    let inner = &t[open + 1..close];
    let (globals, stop_at, base_state) = parse_clauses(&t[close + 1..])?;
    let ret_word = t[..open].trim();
    let (ret, ret_range) = if ret_word.starts_with("int{") {
        match parse_arg(ret_word, 0)? {
            Arg::Range { lo, hi } => (Ret::INT, Some((lo, hi))),
            _ => return Err(format!("bad return range {ret_word:?}")),
        }
    } else {
        let ret =
            ret_kind(ret_word).ok_or_else(|| format!("unknown return kind {ret_word:?}"))?;
        (ret, None)
    };
    let mut args = Vec::new();
    for a in split_args(inner)
        .into_iter()
        .map(str::trim)
        .filter(|a| !a.is_empty() && *a != "void")
    {
        args.push(parse_arg(a, 0)?);
    }
    Ok((
        Signature {
            ret,
            args,
            globals,
            stop_at,
            base_state,
            ret_range,
        },
        !noalias,
    ))
}

/// `global{...}`, `stop{...}` and `state{ram}` after the argument list.
fn parse_clauses(mut t: &str) -> Result<(Vec<Field>, Vec<u32>, bool), String> {
    let (mut globals, mut stop_at, mut base_state) = (Vec::new(), Vec::new(), false);
    loop {
        t = t.trim_start();
        if t.is_empty() {
            return Ok((globals, stop_at, base_state));
        }
        let (word, rest) = t
            .split_once('{')
            .ok_or_else(|| format!("unexpected {t:?} after the arguments"))?;
        let mut depth = 1i32;
        let end = rest
            .char_indices()
            .find(|&(_, c)| {
                match c {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                depth == 0
            })
            .map(|(i, _)| i)
            .ok_or_else(|| format!("missing '}}' in {t:?}"))?;
        let body = &rest[..end];
        let items = split_args(body)
            .into_iter()
            .map(str::trim)
            .filter(|x| !x.is_empty());
        match word.trim() {
            "global" => {
                for g in items {
                    let f = parse_field(g, ee_oracle::SCRATCH_BASE, 0)?;
                    globals.push(f);
                }
            }
            "stop" => {
                for a in items {
                    let a = u32::try_from(number(a)?).map_err(|_| format!("bad address {a:?}"))?;
                    stop_at.push(a);
                }
            }
            "state" => {
                let what: Vec<&str> = items.collect();
                if what != ["ram"] {
                    return Err(format!("state{{...}} takes `ram`, not {what:?}"));
                }
                base_state = true;
            }
            w => return Err(format!("unknown clause {w:?}")),
        }
        t = &rest[end + 1..];
    }
}

/// One argument of a declaration; `depth` counts enclosing pointers.
fn parse_arg(a: &str, depth: usize) -> Result<Arg, String> {
    if depth > MAX_NESTING {
        return Err(format!("pointers nested deeper than {MAX_NESTING}: {a:?}"));
    }
    let (a, nullable) = match a.trim().strip_suffix('?') {
        Some(x) => (x.trim(), true),
        None => (a.trim(), false),
    };
    let (a, fields) = match a.strip_suffix('}').and_then(|x| x.split_once("*{")) {
        Some((ptr, fields)) => (format!("{ptr}*"), Some(fields)),
        None => (a.to_string(), None),
    };
    let a = a.as_str();
    let arg = if let Some(body) = a.strip_prefix("float{").and_then(|b| b.strip_suffix('}')) {
        let (lo, hi) = body
            .split_once("..")
            .ok_or_else(|| format!("bad range {a:?}"))?;
        let f = |x: &str| -> Result<f32, String> {
            let v: f32 = x.trim().parse().map_err(|_| format!("bad float in {a:?}"))?;
            if v.is_finite() {
                Ok(v)
            } else {
                Err(format!("bad float in {a:?}"))
            }
        };
        let (lo, hi) = (f(lo)?, f(hi.trim_start_matches('='))?);
        if lo > hi {
            return Err(format!("empty range {a:?}"));
        }
        Arg::FRange {
            lo: lo.to_bits(),
            hi: hi.to_bits(),
        }
    } else if let Some(body) = a.strip_prefix("int{").and_then(|b| b.strip_suffix('}')) {
        let (lo, hi) = body
            .split_once("..")
            .ok_or_else(|| format!("bad range {a:?}"))?;
        let n = |x: &str| -> Result<i32, String> {
            i32::try_from(number(x)?).map_err(|_| format!("{a:?} out of range"))
        };
        let (lo, hi) = (n(lo)?, n(hi.trim_start_matches('='))?);
        if lo > hi {
            return Err(format!("empty range {a:?}"));
        }
        Arg::Range { lo, hi }
    } else if let Some(body) = a.strip_suffix("]*") {
        let (kind, n) = body
            .split_once('[')
            .ok_or_else(|| format!("bad pointer {a:?}"))?;
        let n = u32::try_from(number(n)?).map_err(|_| format!("bad size in {a:?}"))?;
        let arg = match kind.trim() {
            "f32" => Arg::f32s(n),
            "data" => Arg::data(n),
            "bytes" => Arg::bytes(n),
            "zero" => Arg::zeros(n),
            k => return Err(format!("unknown pointee {k:?} in {a:?}")),
        };
        if n == 0 || n > MAX_POINTEE {
            return Err(format!(
                "{a:?}: a pointee holds 1 to {MAX_POINTEE:#x} bytes"
            ));
        }
        arg
    } else {
        kind(a).ok_or_else(|| format!("unknown argument kind {a:?}"))?
    };
    let arg = match (arg, fields) {
        (Arg::Ptr(mut p), Some(text)) => {
            let fields = split_args(text)
                .into_iter()
                .map(str::trim)
                .filter(|f| !f.is_empty())
                .map(|f| parse_field(f, p.size, depth))
                .collect::<Result<Vec<Field>, String>>()?;
            let mut spans: Vec<(u32, u32)> = fields
                .iter()
                .map(|f| (f.offset, f.offset + u32::from(f.size)))
                .collect();
            spans.sort_unstable();
            if spans.windows(2).any(|w| w[1].0 < w[0].1) {
                return Err(format!("overlapping fields in {a:?}"));
            }
            p.fields = Vec::leak(fields);
            Arg::Ptr(p)
        }
        (_, Some(_)) => return Err(format!("fields need a sized pointer: {a:?}")),
        (arg, None) => arg,
    };
    Ok(if nullable { arg.or_null() } else { arg })
}

/// Split on commas outside `{...}`.
fn split_args(s: &str) -> Vec<&str> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0i32, 0);
    for (i, c) in s.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn number(x: &str) -> Result<i64, String> {
    let x = x.trim();
    let (neg, x) = match x.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, x),
    };
    let v = match x.strip_prefix("0x") {
        Some(h) => i64::from_str_radix(h, 16),
        None => x.parse(),
    }
    .map_err(|_| format!("bad number {x:?}"))?;
    Ok(if neg { -v } else { v })
}

/// `offset:type=lo..hi`, type one of u8 i8 u16 i16 u32 i32; or
/// `offset:ptr=<pointer>` for a nested pointer, e.g. `0x10:ptr=data[0x40]*?`.
fn parse_field(f: &str, pointee_size: u32, depth: usize) -> Result<Field, String> {
    let (off, rest) = f
        .split_once(':')
        .ok_or_else(|| format!("bad field {f:?}"))?;
    let (ty, range) = rest
        .split_once('=')
        .ok_or_else(|| format!("bad field {f:?}"))?;
    let check_place = |offset: u32, size: u32| {
        if offset % size != 0 || offset + size > pointee_size {
            Err(format!("field {f:?} is misaligned or outside the pointee"))
        } else {
            Ok(())
        }
    };
    if ty.trim() == "one" {
        let offset = u32::try_from(number(off)?).map_err(|_| format!("bad offset in {f:?}"))?;
        check_place(offset, 4)?;
        let values = range
            .split('|')
            .map(|v| u32::try_from(number(v)?).map_err(|_| format!("bad value in {f:?}")))
            .collect::<Result<Vec<u32>, String>>()?;
        return Ok(Field {
            offset,
            size: 4,
            lo: 0,
            hi: 0,
            target: None,
            choices: Vec::leak(values),
        });
    }
    if ty.trim() == "ptr" {
        let offset = u32::try_from(number(off)?).map_err(|_| format!("bad offset in {f:?}"))?;
        check_place(offset, 4)?;
        let Arg::Ptr(p) = parse_arg(range, depth + 1)? else {
            return Err(format!("a ptr field needs a pointer: {f:?}"));
        };
        return Ok(Field {
            offset,
            size: 4,
            lo: 0,
            hi: 0,
            target: Some(Box::leak(Box::new(p))),
            choices: &[],
        });
    }
    let (size, min, max): (u8, i64, i64) = match ty.trim() {
        "u8" => (1, 0, 0xFF),
        "i8" => (1, -0x80, 0x7F),
        "u16" => (2, 0, 0xFFFF),
        "i16" => (2, -0x8000, 0x7FFF),
        "u32" => (4, 0, 0xFFFF_FFFF),
        "i32" => (4, -0x8000_0000, 0x7FFF_FFFF),
        t => return Err(format!("unknown field type {t:?} in {f:?}")),
    };
    let offset = u32::try_from(number(off)?).map_err(|_| format!("bad offset in {f:?}"))?;
    let (lo, hi) = range
        .split_once("..")
        .ok_or_else(|| format!("bad range in {f:?}"))?;
    let (lo, hi) = (number(lo)?, number(hi.trim_start_matches('='))?);
    if lo > hi || lo < min || hi > max {
        return Err(format!("range out of the field's type in {f:?}"));
    }
    check_place(offset, u32::from(size))?;
    Ok(Field {
        offset,
        size,
        lo,
        hi,
        target: None,
        choices: &[],
    })
}

/// A signature as declaration text that [`parse_decl`] reads back.
pub fn decl_text(sig: &Signature, allow_alias: bool) -> String {
    let ret = match sig.ret {
        Ret::Void => "void",
        Ret::Float => "float",
        Ret::Ptr => "ptr",
        Ret::Int { bits: 8 } => "char",
        Ret::Int { bits: 16 } => "short",
        Ret::Int { bits: 64 } => "long",
        Ret::Int { .. } => "int",
    };
    let args: Vec<String> = sig.args.iter().map(|a| arg_text(*a)).collect();
    let mut s = format!(
        "{}{ret}({})",
        if allow_alias { "" } else { "noalias " },
        args.join(", ")
    );
    if !sig.globals.is_empty() {
        let g: Vec<String> = sig.globals.iter().map(field_text).collect();
        s.push_str(&format!(" global{{{}}}", g.join(", ")));
    }
    if !sig.stop_at.is_empty() {
        let a: Vec<String> = sig.stop_at.iter().map(|a| format!("{a:#x}")).collect();
        s.push_str(&format!(" stop{{{}}}", a.join(", ")));
    }
    if sig.base_state {
        s.push_str(" state{ram}");
    }
    s
}

fn arg_text(a: Arg) -> String {
    match a {
        Arg::Int { bits, signed } => match (bits, signed) {
            (1, _) => "bool",
            (8, true) => "char",
            (8, false) => "uchar",
            (16, true) => "short",
            (16, false) => "ushort",
            (64, true) => "long",
            (64, false) => "ulong",
            (_, true) => "int",
            (_, false) => "uint",
        }
        .to_string(),
        Arg::Range { lo, hi } => format!("int{{{lo}..{hi}}}"),
        Arg::Float => "float".to_string(),
        Arg::FRange { lo, hi } => {
            format!("float{{{:?}..{:?}}}", f32::from_bits(lo), f32::from_bits(hi))
        }
        Arg::Ptr(p) => pointee_text(&p),
    }
}

fn pointee_text(p: &Pointee) -> String {
    let plain = Arg::PTR;
    let mut s = if Arg::Ptr(Pointee {
        nullable: false,
        ..*p
    }) == plain
    {
        "ptr".to_string()
    } else {
        match p.fill {
            Fill::Floats if p.size % 4 == 0 => format!("f32[{}]*", p.size / 4),
            Fill::Floats | Fill::Bytes => format!("bytes[{:#x}]*", p.size),
            Fill::Mixed => format!("data[{:#x}]*", p.size),
            Fill::Zeros => format!("zero[{:#x}]*", p.size),
        }
    };
    if !p.fields.is_empty() {
        let f: Vec<String> = p.fields.iter().map(field_text).collect();
        s.push_str(&format!("{{{}}}", f.join(", ")));
    }
    if p.nullable {
        s.push('?');
    }
    s
}

fn field_text(f: &Field) -> String {
    if let Some(t) = f.target {
        return format!("{:#x}:ptr={}", f.offset, pointee_text(t));
    }
    if !f.choices.is_empty() {
        let v: Vec<String> = f.choices.iter().map(|c| format!("{c:#x}")).collect();
        return format!("{:#x}:one={}", f.offset, v.join("|"));
    }
    let signed = f.lo < 0;
    let ty = format!(
        "{}{}",
        if signed { "i" } else { "u" },
        8 * u32::from(f.size)
    );
    format!("{:#x}:{ty}={}..{}", f.offset, f.lo, f.hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_globals_and_stops() {
        let (s, alias) = parse_decl(
            "noalias void(ptr) global{0x4a1230:u32=1..1, 0x4a1234:ptr=data[0x40]*} stop{0x12e190, 0x12e1a0}",
        )
        .unwrap();
        assert!(!alias);
        assert_eq!(s.args, [Arg::PTR]);
        assert_eq!((s.globals[0].offset, s.globals[0].lo), (0x4a1230, 1));
        assert_eq!(s.globals[1].target.unwrap().size, 0x40);
        assert_eq!(s.stop_at, [0x12e190, 0x12e1a0]);
        let (f, _) = parse_decl("void(float{-0.5..2})").unwrap();
        assert_eq!(
            f.args,
            [Arg::FRange {
                lo: (-0.5f32).to_bits(),
                hi: 2f32.to_bits()
            }]
        );
        assert!(f.args[0].is_float());
        assert_eq!(super::arg_text(f.args[0]), "float{-0.5..2.0}");
        let (r, _) = parse_decl("int{-1..3}(ptr)").unwrap();
        assert_eq!((r.ret, r.ret_range), (Ret::INT, Some((-1, 3))));
        for bad in [
            "void() global{0x1000000:u32=0..1}",
            "void() global{0x4a1231:u32=0..1}",
            "void() later{0x1}",
            "void() stop{0x12e190",
            "void() junk",
            "void() state{elf}",
            "int{3..1}(int)",
            "void(float{1..0})",
            "void(float{0..inf})",
        ] {
            assert!(parse_decl(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn parses_nested_pointers() {
        let (s, _) =
            parse_decl("void(data[0x40]*{0x10:ptr=data[0x80]*{0x4:u8=0..3}?, 0x20:i32=-1..1})")
                .unwrap();
        let Arg::Ptr(p) = s.args[0] else { panic!() };
        assert_eq!(p.fields.len(), 2);
        let t = p.fields[0].target.unwrap();
        assert_eq!((t.size, t.nullable, t.fields.len()), (0x80, true, 1));
        assert!(p.fields[1].target.is_none());
        for bad in [
            "void(data[0x10]*{0x10:ptr=data[4]*})",
            "void(data[0x10]*{0x2:ptr=data[4]*})",
            "void(data[0x10]*{0x4:ptr=int})",
            "void(data[0x10]*{0x4:ptr=data[4]*, 0x4:u8=0..1})",
            "void(zero[0x40001]*)",
        ] {
            assert!(parse_decl(bad).is_err(), "{bad}");
        }
        assert!(parse_decl("void(zero[0x10600]*)").is_ok());
    }

    #[test]
    fn parses_field_ranges() {
        let (s, _) = parse_decl("int(data[0x40]*{0x16:u16=0..7, 0x20:i32=-1..1}?, int)").unwrap();
        let Arg::Ptr(p) = s.args[0] else { panic!() };
        assert!(p.nullable);
        assert_eq!(
            p.fields,
            [
                Field {
                    offset: 0x16,
                    size: 2,
                    lo: 0,
                    hi: 7,
                    target: None,
                    choices: &[]
                },
                Field {
                    offset: 0x20,
                    size: 4,
                    lo: -1,
                    hi: 1,
                    target: None,
                    choices: &[]
                }
            ]
        );
        assert_eq!(s.args[1], Arg::INT);
        assert!(parse_decl("int(data[0x10]*{0x10:u8=0..1})").is_err());
        assert!(parse_decl("int(data[0x10]*{0x1:u16=0..1})").is_err());
        assert!(parse_decl("int(data[0x10]*{0x0:u8=0..300})").is_err());
        assert!(parse_decl("int(int*{0:u8=0..1})").is_err());
    }

    #[test]
    fn parses_declarations() {
        let (s, alias) = parse_decl("float(f32[3]*, f32[4]*?, int, float)").unwrap();
        assert!(alias);
        assert_eq!(s.ret, Ret::Float);
        assert_eq!(
            s.args,
            vec![Arg::f32s(3), Arg::f32s(4).or_null(), Arg::INT, Arg::Float]
        );
        let (s, alias) = parse_decl("noalias void(zero[0x40]*, ptr, uchar)").unwrap();
        assert!(!alias);
        assert_eq!(s.args, vec![Arg::zeros(64), Arg::PTR, Arg::U8]);
        let (s, _) = parse_decl("int(int{0..3}, bool, int{-2..=0x10})").unwrap();
        assert_eq!(
            s.args,
            vec![
                Arg::Range { lo: 0, hi: 3 },
                Arg::BOOL,
                Arg::Range { lo: -2, hi: 16 }
            ]
        );
        assert!(parse_decl("int(int{3..1})").is_err());
        assert!(parse_decl("int()").unwrap().0.args.is_empty());
        assert!(parse_decl("int(void)").unwrap().0.args.is_empty());
        assert!(parse_decl("int(foo)").is_err());
        assert!(parse_decl("int(f32[3]").is_err());
        assert!(parse_decl("int(data[0x40001]*)").is_err());
    }

    #[test]
    fn parses_the_decomp_format() {
        let text = "# address\treturn\tparams\n0x132b70\tfloat\tptr,ptr\n0x100000\tvoid\t\n0x100010\tint\tint,float,uchar\n0x100020\tbogus\tint\n";
        let (sigs, skipped) = parse_signatures(text);
        assert_eq!(skipped, 1);
        assert_eq!(sigs[&0x132b70].ret, Ret::Float);
        assert_eq!(sigs[&0x132b70].args, vec![Arg::PTR, Arg::PTR]);
        assert!(sigs[&0x100000].args.is_empty());
        let s = &sigs[&0x100010];
        assert_eq!((s.int_count(), s.float_count()), (2, 1));
    }

    #[test]
    fn declarations_round_trip_through_text() {
        for text in [
            "float(f32[3]*, f32[4]*?, int{0..3}, bool, float)",
            "noalias int(data[0x200]*, int{-2..5}, uchar, ushort, long)",
            "void(data[0x80]*{0x10:ptr=data[0x60]*{0x8:ptr=zero[0x20]*?}, 0x20:i16=-1..1})",
            "ptr(ptr, bytes[0x10]*) global{0x4a1230:u32=1..1, 0x4a1234:ptr=data[0x40]*} stop{0x12e190}",
            "void(data[0x40]*{0x0:one=0x4b09f0|0x4b0950})",
            "int(data[0x40]*{0x4:ptr=zero[0x10]*}, int) global{0x4a1230:u32=0..3} state{ram}",
        ] {
            let (sig, alias) = parse_decl(text).unwrap();
            let back = decl_text(&sig, alias);
            let (again, alias2) = parse_decl(&back).unwrap_or_else(|e| panic!("{back}: {e}"));
            assert_eq!((again, alias2), (sig, alias), "{text} -> {back}");
        }
    }
}

//! What the ELF's DWARF 1 `.debug` section says about functions and
//! globals: each function's parameters with their C types, each global
//! variable's address and type, and the layout of every struct, class,
//! union and enum, resolved far enough to build objects from.
//!
//! `tools/dwarf2rs` reads the same section to generate `sor-types`; this
//! module reuses its entry reader and keeps its own small type model,
//! because input generation needs what a pointer points to (the generated
//! Rust layouts store pointers as plain `u32`).

use std::collections::{BTreeMap, HashMap};

use dwarf2rs::dwarf1::{self as dw, DebugInfo, Die, Value};

const TAG_GLOBAL_SUBROUTINE: u16 = 0x06;
const TAG_GLOBAL_VARIABLE: u16 = 0x07;
const TAG_LOCAL_VARIABLE: u16 = 0x08;
const TAG_SUBROUTINE: u16 = 0x14;
const AT_LOW_PC: u16 = 0x011;

const MOD_POINTER_TO: u8 = 1;
const MOD_REFERENCE_TO: u8 = 2;

const OP_ADDR: u8 = 0x03;

/// A scalar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prim {
    Int {
        size: u8,
        signed: bool,
    },
    Bool,
    F32,
    F64,
    /// The EE's 128-bit integer.
    U128,
}

impl Prim {
    pub fn size(self) -> u32 {
        match self {
            Prim::Int { size, .. } => u32::from(size),
            Prim::Bool => 1,
            Prim::F32 => 4,
            Prim::F64 => 8,
            Prim::U128 => 16,
        }
    }
}

fn fund(code: u16) -> Option<Prim> {
    let int = |size, signed| Some(Prim::Int { size, signed });
    match code {
        0x01 | 0x02 => int(1, true),
        0x03 => int(1, false),
        0x04 | 0x05 => int(2, true),
        0x06 => int(2, false),
        0x07 | 0x08 => int(4, true),
        0x09 => int(4, false),
        0x0a | 0x0b | 0x8008 | 0x8108 => int(8, true),
        0x0c | 0x8208 => int(8, false),
        0x0e => Some(Prim::F32),
        0x0f => Some(Prim::F64),
        0x15 => Some(Prim::Bool),
        0xa510 => Some(Prim::U128),
        _ => None,
    }
}

/// A C type, as far as input generation needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ty {
    /// `void`, or something this model does not read.
    Opaque,
    Prim(Prim),
    /// A pointer or reference. `None`: `void *` or a pointer to a function.
    Ptr(Option<Box<Ty>>),
    Array(Box<Ty>, u32),
    /// A struct, class or union, by the section offset of its entry.
    Record(u32),
    /// An enum: its size and the values it names.
    Enum {
        size: u8,
        values: Vec<i64>,
    },
}

impl Ty {
    /// Pointers are 4 bytes on the EE.
    pub fn size(&self, db: &Db) -> u32 {
        match self {
            Ty::Opaque => 0,
            Ty::Prim(p) => p.size(),
            Ty::Ptr(_) => 4,
            Ty::Array(e, n) => e.size(db).saturating_mul(*n),
            Ty::Record(r) => db.record(*r).map_or(0, |r| r.size),
            Ty::Enum { size, .. } => u32::from(*size),
        }
    }

    pub fn describe(&self, db: &Db) -> String {
        match self {
            Ty::Opaque => "void".into(),
            Ty::Prim(p) => format!("{p:?}"),
            Ty::Ptr(None) => "void*".into(),
            Ty::Ptr(Some(t)) => format!("{}*", t.describe(db)),
            Ty::Array(e, n) => format!("{}[{n}]", e.describe(db)),
            Ty::Record(r) => db.record(*r).map_or("?".into(), |r| r.name.clone()),
            Ty::Enum { .. } => "enum".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Member {
    pub offset: u32,
    pub ty: Ty,
    /// A bitfield: left as generated data.
    pub bitfield: bool,
}

#[derive(Debug, Clone)]
pub struct Record {
    pub name: String,
    pub size: u32,
    pub union: bool,
    pub members: Vec<Member>,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: Ty,
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
}

#[derive(Debug, Clone)]
pub struct Global {
    pub name: String,
    pub addr: u32,
    pub ty: Ty,
}

/// Everything read from `.debug`.
pub struct Db {
    /// By section offset; declaration-only entries point at a definition
    /// of the same name when there is one.
    records: HashMap<u32, Record>,
    /// Functions by entry address.
    pub functions: BTreeMap<u32, Function>,
    /// Globals (and function statics) by address.
    pub globals: BTreeMap<u32, Global>,
}

impl Db {
    pub fn record(&self, off: u32) -> Option<&Record> {
        self.records.get(&off)
    }

    pub fn read(elf: &[u8]) -> Result<Db, String> {
        let section = dwarf2rs::elf::section(elf, ".debug")?;
        let info = DebugInfo::parse(section)?;
        let mut b = Builder {
            info: &info,
            records: HashMap::new(),
            by_name: HashMap::new(),
            busy: Vec::new(),
        };
        // Full definitions by name, to resolve declaration-only entries.
        for d in &info.dies {
            if matches!(
                d.tag,
                Some(dw::TAG_CLASS_TYPE | dw::TAG_STRUCTURE_TYPE | dw::TAG_UNION_TYPE)
            ) {
                if let (Some(n), Some(Value::Data4(s))) = (d.name(), d.attr(dw::AT_BYTE_SIZE)) {
                    if s > 0 {
                        b.by_name.entry(n).or_insert(d.offset);
                    }
                }
            }
        }
        let mut functions = BTreeMap::new();
        let mut globals = BTreeMap::new();
        for (i, d) in info.dies.iter().enumerate() {
            match d.tag {
                Some(TAG_GLOBAL_SUBROUTINE | TAG_SUBROUTINE) => {
                    let Some(Value::Addr(pc)) = d.attr(AT_LOW_PC) else {
                        continue;
                    };
                    let mut params = Vec::new();
                    for c in info.children(i) {
                        let cd = info.dies[c];
                        if cd.tag != Some(dw::TAG_FORMAL_PARAMETER) {
                            continue;
                        }
                        params.push(Param {
                            name: cd.name().unwrap_or_default(),
                            ty: b.type_of(&cd),
                        });
                    }
                    functions.entry(pc).or_insert(Function {
                        name: d.name().unwrap_or_default(),
                        params,
                    });
                }
                Some(TAG_GLOBAL_VARIABLE | TAG_LOCAL_VARIABLE) => {
                    let Some(Value::Block(loc)) = d.attr(dw::AT_LOCATION) else {
                        continue;
                    };
                    if loc.len() != 5 || loc[0] != OP_ADDR {
                        continue;
                    }
                    let addr = u32::from_le_bytes([loc[1], loc[2], loc[3], loc[4]]);
                    if addr == 0 {
                        continue;
                    }
                    let ty = b.type_of(d);
                    globals.entry(addr).or_insert(Global {
                        name: d.name().unwrap_or_default(),
                        addr,
                        ty,
                    });
                }
                _ => {}
            }
        }
        Ok(Db {
            records: b.records,
            functions,
            globals,
        })
    }
}

struct Builder<'a, 'd> {
    info: &'a DebugInfo<'d>,
    records: HashMap<u32, Record>,
    by_name: HashMap<String, u32>,
    busy: Vec<u32>,
}

impl Builder<'_, '_> {
    fn type_of(&mut self, die: &Die<'_>) -> Ty {
        for a in die.attrs() {
            match (a.name, a.value) {
                (dw::AT_FUND_TYPE, Value::Data2(code)) => return self.fund_ty(code),
                (dw::AT_USER_DEF_TYPE, Value::Ref(t)) => return self.user(t),
                (dw::AT_MOD_FUND_TYPE, Value::Block(b)) if b.len() >= 2 => {
                    let (mods, base) = b.split_at(b.len() - 2);
                    let code = u16::from_le_bytes([base[0], base[1]]);
                    return self.modified(mods, |s| s.fund_ty(code));
                }
                (dw::AT_MOD_U_D_TYPE, Value::Block(b)) if b.len() >= 4 => {
                    let (mods, base) = b.split_at(b.len() - 4);
                    let t = u32::from_le_bytes([base[0], base[1], base[2], base[3]]);
                    return self.modified(mods, |s| s.user(t));
                }
                _ => {}
            }
        }
        Ty::Opaque
    }

    fn fund_ty(&mut self, code: u16) -> Ty {
        if code == 0x0d {
            return Ty::Ptr(None);
        }
        fund(code).map_or(Ty::Opaque, Ty::Prim)
    }

    /// Modifiers apply outermost first: `*const *T` is `[ptr, const, ptr]`.
    fn modified(&mut self, mods: &[u8], base: impl FnOnce(&mut Self) -> Ty) -> Ty {
        match mods
            .iter()
            .position(|&m| m == MOD_POINTER_TO || m == MOD_REFERENCE_TO)
        {
            None => base(self),
            Some(i) => {
                let inner = self.modified(&mods[i + 1..], base);
                match inner {
                    Ty::Opaque => Ty::Ptr(None),
                    t => Ty::Ptr(Some(Box::new(t))),
                }
            }
        }
    }

    fn user(&mut self, off: u32) -> Ty {
        let Some(die) = self.info.get(off).copied() else {
            return Ty::Opaque;
        };
        match die.tag {
            Some(dw::TAG_CLASS_TYPE | dw::TAG_STRUCTURE_TYPE | dw::TAG_UNION_TYPE) => {
                Ty::Record(self.record(off))
            }
            Some(dw::TAG_ENUMERATION_TYPE) => enum_ty(&die),
            Some(dw::TAG_ARRAY_TYPE) => self.array(&die),
            _ => Ty::Opaque,
        }
    }

    /// Reads the record at `off` once; returns the offset it is kept under.
    fn record(&mut self, off: u32) -> u32 {
        let Some(die) = self.info.get(off).copied() else {
            return off;
        };
        let size = match die.attr(dw::AT_BYTE_SIZE) {
            Some(Value::Data4(s)) => s,
            _ => 0,
        };
        let off = match (size, die.name()) {
            (0, Some(n)) => self.by_name.get(&n).copied().unwrap_or(off),
            _ => off,
        };
        if self.records.contains_key(&off) || self.busy.contains(&off) {
            return off;
        }
        let Some(die) = self.info.get(off).copied() else {
            return off;
        };
        let size = match die.attr(dw::AT_BYTE_SIZE) {
            Some(Value::Data4(s)) => s,
            _ => 0,
        };
        self.busy.push(off);
        let index = self.info.index_of(off).expect("entry exists");
        let mut members = Vec::new();
        for c in self.info.children(index) {
            let cd = self.info.dies[c];
            if !matches!(cd.tag, Some(dw::TAG_MEMBER | dw::TAG_INHERITANCE)) {
                continue;
            }
            let Some(offset) = member_offset(&cd) else {
                continue;
            };
            let ty = self.type_of(&cd);
            members.push(Member {
                offset,
                ty,
                bitfield: cd.attr(dw::AT_BIT_SIZE).is_some(),
            });
        }
        self.busy.pop();
        self.records.insert(
            off,
            Record {
                name: die.name().unwrap_or_default(),
                size,
                union: die.tag == Some(dw::TAG_UNION_TYPE),
                members,
            },
        );
        off
    }

    fn array(&mut self, die: &Die<'_>) -> Ty {
        let Some(Value::Block(block)) = die.attr(dw::AT_SUBSCR_DATA) else {
            return Ty::Opaque;
        };
        let mut dims = Vec::new();
        let mut pos = 0usize;
        let elem = loop {
            let Some(&format) = block.get(pos) else {
                return Ty::Opaque;
            };
            pos += 1;
            match format {
                0 => {
                    let (Some(lo), Some(hi)) =
                        (dw::read_u32(block, pos + 2), dw::read_u32(block, pos + 6))
                    else {
                        return Ty::Opaque;
                    };
                    pos += 10;
                    dims.push(hi.wrapping_sub(lo).wrapping_add(1));
                }
                8 => {
                    let Ok(a) = dw::read_attr(block, &mut pos) else {
                        return Ty::Opaque;
                    };
                    break match (a.name, a.value) {
                        (dw::AT_FUND_TYPE, Value::Data2(c)) => self.fund_ty(c),
                        (dw::AT_USER_DEF_TYPE, Value::Ref(t)) => self.user(t),
                        (dw::AT_MOD_FUND_TYPE, Value::Block(b)) if b.len() >= 2 => {
                            let (mods, base) = b.split_at(b.len() - 2);
                            let code = u16::from_le_bytes([base[0], base[1]]);
                            self.modified(mods, |s| s.fund_ty(code))
                        }
                        (dw::AT_MOD_U_D_TYPE, Value::Block(b)) if b.len() >= 4 => {
                            let (mods, base) = b.split_at(b.len() - 4);
                            let t = u32::from_le_bytes([base[0], base[1], base[2], base[3]]);
                            self.modified(mods, |s| s.user(t))
                        }
                        _ => Ty::Opaque,
                    };
                }
                _ => return Ty::Opaque,
            }
        };
        let mut ty = elem;
        for &n in dims.iter().rev() {
            // `T x[]` has no length: treat it as one element.
            let n = if n == 0 || n > 0x10_0000 { 1 } else { n };
            ty = Ty::Array(Box::new(ty), n);
        }
        ty
    }
}

fn member_offset(die: &Die<'_>) -> Option<u32> {
    match die.attr(dw::AT_LOCATION) {
        Some(Value::Block(b)) if b.len() == 6 && b[0] == 0x04 && b[5] == 0x07 => dw::read_u32(b, 1),
        _ => None,
    }
}

fn enum_ty(die: &Die<'_>) -> Ty {
    let size = match die.attr(dw::AT_BYTE_SIZE) {
        Some(Value::Data4(s @ (1 | 2 | 4))) => s as u8,
        _ => {
            return Ty::Prim(Prim::Int {
                size: 4,
                signed: true,
            })
        }
    };
    let mut values = Vec::new();
    if let Some(Value::Block(block)) = die.attr(dw::AT_ELEMENT_LIST) {
        let w = usize::from(size);
        let mut pos = 0;
        while pos + w <= block.len() {
            let mut b = [0u8; 8];
            b[..w].copy_from_slice(&block[pos..pos + w]);
            // Sign-extend from the enum's width.
            let shift = 64 - 8 * w as u32;
            values.push((i64::from_le_bytes(b) << shift) >> shift);
            pos += w;
            match block[pos..].iter().position(|&c| c == 0) {
                Some(n) => pos += n + 1,
                None => break,
            }
        }
    }
    values.sort_unstable();
    values.dedup();
    Ty::Enum { size, values }
}

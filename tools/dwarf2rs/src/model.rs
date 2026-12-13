//! The type model: struct/class/union/enum definitions recovered from the
//! DWARF entries, with identical definitions from different compilation
//! units merged.

use crate::dwarf1::{self as dw, DebugInfo, Die, Value};
use crate::sha256;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The scalar types a member can have on the Rust side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prim {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    U128,
    /// EE single float; emitted as `sor_ps2::Ps2F32`.
    F32,
    /// Double; emitted as raw `u64` bits.
    F64,
    /// C++ `bool`; emitted as `u8`.
    Bool,
}

impl Prim {
    pub fn size(self) -> u64 {
        match self {
            Prim::I8 | Prim::U8 | Prim::Bool => 1,
            Prim::I16 | Prim::U16 => 2,
            Prim::I32 | Prim::U32 | Prim::F32 => 4,
            Prim::I64 | Prim::U64 | Prim::F64 => 8,
            Prim::U128 => 16,
        }
    }

    pub fn rust(self) -> &'static str {
        match self {
            Prim::I8 => "i8",
            Prim::U8 | Prim::Bool => "u8",
            Prim::I16 => "i16",
            Prim::U16 => "u16",
            Prim::I32 => "i32",
            Prim::U32 => "u32",
            Prim::I64 => "i64",
            Prim::U64 | Prim::F64 => "u64",
            Prim::U128 => "u128",
            Prim::F32 => "Ps2F32",
        }
    }

    pub fn is_signed_int(self) -> bool {
        matches!(self, Prim::I8 | Prim::I16 | Prim::I32 | Prim::I64)
    }

    pub fn is_int(self) -> bool {
        !matches!(self, Prim::F32 | Prim::F64)
    }

    /// The unsigned integer of the same width (for bitfield storage).
    pub fn unsigned_rust(self) -> &'static str {
        match self.size() {
            1 => "u8",
            2 => "u16",
            4 => "u32",
            8 => "u64",
            _ => "u128",
        }
    }

    pub fn signed_rust(self) -> &'static str {
        match self.size() {
            1 => "i8",
            2 => "i16",
            4 => "i32",
            8 => "i64",
            _ => "i128",
        }
    }
}

/// DWARF 1 fundamental types as this compiler (MW MIPS C for the EE) lays
/// them out. `long` is 64 bits on this target. `None` is `void`.
pub fn fund_type(code: u16) -> Result<(Option<Prim>, &'static str), String> {
    Ok(match code {
        0x0001 => (Some(Prim::I8), "char"),
        0x0002 => (Some(Prim::I8), "signed char"),
        0x0003 => (Some(Prim::U8), "unsigned char"),
        0x0004 => (Some(Prim::I16), "short"),
        0x0005 => (Some(Prim::I16), "signed short"),
        0x0006 => (Some(Prim::U16), "unsigned short"),
        0x0007 => (Some(Prim::I32), "int"),
        0x0008 => (Some(Prim::I32), "signed int"),
        0x0009 => (Some(Prim::U32), "unsigned int"),
        0x000a => (Some(Prim::I64), "long"),
        0x000b => (Some(Prim::I64), "signed long"),
        0x000c => (Some(Prim::U64), "unsigned long"),
        0x000d => (Some(Prim::U32), "void *"),
        0x000e => (Some(Prim::F32), "float"),
        0x000f => (Some(Prim::F64), "double"),
        0x0014 => (None, "void"),
        0x0015 => (Some(Prim::Bool), "bool"),
        0x8008 => (Some(Prim::I64), "long long"),
        0x8108 => (Some(Prim::I64), "signed long long"),
        0x8208 => (Some(Prim::U64), "unsigned long long"),
        // Metrowerks extension: the 128-bit integer of the EE.
        0xa510 => (Some(Prim::U128), "__int128"),
        other => return Err(format!("unsupported fundamental type {other:#06x}")),
    })
}

const MOD_POINTER_TO: u8 = 1;
const MOD_REFERENCE_TO: u8 = 2;
const MOD_CONST: u8 = 3;
const MOD_VOLATILE: u8 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ty {
    Prim {
        prim: Prim,
        c_name: &'static str,
    },
    /// A guest pointer or reference. `c_desc` describes the whole type,
    /// e.g. `*classMODEL_BASE`.
    Pointer {
        c_desc: String,
    },
    Array {
        elem: Box<Ty>,
        len: u64,
    },
    /// A struct/class/union/enum by value; `sig` keys [`Model::defs`].
    Def {
        name: String,
        sig: String,
    },
}

impl Ty {
    /// Human-readable description using the original type names.
    pub fn c_desc(&self) -> String {
        match self {
            Ty::Prim { c_name, .. } => (*c_name).to_string(),
            Ty::Pointer { c_desc } => c_desc.clone(),
            Ty::Array { elem, len } => format!("[{}; {len}]", elem.c_desc()),
            Ty::Def { name, .. } => name.clone(),
        }
    }

    fn signature(&self) -> String {
        match self {
            Ty::Def { name, sig } => format!("{name}#{sig}"),
            Ty::Array { elem, len } => format!("[{}; {len}]", elem.signature()),
            other => other.c_desc(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Class,
    Struct,
    Union,
    Enum,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Class => "class",
            Kind::Struct => "struct",
            Kind::Union => "union",
            Kind::Enum => "enum",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// Original name; empty for a base class.
    pub name: String,
    pub offset: u64,
    pub ty: Ty,
    /// `(first bit counted from the least significant bit, width)` for a
    /// bitfield.
    pub bits: Option<(u32, u32)>,
    pub is_base: bool,
}

#[derive(Clone, Debug)]
pub struct Def {
    pub kind: Kind,
    /// Original name.
    pub name: String,
    pub size: u64,
    pub members: Vec<Member>,
    /// `(name, raw value zero-extended)` in debug-data order.
    pub enumerators: Vec<(String, u64)>,
    /// Why the definition could not be read, if it could not.
    pub error: Option<String>,
    /// Section offset of the first entry with this definition.
    pub first_die: u32,
    /// Number of entries that carry this exact definition.
    pub die_count: u64,
}

impl Def {
    /// A struct/class with no size and no members: how the compiler
    /// records a type that is only declared in a compilation unit.
    pub fn is_declaration(&self) -> bool {
        self.kind != Kind::Enum && self.size == 0 && self.members.is_empty() && self.error.is_none()
    }

    fn signature_text(&self) -> String {
        let mut text = match self.kind {
            Kind::Enum => format!("E|{}|{}|", self.name, self.size),
            _ => format!("S|{}|{}|", self.name, self.size),
        };
        for m in &self.members {
            let bits = m
                .bits
                .map(|(lo, width)| format!("{lo}+{width}"))
                .unwrap_or_default();
            text.push_str(&format!(
                "{}:{}@{}:{}:{};",
                u8::from(m.is_base),
                m.name,
                m.offset,
                bits,
                m.ty.signature()
            ));
        }
        for (name, value) in &self.enumerators {
            text.push_str(&format!("{name}={value};"));
        }
        if let Some(error) = &self.error {
            text.push_str("|error:");
            text.push_str(error);
        }
        text
    }
}

pub struct Model {
    /// Unique definitions keyed by layout signature (a SHA-256 over the
    /// name, size and members, including nested by-value types).
    pub defs: BTreeMap<String, Def>,
    /// Number of struct/class/union/enum entries read.
    pub type_dies: u64,
}

impl Model {
    pub fn build(info: &DebugInfo<'_>) -> Model {
        let mut builder = Builder {
            info,
            sigs: HashMap::new(),
            in_progress: HashSet::new(),
            defs: BTreeMap::new(),
        };
        let mut type_dies = 0;
        for die in &info.dies {
            if die.tag.is_some_and(is_type_tag) {
                type_dies += 1;
                // Errors are recorded in the definition itself.
                let sig = builder.signature_of(die.offset);
                if let Some(def) = sig.ok().and_then(|sig| builder.defs.get_mut(&sig)) {
                    def.die_count += 1;
                }
            }
        }
        Model {
            defs: builder.defs,
            type_dies,
        }
    }
}

fn is_type_tag(tag: u16) -> bool {
    matches!(
        tag,
        dw::TAG_CLASS_TYPE | dw::TAG_STRUCTURE_TYPE | dw::TAG_UNION_TYPE | dw::TAG_ENUMERATION_TYPE
    )
}

/// What a type attribute points at before modifiers are applied.
#[derive(Clone, Copy)]
enum Base {
    Fund(u16),
    User(u32),
}

/// Limit for following chains of references while describing a type.
const MAX_DESCRIBE_DEPTH: u32 = 32;

struct Builder<'a, 'd> {
    info: &'a DebugInfo<'d>,
    /// Signature of each type entry already read, by section offset.
    sigs: HashMap<u32, String>,
    in_progress: HashSet<u32>,
    defs: BTreeMap<String, Def>,
}

impl Builder<'_, '_> {
    /// Reads the type entry at `offset` (once) and returns its signature.
    fn signature_of(&mut self, offset: u32) -> Result<String, String> {
        if let Some(sig) = self.sigs.get(&offset) {
            return Ok(sig.clone());
        }
        if !self.in_progress.insert(offset) {
            return Err("type contains itself by value".into());
        }
        let def = self.read_def(offset);
        self.in_progress.remove(&offset);
        let def = def?;
        let sig = sha256::hex_digest(def.signature_text().as_bytes());
        self.sigs.insert(offset, sig.clone());
        self.defs.entry(sig.clone()).or_insert(def);
        Ok(sig)
    }

    fn read_def(&mut self, offset: u32) -> Result<Def, String> {
        let index = self
            .info
            .index_of(offset)
            .ok_or("dangling type reference")?;
        let die = self.info.dies[index];
        let kind = match die.tag {
            Some(dw::TAG_CLASS_TYPE) => Kind::Class,
            Some(dw::TAG_STRUCTURE_TYPE) => Kind::Struct,
            Some(dw::TAG_UNION_TYPE) => Kind::Union,
            Some(dw::TAG_ENUMERATION_TYPE) => Kind::Enum,
            _ => return Err("reference to an entry that is not a type".into()),
        };
        let mut def = Def {
            kind,
            name: die.name().unwrap_or_default(),
            size: 0,
            members: Vec::new(),
            enumerators: Vec::new(),
            error: None,
            first_die: offset,
            die_count: 0,
        };
        match die.attr(dw::AT_BYTE_SIZE) {
            Some(Value::Data4(size)) => def.size = u64::from(size),
            _ => def.error = Some("no byte size".into()),
        }
        if def.error.is_none() {
            let body = if kind == Kind::Enum {
                read_enumerators(&die, def.size).map(|list| def.enumerators = list)
            } else {
                self.read_members(index).map(|list| def.members = list)
            };
            def.error = body.err();
        }
        Ok(def)
    }

    fn read_members(&mut self, parent: usize) -> Result<Vec<Member>, String> {
        let mut members = Vec::new();
        for child in self.info.children(parent) {
            let die = self.info.dies[child];
            let is_base = match die.tag {
                Some(dw::TAG_MEMBER) => false,
                Some(dw::TAG_INHERITANCE) => true,
                // Nested declarations, member functions and so on take no
                // space in the object.
                _ => continue,
            };
            let name = die.name().unwrap_or_default();
            let label = if is_base {
                "base class".to_string()
            } else {
                format!("member `{name}`")
            };
            let offset = member_offset(&die).map_err(|e| format!("{label}: {e}"))?;
            let ty = self.type_of(&die).map_err(|e| format!("{label}: {e}"))?;
            let bits = match (die.attr(dw::AT_BIT_OFFSET), die.attr(dw::AT_BIT_SIZE)) {
                (None, None) => None,
                (Some(Value::Data2(lo)), Some(Value::Data4(width))) => {
                    let Ty::Prim { prim, .. } = &ty else {
                        return Err(format!("{label}: bitfield of a non-scalar type"));
                    };
                    if !prim.is_int()
                        || width == 0
                        || u64::from(lo) + u64::from(width) > prim.size() * 8
                    {
                        return Err(format!(
                            "{label}: bitfield (bit {lo}, width {width}) does not fit its storage unit"
                        ));
                    }
                    Some((u32::from(lo), width))
                }
                _ => return Err(format!("{label}: malformed bitfield attributes")),
            };
            members.push(Member {
                name,
                offset,
                ty,
                bits,
                is_base,
            });
        }
        Ok(members)
    }

    /// The type named by the type attribute of `die`.
    fn type_of(&mut self, die: &Die<'_>) -> Result<Ty, String> {
        for attr in die.attrs() {
            match (attr.name, attr.value) {
                (dw::AT_FUND_TYPE, Value::Data2(code)) => {
                    return self.modified(&[], Base::Fund(code))
                }
                (dw::AT_USER_DEF_TYPE, Value::Ref(target)) => {
                    return self.modified(&[], Base::User(target));
                }
                (dw::AT_MOD_FUND_TYPE, Value::Block(block)) => {
                    let (mods, base) = split_mod_fund(block)?;
                    return self.modified(mods, Base::Fund(base));
                }
                (dw::AT_MOD_U_D_TYPE, Value::Block(block)) => {
                    let (mods, base) = split_mod_user(block)?;
                    return self.modified(mods, Base::User(base));
                }
                _ => {}
            }
        }
        Err("no type attribute".into())
    }

    /// Applies modifiers (outermost first) to a base type.
    fn modified(&mut self, mods: &[u8], base: Base) -> Result<Ty, String> {
        for &m in mods {
            match m {
                MOD_CONST | MOD_VOLATILE => {}
                MOD_POINTER_TO | MOD_REFERENCE_TO => {
                    return Ok(Ty::Pointer {
                        c_desc: self.describe(mods, base, 0),
                    });
                }
                other => return Err(format!("unsupported type modifier {other:#x}")),
            }
        }
        match base {
            Base::Fund(0x000d) => Ok(Ty::Pointer {
                c_desc: "*void".into(),
            }),
            Base::Fund(code) => match fund_type(code)? {
                (Some(prim), c_name) => Ok(Ty::Prim { prim, c_name }),
                (None, _) => Err("object of type void".into()),
            },
            Base::User(target) => {
                let die = *self.info.get(target).ok_or("dangling type reference")?;
                match die.tag {
                    Some(dw::TAG_ARRAY_TYPE) => self.array(&die),
                    Some(tag) if is_type_tag(tag) => {
                        let sig = self.signature_of(target)?;
                        Ok(Ty::Def {
                            name: die.name().unwrap_or_default(),
                            sig,
                        })
                    }
                    Some(dw::TAG_SUBROUTINE_TYPE) => Err("function type used by value".into()),
                    Some(tag) => Err(format!("unsupported type entry with tag {tag:#x}")),
                    None => Err("type reference to a null entry".into()),
                }
            }
        }
    }

    fn array(&mut self, die: &Die<'_>) -> Result<Ty, String> {
        let (dims, elem) = parse_subscripts(die)?;
        let mut ty = match elem {
            ElemType::Plain(base) => self.modified(&[], base)?,
            ElemType::Modified(mods, base) => self.modified(mods, base)?,
        };
        for &len in dims.iter().rev() {
            ty = Ty::Array {
                elem: Box::new(ty),
                len,
            };
        }
        Ok(ty)
    }

    /// Describes a type for documentation and signatures without reading
    /// struct bodies, so pointer cycles are harmless.
    fn describe(&self, mods: &[u8], base: Base, depth: u32) -> String {
        let mut text = match base {
            Base::Fund(code) => match fund_type(code) {
                Ok((_, name)) => name.to_string(),
                Err(_) => format!("fund_{code:#06x}"),
            },
            Base::User(target) => self.describe_user(target, depth),
        };
        for &m in mods.iter().rev() {
            let prefix = match m {
                MOD_POINTER_TO => "*",
                MOD_REFERENCE_TO => "&",
                MOD_CONST => "const ",
                MOD_VOLATILE => "volatile ",
                _ => "?",
            };
            text.insert_str(0, prefix);
        }
        text
    }

    fn describe_user(&self, target: u32, depth: u32) -> String {
        if depth > MAX_DESCRIBE_DEPTH {
            return "...".into();
        }
        let Some(index) = self.info.index_of(target) else {
            return "?".into();
        };
        let die = self.info.dies[index];
        match die.tag {
            Some(dw::TAG_ARRAY_TYPE) => match parse_subscripts(&die) {
                Ok((dims, elem)) => {
                    let mut text = match elem {
                        ElemType::Plain(base) => self.describe(&[], base, depth + 1),
                        ElemType::Modified(mods, base) => self.describe(mods, base, depth + 1),
                    };
                    for len in dims.iter().rev() {
                        text = format!("[{text}; {len}]");
                    }
                    text
                }
                Err(_) => "[?]".into(),
            },
            Some(dw::TAG_SUBROUTINE_TYPE) => {
                let params: Vec<String> = self
                    .info
                    .children(index)
                    .into_iter()
                    .filter(|&c| self.info.dies[c].tag == Some(dw::TAG_FORMAL_PARAMETER))
                    .map(|c| self.describe_die(&self.info.dies[c], depth + 1))
                    .collect();
                format!(
                    "fn({}) -> {}",
                    params.join(", "),
                    self.describe_die(&die, depth + 1)
                )
            }
            _ => die.name().unwrap_or_else(|| "?".into()),
        }
    }

    fn describe_die(&self, die: &Die<'_>, depth: u32) -> String {
        for attr in die.attrs() {
            match (attr.name, attr.value) {
                (dw::AT_FUND_TYPE, Value::Data2(code)) => {
                    return self.describe(&[], Base::Fund(code), depth);
                }
                (dw::AT_USER_DEF_TYPE, Value::Ref(target)) => {
                    return self.describe(&[], Base::User(target), depth);
                }
                (dw::AT_MOD_FUND_TYPE, Value::Block(block)) => {
                    if let Ok((mods, base)) = split_mod_fund(block) {
                        return self.describe(mods, Base::Fund(base), depth);
                    }
                }
                (dw::AT_MOD_U_D_TYPE, Value::Block(block)) => {
                    if let Ok((mods, base)) = split_mod_user(block) {
                        return self.describe(mods, Base::User(base), depth);
                    }
                }
                _ => {}
            }
        }
        "?".into()
    }
}

fn split_mod_fund(block: &[u8]) -> Result<(&[u8], u16), String> {
    let split = block
        .len()
        .checked_sub(2)
        .ok_or("truncated modified type")?;
    let base = dw::read_u16(block, split).ok_or("truncated modified type")?;
    Ok((&block[..split], base))
}

fn split_mod_user(block: &[u8]) -> Result<(&[u8], u32), String> {
    let split = block
        .len()
        .checked_sub(4)
        .ok_or("truncated modified type")?;
    let base = dw::read_u32(block, split).ok_or("truncated modified type")?;
    Ok((&block[..split], base))
}

/// Decodes `AT_location` of a member: `OP_CONST(offset) OP_ADD`.
fn member_offset(die: &Die<'_>) -> Result<u64, String> {
    const OP_CONST: u8 = 0x04;
    const OP_ADD: u8 = 0x07;
    match die.attr(dw::AT_LOCATION) {
        Some(Value::Block(block))
            if block.len() == 6 && block[0] == OP_CONST && block[5] == OP_ADD =>
        {
            Ok(u64::from(
                dw::read_u32(block, 1).ok_or("truncated location")?,
            ))
        }
        Some(_) => Err("unsupported location expression".into()),
        None => Err("no location".into()),
    }
}

enum ElemType<'a> {
    Plain(Base),
    Modified(&'a [u8], Base),
}

/// Decodes `AT_subscr_data`: the dimensions (outermost first) and the
/// element type.
fn parse_subscripts<'a>(die: &Die<'a>) -> Result<(Vec<u64>, ElemType<'a>), String> {
    const FMT_FT_C_C: u8 = 0;
    const FMT_ET: u8 = 8;
    let Some(Value::Block(block)) = die.attr(dw::AT_SUBSCR_DATA) else {
        return Err("array without subscript data".into());
    };
    let truncated = || "truncated subscript data".to_string();
    let mut dims = Vec::new();
    let mut pos = 0usize;
    loop {
        let format = *block.get(pos).ok_or_else(truncated)?;
        pos += 1;
        match format {
            FMT_FT_C_C => {
                // Index type (2 bytes), then constant low and high bounds.
                let low = dw::read_u32(block, pos + 2).ok_or_else(truncated)?;
                let high = dw::read_u32(block, pos + 6).ok_or_else(truncated)?;
                pos += 10;
                // An array with no bound (`T x[]`) has high = low - 1.
                dims.push(u64::from(high.wrapping_sub(low).wrapping_add(1)));
            }
            FMT_ET => {
                let attr = dw::read_attr(block, &mut pos)?;
                let elem = match (attr.name, attr.value) {
                    (dw::AT_FUND_TYPE, Value::Data2(code)) => ElemType::Plain(Base::Fund(code)),
                    (dw::AT_USER_DEF_TYPE, Value::Ref(target)) => {
                        ElemType::Plain(Base::User(target))
                    }
                    (dw::AT_MOD_FUND_TYPE, Value::Block(b)) => {
                        let (mods, base) = split_mod_fund(b)?;
                        ElemType::Modified(mods, Base::Fund(base))
                    }
                    (dw::AT_MOD_U_D_TYPE, Value::Block(b)) => {
                        let (mods, base) = split_mod_user(b)?;
                        ElemType::Modified(mods, Base::User(base))
                    }
                    _ => return Err("unsupported array element type".into()),
                };
                if dims.is_empty() {
                    return Err("array without dimensions".into());
                }
                return Ok((dims, elem));
            }
            other => return Err(format!("unsupported array subscript format {other}")),
        }
    }
}

/// Decodes `AT_element_list`. This compiler stores each value in as many
/// bytes as the enum occupies, followed by the NUL-terminated name.
fn read_enumerators(die: &Die<'_>, size: u64) -> Result<Vec<(String, u64)>, String> {
    let width = match size {
        1 | 2 | 4 | 8 => size as usize,
        other => return Err(format!("unsupported enum size {other}")),
    };
    let block = match die.attr(dw::AT_ELEMENT_LIST) {
        Some(Value::Block(block)) => block,
        Some(_) => return Err("malformed enumerator list".into()),
        None => &[],
    };
    let mut list = Vec::new();
    let mut pos = 0usize;
    while pos < block.len() {
        let raw = block
            .get(pos..pos + width)
            .ok_or("truncated enumerator list")?;
        let mut bytes = [0u8; 8];
        bytes[..width].copy_from_slice(raw);
        pos += width;
        let rest = &block[pos..];
        let len = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or("unterminated enumerator name")?;
        list.push((
            String::from_utf8_lossy(&rest[..len]).into_owned(),
            u64::from_le_bytes(bytes),
        ));
        pos += len + 1;
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dwarf1::testutil::*;

    fn fund(code: u16) -> Vec<u8> {
        attr_data2(dw::AT_FUND_TYPE, code)
    }

    fn mod_user(mods: &[u8], target: u32) -> Vec<u8> {
        let mut block = mods.to_vec();
        block.extend_from_slice(&target.to_le_bytes());
        attr_block2(dw::AT_MOD_U_D_TYPE, &block)
    }

    fn member(s: &mut Section, name: &str, offset: u32, ty: Vec<u8>) {
        s.leaf(
            dw::TAG_MEMBER,
            &[attr_str(dw::AT_NAME, name), ty, member_location(offset)],
        );
    }

    /// `T name[len]` with a fundamental element type.
    fn array_of_fund(s: &mut Section, len: u32, code: u16) -> u32 {
        let mut block = vec![0u8, 0x0a, 0x00];
        block.extend_from_slice(&0u32.to_le_bytes());
        block.extend_from_slice(&len.wrapping_sub(1).to_le_bytes());
        block.push(8);
        block.extend_from_slice(&fund(code));
        s.leaf(
            dw::TAG_ARRAY_TYPE,
            &[attr_block2(dw::AT_SUBSCR_DATA, &block)],
        )
    }

    fn class(s: &mut Section, name: &str, size: u32, body: impl FnOnce(&mut Section)) -> u32 {
        s.parent(
            dw::TAG_CLASS_TYPE,
            &[
                attr_str(dw::AT_NAME, name),
                attr_data4(dw::AT_BYTE_SIZE, size),
            ],
            body,
        )
    }

    fn only_def<'m>(model: &'m Model, name: &str) -> &'m Def {
        let mut found = model.defs.values().filter(|d| d.name == name);
        let def = found.next().expect("definition missing");
        assert!(found.next().is_none(), "more than one definition of {name}");
        def
    }

    #[test]
    fn reads_members_arrays_pointers_and_bitfields() {
        let mut s = Section::default();
        let arr = array_of_fund(&mut s, 4, 0x000e);
        let inner = class(&mut s, "Inner", 16, |s| {
            member(s, "v", 0, attr_ref(dw::AT_USER_DEF_TYPE, arr));
        });
        class(&mut s, "Outer", 32, |s| {
            member(s, "flags", 0, fund(0x0003));
            member(s, "next", 4, mod_user(&[MOD_POINTER_TO], s.here() + 0x1000));
            member(s, "inner", 8, attr_ref(dw::AT_USER_DEF_TYPE, inner));
            s.leaf(
                dw::TAG_MEMBER,
                &[
                    attr_str(dw::AT_NAME, "lo"),
                    fund(0x0009),
                    member_location(24),
                    attr_data2(dw::AT_BIT_OFFSET, 3),
                    attr_data4(dw::AT_BIT_SIZE, 5),
                ],
            );
            member(
                s,
                "pp",
                28,
                mod_user(&[MOD_POINTER_TO, MOD_POINTER_TO], inner),
            );
        });
        let info = DebugInfo::parse(&s.bytes).unwrap();
        let model = Model::build(&info);
        assert_eq!(model.type_dies, 2);
        let outer = only_def(&model, "Outer");
        assert_eq!(outer.error, None);
        assert_eq!(outer.size, 32);
        let m = &outer.members;
        assert_eq!(m.len(), 5);
        assert_eq!(
            m[0].ty,
            Ty::Prim {
                prim: Prim::U8,
                c_name: "unsigned char"
            }
        );
        // A dangling pointee only affects the description.
        assert_eq!(
            m[1].ty,
            Ty::Pointer {
                c_desc: "*?".into()
            }
        );
        assert_eq!((m[2].offset, m[2].ty.c_desc().as_str()), (8, "Inner"));
        assert_eq!(m[3].bits, Some((3, 5)));
        assert_eq!(
            m[4].ty,
            Ty::Pointer {
                c_desc: "**Inner".into()
            }
        );
        let inner = only_def(&model, "Inner");
        assert_eq!(inner.members[0].ty.c_desc(), "[float; 4]");
        let Ty::Array { len, .. } = inner.members[0].ty else {
            panic!("not an array")
        };
        assert_eq!(len, 4);
    }

    #[test]
    fn identical_definitions_merge_and_different_ones_do_not() {
        let mut s = Section::default();
        for size in [8, 8, 16, 8] {
            class(&mut s, "Dup", size, |s| member(s, "a", 0, fund(0x0009)));
        }
        let info = DebugInfo::parse(&s.bytes).unwrap();
        let model = Model::build(&info);
        assert_eq!(model.type_dies, 4);
        let mut counts: Vec<(u64, u64)> =
            model.defs.values().map(|d| (d.size, d.die_count)).collect();
        counts.sort_unstable();
        assert_eq!(counts, [(8, 3), (16, 1)]);
    }

    #[test]
    fn nested_layout_changes_propagate_to_the_container() {
        // Two `Holder`s look the same but hold different `Part`s.
        let mut s = Section::default();
        for part_size in [4u32, 8] {
            let part = class(&mut s, "Part", part_size, |s| {
                member(s, "x", 0, fund(0x0003))
            });
            class(&mut s, "Holder", 8, |s| {
                member(s, "part", 0, attr_ref(dw::AT_USER_DEF_TYPE, part));
            });
        }
        let info = DebugInfo::parse(&s.bytes).unwrap();
        let model = Model::build(&info);
        assert_eq!(
            model.defs.values().filter(|d| d.name == "Holder").count(),
            2
        );
    }

    #[test]
    fn inheritance_and_declarations() {
        let mut s = Section::default();
        let base = class(&mut s, "Base", 4, |s| member(s, "id", 0, fund(0x0008)));
        class(&mut s, "Derived", 8, |s| {
            s.leaf(
                dw::TAG_INHERITANCE,
                &[attr_ref(dw::AT_USER_DEF_TYPE, base), member_location(0)],
            );
            member(s, "extra", 4, fund(0x000e));
        });
        class(&mut s, "Fwd", 0, |_| {});
        let info = DebugInfo::parse(&s.bytes).unwrap();
        let model = Model::build(&info);
        let derived = only_def(&model, "Derived");
        assert!(derived.members[0].is_base);
        assert_eq!(derived.members[0].ty.c_desc(), "Base");
        assert!(only_def(&model, "Fwd").is_declaration());
        assert!(!derived.is_declaration());
    }

    #[test]
    fn enumerator_values_use_the_enum_width() {
        let mut s = Section::default();
        s.leaf(
            dw::TAG_ENUMERATION_TYPE,
            &[
                attr_str(dw::AT_NAME, "Small"),
                attr_data4(dw::AT_BYTE_SIZE, 1),
                attr_block4(dw::AT_ELEMENT_LIST, b"\x00NONE\x00\x80HIGH\x00"),
            ],
        );
        s.leaf(
            dw::TAG_ENUMERATION_TYPE,
            &[
                attr_str(dw::AT_NAME, "Wide"),
                attr_data4(dw::AT_BYTE_SIZE, 4),
                attr_block4(
                    dw::AT_ELEMENT_LIST,
                    b"\x01\x00\x00\x00ONE\x00\xff\xff\xff\xffMAX\x00",
                ),
            ],
        );
        let info = DebugInfo::parse(&s.bytes).unwrap();
        let model = Model::build(&info);
        let small = only_def(&model, "Small");
        assert_eq!(
            small.enumerators,
            [("NONE".to_string(), 0), ("HIGH".to_string(), 0x80)]
        );
        let wide = only_def(&model, "Wide");
        assert_eq!(
            wide.enumerators,
            [("ONE".to_string(), 1), ("MAX".to_string(), 0xffff_ffff)]
        );
    }

    #[test]
    fn unreadable_members_are_recorded_as_errors() {
        let mut s = Section::default();
        class(&mut s, "Bad", 4, |s| member(s, "weird", 0, fund(0x7777)));
        class(&mut s, "Void", 4, |s| member(s, "v", 0, fund(0x0014)));
        class(&mut s, "Wide", 4, |s| {
            s.leaf(
                dw::TAG_MEMBER,
                &[
                    attr_str(dw::AT_NAME, "b"),
                    fund(0x0003),
                    member_location(0),
                    attr_data2(dw::AT_BIT_OFFSET, 6),
                    attr_data4(dw::AT_BIT_SIZE, 4),
                ],
            );
        });
        let info = DebugInfo::parse(&s.bytes).unwrap();
        let model = Model::build(&info);
        assert!(only_def(&model, "Bad")
            .error
            .as_ref()
            .unwrap()
            .contains("0x7777"));
        assert!(only_def(&model, "Void")
            .error
            .as_ref()
            .unwrap()
            .contains("void"));
        assert!(only_def(&model, "Wide")
            .error
            .as_ref()
            .unwrap()
            .contains("does not fit"));
    }

    #[test]
    fn long_is_64_bits_and_int128_is_known() {
        assert_eq!(fund_type(0x000c).unwrap().0.unwrap().size(), 8);
        assert_eq!(fund_type(0xa510).unwrap().0, Some(Prim::U128));
        assert_eq!(fund_type(0x0014).unwrap().0, None);
        assert!(fund_type(0x1234).is_err());
    }
}

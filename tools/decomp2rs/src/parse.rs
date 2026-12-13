//! Recursive-descent parser for the decomp's C++ subset.

use crate::ast::*;
use crate::lex::Tok;
use std::collections::BTreeMap;

/// Prefix of a member name written `p->Class::method(..)`: a
/// non-virtual call (see `emit`).
pub const QUALIFIED: &str = "::";

#[derive(Debug)]
pub struct ParseError(pub String);

type R<T> = Result<T, ParseError>;

pub struct Parser {
    toks: Vec<Tok>,
    pos: usize,
    pub unit: Unit,
    /// Explicit alignment of typedef names (`__attribute__((aligned(N)))`).
    typedef_align: BTreeMap<String, u32>,
    anon: u32,
    /// Set by `__attribute__((mode(TI)))`: the declared integer is 128-bit.
    mode_ti: bool,
    /// Default arguments of the parameter list parsed last.
    last_defaults: Vec<Option<Expr>>,
    /// Reference-ness of the parameters `params` last parsed.
    last_refs: Vec<bool>,
    /// Types of the parameters and locals of the function being parsed, and
    /// its class, for `__typeof__(expr)`.
    scope_tys: BTreeMap<String, Ty>,
    scope_class: Option<usize>,
}

/// Declaration specifiers.
#[derive(Clone, Debug, Default)]
struct Specs {
    ty: Option<Ty>,
    is_typedef: bool,
    is_extern: bool,
    is_static: bool,
    is_inline: bool,
    is_virtual: bool,
    is_friend: bool,
    align: Option<u32>,
}

/// Declarator modifiers, applied in order to the base type.
#[derive(Clone, Debug)]
enum Dm {
    Ptr,
    Array(Option<u32>),
    Func(Vec<(Option<String>, Ty)>, bool, Vec<bool>),
    /// `C::*`: a pointer to member function (MWCC: 12 bytes).
    MemPtr,
}

struct Declarator {
    /// Declared as a reference (`T &x`).
    is_ref: bool,
    /// Qualifier (`Class::`) and name.
    qual: Option<String>,
    name: Option<String>,
    mods: Vec<Dm>,
    align: Option<u32>,
}

const TYPE_KW: &[&str] = &[
    "void",
    "char",
    "short",
    "int",
    "long",
    "float",
    "double",
    "signed",
    "unsigned",
    "bool",
    "__int128",
    "class",
    "struct",
    "union",
    "enum",
    "const",
    "volatile",
    "_Bool",
    "__typeof__",
];
const SPEC_KW: &[&str] = &[
    "typedef",
    "extern",
    "static",
    "inline",
    "__inline",
    "virtual",
    "register",
    "friend",
    "explicit",
    "mutable",
    "__attribute__",
];

/// Whether a declared object is (an array of) pointers, so that the base
/// type's alignment does not apply to it.
fn holds_ptr(t: &Ty) -> bool {
    match t {
        Ty::Ptr(_) => true,
        Ty::Array(e, _) => holds_ptr(e),
        _ => false,
    }
}

impl Parser {
    pub fn new(toks: Vec<Tok>) -> Parser {
        Parser {
            toks,
            pos: 0,
            unit: Unit::default(),
            typedef_align: BTreeMap::new(),
            anon: 0,
            mode_ti: false,
            last_defaults: Vec::new(),
            last_refs: Vec::new(),
            scope_tys: BTreeMap::new(),
            scope_class: None,
        }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn peek_at(&self, n: usize) -> Option<&Tok> {
        self.toks.get(self.pos + n)
    }
    fn is(&self, p: &str) -> bool {
        matches!(self.peek(), Some(Tok::Punct(q)) if *q == p)
    }
    fn is_at(&self, n: usize, p: &str) -> bool {
        matches!(self.peek_at(n), Some(Tok::Punct(q)) if *q == p)
    }
    fn is_kw(&self, k: &str) -> bool {
        matches!(self.peek(), Some(Tok::Ident(s)) if s == k)
    }
    fn eat(&mut self, p: &str) -> bool {
        if self.is(p) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn eat_kw(&mut self, k: &str) -> bool {
        if self.is_kw(k) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn err<T>(&self, msg: &str) -> R<T> {
        let ctx: Vec<String> = self.toks
            [self.pos.saturating_sub(4)..(self.pos + 6).min(self.toks.len())]
            .iter()
            .map(|t| t.to_string())
            .collect();
        Err(ParseError(format!("{msg} near `{}`", ctx.join(" "))))
    }
    fn expect(&mut self, p: &str) -> R<()> {
        if self.eat(p) {
            Ok(())
        } else {
            self.err(&format!("expected `{p}`"))
        }
    }
    fn ident(&mut self) -> R<String> {
        match self.peek() {
            Some(Tok::Ident(s)) => {
                let s = s.clone();
                self.pos += 1;
                Ok(s)
            }
            _ => self.err("expected identifier"),
        }
    }

    pub fn parse_unit(mut self) -> R<Unit> {
        while self.peek().is_some() {
            self.external()?;
        }
        Ok(self.unit)
    }

    fn is_type_name(&self, s: &str) -> bool {
        self.unit.typedefs.contains_key(s) || self.unit.record_names.contains_key(s)
    }

    /// True when the next tokens start a declaration.
    fn starts_decl(&self) -> bool {
        match self.peek() {
            Some(Tok::Ident(s)) => {
                if TYPE_KW.contains(&s.as_str()) || SPEC_KW.contains(&s.as_str()) {
                    return true;
                }
                if self.is_type_name(s) {
                    // `Class::member` is an expression; `Type x`, `Type *x` are declarations.
                    return !self.is_at(1, "::") && !self.is_at(1, "(") && !self.is_at(1, ".");
                }
                false
            }
            _ => false,
        }
    }

    fn skip_attribute(&mut self) -> R<Option<u32>> {
        // __attribute__((...))
        self.expect("(")?;
        let start = self.pos;
        let mut depth = 1;
        while depth > 0 {
            match self.peek() {
                Some(Tok::Punct("(")) => depth += 1,
                Some(Tok::Punct(")")) => depth -= 1,
                None => return self.err("unterminated attribute"),
                _ => {}
            }
            self.pos += 1;
        }
        let body = &self.toks[start..self.pos - 1];
        let mut align = None;
        for (i, t) in body.iter().enumerate() {
            if *t == Tok::Ident("TI".into()) || *t == Tok::Ident("__TI__".into()) {
                self.mode_ti = true;
            }
            if *t == Tok::Ident("aligned".into()) || *t == Tok::Ident("__aligned__".into()) {
                if let Some(Tok::Int(v, ..)) = body.get(i + 2) {
                    align = Some(*v as u32);
                }
            }
        }
        Ok(align)
    }

    fn apply(&mut self, mut ty: Ty, mods: &[Dm]) -> Ty {
        for m in mods {
            ty = match m {
                Dm::Ptr => ty.ptr(),
                Dm::Array(n) => Ty::Array(Box::new(ty), *n),
                Dm::Func(ps, v, refs) => Ty::Func(Box::new(FnTy {
                    ret: ty,
                    params: ps.iter().map(|p| p.1.clone()).collect(),
                    variadic: *v,
                    refs: refs.clone(),
                })),
                Dm::MemPtr => match ty {
                    Ty::Func(f) => Ty::Rec(self.ptmf_record(*f)),
                    other => other.ptr(),
                },
            }
        }
        ty
    }

    /// The record standing for a pointer to member function of type `f`:
    /// MWCC's `{ this delta, vtable offset or -1, function or vptr
    /// offset }`. Its one method `__call` carries the function type.
    fn ptmf_record(&mut self, f: FnTy) -> usize {
        let name = format!("__ptmf {f:?}");
        if let Some(&i) = self.unit.record_names.get(&name) {
            return i;
        }
        let i = self.record_index(&name, false);
        let int = |n: &str, o: u32, signed: bool| Field {
            name: n.into(),
            ty: Ty::Int(4, signed),
            offset: o,
            bits: None,
        };
        let r = &mut self.unit.records[i];
        r.fields = vec![
            int("delta", 0, true),
            int("vofs", 4, true),
            int("func", 8, false),
        ];
        r.methods = vec![Method {
            name: "__call".into(),
            ty: f,
            is_static: false,
            is_virtual: false,
        }];
        r.size = 12;
        r.align = 4;
        r.complete = true;
        i
    }

    fn record_index(&mut self, name: &str, is_union: bool) -> usize {
        if let Some(&i) = self.unit.record_names.get(name) {
            return i;
        }
        let i = self.unit.records.len();
        self.unit.records.push(Record {
            name: name.to_string(),
            is_union,
            ..Default::default()
        });
        self.unit.record_names.insert(name.to_string(), i);
        i
    }

    fn specs(&mut self) -> R<Specs> {
        let mut s = Specs::default();
        let (mut signed, mut unsigned, mut short, mut long, mut int, mut chr) =
            (false, false, false, 0, false, false);
        let mut base: Option<Ty> = None;
        while let Some(Tok::Ident(w)) = self.peek().cloned() {
            match w.as_str() {
                "typedef" => s.is_typedef = true,
                "extern" => {
                    s.is_extern = true;
                    if let Some(Tok::Str(_)) = self.peek_at(1) {
                        self.pos += 1;
                    }
                }
                "static" => s.is_static = true,
                "inline" | "__inline" => s.is_inline = true,
                "virtual" => s.is_virtual = true,
                "friend" => s.is_friend = true,
                "register" | "const" | "volatile" | "explicit" | "mutable" => {}
                "__attribute__" => {
                    self.pos += 1;
                    if let Some(a) = self.skip_attribute()? {
                        s.align = Some(a);
                    }
                    continue;
                }
                "signed" => signed = true,
                "unsigned" => unsigned = true,
                "short" => short = true,
                "long" => long += 1,
                "int" => int = true,
                "char" => chr = true,
                "void" if base.is_none() => base = Some(Ty::Void),
                "float" if base.is_none() => base = Some(Ty::Float),
                "double" if base.is_none() => base = Some(Ty::Double),
                "bool" | "_Bool" if base.is_none() => base = Some(Ty::Bool),
                "__int128" if base.is_none() => base = Some(Ty::Int(16, true)),
                "__typeof__" | "typeof" if base.is_none() => {
                    self.pos += 1;
                    self.expect("(")?;
                    let t = if self.starts_type_name() {
                        self.type_name()?
                    } else {
                        let e = self.expr()?;
                        self.typeof_expr(&e)?
                    };
                    self.expect(")")?;
                    base = Some(t);
                    continue;
                }
                "class" | "struct" | "union" if base.is_none() => {
                    self.pos += 1;
                    base = Some(self.record_spec(w == "union")?);
                    continue;
                }
                "enum" if base.is_none() => {
                    self.pos += 1;
                    self.enum_spec()?;
                    base = Some(INT);
                    continue;
                }
                _ => {
                    let no_int = !(signed || unsigned || short || long > 0 || int || chr);
                    if base.is_none() && no_int {
                        if let Some(t) = self.unit.typedefs.get(&w) {
                            base = Some(t.clone());
                            if let Some(a) = self.typedef_align.get(&w) {
                                s.align = Some(*a);
                            }
                            self.pos += 1;
                            continue;
                        }
                        if let Some(&r) = self.unit.record_names.get(&w) {
                            if !self.is_at(1, "::") || self.is_ctor_qual() {
                                base = Some(Ty::Rec(r));
                                self.pos += 1;
                                continue;
                            }
                        }
                    }
                    break;
                }
            }
            self.pos += 1;
        }
        if base.is_none() && (signed || unsigned || short || long > 0 || int || chr) {
            let size = if chr {
                1
            } else if short {
                2
            } else if long > 0 {
                8
            } else {
                4
            };
            base = Some(Ty::Int(size, !unsigned));
        }
        s.ty = base;
        Ok(s)
    }

    fn is_ctor_qual(&self) -> bool {
        false
    }

    fn enum_spec(&mut self) -> R<()> {
        if let Some(Tok::Ident(n)) = self.peek().cloned() {
            self.unit.typedefs.insert(n, INT);
            self.pos += 1;
        }
        if self.eat("{") {
            let mut next = 0i64;
            while !self.eat("}") {
                let name = self.ident()?;
                if self.eat("=") {
                    let e = self.cond_expr()?;
                    next = self.const_eval(&e)?;
                }
                self.unit.enums.insert(name, next);
                next += 1;
                self.eat(",");
            }
        }
        Ok(())
    }

    fn record_spec(&mut self, is_union: bool) -> R<Ty> {
        while self.eat_kw("__attribute__") {
            self.skip_attribute()?;
        }
        let name = match self.peek() {
            Some(Tok::Ident(n)) => {
                let n = n.clone();
                self.pos += 1;
                n
            }
            _ => {
                self.anon += 1;
                format!("__anon_rec{}", self.anon)
            }
        };
        let idx = self.record_index(&name, is_union);
        if !(self.is(":") || self.is("{")) {
            return Ok(Ty::Rec(idx));
        }
        if self.unit.records[idx].complete {
            // Redefinition (several headers define the same class): parse
            // into a scratch record and keep the first.
            let scratch = self.unit.records.len();
            self.unit.records.push(Record {
                name: format!("{name}__redef"),
                is_union,
                ..Default::default()
            });
            self.record_body(scratch)?;
            return Ok(Ty::Rec(idx));
        }
        self.unit.records[idx].is_union = is_union;
        self.record_body(idx)?;
        Ok(Ty::Rec(idx))
    }

    fn record_body(&mut self, idx: usize) -> R<()> {
        let mut bases = Vec::new();
        if self.eat(":") {
            loop {
                while self.eat_kw("public")
                    || self.eat_kw("private")
                    || self.eat_kw("protected")
                    || self.eat_kw("virtual")
                {}
                let b = self.ident()?;
                let bi = *self
                    .unit
                    .record_names
                    .get(&b)
                    .ok_or_else(|| ParseError(format!("unknown base {b}")))?;
                bases.push(bi);
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.expect("{")?;
        let mut fields: Vec<(String, Ty, Option<u8>, Option<u32>)> = Vec::new();
        let mut methods = Vec::new();
        let mut has_virtual = false;
        let rec_name = self.unit.records[idx].name.clone();
        while !self.eat("}") {
            if (self.is_kw("public") || self.is_kw("private") || self.is_kw("protected"))
                && self.is_at(1, ":")
            {
                self.pos += 2;
                continue;
            }
            if self.eat(";") {
                continue;
            }
            // Constructors and destructors.
            if self.is("~") || (self.is_kw(&rec_name) && self.is_at(1, "(")) {
                self.skip_member()?;
                continue;
            }
            if self.is_kw("template") || self.is_kw("operator") {
                return self.err("templates/operators are not supported");
            }
            if self.is_kw("typedef")
                || self.is_kw("enum") && !self.is_at(2, ";") && self.is_at(1, "{")
            {
                // Nested typedef or enum.
                let s = self.specs()?;
                if s.is_typedef {
                    self.typedef_rest(s)?;
                } else {
                    self.eat(";");
                }
                continue;
            }
            let s = self.specs()?;
            let Some(base) = s.ty.clone() else {
                return self.err("member without a type");
            };
            if self.eat(";") {
                // Anonymous struct/union member, or a nested type definition.
                if let Ty::Rec(r) = base {
                    if self.unit.records[r].name.starts_with("__anon") {
                        self.anon += 1;
                        fields.push((format!("__anon{}", self.anon), base, None, s.align));
                    }
                }
                continue;
            }
            loop {
                let d = self.declarator()?;
                let ty = self.apply(base.clone(), &d.mods);
                // A typedef's alignment belongs to the typedef'd object, not
                // to a pointer to it.
                let align = d.align.or(if holds_ptr(&ty) { None } else { s.align });
                if let Ty::Func(f) = &ty {
                    if s.is_virtual && !has_virtual {
                        has_virtual = true;
                        // MWCC puts the vtable pointer where the first virtual
                        // function is declared, unless a base already has one.
                        let base_has = bases.iter().any(|&b| self.unit.records[b].has_virtual);
                        if !base_has {
                            fields.push(("__vptr".into(), Ty::Int(4, false), None, None));
                        }
                    }
                    let name = d.name.clone().unwrap_or_default();
                    while self.eat_kw("const") {}
                    if self.is("{") {
                        // Inline member function definition.
                        let params = self.param_names(&d);
                        let defaults = std::mem::take(&mut self.last_defaults);
                        self.enter_scope(Some(idx), &params, &f.params);
                        let body = self.block()?;
                        self.unit.functions.push(Function {
                            class: Some(idx),
                            name: name.clone(),
                            ty: (**f).clone(),
                            params,
                            body,
                            is_static_member: s.is_static,
                            is_inline: true,
                            defaults,
                        });
                        methods.push(Method {
                            name,
                            ty: (**f).clone(),
                            is_static: s.is_static,
                            is_virtual: s.is_virtual,
                        });
                        break;
                    }
                    if self.eat("=") {
                        // `= 0`
                        self.pos += 1;
                    }
                    if !s.is_friend {
                        methods.push(Method {
                            name,
                            ty: (**f).clone(),
                            is_static: s.is_static,
                            is_virtual: s.is_virtual,
                        });
                    }
                } else if s.is_static {
                    let name = format!("{rec_name}::{}", d.name.clone().unwrap_or_default());
                    self.unit.globals.insert(
                        name,
                        Global {
                            ty,
                            init: None,
                            is_extern: true,
                            is_static: false,
                        },
                    );
                } else {
                    let mut width = None;
                    if self.eat(":") {
                        let e = self.cond_expr()?;
                        width = Some(self.const_eval(&e)? as u8);
                    }
                    let name = d.name.clone().unwrap_or_else(|| {
                        self.anon += 1;
                        format!("__unnamed{}", self.anon)
                    });
                    fields.push((name, ty, width, align));
                }
                if self.eat(",") {
                    continue;
                }
                self.expect(";")?;
                break;
            }
        }
        let mut rec_align = None;
        while self.eat_kw("__attribute__") {
            rec_align = self.skip_attribute()?.or(rec_align);
        }
        self.layout(idx, bases, fields, rec_align)?;
        let r = &mut self.unit.records[idx];
        r.methods.extend(methods);
        r.has_virtual |= has_virtual;
        Ok(())
    }

    fn skip_member(&mut self) -> R<()> {
        let mut depth = 0;
        loop {
            match self.peek() {
                Some(Tok::Punct("(")) | Some(Tok::Punct("{")) => depth += 1,
                Some(Tok::Punct(")")) => depth -= 1,
                Some(Tok::Punct("}")) => {
                    depth -= 1;
                    if depth == 0 {
                        self.pos += 1;
                        return Ok(());
                    }
                }
                Some(Tok::Punct(";")) if depth == 0 => {
                    self.pos += 1;
                    return Ok(());
                }
                None => return self.err("unterminated member"),
                _ => {}
            }
            self.pos += 1;
        }
    }

    fn layout(
        &mut self,
        idx: usize,
        bases: Vec<usize>,
        fields: Vec<(String, Ty, Option<u8>, Option<u32>)>,
        rec_align: Option<u32>,
    ) -> R<()> {
        let is_union = self.unit.records[idx].is_union;
        let mut off = 0u32;
        let mut align = 1u32;
        let mut out_bases = Vec::new();
        let mut has_virtual = false;
        for b in bases {
            let br = &self.unit.records[b];
            if !br.complete {
                return Err(ParseError(format!("incomplete base {}", br.name)));
            }
            has_virtual |= br.has_virtual;
            // An empty base (no members, no vtable) takes no space, as
            // MWCC lays it out (`classEFC05 : classEFFECT` puts its first
            // member at +0).
            if self.unit.is_empty_record(b) {
                out_bases.push((b, off));
                continue;
            }
            let a = br.align.max(1);
            off = off.next_multiple_of(a);
            out_bases.push((b, off));
            off += br.size;
            align = align.max(a);
        }
        let mut out = Vec::new();
        let mut size = off;
        // Open bitfield unit: (offset, unit size, bits used).
        let mut unit: Option<(u32, u32, u32)> = None;
        for (name, ty, width, falign) in fields {
            let fsize = self
                .unit
                .size_of(&ty)
                .or(if matches!(ty, Ty::Array(_, None)) {
                    Some(0)
                } else {
                    None
                })
                .ok_or_else(|| ParseError(format!("size of member {name} unknown")))?;
            let a = falign.unwrap_or_else(|| self.unit.align_of(&ty)).max(1);
            align = align.max(a);
            if is_union {
                out.push(Field {
                    name,
                    ty,
                    offset: 0,
                    bits: width.map(|w| (0, w)),
                });
                size = size.max(fsize);
                continue;
            }
            if let Some(w) = width {
                // A bitfield packs on from the open unit's last bit, in a
                // unit of its own type's size, as long as it does not
                // cross that type's alignment: `uchar a:4, :4; uint b:24`
                // puts `b` in bits 8..32 of the word at +0, not at +4.
                let packed = unit.filter(|_| fsize > 0).and_then(|(uo, _, used)| {
                    let bit = uo * 8 + used;
                    let start = bit / (fsize * 8) * fsize;
                    let fits = start % a == 0 && bit + w as u32 <= (start + fsize) * 8;
                    fits.then(|| (start, fsize, bit - start * 8))
                });
                match packed {
                    Some(u) if w != 0 => {
                        unit = Some(u);
                        off = off.max(u.0 + fsize);
                    }
                    _ => {
                        let o = off.next_multiple_of(a);
                        unit = Some((o, fsize, 0));
                        off = o + fsize;
                    }
                }
                if w == 0 {
                    unit = None;
                    continue;
                }
                let (uo, us, used) = unit.unwrap();
                out.push(Field {
                    name,
                    ty,
                    offset: uo,
                    bits: Some((used as u8, w)),
                });
                unit = Some((uo, us, used + w as u32));
                size = size.max(off);
                continue;
            }
            unit = None;
            off = off.next_multiple_of(a);
            out.push(Field {
                name,
                ty,
                offset: off,
                bits: None,
            });
            // MWCC adds member sizes in 32 bits: a pad sized
            // `0x90 - 0x50 - sizeof(T)` that goes negative wraps the offset
            // back to where the next member really is.
            off = off.wrapping_add(fsize);
            size = size.max(off);
        }
        if let Some(a) = rec_align {
            align = align.max(a);
        }
        let mut size = size.next_multiple_of(align);
        // Every complete C++ object takes at least a byte, even one whose
        // only bases are empty (it still takes none as a base itself).
        if size == 0 {
            size = 1;
        }
        let r = &mut self.unit.records[idx];
        r.bases = out_bases;
        r.fields = out;
        r.size = size;
        r.align = align;
        r.complete = true;
        r.has_virtual = has_virtual;
        Ok(())
    }

    fn param_names(&self, d: &Declarator) -> Vec<String> {
        // The function modifier closest to the name holds the parameters.
        for m in d.mods.iter().rev() {
            if let Dm::Func(ps, _, _) = m {
                return ps
                    .iter()
                    .enumerate()
                    .map(|(i, p)| p.0.clone().unwrap_or_else(|| format!("_arg{i}")))
                    .collect();
            }
        }
        Vec::new()
    }

    fn declarator(&mut self) -> R<Declarator> {
        let mut ptrs = 0;
        let mut align = None;
        let mut is_ref = false;
        loop {
            if self.eat("&") {
                ptrs += 1;
                is_ref = true;
            } else if self.eat("*") {
                ptrs += 1;
            } else if self.eat_kw("const") || self.eat_kw("volatile") || self.eat_kw("__restrict") {
            } else if self.eat_kw("__attribute__") {
                align = self.skip_attribute()?.or(align);
            } else {
                break;
            }
        }
        let mut qual = None;
        let mut name = None;
        let mut inner: Vec<Dm> = Vec::new();
        let nested = self.is("(")
            && (self.is_at(1, "*")
                || self.is_at(1, "&")
                || self.is_at(1, "(")
                || matches!(self.peek_at(1), Some(Tok::Ident(s)) if !self.is_type_name(s) && !TYPE_KW.contains(&s.as_str()) && !SPEC_KW.contains(&s.as_str())));
        let memptr = self.is("(")
            && matches!(self.peek_at(1), Some(Tok::Ident(_)))
            && self.is_at(2, "::")
            && self.is_at(3, "*");
        if memptr {
            self.pos += 4;
            let d = self.declarator()?;
            self.expect(")")?;
            qual = d.qual;
            name = d.name;
            inner = d.mods;
            inner.insert(0, Dm::MemPtr);
            align = d.align.or(align);
        } else if nested {
            self.pos += 1;
            let d = self.declarator()?;
            self.expect(")")?;
            qual = d.qual;
            name = d.name;
            inner = d.mods;
            align = d.align.or(align);
        } else if self.eat_kw("operator") {
            let mut n = String::from("operator");
            while !self.is("(") || self.is_at(1, ")") && n == "operator" {
                n.push_str(&self.peek().map(|t| t.to_string()).unwrap_or_default());
                self.pos += 1;
            }
            name = Some(n);
        } else if let Some(Tok::Ident(s)) = self.peek().cloned() {
            if !TYPE_KW.contains(&s.as_str()) || s == "const" {
                self.pos += 1;
                if self.is("::") {
                    self.pos += 1;
                    qual = Some(s);
                    if self.eat("~") {
                        name = Some(format!("~{}", self.ident()?));
                    } else {
                        name = Some(self.ident()?);
                    }
                } else {
                    name = Some(s);
                }
            }
        }
        let mut suffix = Vec::new();
        loop {
            if self.eat("[") {
                if self.eat("]") {
                    suffix.push(Dm::Array(None));
                } else {
                    let e = self.expr()?;
                    let n = self.const_eval(&e)?;
                    self.expect("]")?;
                    suffix.push(Dm::Array(Some(n as u32)));
                }
            } else if self.is("(") {
                self.pos += 1;
                let (ps, v) = self.params()?;
                suffix.push(Dm::Func(ps, v, std::mem::take(&mut self.last_refs)));
                while self.eat_kw("const") {}
            } else if self.eat_kw("__attribute__") {
                align = self.skip_attribute()?.or(align);
            } else {
                break;
            }
        }
        let mut mods: Vec<Dm> = vec![Dm::Ptr; ptrs];
        mods.extend(suffix.into_iter().rev());
        mods.extend(inner);
        Ok(Declarator {
            is_ref,
            qual,
            name,
            mods,
            align,
        })
    }

    fn params(&mut self) -> R<(Vec<(Option<String>, Ty)>, bool)> {
        let mut ps = Vec::new();
        let mut defs = Vec::new();
        let mut refs = Vec::new();
        let mut variadic = false;
        if self.eat(")") {
            self.last_defaults = defs;
            self.last_refs = refs;
            return Ok((ps, false));
        }
        if self.is_kw("void") && self.is_at(1, ")") {
            self.pos += 2;
            self.last_defaults = defs;
            self.last_refs = refs;
            return Ok((ps, false));
        }
        loop {
            if self.eat("...") {
                variadic = true;
                self.expect(")")?;
                break;
            }
            let s = self.specs()?;
            let Some(base) = s.ty else {
                return self.err("parameter without type");
            };
            let d = self.declarator()?;
            let mut ty = self.apply(base, &d.mods);
            // Arrays and functions decay in parameters.
            ty = match ty {
                Ty::Array(e, _) => Ty::Ptr(e),
                Ty::Func(_) => ty.ptr(),
                t => t,
            };
            defs.push(if self.eat("=") {
                Some(self.assign_expr()?)
            } else {
                None
            });
            refs.push(d.is_ref);
            ps.push((d.name, ty));
            if self.eat(")") {
                break;
            }
            self.expect(",")?;
        }
        self.last_defaults = defs;
        self.last_refs = refs;
        Ok((ps, variadic))
    }

    fn typedef_rest(&mut self, s: Specs) -> R<()> {
        let base =
            s.ty.clone()
                .ok_or_else(|| ParseError("typedef without type".into()))?;
        loop {
            self.mode_ti = false;
            let d = self.declarator()?;
            let mut ty = self.apply(base.clone(), &d.mods);
            if self.mode_ti {
                if let Ty::Int(_, sg) = ty {
                    ty = Ty::Int(16, sg);
                }
            }
            let name = d
                .name
                .ok_or_else(|| ParseError("typedef without name".into()))?;
            let is_ptr = d.mods.iter().any(|m| matches!(m, Dm::Ptr));
            if let Some(a) = d.align.or(if is_ptr { None } else { s.align }) {
                self.typedef_align.insert(name.clone(), a);
            }
            // Layout checks: typedef char X[sizeof(T) == N];
            if name.starts_with("_DwarfLayoutCheck") || name.contains("LayoutCheck") {
                if let Ty::Array(_, Some(0)) = ty {
                    self.unit.layout_failures.push(name.clone());
                }
            }
            if let (Ty::Rec(r), true) = (&ty, true) {
                // `typedef struct {..} NAME;` names an anonymous record.
                let r = *r;
                if self.unit.records[r].name.starts_with("__anon") {
                    self.unit.records[r].name = name.clone();
                    self.unit.record_names.insert(name.clone(), r);
                }
            }
            self.unit.typedefs.insert(name, ty);
            if !self.eat(",") {
                break;
            }
        }
        self.expect(";")
    }

    fn external(&mut self) -> R<()> {
        if self.eat(";") {
            return Ok(());
        }
        if self.is_kw("extern")
            && matches!(self.peek_at(1), Some(Tok::Str(_)))
            && self.is_at(2, "{")
        {
            self.pos += 3;
            while !self.eat("}") {
                self.external()?;
            }
            return Ok(());
        }
        if self.eat_kw("template") {
            // Function templates (one in vu0.h) are skipped; a use fails later.
            self.expect("<")?;
            while !self.eat(">") {
                self.pos += 1;
            }
            let mut depth = 0;
            loop {
                match self.peek() {
                    Some(Tok::Punct("{")) => depth += 1,
                    Some(Tok::Punct("}")) => {
                        depth -= 1;
                        if depth == 0 {
                            self.pos += 1;
                            return Ok(());
                        }
                    }
                    Some(Tok::Punct(";")) if depth == 0 => {
                        self.pos += 1;
                        return Ok(());
                    }
                    None => return self.err("unterminated template"),
                    _ => {}
                }
                self.pos += 1;
            }
        }
        if self.is_kw("namespace") || self.is_kw("using") {
            return self.err("namespaces are not supported");
        }
        let s = self.specs()?;
        if s.is_typedef {
            return self.typedef_rest(s);
        }
        let base = match s.ty.clone() {
            Some(t) => t,
            None => {
                // Constructor/destructor definitions `X::X()` or implicit int.
                if matches!(self.peek(), Some(Tok::Ident(_))) && self.is_at(1, "::") {
                    let save = self.pos;
                    self.pos += 2;
                    self.eat("~");
                    if self.ident().is_ok() && self.is("(") {
                        self.pos = save;
                        return self.err("constructors are not supported");
                    }
                    self.pos = save;
                }
                INT
            }
        };
        if self.eat(";") {
            return Ok(());
        }
        loop {
            let d = self.declarator()?;
            let ty = self.apply(base.clone(), &d.mods);
            let name = d
                .name
                .clone()
                .ok_or_else(|| ParseError("declaration without a name".into()))?;
            if let Ty::Func(f) = &ty {
                if self.is("{") {
                    let class = match &d.qual {
                        Some(q) => Some(
                            *self
                                .unit
                                .record_names
                                .get(q)
                                .ok_or_else(|| ParseError(format!("unknown class {q}")))?,
                        ),
                        None => None,
                    };
                    let is_static_member = class
                        .and_then(|c| {
                            self.unit.records[c]
                                .methods
                                .iter()
                                .find(|m| m.name == name)
                                .map(|m| m.is_static)
                        })
                        .unwrap_or(false);
                    let params = self.param_names(&d);
                    let defaults = std::mem::take(&mut self.last_defaults);
                    self.enter_scope(class, &params, &f.params);
                    let body = self.block()?;
                    self.unit.functions.push(Function {
                        class,
                        name,
                        ty: (**f).clone(),
                        params,
                        body,
                        is_static_member,
                        is_inline: s.is_inline,
                        defaults,
                    });
                    return Ok(());
                }
                let defs = std::mem::take(&mut self.last_defaults);
                if defs.iter().any(Option::is_some) {
                    self.unit.proto_defaults.insert(name.clone(), defs);
                }
                self.unit.protos.insert(name, (**f).clone());
            } else {
                let full = match &d.qual {
                    Some(q) => format!("{q}::{name}"),
                    None => name,
                };
                let init = if self.eat("=") {
                    Some(self.initializer()?)
                } else {
                    None
                };
                let mut ty = ty;
                if let (Ty::Array(e, None), Some(Init::List(l))) = (&ty, &init) {
                    ty = Ty::Array(e.clone(), Some(l.len() as u32));
                }
                if let (Ty::Array(e, None), Some(Init::Expr(Expr::Str(st)))) = (&ty, &init) {
                    ty = Ty::Array(e.clone(), Some(st.len() as u32 + 1));
                }
                self.unit.globals.insert(
                    full,
                    Global {
                        ty,
                        is_extern: s.is_extern && init.is_none(),
                        is_static: s.is_static,
                        init,
                    },
                );
            }
            if self.eat(",") {
                continue;
            }
            self.expect(";")?;
            return Ok(());
        }
    }

    fn initializer(&mut self) -> R<Init> {
        if self.eat("{") {
            let mut v = Vec::new();
            while !self.eat("}") {
                v.push(self.initializer()?);
                if !self.eat(",") {
                    self.expect("}")?;
                    break;
                }
            }
            Ok(Init::List(v))
        } else {
            Ok(Init::Expr(self.assign_expr()?))
        }
    }

    // ---- statements ----

    fn block(&mut self) -> R<Vec<Stmt>> {
        self.expect("{")?;
        let mut v = Vec::new();
        while !self.eat("}") {
            if self.peek().is_none() {
                return self.err("unterminated block");
            }
            v.push(self.stmt()?);
        }
        Ok(v)
    }

    fn stmt(&mut self) -> R<Stmt> {
        if self.is("{") {
            return Ok(Stmt::Block(self.block()?));
        }
        if self.eat(";") {
            return Ok(Stmt::Empty);
        }
        if let Some(Tok::Ident(w)) = self.peek().cloned() {
            if self.is_at(1, ":")
                && !["default", "public", "private"].contains(&w.as_str())
                && !self.is_type_name(&w)
            {
                self.pos += 2;
                let s = if self.is("}") {
                    Stmt::Empty
                } else {
                    self.stmt()?
                };
                return Ok(Stmt::Label(w, Box::new(s)));
            }
            match w.as_str() {
                "if" => {
                    self.pos += 1;
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    let t = self.stmt()?;
                    let e = if self.eat_kw("else") {
                        Some(Box::new(self.stmt()?))
                    } else {
                        None
                    };
                    return Ok(Stmt::If(c, Box::new(t), e));
                }
                "while" => {
                    self.pos += 1;
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    return Ok(Stmt::While(c, Box::new(self.stmt()?)));
                }
                "do" => {
                    self.pos += 1;
                    let b = self.stmt()?;
                    if !self.eat_kw("while") {
                        return self.err("expected while");
                    }
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    self.expect(";")?;
                    return Ok(Stmt::DoWhile(Box::new(b), c));
                }
                "for" => {
                    self.pos += 1;
                    self.expect("(")?;
                    let init = if self.eat(";") {
                        None
                    } else if self.starts_decl() {
                        Some(Box::new(self.decl_stmt()?))
                    } else {
                        let e = self.expr()?;
                        self.expect(";")?;
                        Some(Box::new(Stmt::Expr(e)))
                    };
                    let c = if self.is(";") {
                        None
                    } else {
                        Some(self.expr()?)
                    };
                    self.expect(";")?;
                    let step = if self.is(")") {
                        None
                    } else {
                        Some(self.expr()?)
                    };
                    self.expect(")")?;
                    return Ok(Stmt::For(init, c, step, Box::new(self.stmt()?)));
                }
                "switch" => {
                    self.pos += 1;
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    return Ok(Stmt::Switch(c, Box::new(self.stmt()?)));
                }
                "case" => {
                    self.pos += 1;
                    let v = self.cond_expr()?;
                    let hi = if self.eat("...") {
                        self.cond_expr()?
                    } else {
                        v.clone()
                    };
                    self.expect(":")?;
                    let s = if self.is("}") {
                        Stmt::Empty
                    } else {
                        self.stmt()?
                    };
                    return Ok(Stmt::Case(v, hi, Box::new(s)));
                }
                "default" => {
                    self.pos += 1;
                    self.expect(":")?;
                    let s = if self.is("}") {
                        Stmt::Empty
                    } else {
                        self.stmt()?
                    };
                    return Ok(Stmt::Default(Box::new(s)));
                }
                "break" => {
                    self.pos += 1;
                    self.expect(";")?;
                    return Ok(Stmt::Break);
                }
                "continue" => {
                    self.pos += 1;
                    self.expect(";")?;
                    return Ok(Stmt::Continue);
                }
                "return" => {
                    self.pos += 1;
                    let e = if self.is(";") {
                        None
                    } else {
                        Some(self.expr()?)
                    };
                    self.expect(";")?;
                    return Ok(Stmt::Return(e));
                }
                "goto" => {
                    self.pos += 1;
                    let l = self.ident()?;
                    self.expect(";")?;
                    return Ok(Stmt::Goto(l));
                }
                "asm" | "__asm__" | "__asm" => {
                    self.pos += 1;
                    return self.asm_stmt();
                }
                _ => {}
            }
        }
        if self.starts_decl() {
            return self.decl_stmt();
        }
        let e = self.expr()?;
        self.expect(";")?;
        Ok(Stmt::Expr(e))
    }

    fn asm_stmt(&mut self) -> R<Stmt> {
        while self.eat_kw("volatile") || self.eat_kw("__volatile__") {}
        self.expect("(")?;
        let mut template = String::new();
        while let Some(Tok::Str(s)) = self.peek().cloned() {
            template.push_str(&String::from_utf8_lossy(&s));
            self.pos += 1;
        }
        let mut outputs = Vec::new();
        let mut inputs = Vec::new();
        let mut clobbers = Vec::new();
        for sec in 0..3 {
            if !self.eat(":") {
                break;
            }
            while let Some(Tok::Str(c)) = self.peek().cloned() {
                self.pos += 1;
                let c = String::from_utf8_lossy(&c).to_string();
                if sec == 2 {
                    clobbers.push(c);
                } else {
                    self.expect("(")?;
                    let e = self.expr()?;
                    self.expect(")")?;
                    if sec == 0 {
                        outputs.push((c, e));
                    } else {
                        inputs.push((c, e));
                    }
                }
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.expect(")")?;
        self.expect(";")?;
        Ok(Stmt::Asm(AsmStmt {
            template,
            outputs,
            inputs,
            clobbers,
        }))
    }

    /// Starts a function body: its parameters are the first names in scope.
    fn enter_scope(&mut self, class: Option<usize>, names: &[String], tys: &[Ty]) {
        self.scope_class = class;
        self.scope_tys = names.iter().cloned().zip(tys.iter().cloned()).collect();
    }

    /// The type of `e` for `__typeof__(e)`: names in the function's scope,
    /// members, globals, and the usual arithmetic conversions.
    fn typeof_expr(&self, e: &Expr) -> R<Ty> {
        let u = &self.unit;
        let field = |rec: usize, n: &str| -> R<Ty> {
            u.find_field(rec, n)
                .map(|(f, _, _)| f.ty)
                .ok_or_else(|| ParseError(format!("__typeof__: no member {n}")))
        };
        let promote = |t: Ty| match t {
            Ty::Int(s, sg) if s < 4 => {
                let _ = sg;
                INT
            }
            Ty::Bool => INT,
            t => t,
        };
        Ok(match e {
            Expr::Int(_, t) => t.clone(),
            Expr::Float(..) => Ty::Float,
            Expr::Ident(n) => {
                if let Some(t) = self.scope_tys.get(n) {
                    t.clone()
                } else if let Some(f) = self.scope_class.and_then(|c| u.find_field(c, n)) {
                    f.0.ty
                } else if let Some(g) = u.globals.get(n) {
                    g.ty.clone()
                } else {
                    return Err(ParseError(format!("__typeof__: unknown name {n}")));
                }
            }
            Expr::Cast(t, _) => t.clone(),
            Expr::Unary("*", a) | Expr::Index(a, _) => match self.typeof_expr(a)? {
                Ty::Ptr(t) => *t,
                Ty::Array(t, _) => *t,
                t => return Err(ParseError(format!("__typeof__: dereference of {t:?}"))),
            },
            Expr::Unary("&", a) => Ty::Ptr(Box::new(self.typeof_expr(a)?)),
            Expr::Unary("!", _) => INT,
            Expr::Unary(_, a) => promote(self.typeof_expr(a)?),
            Expr::Postfix(_, a) => self.typeof_expr(a)?,
            Expr::Member(b, n, arrow) => {
                let bt = self.typeof_expr(b)?;
                let bt = match (bt, arrow) {
                    (Ty::Ptr(t), true) => *t,
                    (t, false) => t,
                    (t, true) => {
                        return Err(ParseError(format!("__typeof__: -> on {t:?}")));
                    }
                };
                match bt {
                    Ty::Rec(r) => field(r, n)?,
                    t => return Err(ParseError(format!("__typeof__: member of {t:?}"))),
                }
            }
            Expr::Binary(op, a, b) => match *op {
                "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||" => INT,
                "<<" | ">>" => promote(self.typeof_expr(a)?),
                _ => {
                    let (ta, tb) = (promote(self.typeof_expr(a)?), promote(self.typeof_expr(b)?));
                    match (&ta, &tb) {
                        (Ty::Ptr(_), _) | (Ty::Array(..), _)
                            if *op != "-" || !matches!(tb, Ty::Ptr(_)) =>
                        {
                            ta
                        }
                        (_, Ty::Ptr(_)) if *op == "+" => tb,
                        (Ty::Ptr(_), Ty::Ptr(_)) => INT,
                        (Ty::Double, _) | (_, Ty::Double) => Ty::Double,
                        (Ty::Float, _) | (_, Ty::Float) => Ty::Float,
                        (Ty::Int(sa, ga), Ty::Int(sb, gb)) => {
                            let size = (*sa).max(*sb);
                            let signed = if sa == sb {
                                *ga && *gb
                            } else if sa > sb {
                                *ga
                            } else {
                                *gb
                            };
                            Ty::Int(size, signed)
                        }
                        _ => return Err(ParseError(format!("__typeof__: {op} of {ta:?}, {tb:?}"))),
                    }
                }
            },
            Expr::Assign(_, a, _) => self.typeof_expr(a)?,
            Expr::Cond(_, a, _) => self.typeof_expr(a)?,
            Expr::Comma(_, b) => self.typeof_expr(b)?,
            Expr::SizeofTy(_) | Expr::SizeofExpr(_) => Ty::Int(4, false),
            other => return Err(ParseError(format!("__typeof__ of {other:?}"))),
        })
    }

    fn decl_stmt(&mut self) -> R<Stmt> {
        let s = self.specs()?;
        if s.is_typedef {
            self.typedef_rest(s)?;
            return Ok(Stmt::Empty);
        }
        let base =
            s.ty.clone()
                .ok_or_else(|| ParseError("declaration without type".into()))?;
        let mut v = Vec::new();
        if self.eat(";") {
            return Ok(Stmt::Empty);
        }
        loop {
            let d = self.declarator()?;
            let mut ty = self.apply(base.clone(), &d.mods);
            let name = d
                .name
                .ok_or_else(|| ParseError("local without name".into()))?;
            if let Ty::Func(f) = &ty {
                self.unit.protos.insert(name, (**f).clone());
            } else {
                let init = if self.eat("=") {
                    Some(self.initializer()?)
                } else {
                    None
                };
                if let (Ty::Array(e, None), Some(Init::List(l))) = (&ty, &init) {
                    ty = Ty::Array(e.clone(), Some(l.len() as u32));
                }
                if s.is_extern {
                    self.unit.globals.insert(
                        name,
                        Global {
                            ty,
                            init: None,
                            is_extern: true,
                            is_static: false,
                        },
                    );
                } else {
                    self.scope_tys.insert(name.clone(), ty.clone());
                    let align = d.align.or(if holds_ptr(&ty) { None } else { s.align });
                    v.push(VarDecl {
                        name,
                        ty,
                        init,
                        is_static: s.is_static,
                        align,
                    });
                }
            }
            if !self.eat(",") {
                break;
            }
        }
        self.expect(";")?;
        Ok(Stmt::Decl(v))
    }

    // ---- expressions ----

    pub fn expr(&mut self) -> R<Expr> {
        let mut e = self.assign_expr()?;
        while self.eat(",") {
            let r = self.assign_expr()?;
            e = Expr::Comma(Box::new(e), Box::new(r));
        }
        Ok(e)
    }

    fn assign_expr(&mut self) -> R<Expr> {
        let lhs = self.cond_expr()?;
        for op in [
            "=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=",
        ] {
            if self.is(op) {
                self.pos += 1;
                let rhs = self.assign_expr()?;
                let op: &'static str = match op {
                    "=" => "=",
                    "+=" => "+",
                    "-=" => "-",
                    "*=" => "*",
                    "/=" => "/",
                    "%=" => "%",
                    "&=" => "&",
                    "|=" => "|",
                    "^=" => "^",
                    "<<=" => "<<",
                    _ => ">>",
                };
                return Ok(Expr::Assign(op, Box::new(lhs), Box::new(rhs)));
            }
        }
        Ok(lhs)
    }

    fn cond_expr(&mut self) -> R<Expr> {
        let c = self.bin_expr(1)?;
        if self.eat("?") {
            let a = self.expr()?;
            self.expect(":")?;
            let b = self.cond_expr()?;
            return Ok(Expr::Cond(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(c)
    }

    fn bin_expr(&mut self, min: u8) -> R<Expr> {
        const OPS: &[(&str, u8)] = &[
            ("||", 1),
            ("&&", 2),
            ("|", 3),
            ("^", 4),
            ("&", 5),
            ("==", 6),
            ("!=", 6),
            ("<", 7),
            (">", 7),
            ("<=", 7),
            (">=", 7),
            ("<<", 8),
            (">>", 8),
            ("+", 9),
            ("-", 9),
            ("*", 10),
            ("/", 10),
            ("%", 10),
            ("->*", 11),
            (".*", 11),
        ];
        let mut lhs = self.unary()?;
        while let Some(Tok::Punct(p)) = self.peek() {
            let Some(&(op, prec)) = OPS.iter().find(|(o, _)| o == p) else {
                break;
            };
            if prec < min {
                break;
            }
            self.pos += 1;
            let rhs = self.bin_expr(prec + 1)?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn starts_type_name(&self) -> bool {
        match self.peek() {
            Some(Tok::Ident(s)) => {
                (TYPE_KW.contains(&s.as_str()) && s != "const" || s == "const")
                    || (self.is_type_name(s) && !self.is_at(1, "::"))
            }
            _ => false,
        }
    }

    fn type_name(&mut self) -> R<Ty> {
        let s = self.specs()?;
        let base = s.ty.ok_or_else(|| ParseError("expected a type".into()))?;
        let d = self.declarator()?;
        Ok(self.apply(base, &d.mods))
    }

    fn unary(&mut self) -> R<Expr> {
        if let Some(Tok::Punct(p)) = self.peek().cloned() {
            match p {
                "(" => {
                    let save = self.pos;
                    self.pos += 1;
                    if self.starts_type_name() {
                        let t = self.type_name()?;
                        if self.eat(")") {
                            if self.is("{") {
                                return self.err("compound literals are not supported");
                            }
                            let e = self.unary()?;
                            return Ok(Expr::Cast(t, Box::new(e)));
                        }
                    }
                    self.pos = save;
                }
                "-" | "+" | "!" | "~" | "*" | "&" => {
                    self.pos += 1;
                    let e = self.unary()?;
                    return Ok(Expr::Unary(p, Box::new(e)));
                }
                "++" | "--" => {
                    self.pos += 1;
                    let e = self.unary()?;
                    return Ok(Expr::Unary(p, Box::new(e)));
                }
                _ => {}
            }
        }
        if self.eat_kw("sizeof") {
            if self.is("(") {
                let save = self.pos;
                self.pos += 1;
                if self.starts_type_name() {
                    let t = self.type_name()?;
                    self.expect(")")?;
                    return Ok(Expr::SizeofTy(t));
                }
                self.pos = save;
            }
            let e = self.unary()?;
            return Ok(Expr::SizeofExpr(Box::new(e)));
        }
        for kw in ["reinterpret_cast", "static_cast", "const_cast"] {
            if self.eat_kw(kw) {
                self.expect("<")?;
                // Parse the type without consuming '>' as an operator.
                let t = self.type_name()?;
                self.expect(">")?;
                self.expect("(")?;
                let e = self.expr()?;
                self.expect(")")?;
                return Ok(Expr::Cast(t, Box::new(e)));
            }
        }
        if self.is_kw("new") {
            // Only placement new: `new (place) T` or `new (place) T()`.
            self.pos += 1;
            if !self.is("(") {
                return self.err("new without a placement is not supported");
            }
            self.expect("(")?;
            let place = self.expr()?;
            self.expect(")")?;
            let t = self.type_name()?;
            if self.is("(") && self.is_at(1, ")") {
                self.pos += 2;
            }
            return Ok(Expr::New(Box::new(place), t));
        }
        if self.is_kw("delete") {
            return self.err("delete is not supported");
        }
        let e = self.primary()?;
        self.postfix(e)
    }

    fn postfix(&mut self, mut e: Expr) -> R<Expr> {
        loop {
            if self.eat("[") {
                let i = self.expr()?;
                self.expect("]")?;
                e = Expr::Index(Box::new(e), Box::new(i));
            } else if self.eat("(") {
                let mut args = Vec::new();
                if !self.eat(")") {
                    loop {
                        args.push(self.assign_expr()?);
                        if self.eat(")") {
                            break;
                        }
                        self.expect(",")?;
                    }
                }
                e = Expr::Call(Box::new(e), args);
            } else if self.eat(".") {
                let n = self.member_name()?;
                e = Expr::Member(Box::new(e), n, false);
            } else if self.eat("->") {
                let n = self.member_name()?;
                e = Expr::Member(Box::new(e), n, true);
            } else if self.eat("++") {
                e = Expr::Postfix("++", Box::new(e));
            } else if self.eat("--") {
                e = Expr::Postfix("--", Box::new(e));
            } else {
                return Ok(e);
            }
        }
    }

    fn member_name(&mut self) -> R<String> {
        let mut n = self.ident()?;
        // `p->Base::member`
        let mut qualified = false;
        while self.eat("::") {
            n = self.ident()?;
            qualified = true;
        }
        // `p->Base::method(..)` names the method statically: it is a direct
        // call, never through the vtable. Marked for the emitter.
        if qualified && self.is("(") {
            n.insert_str(0, QUALIFIED);
        }
        Ok(n)
    }

    fn primary(&mut self) -> R<Expr> {
        match self.peek().cloned() {
            Some(Tok::Int(v, u, l, radix)) => {
                self.pos += 1;
                let ty = if l > 0 {
                    Ty::Int(8, !(u || (radix && v > i64::MAX as u64)))
                } else if u {
                    if v <= u32::MAX as u64 {
                        UINT
                    } else {
                        Ty::Int(8, false)
                    }
                } else if v <= i32::MAX as u64 {
                    INT
                } else if radix && v <= u32::MAX as u64 {
                    UINT
                } else {
                    Ty::Int(8, true)
                };
                Ok(Expr::Int(v, ty))
            }
            Some(Tok::Float(s, fsuf)) => {
                self.pos += 1;
                let bits = if fsuf {
                    s.parse::<f32>()
                        .map_err(|e| ParseError(format!("float {s}: {e}")))?
                        .to_bits()
                } else {
                    (s.parse::<f64>()
                        .map_err(|e| ParseError(format!("float {s}: {e}")))?
                        as f32)
                        .to_bits()
                };
                Ok(Expr::Float(bits, s, !fsuf))
            }
            Some(Tok::Char(c)) => {
                self.pos += 1;
                Ok(Expr::Int(c as u64, INT))
            }
            Some(Tok::Str(s)) => {
                self.pos += 1;
                Ok(Expr::Str(s))
            }
            Some(Tok::Punct("(")) => {
                self.pos += 1;
                let e = self.expr()?;
                self.expect(")")?;
                Ok(e)
            }
            Some(Tok::Punct("::")) => {
                self.pos += 1;
                Ok(Expr::Ident(self.ident()?))
            }
            Some(Tok::Ident(s)) => {
                self.pos += 1;
                match s.as_str() {
                    "this" => return Ok(Expr::This),
                    "true" => return Ok(Expr::Int(1, Ty::Bool)),
                    "false" => return Ok(Expr::Int(0, Ty::Bool)),
                    _ => {}
                }
                if self.is("::") {
                    self.pos += 1;
                    let n = self.ident()?;
                    return Ok(Expr::Scoped(s, n));
                }
                // Functional cast `int(x)`.
                if TYPE_KW.contains(&s.as_str()) && self.is("(") {
                    self.pos -= 1;
                    let t = self.type_name()?;
                    self.expect("(")?;
                    let e = self.expr()?;
                    self.expect(")")?;
                    return Ok(Expr::Cast(t, Box::new(e)));
                }
                if let Some(v) = self.unit.enums.get(&s) {
                    return Ok(Expr::Int(*v as u64, INT));
                }
                Ok(Expr::Ident(s))
            }
            _ => self.err("expected an expression"),
        }
    }

    pub fn const_eval(&self, e: &Expr) -> R<i64> {
        Ok(match e {
            Expr::Int(v, _) => *v as i64,
            Expr::Unary("-", a) => self.const_eval(a)?.wrapping_neg(),
            Expr::Unary("~", a) => !self.const_eval(a)?,
            Expr::Unary("!", a) => (self.const_eval(a)? == 0) as i64,
            Expr::Unary("+", a) => self.const_eval(a)?,
            Expr::Cast(_, a) => self.const_eval(a)?,
            Expr::SizeofTy(t) => self
                .unit
                .size_of(t)
                .ok_or_else(|| ParseError("sizeof incomplete type".into()))?
                as i64,
            Expr::SizeofExpr(_) => {
                return Err(ParseError("sizeof expression in a constant".into()))
            }
            Expr::Ident(n) => *self
                .unit
                .enums
                .get(n)
                .ok_or_else(|| ParseError(format!("not a constant: {n}")))?,
            Expr::Cond(c, a, b) => {
                if self.const_eval(c)? != 0 {
                    self.const_eval(a)?
                } else {
                    self.const_eval(b)?
                }
            }
            Expr::Binary(op, a, b) => {
                let (a, b) = (self.const_eval(a)?, self.const_eval(b)?);
                match *op {
                    "+" => a.wrapping_add(b),
                    "-" => a.wrapping_sub(b),
                    "*" => a.wrapping_mul(b),
                    "/" if b != 0 => a / b,
                    "%" if b != 0 => a % b,
                    "<<" => a << b,
                    ">>" => a >> b,
                    "&" => a & b,
                    "|" => a | b,
                    "^" => a ^ b,
                    "==" => (a == b) as i64,
                    "!=" => (a != b) as i64,
                    "<" => (a < b) as i64,
                    ">" => (a > b) as i64,
                    "<=" => (a <= b) as i64,
                    ">=" => (a >= b) as i64,
                    "&&" => (a != 0 && b != 0) as i64,
                    "||" => (a != 0 || b != 0) as i64,
                    _ => return Err(ParseError(format!("bad constant operator {op}"))),
                }
            }
            _ => return Err(ParseError(format!("not a constant expression: {e:?}"))),
        })
    }
}

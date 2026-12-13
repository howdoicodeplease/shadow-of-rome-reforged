//! Syntax tree and C types.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Void,
    Bool,
    /// Size in bytes (1, 2, 4, 8, 16) and signedness.
    Int(u8, bool),
    Float,
    /// `double`. The game's leaf code only uses it in constant expressions.
    Double,
    Ptr(Box<Ty>),
    Array(Box<Ty>, Option<u32>),
    Func(Box<FnTy>),
    /// A record (struct, class, union) by index into [`Unit::records`].
    Rec(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FnTy {
    pub ret: Ty,
    pub params: Vec<Ty>,
    pub variadic: bool,
    /// Which parameters are C++ references (passed as pointers).
    pub refs: Vec<bool>,
}

pub const INT: Ty = Ty::Int(4, true);
pub const UINT: Ty = Ty::Int(4, false);

impl Ty {
    pub fn ptr(self) -> Ty {
        Ty::Ptr(Box::new(self))
    }
    pub fn is_int(&self) -> bool {
        matches!(self, Ty::Int(..) | Ty::Bool)
    }
    pub fn is_float(&self) -> bool {
        matches!(self, Ty::Float | Ty::Double)
    }
    pub fn is_arith(&self) -> bool {
        self.is_int() || self.is_float()
    }
    pub fn is_ptr(&self) -> bool {
        matches!(self, Ty::Ptr(_))
    }
    pub fn is_scalar(&self) -> bool {
        self.is_arith() || self.is_ptr()
    }
    pub fn pointee(&self) -> Option<&Ty> {
        match self {
            Ty::Ptr(t) | Ty::Array(t, _) => Some(t),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub ty: Ty,
    pub offset: u32,
    /// Bit position and width for a bitfield.
    pub bits: Option<(u8, u8)>,
}

#[derive(Clone, Debug)]
pub struct Method {
    pub name: String,
    pub ty: FnTy,
    pub is_static: bool,
    pub is_virtual: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Record {
    pub name: String,
    pub is_union: bool,
    pub bases: Vec<(usize, u32)>,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>,
    pub size: u32,
    pub align: u32,
    pub complete: bool,
    pub has_virtual: bool,
}

#[derive(Clone, Debug)]
pub enum Expr {
    Int(u64, Ty),
    /// f32 bits, source text.
    Float(u32, String, bool),
    Str(Vec<u8>),
    Ident(String),
    This,
    Unary(&'static str, Box<Expr>),
    Postfix(&'static str, Box<Expr>),
    Binary(&'static str, Box<Expr>, Box<Expr>),
    Assign(&'static str, Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    Cast(Ty, Box<Expr>),
    SizeofTy(Ty),
    SizeofExpr(Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    /// Base, member name, through a pointer (`->`).
    Member(Box<Expr>, String, bool),
    Comma(Box<Expr>, Box<Expr>),
    /// `Class::name` used as a value (a static member or method).
    Scoped(String, String),
    /// Placement `new (place) T`: the place, and the constructed type.
    New(Box<Expr>, Ty),
}

#[derive(Clone, Debug)]
pub enum Init {
    Expr(Expr),
    List(Vec<Init>),
}

#[derive(Clone, Debug)]
pub struct VarDecl {
    pub name: String,
    pub ty: Ty,
    pub init: Option<Init>,
    pub is_static: bool,
    /// Explicit alignment (`__attribute__((aligned(N)))` on the declaration
    /// or its typedef, e.g. `sceVu0FVECTOR`).
    pub align: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct AsmStmt {
    pub template: String,
    pub outputs: Vec<(String, Expr)>,
    pub inputs: Vec<(String, Expr)>,
    pub clobbers: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Expr(Expr),
    Decl(Vec<VarDecl>),
    Block(Vec<Stmt>),
    If(Expr, Box<Stmt>, Option<Box<Stmt>>),
    While(Expr, Box<Stmt>),
    DoWhile(Box<Stmt>, Expr),
    For(Option<Box<Stmt>>, Option<Expr>, Option<Expr>, Box<Stmt>),
    Switch(Expr, Box<Stmt>),
    Case(Expr, Expr, Box<Stmt>),
    Default(Box<Stmt>),
    Break,
    Continue,
    Return(Option<Expr>),
    Goto(String),
    Label(String, Box<Stmt>),
    Asm(AsmStmt),
    Empty,
}

#[derive(Clone, Debug)]
pub struct Function {
    /// Owning class for a member function.
    pub class: Option<usize>,
    pub name: String,
    pub ty: FnTy,
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
    pub is_static_member: bool,
    pub is_inline: bool,
    /// Default arguments, one per parameter (`None` where there is none).
    pub defaults: Vec<Option<Expr>>,
}

#[derive(Clone, Debug)]
pub struct Global {
    pub ty: Ty,
    pub init: Option<Init>,
    pub is_extern: bool,
    pub is_static: bool,
}

#[derive(Default, Debug)]
pub struct Unit {
    pub records: Vec<Record>,
    pub record_names: BTreeMap<String, usize>,
    pub typedefs: BTreeMap<String, Ty>,
    pub enums: BTreeMap<String, i64>,
    pub globals: BTreeMap<String, Global>,
    pub functions: Vec<Function>,
    /// Function declarations without a body (prototype by name).
    pub protos: BTreeMap<String, FnTy>,
    /// Default arguments of declared functions, by name.
    pub proto_defaults: BTreeMap<String, Vec<Option<Expr>>>,
    /// Layout checks (`typedef char _Check[sizeof(T) == N]`) that failed.
    pub layout_failures: Vec<String>,
}

impl Unit {
    /// True for a complete record with no data members, no vtable and only
    /// empty bases: as a base it takes no space.
    pub fn is_empty_record(&self, r: usize) -> bool {
        let rec = &self.records[r];
        rec.complete
            && !rec.is_union
            && rec.fields.is_empty()
            && !rec.has_virtual
            && rec.bases.iter().all(|&(b, _)| self.is_empty_record(b))
    }

    pub fn size_of(&self, t: &Ty) -> Option<u32> {
        Some(match t {
            Ty::Void => 1,
            Ty::Bool => 1,
            Ty::Int(s, _) => *s as u32,
            Ty::Float => 4,
            Ty::Double => 8,
            Ty::Ptr(_) => 4,
            Ty::Array(e, n) => self.size_of(e)? * (*n)?,
            Ty::Func(_) => return None,
            Ty::Rec(i) => {
                let r = &self.records[*i];
                if !r.complete {
                    return None;
                }
                r.size
            }
        })
    }

    pub fn align_of(&self, t: &Ty) -> u32 {
        match t {
            Ty::Array(e, _) => self.align_of(e),
            Ty::Rec(i) => self.records[*i].align.max(1),
            Ty::Double => 8,
            Ty::Int(s, _) => *s as u32,
            _ => self.size_of(t).unwrap_or(1).max(1),
        }
    }

    /// Finds a member through the base-class chain: (field, offset from
    /// the start of `rec`, the record that declares it).
    pub fn find_field(&self, rec: usize, name: &str) -> Option<(Field, u32, usize)> {
        let r = &self.records[rec];
        if let Some(f) = r.fields.iter().find(|f| f.name == name) {
            return Some((f.clone(), f.offset, rec));
        }
        for &(b, off) in &r.bases {
            if let Some((f, o, d)) = self.find_field(b, name) {
                return Some((f, o + off, d));
            }
        }
        // Anonymous members (flattened unions/structs).
        for f in &r.fields {
            if f.name.starts_with("__anon") {
                if let Ty::Rec(sub) = f.ty {
                    if let Some((g, o, d)) = self.find_field(sub, name) {
                        return Some((g, o + f.offset, d));
                    }
                }
            }
        }
        None
    }

    /// Virtual methods in vtable order: a base's first, then the ones a
    /// derived class adds (an override keeps its base's slot).
    fn virtuals(&self, rec: usize) -> Vec<String> {
        let r = &self.records[rec];
        let mut v = match r.bases.first() {
            Some(&(b, _)) => self.virtuals(b),
            None => Vec::new(),
        };
        for m in &r.methods {
            if m.is_virtual && !v.contains(&m.name) {
                v.push(m.name.clone());
            }
        }
        v
    }

    /// Offset of the vtable pointer in `rec`: the `__vptr` slot the layout
    /// put where the first virtual function is declared.
    pub fn vptr_offset(&self, rec: usize) -> Option<u32> {
        let r = &self.records[rec];
        if let Some(f) = r.fields.iter().find(|f| f.name == "__vptr") {
            return Some(f.offset);
        }
        let &(b, off) = r.bases.first()?;
        Some(off + self.vptr_offset(b)?)
    }

    /// `(vptr offset, vtable byte offset)` of a virtual method: entries are
    /// 4 bytes after an 8-byte header.
    pub fn vslot(&self, rec: usize, name: &str) -> Option<(u32, u32)> {
        let i = self.virtuals(rec).iter().position(|n| n == name)? as u32;
        Some((self.vptr_offset(rec)?, 8 + 4 * i))
    }

    /// Like [`Unit::find_method`], but among overloads prefers the one with
    /// `nargs` parameters (searching the class, then its bases).
    pub fn find_method_n(&self, rec: usize, name: &str, nargs: usize) -> Option<(Method, usize)> {
        fn walk(u: &Unit, rec: usize, name: &str, nargs: usize) -> Option<(Method, usize)> {
            let r = &u.records[rec];
            if let Some(m) = r
                .methods
                .iter()
                .find(|m| m.name == name && m.ty.params.len() == nargs)
            {
                return Some((m.clone(), rec));
            }
            r.bases.iter().find_map(|&(b, _)| walk(u, b, name, nargs))
        }
        walk(self, rec, name, nargs).or_else(|| self.find_method(rec, name))
    }

    pub fn find_method(&self, rec: usize, name: &str) -> Option<(Method, usize)> {
        let r = &self.records[rec];
        if let Some(m) = r.methods.iter().find(|m| m.name == name) {
            return Some((m.clone(), rec));
        }
        for &(b, _) in &r.bases {
            if let Some(x) = self.find_method(b, name) {
                return Some(x);
            }
        }
        None
    }

    pub fn ty_name(&self, t: &Ty) -> String {
        match t {
            Ty::Void => "void".into(),
            Ty::Bool => "bool".into(),
            Ty::Int(s, sg) => format!("{}{}", if *sg { "i" } else { "u" }, *s as u32 * 8),
            Ty::Float => "float".into(),
            Ty::Double => "double".into(),
            Ty::Ptr(p) => format!("*{}", self.ty_name(p)),
            Ty::Array(e, n) => format!(
                "[{}; {}]",
                self.ty_name(e),
                n.map(|n| n.to_string()).unwrap_or_default()
            ),
            Ty::Func(_) => "fn".into(),
            Ty::Rec(i) => self.records[*i].name.clone(),
        }
    }
}

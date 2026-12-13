//! Rust code generation for one decomp function and the inline helpers it
//! uses.

use crate::ast::*;
use crate::cprint;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

/// Field offsets of the generated `sor-types` structs: type -> field -> offset.
#[derive(Default)]
pub struct SorTypes {
    pub fields: HashMap<String, HashMap<String, u32>>,
}

impl SorTypes {
    /// Reads `pub struct NAME {` / `/// `+0x..` `name`` / `pub name:` lines
    /// of the generated sources.
    pub fn load(dir: &std::path::Path) -> SorTypes {
        let mut st = SorTypes::default();
        let Ok(rd) = std::fs::read_dir(dir) else {
            return st;
        };
        for e in rd.flatten() {
            let Ok(text) = std::fs::read_to_string(e.path()) else {
                continue;
            };
            let mut cur: Option<String> = None;
            let mut pending: Option<u32> = None;
            for line in text.lines() {
                let l = line.trim();
                if let Some(rest) = l.strip_prefix("pub struct ") {
                    cur = rest.split([' ', '{', '(']).next().map(str::to_string);
                    pending = None;
                    continue;
                }
                if l == "}" {
                    cur = None;
                    continue;
                }
                let Some(c) = &cur else { continue };
                if let Some(rest) = l.strip_prefix("/// `+0x") {
                    pending = rest
                        .split('`')
                        .next()
                        .and_then(|h| u32::from_str_radix(h, 16).ok());
                    continue;
                }
                if let Some(rest) = l.strip_prefix("pub ") {
                    if let (Some(off), Some((name, _))) = (pending.take(), rest.split_once(':')) {
                        st.fields
                            .entry(c.clone())
                            .or_default()
                            .insert(name.trim().to_string(), off);
                    }
                }
            }
        }
        st
    }
}

thread_local! {
    /// Integer and float argument counts of every retail function, from the
    /// decomp's `signatures.tsv` (see [`set_callee_sigs`]).
    static CALLEE_SIGS: std::cell::RefCell<BTreeMap<u32, (usize, usize)>> =
        const { std::cell::RefCell::new(BTreeMap::new()) };
}

/// Sets the retail argument counts used for tail calls (see
/// [`parse_callee_sigs`]). Empty by default.
pub fn set_callee_sigs(m: BTreeMap<u32, (usize, usize)>) {
    CALLEE_SIGS.with(|c| *c.borrow_mut() = m);
}

/// `signatures.tsv` rows (`0xaddr<TAB>ret<TAB>arg,arg,..`) as integer and
/// float argument counts.
pub fn parse_callee_sigs(text: &str) -> BTreeMap<u32, (usize, usize)> {
    let mut m = BTreeMap::new();
    for line in text.lines() {
        let mut cols = line.split('\t');
        let (Some(a), Some(_), args) = (cols.next(), cols.next(), cols.next().unwrap_or("")) else {
            continue;
        };
        let Ok(a) = u32::from_str_radix(a.trim_start_matches("0x"), 16) else {
            continue;
        };
        let kinds: Vec<&str> = args
            .split(',')
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .collect();
        let nf = kinds.iter().filter(|&&k| k == "float").count();
        m.insert(a, (kinds.len() - nf, nf));
    }
    m
}

/// Keys in [`Env::syms`] for the build's `--data` and `--rodata` addresses.
pub const DATA_SYM: &str = "@data";
pub const RODATA_SYM: &str = "@rodata";

pub struct Env<'a> {
    pub unit: &'a Unit,
    /// Guest addresses of external symbols (the build's `--defsym` list).
    pub syms: &'a BTreeMap<String, u32>,
    pub types: &'a SorTypes,
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub kind: &'static str,
    pub value: String,
    pub context: String,
}

#[derive(Clone)]
pub struct V {
    code: String,
    ty: Ty,
    /// Constant integer value, for folding.
    ilit: Option<i128>,
    /// Constant float bits, for folding.
    flit: Option<u32>,
    /// Constant `double` bits, for folding.
    dlit: Option<u64>,
}

fn v(code: impl Into<String>, ty: Ty) -> V {
    V {
        code: code.into(),
        ty,
        ilit: None,
        flit: None,
        dlit: None,
    }
}

#[derive(Clone)]
enum L {
    Var(String, Ty),
    Mem(String, Ty, Option<(u8, u8)>),
}

#[derive(Clone)]
enum Local {
    Var(String, Ty),
    Frame(u32, Ty),
    /// A `static` local with an initializer: lives in the unit's `.data`
    /// (placed by the build's `--data` address), at this guest address.
    Static(u32, Ty),
}

struct LoopCtx {
    brk: String,
    cont: Option<String>,
}

pub type E<T> = Result<T, String>;

/// A helper (inline function of the same unit) the generated code calls.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HelperKey {
    pub class: Option<usize>,
    pub name: String,
    /// Parameter count, which tells overloads apart.
    pub arity: usize,
}

pub fn rust_ty(t: &Ty) -> E<&'static str> {
    Ok(match t {
        Ty::Bool => "bool",
        Ty::Int(1, true) => "i8",
        Ty::Int(1, false) => "u8",
        Ty::Int(2, true) => "i16",
        Ty::Int(2, false) => "u16",
        Ty::Int(4, true) => "i32",
        Ty::Int(4, false) => "u32",
        Ty::Int(8, true) => "i64",
        Ty::Int(8, false) => "u64",
        Ty::Int(16, true) => "i128",
        Ty::Int(16, false) => "u128",
        Ty::Float => "Ps2F32",
        // Raw IEEE-754 bits: the EE keeps a double in one 64-bit GPR.
        Ty::Double => "u64",
        Ty::Ptr(_) | Ty::Func(_) => "u32",
        Ty::Void => "()",
        other => return Err(format!("no Rust value type for {other:?}")),
    })
}

const RUST_KW: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
    "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen", "m", "g", "fp",
];

pub fn rust_ident(s: &str) -> String {
    if RUST_KW.contains(&s) {
        format!("{s}_")
    } else {
        s.to_string()
    }
}

fn hex(v: u32) -> String {
    if v < 10 {
        v.to_string()
    } else {
        format!("{v:#x}")
    }
}

fn int_lit(val: i128, t: &Ty) -> String {
    let rt = rust_ty(t).unwrap_or("i32");
    match t {
        Ty::Bool => (val != 0).to_string(),
        Ty::Int(size, signed) => {
            let bits = *size as u32 * 8;
            let masked = if bits == 128 {
                val as u128
            } else {
                (val as u128) & ((1u128 << bits) - 1)
            };
            if *signed {
                let sv = if bits == 128 {
                    masked as i128
                } else {
                    ((masked << (128 - bits)) as i128) >> (128 - bits)
                };
                if sv < 0 {
                    format!("({sv}{rt})")
                } else if sv > 255 {
                    format!("{sv:#x}{rt}")
                } else {
                    format!("{sv}{rt}")
                }
            } else if masked > 255 {
                format!("{masked:#x}{rt}")
            } else {
                format!("{masked}{rt}")
            }
        }
        _ => format!("{val}"),
    }
}

/// MWCC's "call through a pointer to member function" helper.
const PTMF_SCALL: u32 = 0x100390;

fn double_lit(bits: u64) -> String {
    let f = f64::from_bits(bits);
    format!("{bits:#018x}u64 /* {f:?} */")
}

fn parse_double(text: &str) -> E<f64> {
    text.trim_end_matches(['l', 'L'])
        .parse::<f64>()
        .map_err(|e| format!("double literal {text}: {e}"))
}

/// How many real calls an expression's code makes. In double arithmetic
/// MWCC evaluates the operand with more calls first and otherwise goes left
/// to right; the soft-double helpers (`fptodp`, `dpadd`, ...) do not count,
/// but `_d_utod` does (it is an ordinary function to the compiler), and
/// inline helpers (ported as Rust functions taking `m`) do not. Checked
/// against `density_check_init`, `weapon_throw_spd_calc2` and `Num_print`.
fn call_weight(code: &str) -> usize {
    ["m.call(", "m.call_through(", "m.utodp("]
        .iter()
        .map(|p| code.matches(p).count())
        .sum()
}

/// A `double` value that is exactly a `float`: a widened float, or a
/// literal that converts without rounding. Comparing two of these as floats
/// gives the same answer as comparing them as doubles.
fn exact_float(val: &V) -> bool {
    match val.ty {
        Ty::Float => true,
        Ty::Double => val
            .dlit
            .is_some_and(|b| (f64::from_bits(b) as f32) as f64 == f64::from_bits(b)),
        _ => false,
    }
}

fn float_lit(bits: u32) -> String {
    let f = f32::from_bits(bits);
    format!("Ps2F32::from_bits({bits:#010x}) /* {f:?} */")
}

fn needs_hoist(code: &str) -> bool {
    code.contains("m.") || code.contains("(m,") || code.contains("(m)")
}

pub struct FnGen<'a> {
    env: &'a Env<'a>,
    f: &'a Function,
    out: Vec<String>,
    ind: usize,
    scopes: Vec<HashMap<String, Local>>,
    hoisted: Vec<(String, Ty)>,
    names: HashSet<String>,
    frame: u32,
    addr_taken: HashSet<String>,
    tmp: u32,
    loops: Vec<LoopCtx>,
    labels: HashMap<String, usize>,
    pub helpers: BTreeSet<HelperKey>,
    pub cands: Vec<Candidate>,
    pub notes: BTreeSet<String>,
    /// `sor-types` offsets this function relies on: (type, field, offset).
    pub offset_checks: BTreeSet<(String, String, u32)>,
    stmt_text: String,
    ret: Ty,
    has_frame_locals: bool,
    /// Rust names of the helpers this function may call.
    pub helper_names: &'a BTreeMap<HelperKey, String>,
    record_literals: bool,
    /// `Debug` text of the body, to spot repeated products (MWCC CSEs them
    /// and then does not fuse them into `madd.s`).
    body_dbg: String,
    /// The callee expression of the call the body ends with (`return
    /// f(..)` or a last `f(..);`), when it is called only there: retail
    /// makes it a `j`, so argument registers pass through.
    tail_callee: Option<String>,
    /// Argument count of the call being resolved (overloads, defaults).
    call_nargs: usize,
    /// Next free addresses in the unit's `.data` (static locals) and
    /// `.rodata` (string literals), from the build's `--data`/`--rodata`.
    data_cursor: Option<u32>,
    rodata_cursor: Option<u32>,
    /// String literals already placed, by their bytes.
    strings: HashMap<Vec<u8>, u32>,
    /// Declared alignment of the local being declared.
    next_align: Option<u32>,
    /// Argument types of the call being resolved (for overloads).
    call_arg_tys: Vec<Ty>,
}

impl<'a> FnGen<'a> {
    pub fn new(
        env: &'a Env<'a>,
        f: &'a Function,
        helper_names: &'a BTreeMap<HelperKey, String>,
    ) -> FnGen<'a> {
        FnGen {
            env,
            f,
            out: Vec::new(),
            ind: 1,
            scopes: vec![HashMap::new()],
            hoisted: Vec::new(),
            names: HashSet::new(),
            frame: 0,
            addr_taken: HashSet::new(),
            tmp: 0,
            loops: Vec::new(),
            labels: HashMap::new(),
            helpers: BTreeSet::new(),
            cands: Vec::new(),
            notes: BTreeSet::new(),
            offset_checks: BTreeSet::new(),
            stmt_text: String::new(),
            ret: f.ty.ret.clone(),
            has_frame_locals: false,
            helper_names,
            record_literals: true,
            body_dbg: format!("{:?}", f.body),
            tail_callee: tail_callee(&f.body),
            call_nargs: 0,
            data_cursor: env.syms.get(DATA_SYM).copied(),
            rodata_cursor: env.syms.get(RODATA_SYM).copied(),
            strings: HashMap::new(),
            next_align: None,
            call_arg_tys: Vec::new(),
        }
    }

    fn u(&self) -> &'a Unit {
        self.env.unit
    }

    fn line(&mut self, s: impl AsRef<str>) {
        for l in s.as_ref().lines() {
            self.out.push(format!("{}{}", "    ".repeat(self.ind), l));
        }
    }

    /// Runs `f`, and wraps any statements it emitted into a block
    /// expression with its result, so they run only where the expression
    /// is evaluated (right operand of `&&`/`||`).
    fn guarded(&mut self, f: impl FnOnce(&mut Self) -> E<String>) -> E<String> {
        let mark = self.out.len();
        let code = f(self)?;
        let pre: Vec<String> = self.out.drain(mark..).collect();
        Ok(with_pre(&pre, code))
    }

    fn fresh(&mut self, base: &str) -> String {
        let base = rust_ident(base);
        let mut n = base.clone();
        let mut i = 1;
        while self.names.contains(&n) {
            i += 1;
            n = format!("{base}_{i}");
        }
        self.names.insert(n.clone());
        n
    }

    fn tmpname(&mut self) -> String {
        self.tmp += 1;
        format!("__t{}", self.tmp)
    }

    fn size_of(&self, t: &Ty) -> E<u32> {
        self.u()
            .size_of(t)
            .ok_or_else(|| format!("size of {} unknown", self.u().ty_name(t)))
    }

    fn alloc_frame(&mut self, t: &Ty) -> E<u32> {
        let size = self.size_of(t)?.max(1);
        let align = self
            .u()
            .align_of(t)
            .max(self.next_align.unwrap_or(0))
            .clamp(4, 16);
        let off = self.frame.next_multiple_of(align);
        self.frame = off + size;
        self.has_frame_locals = true;
        Ok(off)
    }

    // ---------- scopes ----------

    fn lookup_local(&self, n: &str) -> Option<Local> {
        self.scopes.iter().rev().find_map(|s| s.get(n).cloned())
    }

    fn declare(&mut self, cname: &str, ty: &Ty) -> E<Local> {
        let in_frame = matches!(ty, Ty::Array(..) | Ty::Rec(_)) || self.addr_taken.contains(cname);
        let l = if in_frame {
            Local::Frame(self.alloc_frame(ty)?, ty.clone())
        } else {
            let n = self.fresh(cname);
            self.hoisted.push((n.clone(), ty.clone()));
            Local::Var(n, ty.clone())
        };
        self.scopes
            .last_mut()
            .unwrap()
            .insert(cname.to_string(), l.clone());
        Ok(l)
    }

    // ---------- function ----------

    /// Generates the function as `fn name(m: &mut Mem, params) -> ret`.
    pub fn function(mut self, rust_name: &str, public: bool) -> E<(String, Self)> {
        let body = if !contains_goto(&self.f.body) {
            self.f.body.iter().map(crate::lower::strip_labels).collect()
        } else if crate::lower::has_nested_label(&self.f.body) {
            self.notes
                .insert("labels inside nested blocks: control flow lowered to gotos".into());
            crate::lower::flatten(&self.f.body, &self.f.params)?
        } else {
            self.f.body.clone()
        };
        let mut body = body;
        // C++ references: a reference parameter is a pointer the port
        // dereferences at each use, and a call passes the argument's address.
        for (i, pn) in self.f.params.clone().iter().enumerate() {
            if self.f.ty.refs.get(i).copied().unwrap_or(false) {
                crate::lower::deref_param(&mut body, pn);
            }
        }
        let refs_of: std::collections::HashMap<String, Vec<bool>> = self
            .u()
            .functions
            .iter()
            .map(|x| (x.name.clone(), x.ty.refs.clone()))
            .chain(
                self.u()
                    .protos
                    .iter()
                    .map(|(n, t)| (n.clone(), t.refs.clone())),
            )
            .filter(|(_, r)| r.iter().any(|&b| b))
            .collect();
        let mut passed_refs = false;
        if !refs_of.is_empty() {
            crate::lower::visit_exprs(&mut body, &mut |e| {
                if let Expr::Call(g, args) = e {
                    if let Expr::Ident(n) = &**g {
                        if let Some(r) = refs_of.get(n) {
                            for (a, &is_ref) in args.iter_mut().zip(r) {
                                if is_ref {
                                    *a = Expr::Unary("&", Box::new(a.clone()));
                                    passed_refs = true;
                                }
                            }
                        }
                    }
                }
            });
        }
        if passed_refs || self.f.ty.refs.iter().any(|&b| b) {
            self.notes
                .insert("C++ references: passed as pointers".into());
        }
        collect_addr_taken(&body, &mut self.addr_taken);
        let mut params = Vec::new();
        let mut entry_copies = Vec::new();
        if self.f.class.is_some() && !self.f.is_static_member {
            self.names.insert("this".into());
            params.push("this: u32".to_string());
        }
        for (pn, pt) in self.f.params.iter().zip(self.f.ty.params.iter()) {
            let rn = self.fresh(pn);
            let rt = rust_ty(pt).map_err(|e| format!("parameter {pn}: {e}"))?;
            params.push(format!("mut {rn}: {rt}"));
            if self.addr_taken.contains(pn) {
                let off = self.alloc_frame(pt)?;
                entry_copies.push((off, pt.clone(), rn.clone()));
                self.scopes[0].insert(pn.clone(), Local::Frame(off, pt.clone()));
            } else {
                self.scopes[0].insert(pn.clone(), Local::Var(rn.clone(), pt.clone()));
            }
        }
        let uses_goto = contains_goto(&body);
        if uses_goto {
            self.goto_machine(&body)?;
        } else {
            for s in &body {
                self.stmt(s)?;
            }
        }
        if self.ret != Ty::Void && !ends_in_return(&body) {
            // Falling off the end of a non-void function: the original returns
            // whatever is in $v0; zero is as good a guess as any.
            self.notes
                .insert("falls off the end of a non-void function".into());
            let z = self.zero(&self.ret.clone())?;
            self.leave_and_return(Some(z));
        }
        let mut s = String::new();
        let ret = if self.ret == Ty::Void {
            String::new()
        } else {
            format!(" -> {}", rust_ty(&self.ret)?)
        };
        let vis = if public { "pub(crate) " } else { "" };
        writeln!(
            s,
            "{vis}fn {rust_name}(m: &mut Mem<'_>{}{}){ret} {{",
            if params.is_empty() { "" } else { ", " },
            params.join(", ")
        )
        .unwrap();
        if self.frame > 0 {
            writeln!(s, "    let fp = m.enter({});", hex(self.frame)).unwrap();
        }
        for (n, t) in &self.hoisted {
            writeln!(s, "    let mut {n}: {} = {};", rust_ty(t)?, self.zero(t)?).unwrap();
        }
        for (off, t, rn) in &entry_copies {
            let st = self.store(
                &L::Mem(format!("(fp + {})", hex(*off)), t.clone(), None),
                rn,
            )?;
            writeln!(s, "    {st}").unwrap();
        }
        for l in &self.out {
            s.push_str(l);
            s.push('\n');
        }
        if self.frame > 0 && self.ret == Ty::Void {
            s.push_str("    m.leave(fp);\n");
        }
        s.push_str("}\n");
        Ok((s, self))
    }

    fn zero(&self, t: &Ty) -> E<String> {
        Ok(match t {
            Ty::Bool => "false".into(),
            Ty::Float => "Ps2F32::ZERO".into(),
            _ => format!("0{}", rust_ty(t)?),
        })
    }

    fn leave_and_return(&mut self, val: Option<String>) {
        match (val, self.frame > 0 || self.has_frame_locals) {
            (Some(v), true) => self.line(format!(
                "{{\n    let __r = {v};\n    m.leave(fp);\n    return __r;\n}}"
            )),
            (Some(v), false) => self.line(format!("return {v};")),
            (None, true) => self.line("m.leave(fp);\nreturn;"),
            (None, false) => self.line("return;"),
        }
    }

    // ---------- goto ----------

    fn goto_machine(&mut self, body: &[Stmt]) -> E<()> {
        // Split the top level at labels.
        let mut segs: Vec<Vec<Stmt>> = vec![Vec::new()];
        let mut flat = Vec::new();
        for s in body {
            let mut s = s.clone();
            loop {
                match s {
                    Stmt::Label(l, inner) => {
                        flat.push(Stmt::Label(l, Box::new(Stmt::Empty)));
                        s = *inner;
                    }
                    other => {
                        flat.push(other);
                        break;
                    }
                }
            }
        }
        for s in flat {
            if let Stmt::Label(l, _) = &s {
                self.labels.insert(l.clone(), segs.len());
                segs.push(Vec::new());
            } else {
                if contains_label(&s) {
                    return Err("goto label inside a nested block".into());
                }
                segs.last_mut().unwrap().push(s);
            }
        }
        self.names.insert("__pc".into());
        self.line("let mut __pc = 0u32;");
        self.line("'f: loop {");
        self.ind += 1;
        self.line("m.step();");
        self.line("match __pc {");
        self.ind += 1;
        let n = segs.len();
        for (i, seg) in segs.iter().enumerate() {
            if i + 1 == n {
                self.line("_ => {");
            } else {
                self.line(format!("{i} => {{"));
            }
            self.ind += 1;
            for s in seg {
                self.stmt(s)?;
            }
            if i + 1 < n {
                self.line(format!("__pc = {};", i + 1));
            } else if self.ret == Ty::Void {
                self.leave_and_return(None);
            } else if !seg.last().is_some_and(|s| matches!(s, Stmt::Return(_))) {
                let z = self.zero(&self.ret.clone())?;
                self.leave_and_return(Some(z));
            }
            self.ind -= 1;
            self.line("}");
        }
        self.ind -= 1;
        self.line("}");
        self.ind -= 1;
        self.line("}");
        Ok(())
    }

    // ---------- statements ----------

    fn block(&mut self, stmts: &[Stmt]) -> E<()> {
        self.scopes.push(HashMap::new());
        for s in stmts {
            self.stmt(s)?;
        }
        self.scopes.pop();
        Ok(())
    }

    fn sub(&mut self, s: &Stmt) -> E<()> {
        self.ind += 1;
        match s {
            Stmt::Block(b) => self.block(b)?,
            other => {
                self.scopes.push(HashMap::new());
                self.stmt(other)?;
                self.scopes.pop();
            }
        }
        self.ind -= 1;
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt) -> E<()> {
        match s {
            Stmt::Empty => {}
            Stmt::Expr(e) => {
                self.stmt_text = cprint::expr(self.u(), e);
                self.record_pad_use();
                self.expr_stmt(e)?;
            }
            Stmt::Decl(ds) => {
                for d in ds {
                    if d.is_static {
                        // Initialised statics are in `.data`, in declaration
                        // order from the build's `--data` address; the
                        // retail image already holds their initial values.
                        let (Some(base), Some(_)) = (self.data_cursor, &d.init) else {
                            return Err(format!("static local {}", d.name));
                        };
                        let al = self.u().align_of(&d.ty).max(d.align.unwrap_or(1));
                        let a = base.next_multiple_of(al);
                        self.data_cursor = Some(a + self.size_of(&d.ty)?);
                        self.scopes
                            .last_mut()
                            .expect("scope")
                            .insert(d.name.clone(), Local::Static(a, d.ty.clone()));
                        continue;
                    }
                    self.next_align = d.align;
                    let l = self.declare(&d.name, &d.ty)?;
                    self.next_align = None;
                    if let Some(init) = &d.init {
                        self.stmt_text = format!("{} = ...", d.name);
                        let lv = match l {
                            Local::Var(n, t) => L::Var(n, t),
                            Local::Frame(off, t) => L::Mem(format!("(fp + {})", hex(off)), t, None),
                            Local::Static(a, t) => L::Mem(format!("{a:#x}u32"), t, None),
                        };
                        self.init(&lv, init)?;
                    }
                }
            }
            Stmt::Block(b) => {
                self.line("{");
                self.ind += 1;
                self.block(b)?;
                self.ind -= 1;
                self.line("}");
            }
            Stmt::If(c, t, e) => {
                self.stmt_text = cprint::expr(self.u(), c);
                self.record_pad_use();
                let cc = self.cond(c)?;
                self.line(format!("if {cc} {{"));
                self.sub(t)?;
                if let Some(e) = e {
                    if let Stmt::If(..) = **e {
                        self.line("} else {");
                        self.sub(e)?;
                        self.line("}");
                    } else {
                        self.line("} else {");
                        self.sub(e)?;
                        self.line("}");
                    }
                } else {
                    self.line("}");
                }
            }
            Stmt::While(c, b) => {
                let lab = format!("'l{}", self.loops.len());
                self.stmt_text = cprint::expr(self.u(), c);
                let cc = self.cond(c)?;
                if cc == "true" || matches!(c, Expr::Int(n, _) if *n != 0) {
                    // `while (true)`: a Rust `loop`, so the compiler sees it only
                    // leaves through break or return.
                    self.line(format!("{lab}: loop {{"));
                } else {
                    self.line(format!("{lab}: while {cc} {{"));
                }
                self.line("    m.step();");
                self.loops.push(LoopCtx {
                    brk: format!("break {lab};"),
                    cont: Some(format!("continue {lab};")),
                });
                self.sub(b)?;
                self.loops.pop();
                self.line("}");
            }
            Stmt::DoWhile(b, c) => {
                let n = self.loops.len();
                let lab = format!("'l{n}");
                let cl = format!("'c{n}");
                self.line(format!("{lab}: loop {{"));
                self.ind += 1;
                self.line("m.step();");
                self.line(format!("{cl}: {{"));
                self.loops.push(LoopCtx {
                    brk: format!("break {lab};"),
                    cont: Some(format!("break {cl};")),
                });
                self.sub(b)?;
                self.loops.pop();
                self.line("}");
                self.stmt_text = cprint::expr(self.u(), c);
                let cc = self.cond(c)?;
                self.line(format!("if !({cc}) {{\n    break;\n}}"));
                self.ind -= 1;
                self.line("}");
            }
            Stmt::For(init, c, step, b) => {
                self.scopes.push(HashMap::new());
                if let Some(i) = init {
                    self.stmt(i)?;
                }
                let n = self.loops.len();
                let lab = format!("'l{n}");
                let cl = format!("'c{n}");
                self.line(format!("{lab}: loop {{"));
                self.ind += 1;
                self.line("m.step();");
                if let Some(c) = c {
                    self.stmt_text = cprint::expr(self.u(), c);
                    let cc = self.cond(c)?;
                    self.line(format!("if !({cc}) {{\n    break;\n}}"));
                }
                let uses_continue = contains_continue(b);
                if uses_continue {
                    self.line(format!("{cl}: {{"));
                }
                self.loops.push(LoopCtx {
                    brk: format!("break {lab};"),
                    cont: Some(if uses_continue {
                        format!("break {cl};")
                    } else {
                        format!("continue {lab};")
                    }),
                });
                if uses_continue {
                    self.sub(b)?;
                } else {
                    self.ind -= 1;
                    self.sub(b)?;
                    self.ind += 1;
                }
                self.loops.pop();
                if uses_continue {
                    self.line("}");
                }
                if let Some(st) = step {
                    self.stmt_text = cprint::expr(self.u(), st);
                    self.expr_stmt(st)?;
                }
                self.ind -= 1;
                self.line("}");
                self.scopes.pop();
            }
            Stmt::Switch(e, b) => self.switch(e, b)?,
            Stmt::Case(..) | Stmt::Default(_) => {
                return Err("case label outside a switch body".into())
            }
            Stmt::Break => {
                let b = self.loops.last().ok_or("break outside a loop")?.brk.clone();
                self.line(b);
            }
            Stmt::Continue => {
                let c = self
                    .loops
                    .iter()
                    .rev()
                    .find_map(|l| l.cont.clone())
                    .ok_or("continue outside a loop")?;
                self.line(c);
            }
            Stmt::Return(e) => match e {
                None => self.leave_and_return(None),
                Some(e) => {
                    self.stmt_text = format!("return {}", cprint::expr(self.u(), e));
                    self.record_pad_use();
                    let ret = self.ret.clone();
                    if ret == Ty::Void {
                        self.expr_stmt(e)?;
                        self.leave_and_return(None);
                    } else {
                        let val = self.rv(e)?;
                        let c = self.conv(&val, &ret)?;
                        self.leave_and_return(Some(c));
                    }
                }
            },
            Stmt::Goto(l) => {
                let i = *self
                    .labels
                    .get(l)
                    .ok_or_else(|| format!("goto to unknown label {l}"))?;
                self.line(format!("__pc = {i};\ncontinue 'f;"));
            }
            Stmt::Label(..) => return Err("label inside a nested block".into()),
            Stmt::Asm(a) => {
                // The recomp holds no assembly (ADR 0001). Interrupt masking
                // and pipeline syncs have no effect in the port; anything
                // else must be a value-level port in `sor_sim::vu0lib`.
                let only_sync = crate::lower::asm_is_noop(a);
                if !only_sync {
                    return Err(
                        "inline assembly (needs a value-level port in sor_sim::vu0lib)".into(),
                    );
                }
                self.notes.insert(
                    "inline asm only masks interrupts or syncs (no effect in the port)".into(),
                );
            }
        }
        Ok(())
    }

    fn switch(&mut self, e: &Expr, body: &Stmt) -> E<()> {
        self.stmt_text = format!("switch ({})", cprint::expr(self.u(), e));
        let sv = self.rv(e)?;
        let st = promote(&sv.ty);
        let scode = self.conv(&sv, &st)?;
        let Stmt::Block(stmts) = body else {
            return Err("switch without a block".into());
        };
        // Segments: (labels, statements). Labels: Some((lo, hi)) or None (default).
        let mut segs: Vec<(Vec<Option<(i128, i128)>>, Vec<Stmt>)> = Vec::new();
        let mut pre = Vec::new();
        for s in stmts {
            let mut s = s.clone();
            let mut labs = Vec::new();
            loop {
                match s {
                    Stmt::Case(lo, hi, inner) => {
                        let lo = self.const_eval(&lo)?;
                        let hi = self.const_eval(&hi)?;
                        labs.push(Some((lo, hi)));
                        s = *inner;
                    }
                    Stmt::Default(inner) => {
                        labs.push(None);
                        s = *inner;
                    }
                    other => {
                        s = other;
                        break;
                    }
                }
            }
            if labs.is_empty() {
                match segs.last_mut() {
                    Some(seg) => seg.1.push(s),
                    None => pre.push(s),
                }
            } else {
                segs.push((labs, vec![s]));
            }
        }
        if pre.iter().any(|s| !matches!(s, Stmt::Empty)) {
            return Err("statements before the first case".into());
        }
        if segs.iter().any(|s| s.1.iter().any(contains_case)) {
            return Err("case label inside a nested statement".into());
        }
        let n = self.loops.len();
        let lab = format!("'s{n}");
        let rt = rust_ty(&st)?;
        let fallthrough = segs
            .iter()
            .enumerate()
            .any(|(i, seg)| i + 1 < segs.len() && !seg.1.last().is_some_and(is_jump));
        let pat = |labs: &Vec<Option<(i128, i128)>>, rt: &str| -> String {
            labs.iter()
                .filter_map(|l| l.as_ref())
                .map(|(lo, hi)| {
                    if lo == hi {
                        format!("{lo}{rt}")
                    } else {
                        format!("{lo}{rt}..={hi}{rt}")
                    }
                })
                .collect::<Vec<_>>()
                .join(" | ")
        };
        self.line(format!("{lab}: {{"));
        self.ind += 1;
        self.loops.push(LoopCtx {
            brk: format!("break {lab};"),
            cont: None,
        });
        if !fallthrough {
            self.line(format!("match {scode} {{"));
            self.ind += 1;
            let mut has_default = false;
            // `_` must be the last arm: a `default:` written first in C
            // would otherwise take every value.
            let mut order: Vec<&(Vec<Option<(i128, i128)>>, Vec<Stmt>)> = segs.iter().collect();
            order.sort_by_key(|s| s.0.iter().any(|l| l.is_none()));
            for (labs, body) in order {
                let is_default = labs.iter().any(|l| l.is_none());
                has_default |= is_default;
                let p = if is_default {
                    "_".to_string()
                } else {
                    pat(labs, rt)
                };
                self.line(format!("{p} => {{"));
                self.ind += 1;
                self.scopes.push(HashMap::new());
                let mut body = body.clone();
                if matches!(body.last(), Some(Stmt::Break)) {
                    body.pop();
                }
                for s in &body {
                    self.stmt(s)?;
                }
                self.scopes.pop();
                self.ind -= 1;
                self.line("}");
            }
            if !has_default {
                self.line("_ => {}");
            }
            self.ind -= 1;
            self.line("}");
        } else {
            let k = segs.len();
            let def = segs
                .iter()
                .position(|s| s.0.iter().any(|l| l.is_none()))
                .unwrap_or(k);
            self.line(format!("let __entry: usize = match {scode} {{"));
            for (i, (labs, _)) in segs.iter().enumerate() {
                let p = pat(labs, rt);
                if !p.is_empty() {
                    self.line(format!("    {p} => {i},"));
                }
            }
            self.line(format!("    _ => {def},\n}};"));
            for (i, (_, body)) in segs.iter().enumerate() {
                self.line(format!("if __entry <= {i} {{"));
                self.ind += 1;
                self.scopes.push(HashMap::new());
                for s in body {
                    self.stmt(s)?;
                }
                self.scopes.pop();
                self.ind -= 1;
                self.line("}");
            }
        }
        self.loops.pop();
        self.ind -= 1;
        self.line("}");
        Ok(())
    }

    fn const_eval(&self, e: &Expr) -> E<i128> {
        Ok(match e {
            Expr::Int(v, t) => {
                let v = *v as i128;
                match t {
                    Ty::Int(4, true) => v as i32 as i128,
                    _ => v,
                }
            }
            Expr::Unary("-", a) => -self.const_eval(a)?,
            Expr::Unary("~", a) => !self.const_eval(a)?,
            Expr::Cast(t, a) => {
                let x = self.const_eval(a)?;
                match t {
                    Ty::Int(1, true) => x as i8 as i128,
                    Ty::Int(1, false) => x as u8 as i128,
                    Ty::Int(2, true) => x as i16 as i128,
                    Ty::Int(2, false) => x as u16 as i128,
                    Ty::Int(4, true) => x as i32 as i128,
                    Ty::Int(4, false) => x as u32 as i128,
                    _ => x,
                }
            }
            Expr::Binary(op, a, b) => {
                let (a, b) = (self.const_eval(a)?, self.const_eval(b)?);
                match *op {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "<<" => a << b,
                    ">>" => a >> b,
                    "|" => a | b,
                    "&" => a & b,
                    "^" => a ^ b,
                    "/" if b != 0 => a / b,
                    _ => return Err("unsupported constant".into()),
                }
            }
            Expr::SizeofTy(t) => self.size_of(t)? as i128,
            _ => return Err(format!("not a constant: {}", cprint::expr(self.u(), e))),
        })
    }

    fn init(&mut self, l: &L, init: &Init) -> E<()> {
        match init {
            Init::Expr(e) => {
                let ty = match l {
                    L::Var(_, t) | L::Mem(_, t, _) => t.clone(),
                };
                if let (Ty::Array(..), Expr::Str(_)) = (&ty, e) {
                    return Err("string initializer".into());
                }
                if let (Ty::Rec(r), Expr::Unary("&", inner), L::Mem(addr, ..)) = (&ty, e, l) {
                    if let Expr::Scoped(c, f) = &**inner {
                        if self.u().records[*r].name.starts_with("__ptmf") {
                            let s = self.ptmf_const(addr, c, f)?;
                            self.line(s);
                            return Ok(());
                        }
                    }
                }
                let val = self.rv(e)?;
                let s = self.assign_to(l, &val)?;
                self.line(s);
            }
            Init::List(items) => {
                let L::Mem(addr, ty, _) = l else {
                    return Err("brace initializer for a register local".into());
                };
                let size = self.size_of(ty)?;
                // Zero the whole object first, as C does for missing members.
                self.line(format!(
                    "for __i in 0..{size}u32 {{\n    m.w_u8({addr} + __i, 0);\n}}"
                ));
                match ty {
                    Ty::Array(..) | Ty::Rec(_) => {
                        let mut pos = 0;
                        self.init_agg(addr, ty, items, &mut pos)?;
                    }
                    _ => {
                        if let Some(it) = items.first() {
                            self.init(&L::Mem(addr.clone(), ty.clone(), None), it)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Fills the aggregate at `addr` from `items[*pos..]`. A scalar item
    /// where a sub-aggregate is expected starts brace elision: the
    /// sub-aggregate takes its scalars from the following items, as in C
    /// (`float m[4][4] = {0}`).
    fn init_agg(&mut self, addr: &str, ty: &Ty, items: &[Init], pos: &mut usize) -> E<()> {
        match ty {
            Ty::Array(et, n) => {
                let es = self.size_of(et)?;
                let mut i = 0u32;
                while *pos < items.len() && n.map_or(true, |n| i < n) {
                    let sub = format!("({addr} + {})", hex(i * es));
                    self.init_elem(&sub, et, items, pos)?;
                    i += 1;
                }
            }
            Ty::Rec(r) => {
                let fields = self.u().records[*r].fields.clone();
                for f in &fields {
                    if *pos >= items.len() {
                        break;
                    }
                    if f.bits.is_some() || !matches!(f.ty, Ty::Array(..) | Ty::Rec(_)) {
                        let sub = L::Mem(
                            format!("({addr} + {})", hex(f.offset)),
                            f.ty.clone(),
                            f.bits,
                        );
                        self.init(&sub, &items[*pos])?;
                        *pos += 1;
                    } else {
                        let sub = format!("({addr} + {})", hex(f.offset));
                        self.init_elem(&sub, &f.ty, items, pos)?;
                    }
                }
            }
            _ => {
                self.init(&L::Mem(addr.to_string(), ty.clone(), None), &items[*pos])?;
                *pos += 1;
            }
        }
        Ok(())
    }

    fn init_elem(&mut self, sub: &str, et: &Ty, items: &[Init], pos: &mut usize) -> E<()> {
        let elide = match (&items[*pos], et) {
            (Init::Expr(Expr::Str(_)), Ty::Array(..)) => false,
            // An item whose type can't be read here (`&C::f` for a member
            // pointer) initialises the element directly.
            (Init::Expr(e), Ty::Array(..)) => {
                matches!(self.type_of(e), Ok(t) if !matches!(t, Ty::Array(..)))
            }
            (Init::Expr(e), Ty::Rec(r)) => {
                !self.u().records[*r].name.starts_with("__ptmf")
                    && matches!(self.type_of(e), Ok(t) if !matches!(t, Ty::Rec(_)))
            }
            _ => false,
        };
        if elide {
            return self.init_agg(sub, et, items, pos);
        }
        self.init(&L::Mem(sub.to_string(), et.clone(), None), &items[*pos])?;
        *pos += 1;
        Ok(())
    }

    // ---------- expressions as statements ----------

    fn expr_stmt(&mut self, e: &Expr) -> E<()> {
        match e {
            Expr::Assign(op, l, r) => {
                let s = self.assign(op, l, r)?;
                self.line(s);
            }
            Expr::Unary(op @ ("++" | "--"), a) | Expr::Postfix(op @ ("++" | "--"), a) => {
                let lv = self.lv(a)?;
                let s = self.incdec(&lv, op)?;
                self.line(s);
            }
            Expr::Comma(a, b) => {
                self.expr_stmt(a)?;
                self.expr_stmt(b)?;
            }
            Expr::Cond(c, a, b) => {
                let cc = self.cond(c)?;
                self.line(format!("if {cc} {{"));
                self.ind += 1;
                self.expr_stmt(a)?;
                self.ind -= 1;
                self.line("} else {");
                self.ind += 1;
                self.expr_stmt(b)?;
                self.ind -= 1;
                self.line("}");
            }
            Expr::Cast(Ty::Void, a) => self.expr_stmt(a)?,
            Expr::Call(..) => {
                let val = self.rv(e)?;
                if val.ty == Ty::Void {
                    self.line(format!("{};", val.code));
                } else {
                    self.line(format!("let _ = {};", val.code));
                }
            }
            Expr::Binary("&&", a, b) | Expr::Binary("||", a, b) => {
                let cc = self.cond(a)?;
                let neg = if matches!(e, Expr::Binary("&&", ..)) {
                    ""
                } else {
                    "!"
                };
                self.line(format!("if {neg}({cc}) {{"));
                self.ind += 1;
                self.expr_stmt(b)?;
                self.ind -= 1;
                self.line("}");
            }
            _ => {
                let val = self.rv(e)?;
                self.line(format!("let _ = {};", val.code));
            }
        }
        Ok(())
    }

    fn assign_to(&mut self, l: &L, val: &V) -> E<String> {
        let lt = match l {
            L::Var(_, t) | L::Mem(_, t, _) => t.clone(),
        };
        if let Ty::Rec(_) = lt {
            let L::Mem(addr, _, _) = l else {
                return Err("struct in a register".into());
            };
            let size = self.size_of(&lt)?;
            // C++ assignment copies members, not the padding between or
            // after them (nor a vtable pointer), so copy member ranges only.
            let Ty::Rec(r) = lt else { unreachable!() };
            let mut ranges = Vec::new();
            member_ranges(self.u(), r, 0, &mut ranges);
            let mut out = format!("{{\n    let (__d, __s) = ({addr}, {});", val.code);
            for (o, l) in coalesce(ranges, size) {
                if o == 0 {
                    out.push_str(&format!("\n    m.copy(__d, __s, {});", hex(l)));
                } else {
                    out.push_str(&format!(
                        "\n    m.copy(__d.wrapping_add({}), __s.wrapping_add({}), {});",
                        hex(o),
                        hex(o),
                        hex(l)
                    ));
                }
            }
            out.push_str("\n}");
            return Ok(out);
        }
        // A float moved from memory to memory travels through lwc1/swc1 (or
        // lw/sw) untouched: keep the raw bits, denormals included.
        if lt == Ty::Float && val.ty == Ty::Float && l.is_plain_mem() {
            if let Some(raw) = raw_f32_load(&val.code) {
                let L::Mem(a, _, _) = l else { unreachable!() };
                return Ok(self.simple_store(a, "u32", &raw));
            }
        }
        let c = self.conv(val, &lt)?;
        self.store(l, &c)
    }

    fn assign(&mut self, op: &str, l: &Expr, r: &Expr) -> E<String> {
        let lv = self.lv(l)?;
        if op == "=" {
            if let (L::Mem(addr, Ty::Rec(rc), None), Expr::Unary("&", inner)) = (&lv, r) {
                if let Expr::Scoped(c, f) = &**inner {
                    if self.u().records[*rc].name.starts_with("__ptmf") {
                        let (addr, c, f) = (addr.clone(), c.clone(), f.clone());
                        return self.ptmf_const(&addr, &c, &f);
                    }
                }
            }
            let val = self.rv(r)?;
            // `f()->m = g()`: MWCC calls `g` first, then `f` for the
            // address (Em42_init's `get_hit_work_adr(..)->m70 =
            // guard_attr_get(..)`). Bind the value before the address.
            if let L::Mem(addr, t, _) = &lv {
                if !matches!(t, Ty::Rec(_))
                    && addr.contains("m.call(")
                    && val.code.contains("m.call(")
                {
                    let n = self.tmpname();
                    let bound = V {
                        code: n.clone(),
                        ..val.clone()
                    };
                    let st = self.assign_to(&lv, &bound)?;
                    return Ok(format!(
                        "{{\n    let {n} = {};\n    {}\n}}",
                        val.code.replace('\n', "\n    "),
                        st.replace('\n', "\n    ")
                    ));
                }
            }
            return self.assign_to(&lv, &val);
        }
        // Compound: evaluate the address once.
        let (lv2, pre) = self.pin(&lv);
        let cur = self.read(&lv2)?;
        let mut rhs = self.rv(r)?;
        if cur.ty == Ty::Float && rhs.ty == Ty::Double {
            // MWCC narrows the right side first and does the operation in
            // single precision (`f += d` is `dptofp` then `add.s`).
            let c = self.conv(&rhs, &Ty::Float)?;
            rhs = v(c, Ty::Float);
        }
        let res = self.binop(op, cur, rhs)?;
        let st = self.assign_to(&lv2, &res)?;
        Ok(if pre.is_empty() {
            st
        } else {
            format!("{{\n    {pre}\n    {}\n}}", st.replace('\n', "\n    "))
        })
    }

    /// Binds a memory lvalue's address to a temporary so it is evaluated once.
    fn pin(&mut self, l: &L) -> (L, String) {
        match l {
            L::Mem(a, t, b) if needs_hoist(a) || a.contains(' ') => {
                let n = self.tmpname();
                (L::Mem(n.clone(), t.clone(), *b), format!("let {n} = {a};"))
            }
            other => (other.clone(), String::new()),
        }
    }

    fn incdec(&mut self, l: &L, op: &str) -> E<String> {
        let (l2, pre) = self.pin(l);
        let cur = self.read(&l2)?;
        let one = V {
            code: "1i32".into(),
            ty: INT,
            ilit: Some(1),
            flit: None,
            dlit: None,
        };
        let res = self.binop(if op == "++" { "+" } else { "-" }, cur, one)?;
        let st = self.assign_to(&l2, &res)?;
        Ok(if pre.is_empty() {
            st
        } else {
            format!("{{\n    {pre}\n    {}\n}}", st.replace('\n', "\n    "))
        })
    }

    // ---------- lvalues ----------

    fn field_addr(
        &mut self,
        base: &str,
        rec: usize,
        name: &str,
    ) -> E<(String, Ty, Option<(u8, u8)>)> {
        let (f, off, decl) = self
            .u()
            .find_field(rec, name)
            .ok_or_else(|| format!("no member {name} in {}", self.u().records[rec].name))?;
        let decl_name = self.u().records[decl].name.clone();
        let local_off = f.offset;
        let base_off = off - local_off;
        let sor = self
            .env
            .types
            .fields
            .get(&decl_name)
            .and_then(|m| m.get(&rust_ident(name)).or_else(|| m.get(name)))
            .copied();
        let field_code = if sor == Some(local_off) {
            let fname = sor_field_name(self.env.types, &decl_name, name);
            self.offset_checks
                .insert((decl_name.clone(), fname.clone(), local_off));
            if base_off == 0 {
                format!("off!({decl_name}, {fname})")
            } else {
                format!("{} + off!({decl_name}, {fname})", hex(base_off))
            }
        } else {
            format!("{} /* {decl_name}::{name} */", hex(off))
        };
        let addr = if off == 0 && sor != Some(local_off) {
            format!("{base} /* {decl_name}::{name} */")
        } else {
            format!("{}.wrapping_add({field_code})", paren(base))
        };
        Ok((addr, f.ty, f.bits))
    }

    fn lv(&mut self, e: &Expr) -> E<L> {
        match e {
            Expr::Ident(n) => self.ident_lv(n),
            Expr::Scoped(c, n) => {
                let full = format!("{c}::{n}");
                let g = self
                    .u()
                    .globals
                    .get(&full)
                    .ok_or_else(|| format!("unknown {full}"))?;
                let a = self.sym_addr(&full).or_else(|_| self.sym_addr(n))?;
                Ok(L::Mem(format!("{a:#x}u32"), g.ty.clone(), None))
            }
            Expr::Unary("*", p) => {
                let pv = self.rv(p)?;
                let t = match &pv.ty {
                    Ty::Ptr(t) => (**t).clone(),
                    other => return Err(format!("dereference of {other:?}")),
                };
                if let Ty::Func(_) = t {
                    return Ok(L::Mem(pv.code, t, None));
                }
                Ok(L::Mem(pv.code, t, None))
            }
            Expr::Index(a, i) => {
                let mut av = self.rv(a)?;
                let mut iv = self.rv(i)?;
                if av.ty.is_int() && iv.ty.is_ptr() {
                    std::mem::swap(&mut av, &mut iv);
                }
                let et = match &av.ty {
                    Ty::Ptr(t) => (**t).clone(),
                    other => return Err(format!("index into {other:?}")),
                };
                let addr = self.ptr_add(&av.code, &iv, &et, "+")?;
                Ok(L::Mem(addr, et, None))
            }
            Expr::Member(b, name, arrow) => {
                let (base, rt) = if *arrow {
                    let bv = self.rv(b)?;
                    match bv.ty {
                        Ty::Ptr(t) => (bv.code, *t),
                        other => return Err(format!("-> on {other:?}")),
                    }
                } else {
                    match self.lv(b)? {
                        L::Mem(a, t, _) => (a, t),
                        L::Var(..) => return Err("member of a register value".into()),
                    }
                };
                let Ty::Rec(r) = rt else {
                    return Err(format!("member {name} of a non-record"));
                };
                if self.u().records[r].has_virtual {
                    self.notes.insert(format!(
                        "{} has virtual functions: layout includes a vtable pointer",
                        self.u().records[r].name
                    ));
                }
                let (addr, ty, bits) = self.field_addr(&base, r, name)?;
                Ok(L::Mem(addr, ty, bits))
            }
            Expr::Cast(t, a) => {
                // Cast of an lvalue (`(int)x = ...` / `*(T*)&x`): only same-size reinterpretation.
                let l = self.lv(a)?;
                match l {
                    L::Mem(addr, _, _) => Ok(L::Mem(addr, t.clone(), None)),
                    L::Var(n, lt) if self.size_of(&lt)? == self.size_of(t)? => Ok(L::Var(n, lt)),
                    _ => Err("cast lvalue".into()),
                }
            }
            Expr::Comma(a, b) => {
                self.expr_stmt(a)?;
                self.lv(b)
            }
            Expr::Unary(op @ ("++" | "--"), a) => {
                let l = self.lv(a)?;
                let s = self.incdec(&l, op)?;
                self.line(s);
                Ok(l)
            }
            Expr::Assign(op, l, r) => {
                let s = self.assign(op, l, r)?;
                self.line(s);
                self.lv(l)
            }
            other => Err(format!("not an lvalue: {}", cprint::expr(self.u(), other))),
        }
    }

    fn sym_addr(&self, name: &str) -> E<u32> {
        if let Some(a) = self.env.syms.get(name) {
            return Ok(*a);
        }
        // A static data member `Class::member`: MWCC mangles it as
        // `member__<len>Class` (e.g. `mpMove_func_tbl__12classEFC_SYS`).
        if let Some((class, member)) = name.rsplit_once("::") {
            if !class.contains("::") {
                let mangled = format!("{member}__{}{class}", class.len());
                if let Some(a) = self.env.syms.get(&mangled) {
                    return Ok(*a);
                }
            }
        }
        // A free C++ function: its mangled name is `name__F<params>`.
        let pre = format!("{name}__F");
        let mut m = self
            .env
            .syms
            .range(pre.clone()..)
            .take_while(|(k, _)| k.starts_with(&pre));
        if let (Some((_, a)), None) = (m.next(), m.next()) {
            return Ok(*a);
        }
        // DAT_00437630, FUN_00123456, func_123456, PTR_..._004d0000
        if let Some(pos) = name.rfind('_') {
            let h = &name[pos + 1..];
            if (6..=8).contains(&h.len()) && h.chars().all(|c| c.is_ascii_hexdigit()) {
                if let Ok(a) = u32::from_str_radix(h, 16) {
                    if (0x100000..0x2000000).contains(&a) || a >= 0x7000_0000 {
                        return Ok(a);
                    }
                }
            }
        }
        Err(format!("no address for {name}"))
    }

    fn ident_lv(&mut self, n: &str) -> E<L> {
        if let Some(l) = self.lookup_local(n) {
            return Ok(match l {
                Local::Var(rn, t) => L::Var(rn, t),
                Local::Frame(off, t) => L::Mem(format!("(fp + {})", hex(off)), t, None),
                Local::Static(a, t) => L::Mem(format!("{a:#x}u32"), t, None),
            });
        }
        if let Some(c) = self.f.class {
            if self.u().find_field(c, n).is_some() {
                let (addr, ty, bits) = self.field_addr("this", c, n)?;
                return Ok(L::Mem(addr, ty, bits));
            }
            let cname = self.u().records[c].name.clone();
            let full = format!("{cname}::{n}");
            if let Some(g) = self.u().globals.get(&full) {
                let a = self.sym_addr(&full).or_else(|_| self.sym_addr(n))?;
                return Ok(L::Mem(format!("{a:#x}u32"), g.ty.clone(), None));
            }
        }
        if let Some(g) = self.u().globals.get(n) {
            if !g.is_extern && g.init.is_some() && self.env.syms.get(n).is_none() {
                return Err(format!("file-local data {n} has no retail address"));
            }
            let a = self.sym_addr(n)?;
            return Ok(L::Mem(format!("{a:#x}u32"), g.ty.clone(), None));
        }
        Err(format!("unknown name {n}"))
    }

    // ---------- reads and writes ----------

    fn read(&mut self, l: &L) -> E<V> {
        match l {
            L::Var(n, t) => Ok(v(n.clone(), t.clone())),
            L::Mem(a, t, bits) => {
                if let Some((sh, w)) = bits {
                    let st = match t {
                        Ty::Int(s, sg) => (*s, *sg),
                        Ty::Bool => (1, false),
                        _ => return Err("bitfield of a non-integer".into()),
                    };
                    // MWCC touches only the smallest aligned unit that holds
                    // the bits (`lbu`/`lhu`/`lw`), not the whole container.
                    let (ua, usz, sh) = narrow_bits(a, st.0, *sh, *w);
                    let sh = &sh;
                    let orig_rt = rust_ty(&Ty::Int(st.0, st.1))?;
                    let st = (usz, st.1);
                    let ut = Ty::Int(st.0, false);
                    let raw = self.read(&L::Mem(ua, ut.clone(), None))?.code;
                    let nb = st.0 as u32 * 8;
                    let urt = rust_ty(&ut)?;
                    let code = if st.1 {
                        let srt = rust_ty(&Ty::Int(st.0, true))?;
                        format!(
                            "(({raw} << {}) as {srt} >> {})",
                            nb - *sh as u32 - *w as u32,
                            nb - *w as u32
                        )
                    } else {
                        let mask: u128 = (1u128 << *w) - 1;
                        format!("(({raw} >> {sh}) & {mask:#x}{urt})")
                    };
                    let code = format!("({code} as {orig_rt})");
                    return Ok(v(
                        code,
                        if *t == Ty::Bool {
                            Ty::Int(1, false)
                        } else {
                            t.clone()
                        },
                    ));
                }
                let (pre, a2) = if needs_hoist(a) {
                    ("{ let __a = ".to_string() + a + "; ", "__a".to_string())
                } else {
                    (String::new(), a.clone())
                };
                let post = if pre.is_empty() { "" } else { " }" };
                let code = match t {
                    Ty::Bool => format!("{pre}(m.r_u8({a2}) != 0){post}"),
                    Ty::Int(..) => format!("{pre}m.r_{}({a2}){post}", rust_ty(t)?),
                    Ty::Float => format!("{pre}m.r_f32({a2}){post}"),
                    Ty::Double => format!("{pre}m.r_u64({a2}){post}"),
                    Ty::Ptr(_) | Ty::Func(_) => format!("{pre}m.r_u32({a2}){post}"),
                    Ty::Array(et, _) => return Ok(v(a.clone(), Ty::Ptr(et.clone()))),
                    Ty::Rec(_) => return Ok(v(a.clone(), t.clone())),
                    Ty::Void => return Err("read of void".into()),
                };
                Ok(v(code, t.clone()))
            }
        }
    }

    fn store(&mut self, l: &L, val: &str) -> E<String> {
        match l {
            L::Var(n, _) => Ok(format!("{n} = {val};")),
            L::Mem(a, t, bits) => {
                if let Some((sh, w)) = bits {
                    let size = match t {
                        Ty::Int(s, _) => *s,
                        _ => 1,
                    };
                    let (a, size, sh) = narrow_bits(a, size, *sh, *w);
                    let a = &a;
                    let sh = &sh;
                    let ut = Ty::Int(size, false);
                    let urt = rust_ty(&ut)?;
                    let mask: u128 = (1u128 << *w) - 1;
                    let val = format!("({val} as {urt})");
                    return Ok(format!(
                        "{{\n    let __a = {a};\n    let __v = {val};\n    let __o = m.r_{urt}(__a);\n    m.w_{urt}(__a, (__o & !({mask:#x}{urt} << {sh})) | ((__v & {mask:#x}{urt}) << {sh}));\n}}"
                    ));
                }
                let w = match t {
                    Ty::Bool => {
                        let val = format!("({val}) as u8");
                        return Ok(self.simple_store(a, "u8", &val));
                    }
                    Ty::Int(..) => rust_ty(t)?.to_string(),
                    Ty::Float => "f32".into(),
                    Ty::Double => "u64".into(),
                    Ty::Ptr(_) | Ty::Func(_) => "u32".into(),
                    other => return Err(format!("store of {other:?}")),
                };
                Ok(self.simple_store(a, &w, val))
            }
        }
    }

    fn simple_store(&self, a: &str, w: &str, val: &str) -> String {
        if needs_hoist(a) || needs_hoist(val) {
            format!("{{\n    let __a = {a};\n    let __v = {val};\n    m.w_{w}(__a, __v);\n}}")
        } else {
            format!("m.w_{w}({a}, {val});")
        }
    }

    // ---------- conversions ----------

    pub fn conv(&mut self, val: &V, to: &Ty) -> E<String> {
        let from = &val.ty;
        let c = &val.code;
        if from == to {
            return Ok(c.clone());
        }
        Ok(match (from, to) {
            (_, Ty::Void) => c.clone(),
            (Ty::Int(..) | Ty::Bool, Ty::Int(..)) if val.ilit.is_some() => {
                int_lit(val.ilit.unwrap(), to)
            }
            (Ty::Int(..) | Ty::Bool, Ty::Bool) if val.ilit.is_some() => {
                (val.ilit.unwrap() != 0).to_string()
            }
            (Ty::Int(..), Ty::Bool) => format!("({c} != 0)"),
            (Ty::Ptr(_) | Ty::Func(_), Ty::Bool) => format!("({c} != 0)"),
            (Ty::Double, _) if val.dlit.is_some() => {
                // Folded by the compiler.
                let d = f64::from_bits(val.dlit.unwrap());
                match to {
                    Ty::Float => {
                        let b = (d as f32).to_bits();
                        return self.conv(
                            &V {
                                code: float_lit(b),
                                ty: Ty::Float,
                                ilit: None,
                                flit: Some(b),
                                dlit: None,
                            },
                            &Ty::Float,
                        );
                    }
                    Ty::Bool => (d != 0.0).to_string(),
                    Ty::Int(..) => int_lit(d as i64 as i128, to),
                    _ => return Err(format!("double literal to {to:?}")),
                }
            }
            (Ty::Float, Ty::Double) => {
                if let Some(b) = val.flit {
                    return Ok(double_lit((f32::from_bits(b) as f64).to_bits()));
                }
                format!("{{\n    let __f = {c};\n    m.fptodp(__f)\n}}")
            }
            (Ty::Double, Ty::Float) => format!("{{\n    let __d = {c};\n    m.dptofp(__d)\n}}"),
            (Ty::Int(..) | Ty::Bool, Ty::Double) => {
                if let Some(x) = val.ilit {
                    return Ok(double_lit((x as f64).to_bits()));
                }
                let l = match from {
                    Ty::Int(4, false) => {
                        return Ok(format!("{{\n    let __u = {c};\n    m.utodp(__u)\n}}"));
                    }
                    Ty::Int(8, _) => format!("({c} as i64)"),
                    _ => format!("({c} as i32 as i64)"),
                };
                format!("{{\n    let __l = {l};\n    m.litodp(__l)\n}}")
            }
            (Ty::Double, Ty::Int(..)) => {
                format!(
                    "{{\n    let __d = {c};\n    (m.dptoli(__d) as {})\n}}",
                    rust_ty(to)?
                )
            }
            (Ty::Double, Ty::Bool) => return Err("double truth test".into()),
            (Ty::Float, Ty::Bool) => format!("rt::ftrue({c})"),
            (Ty::Bool, Ty::Int(..)) => format!("({c} as {})", rust_ty(to)?),
            (Ty::Int(..), Ty::Int(..)) => format!("({c} as {})", rust_ty(to)?),
            (Ty::Int(..) | Ty::Bool, Ty::Float) => {
                if let Some(x) = val.ilit {
                    // Folded by the compiler with round-to-nearest.
                    return Ok(float_lit((x as f32).to_bits()));
                }
                match from {
                    Ty::Bool | Ty::Int(1 | 2, _) | Ty::Int(4, true) => {
                        format!("Ps2F32::from_i32({c} as i32)")
                    }
                    Ty::Int(4, false) => {
                        self.notes.insert(
                            "unsigned int to float conversion (sequence unverified)".into(),
                        );
                        format!("rt::f32_from_u32({c})")
                    }
                    // MWCC calls libgcc's `__floatdisf` (64-bit in one
                    // register); the build names its address.
                    Ty::Int(8, true) => match self.env.syms.get("__floatdisf") {
                        Some(a) => format!(
                            "{{\n    let __l = ({c}) as i64;\n    m.call({a:#x}, &[__l as u64], &[]).1\n}}"
                        ),
                        None => return Err("64-bit integer to float".into()),
                    },
                    _ => return Err("64-bit integer to float".into()),
                }
            }
            (Ty::Float, Ty::Int(size, signed)) => {
                if let Some(b) = val.flit {
                    let x = f32::from_bits(b) as i64;
                    return Ok(int_lit(x as i128, to));
                }
                if *size > 4 {
                    return Err("float to 64-bit integer".into());
                }
                if *size == 4 && !signed {
                    return Ok(format!("rt::u32_from_f32({c})"));
                }
                format!("({c}.to_i32() as {})", rust_ty(to)?)
            }
            (Ty::Ptr(_) | Ty::Func(_), Ty::Int(..)) => format!("({c} as {})", rust_ty(to)?),
            (Ty::Int(..), Ty::Ptr(_) | Ty::Func(_)) => {
                if let Some(x) = val.ilit {
                    format!("{:#x}u32", x as u32)
                } else {
                    format!("({c} as u32)")
                }
            }
            (Ty::Ptr(_) | Ty::Func(_), Ty::Ptr(_) | Ty::Func(_)) => c.clone(),
            (Ty::Rec(_), Ty::Rec(_)) => c.clone(),
            (f, t) => return Err(format!("conversion {f:?} -> {t:?}")),
        })
    }

    // ---------- rvalues ----------

    fn record_literal(&mut self, value: String) {
        if !self.record_literals {
            return;
        }
        self.cands.push(Candidate {
            kind: "tunable",
            value,
            context: self.stmt_text.clone(),
        });
    }

    fn record_pad_use(&mut self) {
        const KEYS: &[&str] = &[
            "pad", "Pad", "PAD", "lever", "Lever", "LEVER", "analog", "Analog", "stick", "Stick",
            "vib", "Vib", "VIB", "rumble", "Rumble", "button", "Button", "trg", "Trg", "TRG",
            "press", "Press", "renda", "Renda", "mash", "Mash", "rep_", "Rep",
        ];
        let t = &self.stmt_text;
        if KEYS.iter().any(|k| t.contains(k)) && !t.contains("_pad") {
            self.cands.push(Candidate {
                kind: "pad",
                value: String::new(),
                context: t.clone(),
            });
        }
    }

    pub fn rv(&mut self, e: &Expr) -> E<V> {
        match e {
            Expr::Int(x, t) => {
                let val = *x as i128;
                if val >= 2 && !matches!(t, Ty::Bool) {
                    self.record_literal(if val > 255 {
                        format!("{val:#x}")
                    } else {
                        val.to_string()
                    });
                }
                Ok(V {
                    code: int_lit(val, t),
                    ty: t.clone(),
                    ilit: Some(val),
                    flit: None,
                    dlit: None,
                })
            }
            Expr::Float(_, text, true) => {
                let d = parse_double(text)?;
                let b = d.to_bits();
                if d != 0.0 && d != 1.0 && d != -1.0 {
                    self.record_literal(format!("{text} (double {b:#018x})"));
                }
                Ok(V {
                    code: double_lit(b),
                    ty: Ty::Double,
                    ilit: None,
                    flit: None,
                    dlit: Some(b),
                })
            }
            Expr::Float(bits, text, _) => {
                let f = f32::from_bits(*bits);
                if f != 0.0 && f != 1.0 && f != -1.0 {
                    self.record_literal(format!("{text}f ({bits:#010x})"));
                }
                Ok(V {
                    code: float_lit(*bits),
                    ty: Ty::Float,
                    ilit: None,
                    flit: Some(*bits),
                    dlit: None,
                })
            }
            Expr::Str(bytes) => {
                // String literals are in `.rodata`, in order of use from the
                // build's `--rodata` address, each 8-byte aligned.
                let a = if let Some(&a) = self.strings.get(bytes) {
                    a
                } else {
                    let base = self.rodata_cursor.ok_or("string literal (needs rodata)")?;
                    let a = base.next_multiple_of(8);
                    self.rodata_cursor = Some(a + bytes.len() as u32 + 1);
                    self.strings.insert(bytes.clone(), a);
                    a
                };
                Ok(v(format!("{a:#x}u32"), Ty::Int(1, true).ptr()))
            }
            // A C file may name a plain parameter `this` (a member function
            // written out as a free function with explicit `this`).
            Expr::This if self.f.class.is_none() && self.lookup_local("this").is_some() => {
                self.rv(&Expr::Ident("this".into()))
            }
            Expr::This => Ok(v(
                "this",
                Ty::Rec(self.f.class.ok_or("this outside a member")?).ptr(),
            )),
            Expr::Ident(n) => {
                if n == "__I_nop" {
                    return Ok(v("()", Ty::Void));
                }
                if self.lookup_local(n).is_none()
                    && self
                        .f
                        .class
                        .map_or(true, |c| self.u().find_field(c, n).is_none())
                    && !self.u().globals.contains_key(n)
                {
                    // A function used as a value: its address.
                    if let Some(ft) = self.u().protos.get(n).cloned() {
                        let a = self.sym_addr(n)?;
                        return Ok(v(format!("{a:#x}u32"), Ty::Func(Box::new(ft))));
                    }
                    // A free function defined in this unit (its retail
                    // address comes from `--defsym`/`--callee`).
                    if let Some(f) = self
                        .u()
                        .functions
                        .iter()
                        .find(|f| f.class.is_none() && f.name == *n)
                    {
                        let ft = f.ty.clone();
                        let a = self.sym_addr(n)?;
                        return Ok(v(format!("{a:#x}u32"), Ty::Func(Box::new(ft))));
                    }
                }
                let l = self.lv(e)?;
                self.read(&l)
            }
            Expr::Scoped(..) | Expr::Index(..) | Expr::Member(..) => {
                let l = self.lv(e)?;
                self.read(&l)
            }
            Expr::New(place, t) => self.placement_new(place, t),
            Expr::Unary(op, a) => self.unary(op, a),
            Expr::Postfix(op, a) => {
                let l = self.lv(a)?;
                let (l2, pre) = self.pin(&l);
                let cur = self.read(&l2)?;
                let n = self.tmpname();
                let rt = rust_ty(&cur.ty)?;
                let step = self.incdec(&l2, op)?;
                Ok(v(
                    format!(
                        "{{\n    {pre}\n    let {n}: {rt} = {};\n    {}\n    {n}\n}}",
                        cur.code,
                        step.replace('\n', "\n    ")
                    ),
                    cur.ty,
                ))
            }
            Expr::Binary("&&", a, b) | Expr::Binary("||", a, b) => {
                let ca = self.cond(a)?;
                // The right operand runs only when the left one allows it:
                // its side effects (`(x = f(), x != 0)`) must not be hoisted
                // in front of the whole condition.
                let cb = self.guarded(|s| s.cond(b))?;
                let op = if matches!(e, Expr::Binary("&&", ..)) {
                    "&&"
                } else {
                    "||"
                };
                Ok(v(format!("({ca} {op} {cb})"), Ty::Bool))
            }
            Expr::Binary(op @ ("+" | "-"), a, b) if self.fuse_plan(op, a, b).is_some() => {
                let (p, acc, sub) = self.fuse_plan(op, a, b).unwrap();
                if self.type_of(a)? != Ty::Float || self.type_of(b)? != Ty::Float {
                    let va = self.rv(a)?;
                    let vb = self.rv(b)?;
                    return self.binop(op, va, vb);
                }
                let Expr::Binary(_, x, y) = p else {
                    unreachable!()
                };
                // A sum in the accumulator is a plain `adda.s` of its two
                // operands; only those operands may fuse further down.
                let vacc = match acc {
                    Expr::Binary(aop @ ("+" | "-"), l, r) => {
                        let vl = self.rv(l)?;
                        let vr = self.rv(r)?;
                        self.binop(aop, vl, vr)?
                    }
                    _ => self.rv(acc)?,
                };
                let cacc = self.conv(&vacc, &Ty::Float)?;
                // Same operand order as a plain multiply: a constant
                // product on the left stays first (`2.0f * g * t` is
                // `msub acc, (2g), t`: screfc_light_scattering 0x2c4c44).
                let (x, y) = if mul_rank(x) > mul_rank(y) && !const_product(x) {
                    (y, x)
                } else {
                    (x, y)
                };
                let vx = self.rv(x)?;
                let vy = self.rv(y)?;
                let cx = self.conv(&vx, &Ty::Float)?;
                let cy = self.conv(&vy, &Ty::Float)?;
                let f = if sub { "mul_sub" } else { "mul_add" };
                // Calls keep source order: when the accumulator is the left
                // operand and both sides call, the accumulator's calls come
                // first (Rust would evaluate the receiver first).
                if std::ptr::eq(acc, &**a)
                    && call_weight(&cacc) > 0
                    && call_weight(&cx) + call_weight(&cy) > 0
                {
                    return Ok(v(
                        format!(
                            "{{\n    let __acc = {cacc};\n    {}.{f}({cy}, __acc)\n}}",
                            paren(&cx)
                        ),
                        Ty::Float,
                    ));
                }
                Ok(v(format!("{}.{f}({cy}, {cacc})", paren(&cx)), Ty::Float))
            }
            Expr::Binary(op, a, b) => {
                let saved = self.record_literals;
                if matches!(*op, "&" | "|" | "^" | "<<" | ">>") {
                    self.record_literals = false;
                }
                let va = self.rv(a)?;
                let vb = self.rv(b)?;
                self.record_literals = saved;
                // Both operands call: MWCC evaluates the bigger subtree
                // first (`TEX0(.., calc_2n(512), calc_2n(224), ..)` calls
                // for 512 first), so bind the right one first when it is
                // bigger. Double arithmetic orders its own calls in `binop`.
                if !matches!(va.ty, Ty::Double)
                    && !matches!(vb.ty, Ty::Double)
                    && call_weight(&va.code) > 0
                    && call_weight(&vb.code) > 0
                    && live_leaves(b) > live_leaves(a)
                {
                    let n = self.tmpname();
                    let rt = rust_ty(&vb.ty)?;
                    let first = vb.code.clone();
                    let res = self.binop(
                        op,
                        va,
                        V {
                            code: n.clone(),
                            ..vb
                        },
                    )?;
                    return Ok(V {
                        code: format!("{{\n    let {n}: {rt} = {first};\n    {}\n}}", res.code),
                        ..res
                    });
                }
                // MWCC puts the simpler operand of a float multiply first
                // (constants, then variables and loads, then computed
                // values). EE `mul.s` truncation is not commutative, so the
                // operand order has to follow the retail instruction.
                // A product with a constant factor on the left of a chain
                // stays first: `2.0f * r * cos` is `mul (2r), cos` in retail
                // (make_light_view_mat 0x3c6c04, weapon_throw_spd_calc2
                // 0x1b5050); `w * (0.5f * x)` still puts `w` first.
                if *op == "*"
                    && va.ty == Ty::Float
                    && vb.ty == Ty::Float
                    && mul_rank(a) > mul_rank(b)
                    && !const_product(a)
                {
                    return self.binop(op, vb, va);
                }
                self.binop(op, va, vb)
            }
            Expr::Assign(op, l, r) => {
                let s = self.assign(op, l, r)?;
                let lv = self.lv(l)?;
                let cur = self.read(&lv)?;
                let n = self.tmpname();
                let rt = rust_ty(&cur.ty)?;
                Ok(v(
                    format!(
                        "{{\n    {}\n    let {n}: {rt} = {};\n    {n}\n}}",
                        s.replace('\n', "\n    "),
                        cur.code
                    ),
                    cur.ty,
                ))
            }
            Expr::Cond(c, a, b) => {
                let cc = self.cond(c)?;
                // Each arm's side effects stay inside its own branch.
                let mark = self.out.len();
                let va = self.rv(a)?;
                let pre_a: Vec<String> = self.out.drain(mark..).collect();
                let vb = self.rv(b)?;
                let pre_b: Vec<String> = self.out.drain(mark..).collect();
                let t = if va.ty.is_arith() && vb.ty.is_arith() {
                    arith_ty(&va.ty, &vb.ty)
                } else if va.ty.is_ptr() {
                    va.ty.clone()
                } else {
                    vb.ty.clone()
                };
                let ca = with_pre(&pre_a, self.conv(&va, &t)?);
                let cb = with_pre(&pre_b, self.conv(&vb, &t)?);
                Ok(v(format!("(if {cc} {{ {ca} }} else {{ {cb} }})"), t))
            }
            Expr::Cast(t, a) => {
                let val = self.rv(a)?;
                if *t == Ty::Void {
                    return Ok(v(format!("{{ let _ = {}; }}", val.code), Ty::Void));
                }
                let t = match t {
                    Ty::Array(e, _) => Ty::Ptr(e.clone()),
                    o => o.clone(),
                };
                let c = self.conv(&val, &t)?;
                let mut out = v(c, t.clone());
                if t.is_int() {
                    out.ilit = val.ilit.map(|x| truncate(x, &t));
                }
                if t.is_float() {
                    out.flit = val.flit;
                }
                Ok(out)
            }
            Expr::SizeofTy(t) => {
                let s = self.size_of(t)?;
                Ok(V {
                    code: format!("{}u32", hex(s)),
                    ty: UINT,
                    ilit: Some(s as i128),
                    flit: None,
                    dlit: None,
                })
            }
            Expr::SizeofExpr(a) => {
                let t = self.type_of(a)?;
                let s = self.size_of(&t)?;
                Ok(V {
                    code: format!("{}u32", hex(s)),
                    ty: UINT,
                    ilit: Some(s as i128),
                    flit: None,
                    dlit: None,
                })
            }
            Expr::Call(f, args) => self.call(f, args),
            Expr::Comma(a, b) => {
                self.expr_stmt(a)?;
                self.rv(b)
            }
        }
    }

    /// Type of an expression without generating code (for sizeof).
    /// MWCC's `madd.s`/`msub.s` fusion of `L + R` / `L - R`: returns the
    /// product that goes to `madd`/`msub`, the expression that ends up in
    /// the accumulator (via `mula`/`adda`), and whether it subtracts.
    /// Products that appear more than once in the function are CSE'd by the
    /// compiler and never fused.
    fn fuse_plan<'e>(
        &self,
        op: &str,
        a: &'e Expr,
        b: &'e Expr,
    ) -> Option<(&'e Expr, &'e Expr, bool)> {
        let prod = |e: &Expr| {
            matches!(e, Expr::Binary("*", ..))
                && self.body_dbg.matches(&format!("{e:?}")).count() == 1
        };
        let sum = |e: &Expr| matches!(e, Expr::Binary("+" | "-", ..));
        match op {
            // Both products: MWCC computes the bigger one first into the
            // accumulator (`mula`) and fuses the other (`madd`); a tie keeps
            // the left one in the accumulator.
            "+" if prod(a) && prod(b) => Some(if leaves(a) >= leaves(b) {
                (b, a, false)
            } else {
                (a, b, false)
            }),
            "+" if sum(a) && prod(b) => Some((b, a, false)),
            "-" if prod(b) && (prod(a) || sum(a)) => Some((b, a, true)),
            _ => None,
        }
    }

    fn type_of(&mut self, e: &Expr) -> E<Ty> {
        let saved = (self.out.len(), self.tmp, self.cands.len());
        let r = match self.lv(e) {
            Ok(L::Var(_, t)) | Ok(L::Mem(_, t, _)) => Ok(t),
            Err(_) => self.rv(e).map(|v| v.ty),
        };
        self.out.truncate(saved.0);
        self.cands.truncate(saved.2);
        r
    }

    /// Stores the constant `&C::f` into a pointer to member function at
    /// `addr`: `{ 0, -1, f }`, or `{ 0, vtable slot, vptr offset }` for a
    /// virtual `f` (MWCC's layout, as `__ptmf_scall` reads it).
    fn ptmf_const(&mut self, addr: &str, c: &str, f: &str) -> E<String> {
        let r = *self
            .u()
            .record_names
            .get(c)
            .ok_or_else(|| format!("unknown class {c}"))?;
        let (vofs, func) = match self.u().vslot(r, f) {
            Some((vptr, slot)) => (slot as i32, vptr),
            None => (-1, self.method_addr(r, f)?),
        };
        Ok(format!(
            "{{\n    let __a = {addr};\n    m.w_i32(__a, 0);\n    m.w_i32(__a.wrapping_add(4), {vofs}i32);\n    m.w_u32(__a.wrapping_add(8), {func:#x}u32);\n}}"
        ))
    }

    /// Placement `new (place) T`: MWCC calls `operator new(size, place)`
    /// and, when that returns non-null, runs the implicit constructor
    /// inline, which only stores each class's vtable pointer, base first.
    fn placement_new(&mut self, place: &Expr, t: &Ty) -> E<V> {
        let Ty::Rec(r) = t else {
            return Err("placement new of a non-class".into());
        };
        let size = self.size_of(t)?;
        // The primary-base chain, most derived first, with each class's
        // offset in the object.
        let mut chain = vec![(*r, 0u32)];
        loop {
            let (c, off) = *chain.last().unwrap();
            let rec = &self.u().records[c];
            if rec.methods.iter().any(|m| m.name == rec.name) {
                return Err(format!("placement new of {} runs a constructor", rec.name));
            }
            if rec.bases.len() > 1 {
                return Err("placement new of a class with several bases".into());
            }
            match rec.bases.first() {
                Some(&(b, boff)) => chain.push((b, off + boff)),
                None => break,
            }
        }
        let mut stores = Vec::new();
        for &(c, off) in chain.iter().rev() {
            let u = self.u();
            let rec = &u.records[c];
            let has_vptr = rec.has_virtual || rec.fields.iter().any(|f| f.name == "__vptr");
            if !has_vptr {
                continue;
            }
            let Some(vo) = u.vptr_offset(c) else {
                continue;
            };
            let sym = format!("__vt__{}{}", rec.name.len(), rec.name);
            let vt = self
                .sym_addr(&sym)
                .map_err(|_| format!("no address for {sym}"))?;
            stores.push(format!(
                "m.w_u32(__r.wrapping_add({:#x}), {vt:#x}u32);",
                off + vo
            ));
        }
        let pv = self.rv(place)?;
        let pc = self.conv(&pv, &Ty::Void.ptr())?;
        let nw = self.sym_addr("__nw__FUiPv")?;
        self.notes.insert(
            "placement new: calls operator new, then the implicit constructor's vtable stores"
                .into(),
        );
        let ctor = if stores.is_empty() {
            String::new()
        } else {
            format!(
                "\n    if __r != 0 {{\n        {}\n    }}",
                stores.join("\n        ")
            )
        };
        Ok(v(
            format!(
                "{{\n    let __p: u32 = {pc};\n    let __r: u32 = m.call({nw:#x}, &[rt::sx({size:#x}), rt::sx(__p)], &[]).0 as u32;{ctor}\n    __r\n}}"
            ),
            t.clone().ptr(),
        ))
    }

    fn unary(&mut self, op: &str, a: &Expr) -> E<V> {
        match op {
            "&" => {
                if let Expr::Ident(n) = a {
                    if self.lookup_local(n).is_none() && self.u().protos.contains_key(n) {
                        let ft = self.u().protos[n].clone();
                        let addr = self.sym_addr(n)?;
                        return Ok(v(format!("{addr:#x}u32"), Ty::Func(Box::new(ft)).ptr()));
                    }
                }
                match self.lv(a)? {
                    L::Mem(addr, t, None) => Ok(v(addr, t.ptr())),
                    L::Mem(..) => Err("address of a bitfield".into()),
                    L::Var(n, _) => Err(format!("address of register local {n}")),
                }
            }
            "*" => {
                let l = self.lv(&Expr::Unary("*", Box::new(a.clone())))?;
                self.read(&l)
            }
            "++" | "--" => {
                let l = self.lv(a)?;
                let (l2, pre) = self.pin(&l);
                let st = self.incdec(&l2, op)?;
                let cur = self.read(&l2)?;
                let n = self.tmpname();
                let rt = rust_ty(&cur.ty)?;
                Ok(v(
                    format!(
                        "{{\n    {pre}\n    {}\n    let {n}: {rt} = {};\n    {n}\n}}",
                        st.replace('\n', "\n    "),
                        cur.code
                    ),
                    cur.ty,
                ))
            }
            "!" => {
                let c = self.cond(a)?;
                Ok(v(format!("!{}", paren(&c)), Ty::Bool))
            }
            "-" => {
                let val = self.rv(a)?;
                if matches!(val.ty, Ty::Double) {
                    let Some(b) = val.dlit else {
                        // Inline: the original flips the sign bit with an `xor`.
                        return Ok(v(
                            format!("({} ^ (1u64 << 63))", paren(&val.code)),
                            Ty::Double,
                        ));
                    };
                    let b = b ^ (1 << 63);
                    return Ok(V {
                        code: double_lit(b),
                        ty: Ty::Double,
                        ilit: None,
                        flit: None,
                        dlit: Some(b),
                    });
                }
                if val.ty.is_float() {
                    if let Some(b) = val.flit {
                        return Ok(V {
                            code: float_lit(b ^ 0x8000_0000),
                            ty: Ty::Float,
                            ilit: None,
                            flit: Some(b ^ 0x8000_0000),
                            dlit: None,
                        });
                    }
                    return Ok(v(format!("(-{})", paren(&val.code)), Ty::Float));
                }
                let t = promote(&val.ty);
                if let Some(x) = val.ilit {
                    let r = truncate(-x, &t);
                    return Ok(V {
                        code: int_lit(r, &t),
                        ty: t,
                        ilit: Some(r),
                        flit: None,
                        dlit: None,
                    });
                }
                let c = self.conv(&val, &t)?;
                Ok(v(format!("{}.wrapping_neg()", paren(&c)), t))
            }
            "+" => {
                let val = self.rv(a)?;
                let t = promote(&val.ty);
                let c = self.conv(&val, &t)?;
                Ok(v(c, t))
            }
            "~" => {
                let val = self.rv(a)?;
                let t = promote(&val.ty);
                if let Some(x) = val.ilit {
                    let r = truncate(!x, &t);
                    return Ok(V {
                        code: int_lit(r, &t),
                        ty: t,
                        ilit: Some(r),
                        flit: None,
                        dlit: None,
                    });
                }
                let c = self.conv(&val, &t)?;
                Ok(v(format!("!{}", paren(&c)), t))
            }
            _ => Err(format!("unary {op}")),
        }
    }

    pub fn cond(&mut self, e: &Expr) -> E<String> {
        let val = self.rv(e)?;
        self.conv(&val, &Ty::Bool)
    }

    fn ptr_add(&mut self, p: &str, i: &V, et: &Ty, op: &str) -> E<String> {
        let size = if matches!(et, Ty::Void) {
            1
        } else {
            self.size_of(et)?
        };
        if let Some(x) = i.ilit {
            let off = (x as i64).wrapping_mul(size as i64);
            let off = if op == "-" { -off } else { off };
            if off == 0 {
                return Ok(p.to_string());
            }
            return Ok(if off < 0 {
                format!("{}.wrapping_sub({})", paren(p), hex((-off) as u32))
            } else {
                format!("{}.wrapping_add({})", paren(p), hex(off as u32))
            });
        }
        let ic = self.conv(i, &UINT)?;
        let scaled = if size == 1 {
            ic
        } else {
            format!("{}.wrapping_mul({})", paren(&ic), hex(size))
        };
        let f = if op == "-" {
            "wrapping_sub"
        } else {
            "wrapping_add"
        };
        Ok(format!("{}.{f}({scaled})", paren(p)))
    }

    fn binop(&mut self, op: &str, a: V, b: V) -> E<V> {
        // Pointer arithmetic.
        if let (Ty::Ptr(et), true) = (&a.ty, b.ty.is_int()) {
            if op == "+" || op == "-" {
                let et = (**et).clone();
                let c = self.ptr_add(&a.code, &b, &et, op)?;
                return Ok(v(c, a.ty.clone()));
            }
        }
        if let (true, Ty::Ptr(et)) = (a.ty.is_int(), &b.ty) {
            if op == "+" {
                let et = (**et).clone();
                let c = self.ptr_add(&b.code, &a, &et, op)?;
                return Ok(v(c, b.ty.clone()));
            }
        }
        if let (Ty::Ptr(et), Ty::Ptr(_)) = (&a.ty, &b.ty) {
            if op == "-" {
                let size = self.size_of(et).unwrap_or(1).max(1);
                return Ok(v(
                    format!(
                        "({}.wrapping_sub({}) as i32 / {size})",
                        paren(&a.code),
                        b.code
                    ),
                    INT,
                ));
            }
        }
        let is_cmp = matches!(op, "<" | ">" | "<=" | ">=" | "==" | "!=");
        // Pointer comparisons (and with integer zero).
        if is_cmp
            && (a.ty.is_ptr()
                || b.ty.is_ptr()
                || matches!(a.ty, Ty::Func(_))
                || matches!(b.ty, Ty::Func(_)))
        {
            let ca = self.conv(&a, &UINT)?;
            let cb = self.conv(&b, &UINT)?;
            return Ok(v(format!("({ca} {op} {cb})"), Ty::Bool));
        }
        if !(a.ty.is_arith() && b.ty.is_arith()) {
            return Err(format!("operator {op} on {:?} and {:?}", a.ty, b.ty));
        }
        if matches!(op, "<<" | ">>") {
            let t = promote(&a.ty);
            let ca = self.conv(&a, &t)?;
            let cb = self.conv(&b, &UINT)?;
            if let (Some(x), Some(y)) = (a.ilit, b.ilit) {
                let r = if op == "<<" {
                    truncate(x << (y & 127), &t)
                } else {
                    truncate(x >> (y & 127), &t)
                };
                return Ok(V {
                    code: int_lit(r, &t),
                    ty: t,
                    ilit: Some(r),
                    flit: None,
                    dlit: None,
                });
            }
            let f = if op == "<<" {
                "wrapping_shl"
            } else {
                "wrapping_shr"
            };
            return Ok(v(format!("{}.{f}({cb})", paren(&ca)), t));
        }
        let mut t = arith_ty(&a.ty, &b.ty);
        if matches!(t, Ty::Double) && is_cmp {
            // A comparison of values that are exactly floats needs no
            // double arithmetic; the compiler compares them as floats.
            if !(exact_float(&a) && exact_float(&b)) {
                return Err("double comparison".into());
            }
            t = Ty::Float;
        }
        if matches!(t, Ty::Double) {
            let lit = |x: &V| {
                x.dlit
                    .map(f64::from_bits)
                    .or(x.flit.map(|b| f32::from_bits(b) as f64))
                    .or(x.ilit.map(|i| i as f64))
            };
            if let (Some(x), Some(y)) = (lit(&a), lit(&b)) {
                let r = match op {
                    "+" => x + y,
                    "-" => x - y,
                    "*" => x * y,
                    "/" => x / y,
                    _ => return Err(format!("double operator {op}")),
                };
                return Ok(V {
                    code: double_lit(r.to_bits()),
                    ty: Ty::Double,
                    ilit: None,
                    flit: None,
                    dlit: Some(r.to_bits()),
                });
            }
            // MWCC passes a constant operand of a commutative operation
            // first.
            let is_lit = |x: &V| x.dlit.is_some() || x.flit.is_some() || x.ilit.is_some();
            let (a, b) = if matches!(op, "+" | "*") && is_lit(&b) && !is_lit(&a) {
                (b, a)
            } else {
                (a, b)
            };
            let ca = self.conv(&a, &Ty::Double)?;
            let cb = self.conv(&b, &Ty::Double)?;
            let f = match op {
                "+" => "dp_add",
                "-" => "dp_sub",
                "*" => "dp_mul",
                "/" => "dp_div",
                _ => return Err(format!("double operator {op}")),
            };
            self.notes.insert(
                "double arithmetic: calls the soft-double runtime as the original does".into(),
            );
            let body = if call_weight(&cb) > call_weight(&ca) {
                format!("let __y = {cb};\n    let __x = {ca};")
            } else {
                format!("let __x = {ca};\n    let __y = {cb};")
            };
            return Ok(v(
                format!("{{\n    {body}\n    m.{f}(__x, __y)\n}}"),
                Ty::Double,
            ));
        }
        if t.is_float() {
            if let (Some(x), Some(y)) = (
                a.flit.or(a.ilit.map(|i| (i as f32).to_bits())),
                b.flit.or(b.ilit.map(|i| (i as f32).to_bits())),
            ) {
                // Constant folding the compiler did with IEEE arithmetic.
                let (fx, fy) = (f32::from_bits(x), f32::from_bits(y));
                let r = match op {
                    "+" => Some(fx + fy),
                    "-" => Some(fx - fy),
                    "*" => Some(fx * fy),
                    "/" => Some(fx / fy),
                    _ => None,
                };
                if let Some(r) = r {
                    return Ok(V {
                        code: float_lit(r.to_bits()),
                        ty: Ty::Float,
                        ilit: None,
                        flit: Some(r.to_bits()),
                        dlit: None,
                    });
                }
            }
            let ca = self.conv(&a, &Ty::Float)?;
            let cb = self.conv(&b, &Ty::Float)?;
            return Ok(match op {
                "+" | "-" | "*" | "/" => v(format!("({ca} {op} {cb})"), Ty::Float),
                "<" => v(format!("{}.ps2_lt({cb})", paren(&ca)), Ty::Bool),
                ">" => v(format!("{}.ps2_lt({ca})", paren(&cb)), Ty::Bool),
                "<=" => v(format!("{}.ps2_le({cb})", paren(&ca)), Ty::Bool),
                ">=" => v(format!("{}.ps2_le({ca})", paren(&cb)), Ty::Bool),
                "==" => v(format!("{}.ps2_eq({cb})", paren(&ca)), Ty::Bool),
                "!=" => v(format!("!{}.ps2_eq({cb})", paren(&ca)), Ty::Bool),
                _ => return Err(format!("float operator {op}")),
            });
        }
        if let (Some(x), Some(y)) = (a.ilit, b.ilit) {
            let r = match op {
                "+" => Some(x + y),
                "-" => Some(x - y),
                "*" => Some(x * y),
                "&" => Some(x & y),
                "|" => Some(x | y),
                "^" => Some(x ^ y),
                "/" if y != 0 => Some(x / y),
                _ => None,
            };
            if let Some(r) = r {
                let r = truncate(r, &t);
                return Ok(V {
                    code: int_lit(r, &t),
                    ty: t,
                    ilit: Some(r),
                    flit: None,
                    dlit: None,
                });
            }
        }
        let ca = self.conv(&a, &t)?;
        let cb = self.conv(&b, &t)?;
        let rt = rust_ty(&t)?;
        let signed = matches!(t, Ty::Int(_, true));
        // 64-bit multiply and divide: MWCC calls libgcc's helpers (both
        // operands and the result in one register each); the build names
        // their addresses.
        if matches!(t, Ty::Int(8, _)) {
            let helper = match (op, signed) {
                ("*", _) => Some("__muldi3"),
                ("/", true) => Some("__divdi3"),
                ("/", false) => Some("__udivdi3"),
                ("%", true) => Some("__moddi3"),
                ("%", false) => Some("__umoddi3"),
                _ => None,
            };
            if let Some(a) = helper.and_then(|h| self.env.syms.get(h).copied()) {
                return Ok(v(
                    format!(
                        "{{\n    let __x = ({ca}) as u64;\n    let __y = ({cb}) as u64;\n    m.call({a:#x}, &[__x, __y], &[]).0 as {rt}\n}}"
                    ),
                    t,
                ));
            }
        }
        Ok(match op {
            "+" => v(format!("{}.wrapping_add({cb})", paren(&ca)), t),
            "-" => v(format!("{}.wrapping_sub({cb})", paren(&ca)), t),
            "*" => v(format!("{}.wrapping_mul({cb})", paren(&ca)), t),
            "/" | "%" => {
                let f = match (op, rt) {
                    ("/", "i32") => "rt::div_s32",
                    ("%", "i32") => "rt::rem_s32",
                    ("/", "u32") => "rt::div_u32",
                    ("%", "u32") => "rt::rem_u32",
                    _ => return Err(format!("64-bit {op}")),
                };
                v(format!("{f}({ca}, {cb})"), t)
            }
            "&" | "|" | "^" => v(format!("({ca} {op} {cb})"), t),
            "<" | ">" | "<=" | ">=" | "==" | "!=" => {
                let _ = signed;
                v(format!("({ca} {op} {cb})"), Ty::Bool)
            }
            _ => return Err(format!("operator {op}")),
        })
    }

    // ---------- calls ----------

    fn call(&mut self, f: &Expr, args: &[Expr]) -> E<V> {
        // Intrinsics.
        if let Expr::Ident(n) = f {
            if n == "__I_nop" {
                return Ok(v("()", Ty::Void));
            }
            // Float intrinsics the compiler expands inline (`sqrt.s`, `abs.s`).
            // Not `fabsf` when the build links it to libm's address: then the
            // retail code makes a real `jal` to it. (`sqrtf` is always
            // `sqrt.s`; its few `--defsym`s are placeholders that point
            // into the middle of other code.)
            let defined = self.u().functions.iter().any(|x| x.name == *n);
            let linked = n == "fabsf" && self.env.syms.get(n).is_some_and(|&a| a != 0);
            if !defined
                && !linked
                && args.len() == 1
                && matches!(
                    n.as_str(),
                    "sqrtf" | "fabsf" | "__builtin_sqrtf" | "__builtin_fabsf"
                )
            {
                let a = self.rv(&args[0])?;
                let c = self.conv(&a, &Ty::Float)?;
                let m = if n.contains("sqrt") { "sqrt" } else { "abs" };
                return Ok(v(format!("{}.{m}()", paren(&c)), Ty::Float));
            }
        }
        self.call_nargs = args.len();
        let mut tys = Vec::new();
        let saved_tmp = self.tmp;
        for a in args {
            match self.type_of(a) {
                Ok(Ty::Array(e, _)) => tys.push(Ty::Ptr(e)),
                Ok(t) => tys.push(t),
                Err(_) => {
                    tys.clear();
                    break;
                }
            }
        }
        self.tmp = saved_tmp;
        self.call_arg_tys = tys;
        // Resolve the callee.
        enum Callee {
            Helper(HelperKey, FnTy, Option<String>),
            Extern(u32, FnTy, Option<String>),
            Indirect(String, FnTy),
            /// Through the vtable: vptr at `this + off`, entry at `vptr + slot`.
            Virtual(u32, u32, FnTy, Option<String>),
        }
        // For `__ptmf_scall`: the address of the 12-byte member pointer.
        let mut ptmf_entry: Option<String> = None;
        let callee = match f {
            Expr::Ident(n) if self.lookup_local(n).is_none() => {
                // Implicit this->method() inside a member function.
                let mut found = None;
                let mut virt = None;
                if let Some(c) = self.f.class {
                    if let Some((mth, owner)) = self.find_method_fit(c, n) {
                        let this = if mth.is_static {
                            None
                        } else {
                            Some("this".to_string())
                        };
                        if mth.is_virtual && this.is_some() {
                            if let Some((off, slot)) = self.u().vslot(c, n) {
                                let ty = self
                                    .pick_fn(Some(owner), n)
                                    .map_or_else(|| mth.ty.clone(), |f| f.ty.clone());
                                virt = Some(Callee::Virtual(off, slot, ty, this.clone()));
                            }
                        }
                        found = Some(self.method_callee(owner, n, &mth.ty, this)?);
                    }
                }
                if let Some(v) = virt {
                    v
                } else {
                    match found {
                        Some(x) => match x {
                            (Some(key), t, th) => Callee::Helper(key, t, th),
                            (None, t, th) => {
                                Callee::Extern(self.method_addr(self.f.class.unwrap(), n)?, t, th)
                            }
                        },
                        None => {
                            if let Some(func) = self
                                .pick_fn(None, n)
                                .filter(|x| x.is_inline || self.sym_addr(n).is_err())
                            {
                                Callee::Helper(
                                    HelperKey {
                                        class: None,
                                        name: n.clone(),
                                        arity: func.ty.params.len(),
                                    },
                                    func.ty.clone(),
                                    None,
                                )
                            } else if let Some(ft) = self
                                .pick_fn(None, n)
                                .map(|x| x.ty.clone())
                                .or_else(|| self.u().protos.get(n).cloned())
                            {
                                Callee::Extern(self.sym_addr(n)?, ft, None)
                            } else {
                                let val = self.rv(f)?;
                                match val.ty {
                                    Ty::Ptr(t) => match *t {
                                        Ty::Func(ft) => Callee::Indirect(val.code, *ft),
                                        _ => return Err(format!("call through non-function {n}")),
                                    },
                                    Ty::Func(ft) => Callee::Indirect(val.code, *ft),
                                    _ => return Err(format!("call of non-function {n}")),
                                }
                            }
                        }
                    }
                }
            }
            Expr::Member(obj, name, arrow) => {
                // Method call, or a call through a function-pointer member.
                let objt = if *arrow {
                    let ov = self.rv(obj)?;
                    match ov.ty {
                        Ty::Ptr(t) => Some((ov.code, *t)),
                        _ => None,
                    }
                } else {
                    match self.lv(obj)? {
                        L::Mem(a, t, _) => Some((a, t)),
                        _ => None,
                    }
                };
                let Some((ocode, Ty::Rec(r))) = objt else {
                    return Err("method call on a non-object".into());
                };
                // `p->Class::method()`: named statically, so a direct call.
                let qualified = name.starts_with(crate::parse::QUALIFIED);
                let name = &name.trim_start_matches(crate::parse::QUALIFIED).to_string();
                if let Some((mth, owner)) = self.find_method_fit(r, name) {
                    let this = if mth.is_static { None } else { Some(ocode) };
                    let vs = if mth.is_virtual && *arrow && this.is_some() && !qualified {
                        self.u().vslot(r, name)
                    } else {
                        None
                    };
                    if let Some((off, slot)) = vs {
                        let ty = self
                            .pick_fn(Some(owner), name)
                            .map_or_else(|| mth.ty.clone(), |f| f.ty.clone());
                        Callee::Virtual(off, slot, ty, this)
                    } else {
                        match self.method_callee(owner, name, &mth.ty, this)? {
                            (Some(key), t, th) => Callee::Helper(key, t, th),
                            (None, t, th) => Callee::Extern(self.method_addr(r, name)?, t, th),
                        }
                    }
                } else {
                    let val = self.rv(f)?;
                    match val.ty {
                        Ty::Ptr(t) => match *t {
                            Ty::Func(ft) => Callee::Indirect(val.code, *ft),
                            _ => return Err("call through a non-function member".into()),
                        },
                        _ => return Err(format!("no method {name}")),
                    }
                }
            }
            Expr::Scoped(c, n) => {
                let r = *self
                    .u()
                    .record_names
                    .get(c)
                    .ok_or_else(|| format!("unknown class {c}"))?;
                let (mth, owner) = self
                    .find_method_fit(r, n)
                    .ok_or_else(|| format!("no method {c}::{n}"))?;
                let this = if mth.is_static {
                    None
                } else {
                    Some("this".to_string())
                };
                match self.method_callee(owner, n, &mth.ty, this)? {
                    (Some(key), t, th) => Callee::Helper(key, t, th),
                    (None, t, th) => Callee::Extern(self.method_addr(r, n)?, t, th),
                }
            }
            // `(obj->*pmf)(args)`: MWCC calls its `__ptmf_scall` helper
            // with `this` in `$a0` and the pointer's address in `$t9`,
            // which a guest call cannot carry (the hand port of
            // `classSAVELOAD` makes the same call).
            Expr::Binary(op @ ("->*" | ".*"), o, p) => {
                let ov = if *op == "->*" {
                    self.rv(o)?
                } else {
                    self.unary("&", o)?
                };
                let pv = self.rv(p)?;
                let Ty::Rec(r) = pv.ty else {
                    return Err("call through a non-member pointer".into());
                };
                let ft = self.u().records[r]
                    .methods
                    .iter()
                    .find(|m| m.name == "__call")
                    .map(|m| m.ty.clone())
                    .ok_or("call through a non-member pointer")?;
                self.notes.insert(
                    "calls through a pointer to member function via `__ptmf_scall` (0x100390): the original passes the member pointer's address in `$t9`; the port passes it as the third argument, after `this` and `$a1`, which the runtime reads instead".into(),
                );
                let ev = self.unary("&", p)?;
                ptmf_entry = Some(self.conv(&ev, &UINT)?);
                let this = self.conv(&ov, &UINT)?;
                Callee::Extern(PTMF_SCALL, ft, Some(this))
            }
            other => {
                let val = self.rv(other)?;
                match val.ty {
                    Ty::Ptr(t) => match *t {
                        Ty::Func(ft) => Callee::Indirect(val.code, *ft),
                        _ => return Err("call through a non-function pointer".into()),
                    },
                    Ty::Func(ft) => Callee::Indirect(val.code, *ft),
                    _ => return Err("call of a non-function".into()),
                }
            }
        };
        let (ft, this) = match &callee {
            Callee::Helper(_, t, th) | Callee::Extern(_, t, th) | Callee::Virtual(_, _, t, th) => {
                (t.clone(), th.clone())
            }
            Callee::Indirect(_, t) => (t.clone(), None),
        };
        // Default arguments the call leaves out.
        let mut full: Vec<Expr> = args.to_vec();
        if full.len() < ft.params.len() {
            let name = match f {
                Expr::Ident(n) => Some((self.f.class, n.clone())),
                Expr::Member(_, n, _) => Some((
                    None,
                    n.trim_start_matches(crate::parse::QUALIFIED).to_string(),
                )),
                Expr::Scoped(_, n) => Some((None, n.clone())),
                _ => None,
            };
            let defs: Option<Vec<Option<Expr>>> = name.and_then(|(cls, n)| {
                let np = ft.params.len();
                self.u()
                    .functions
                    .iter()
                    .filter(|x| {
                        x.name == n
                            && x.ty.params.len() == np
                            && (cls.is_none() || x.class == cls || x.class.is_none())
                    })
                    .map(|x| x.defaults.clone())
                    .find(|d| d.len() == np)
                    .or_else(|| self.u().proto_defaults.get(&n).cloned())
            });
            if let Some(d) = defs {
                for i in full.len()..ft.params.len() {
                    match d.get(i).cloned().flatten() {
                        Some(e) => full.push(e),
                        None => return Err(format!("call misses argument {i}")),
                    }
                }
            }
        }
        let args = &full[..];
        // Evaluate arguments into temporaries, left to right.
        let mut pre = Vec::new();
        let mut names = Vec::new();
        let mut kinds = Vec::new();
        if let Some(th) = &this {
            let n = self.tmpname();
            pre.push(format!("let {n}: u32 = {th};"));
            names.push(n);
            kinds.push(UINT.ptr());
        }
        // MWCC evaluates the arguments of an inline helper last first. It
        // only shows when more than one of them writes memory:
        // `fade_set(p, a, spread(x, RAND_STEP()), spread(y, RAND_STEP() >>
        // 3), ..)` steps the generator for the last argument first
        // (efc_set_particle_move 0x18a6b8).
        let reverse = matches!(callee, Callee::Helper(..))
            && args.iter().filter(|a| writes(a)).count() > 1;
        let mut slots: Vec<Option<(String, Ty)>> = vec![None; args.len()];
        let order: Vec<usize> = if reverse {
            (0..args.len()).rev().collect()
        } else {
            (0..args.len()).collect()
        };
        for &i in &order {
            let a = &args[i];
            let val = self.rv(a)?;
            let pt = match ft.params.get(i) {
                Some(t) => t.clone(),
                None => {
                    if val.ty.is_float() {
                        Ty::Float
                    } else {
                        promote(&val.ty)
                    }
                }
            };
            let pt = match pt {
                Ty::Array(e, _) => Ty::Ptr(e),
                t => t,
            };
            if let Ty::Rec(_) = pt {
                return Err("struct passed by value".into());
            }
            let c = self.conv(&val, &pt)?;
            let n = self.tmpname();
            pre.push(format!("let {n}: {} = {c};", rust_ty(&pt)?));
            slots[i] = Some((n, pt));
        }
        for (n, pt) in slots.into_iter().flatten() {
            names.push(n);
            kinds.push(pt);
        }
        if let Some(entry) = ptmf_entry {
            // `[this, $a1, entry]`: the runtime forwards `this` (adjusted)
            // and `$a1` to the target. With no argument `$a1` is whatever
            // the original left there; the target does not read it.
            if args.len() > 1 {
                return Err("call through a member pointer with more than one argument".into());
            }
            if args.is_empty() {
                names.push("0u32".into());
                kinds.push(UINT);
            }
            let n = self.tmpname();
            pre.push(format!("let {n}: u32 = {entry};"));
            names.push(n);
            kinds.push(UINT);
        }
        let ret = ft.ret.clone();
        let call = match callee {
            Callee::Helper(key, _, _) => {
                let rn = self
                    .helper_names
                    .get(&key)
                    .cloned()
                    .ok_or_else(|| format!("helper {} not available", key.name))?;
                self.helpers.insert(key);
                format!(
                    "{rn}(m{}{})",
                    if names.is_empty() { "" } else { ", " },
                    names.join(", ")
                )
            }
            // A callee whose mangled name takes more arguments than the
            // decomp passes: the registers past the declared ones keep this
            // function's own incoming values, as the original leaves them
            // (`area0a0_prog` calls `retail_area0a0_init__FP9classAREAi`
            // with one argument; `$a1` still holds `rno`).
            Callee::Extern(addr, ..) => {
                let c = self.ext_call(&format!("{addr:#x}"), &names, &kinds, &ret)?;
                let real = match f {
                    Expr::Ident(n) => n.rsplit_once("__F").and_then(|(_, p)| mangled_count(p)),
                    _ => None,
                };
                // A tail call (`j`) passes every argument register the
                // retail callee takes, whatever the decomp declared: the
                // ones it does not set still hold this function's own
                // incoming values (analog_rad_dist_get forwards `$a3`,
                // `$t0`, `$t1` and `$f12` to 0x12cad0).
                let (pi, pf) = kinds.iter().fold((0, 0), |(i, fl), k| {
                    if *k == Ty::Float {
                        (i, fl + 1)
                    } else {
                        (i + 1, fl)
                    }
                });
                let short_tail = self.tail_callee.as_deref() == Some(format!("{f:?}").as_str())
                    && CALLEE_SIGS.with(|c| {
                        c.borrow()
                            .get(&addr)
                            .is_some_and(|&(ni, nf)| ni > pi || nf > pf)
                    });
                if short_tail {
                    self.notes.insert(
                        "tail call passes fewer arguments than the callee takes: the rest pass through from this function's own registers".into(),
                    );
                    c.replacen("m.call(", "m.call_through(", 1)
                } else if real.is_some_and(|r| r > names.len()) {
                    self.notes.insert(
                        "calls a function with fewer arguments than its mangled name declares: the rest pass through from this function's own registers".into(),
                    );
                    c.replacen("m.call(", "m.call_through(", 1)
                } else {
                    c
                }
            }
            Callee::Virtual(off, slot, ..) => {
                // `this` is the first temporary; load its vtable entry.
                let n = self.tmpname();
                pre.push(format!(
                    "let {n}: u32 = {{ let __vt = m.r_u32({}.wrapping_add({off:#x})); m.r_u32(__vt.wrapping_add({slot:#x})) }};",
                    names[0]
                ));
                self.notes
                    .insert("virtual calls dispatch through the object's vtable".into());
                self.ext_call(&n, &names, &kinds, &ret)?
            }
            Callee::Indirect(code, _) => {
                let n = self.tmpname();
                pre.insert(0, format!("let {n}: u32 = {code};"));
                self.notes.insert(
                    "calls through a pointer: argument registers the declared type does not use are passed through from this function's own arguments, as the original leaves them".into(),
                );
                self.ext_call(&n, &names, &kinds, &ret)?
                    .replacen("m.call(", "m.call_through(", 1)
            }
        };
        if pre.is_empty() {
            return Ok(v(call, ret));
        }
        Ok(v(
            format!("{{\n    {}\n    {call}\n}}", pre.join("\n    ")),
            ret,
        ))
    }

    fn ext_call(&mut self, addr: &str, names: &[String], kinds: &[Ty], ret: &Ty) -> E<String> {
        let mut ints = Vec::new();
        let mut floats = Vec::new();
        for (n, k) in names.iter().zip(kinds) {
            match k {
                Ty::Float => floats.push(n.clone()),
                Ty::Double => ints.push(n.clone()),
                Ty::Int(8, _) => ints.push(format!("{n} as u64")),
                // A 128-bit value takes two argument registers, low half
                // first (as the SDK's quadword arguments are read).
                Ty::Int(16, _) => {
                    ints.push(format!("{n} as u64"));
                    ints.push(format!("({n} >> 64) as u64"));
                }
                Ty::Bool => ints.push(format!("{n} as u64")),
                Ty::Int(_, true) => ints.push(format!("{n} as i64 as u64")),
                Ty::Int(_, false) if matches!(k, Ty::Int(4, false)) => {
                    ints.push(format!("rt::sx({n})"))
                }
                Ty::Int(..) => ints.push(format!("{n} as u64")),
                _ => ints.push(format!("rt::sx({n})")),
            }
        }
        let call = format!(
            "m.call({addr}, &[{}], &[{}])",
            ints.join(", "),
            floats.join(", ")
        );
        Ok(match ret {
            Ty::Void => format!("{{\n    let _ = {call};\n}}"),
            Ty::Float => format!("{call}.1"),
            Ty::Double => format!("{call}.0"),
            Ty::Bool => format!("({call}.0 as u8 != 0)"),
            t => format!("({call}.0 as {})", rust_ty(t)?),
        })
    }

    /// For a method: (helper key if its body is in this unit, type, this).
    fn method_callee(
        &self,
        owner: usize,
        name: &str,
        ty: &FnTy,
        this: Option<String>,
    ) -> E<(Option<HelperKey>, FnTy, Option<String>)> {
        // A retail function is called through the guest (so port-check can
        // isolate it); only inline bodies, or bodies with no known address,
        // are translated into this function as helpers.
        // A body in this unit counts only if a call with this many arguments
        // can reach it: an overload declared in the class but defined
        // elsewhere must keep its declared type.
        let n = self.call_nargs;
        let reaches = |f: &&Function| {
            f.ty.params.len() == n
                || (f.ty.params.len() > n
                    && f.defaults.len() == f.ty.params.len()
                    && f.defaults[n..].iter().all(Option::is_some))
                || ty.params.len() != n
        };
        let body = self
            .pick_fn(Some(owner), name)
            .filter(reaches)
            .filter(|f| f.is_inline || self.method_addr(owner, name).is_err());
        let ty = self
            .pick_fn(Some(owner), name)
            .filter(reaches)
            .map_or_else(|| ty.clone(), |f| f.ty.clone());
        let key = body.map(|f| HelperKey {
            class: Some(owner),
            name: name.to_string(),
            arity: f.ty.params.len(),
        });
        Ok((key, ty, this))
    }

    /// The function of this unit a call with `call_nargs` arguments reaches:
    /// the overload with that many parameters, else one whose missing
    /// parameters all have defaults.
    fn pick_fn(&self, class: Option<usize>, name: &str) -> Option<&'a Function> {
        let n = self.call_nargs;
        let unit: &'a Unit = self.env.unit;
        let mut c = unit
            .functions
            .iter()
            .filter(|f| f.class == class && f.name == name);
        let all: Vec<&'a Function> = c.by_ref().collect();
        // Overloads that differ only in float versus integer scalars
        // (`f(long, long)` / `f(float, float)`): the one the arguments fit.
        let same_count: Vec<&&'a Function> =
            all.iter().filter(|f| f.ty.params.len() == n).collect();
        if same_count.len() > 1 {
            let fits: Vec<_> = same_count
                .iter()
                .filter(|f| self.scalars_fit(&f.ty.params))
                .collect();
            if fits.len() == 1 {
                return Some(**fits[0]);
            }
        }
        all.iter()
            .find(|f| f.ty.params.len() == n)
            .or_else(|| {
                all.iter().find(|f| {
                    f.ty.params.len() > n
                        && f.defaults.len() == f.ty.params.len()
                        && f.defaults[n..].iter().all(Option::is_some)
                })
            })
            .or_else(|| all.first())
            .copied()
    }

    /// The method `name` of `rec` (or a base) a call reaches: the overload
    /// with the call's argument count, and among several such the one
    /// whose float / integer parameters the arguments fit.
    fn find_method_fit(&self, rec: usize, name: &str) -> Option<(crate::ast::Method, usize)> {
        let n = self.call_nargs;
        let mut recs = vec![rec];
        let mut i = 0;
        while i < recs.len() {
            let r = &self.u().records[recs[i]];
            let same: Vec<&crate::ast::Method> = r
                .methods
                .iter()
                .filter(|m| m.name == name && m.ty.params.len() == n)
                .collect();
            if same.len() > 1 {
                let fits: Vec<_> = same.iter().filter(|m| self.scalars_fit(&m.ty.params)).collect();
                if fits.len() == 1 {
                    return Some(((**fits[0]).clone(), recs[i]));
                }
            }
            if !same.is_empty() {
                break;
            }
            for &(b, _) in &r.bases {
                recs.push(b);
            }
            i += 1;
        }
        self.u().find_method_n(rec, name, n)
    }

    /// Whether the call's scalar arguments agree with `params` on float
    /// versus integer (pointers and unknown types are not judged).
    fn scalars_fit(&self, params: &[Ty]) -> bool {
        self.call_arg_tys.len() != params.len()
            || params.iter().zip(&self.call_arg_tys).all(|(p, a)| {
                !matches!((p, a), (Ty::Float, Ty::Int(..)) | (Ty::Int(..), Ty::Float))
            })
    }

    /// Address of an external method, from the `--defsym` list by its
    /// mangled-name prefix `name__<len>Class`.
    fn method_addr(&self, rec: usize, name: &str) -> E<u32> {
        let mut recs = vec![rec];
        let mut i = 0;
        while i < recs.len() {
            for &(b, _) in &self.u().records[recs[i]].bases {
                recs.push(b);
            }
            i += 1;
        }
        for r in recs {
            let cname = &self.u().records[r].name;
            let prefix = format!("{name}__{}{cname}", cname.len());
            let hits: Vec<_> = self
                .env
                .syms
                .iter()
                .filter(|(k, _)| k.starts_with(&prefix))
                .collect();
            if hits.len() == 1 {
                return Ok(*hits[0].1);
            }
            if hits.len() > 1 {
                if let Some(a) = self.pick_overload(r, name, &prefix, &hits) {
                    return Ok(a);
                }
                return Err(format!("overloaded method {cname}::{name}"));
            }
        }
        Err(format!("no address for method {name}"))
    }
}

impl<'a> FnGen<'a> {
    /// Picks one of several mangled overloads `prefix` + `F<params>`: by the
    /// call's argument count, then by the parameter types of the declaration
    /// this unit has for it.
    fn pick_overload(
        &self,
        rec: usize,
        name: &str,
        prefix: &str,
        hits: &[(&String, &u32)],
    ) -> Option<u32> {
        let params = |k: &str| -> Option<String> {
            let rest = &k[prefix.len()..];
            let rest = rest.strip_prefix('C').unwrap_or(rest);
            rest.strip_prefix('F').map(str::to_string)
        };
        let n = self.call_nargs;
        let by_count: Vec<_> = hits
            .iter()
            .filter(|(k, _)| params(k).and_then(|p| mangled_count(&p)) == Some(n))
            .collect();
        if by_count.len() == 1 {
            return Some(*by_count[0].1);
        }
        // The declared overload whose pointer parameters match the call's
        // argument types, when exactly one does.
        let by_args = (self.call_arg_tys.len() == n)
            .then(|| {
                let arg_m: Vec<Option<String>> = self
                    .call_arg_tys
                    .iter()
                    .map(|t| match t {
                        Ty::Ptr(_) => self.mangle(t),
                        _ => None,
                    })
                    .collect();
                let mut cands = Vec::new();
                let mut r = Some(rec);
                while let Some(c) = r {
                    for m in &self.u().records[c].methods {
                        if m.name == name && m.ty.params.len() == n {
                            let ok = m.ty.params.iter().zip(&arg_m).all(|(p, a)| match a {
                                Some(a) => self.mangle(p).as_ref() == Some(a),
                                None => true,
                            });
                            if ok {
                                cands.push(m.ty.params.clone());
                            }
                        }
                    }
                    r = self.u().records[c].bases.first().map(|b| b.0);
                }
                // Several left: the one whose float / integer scalars fit.
                if cands.len() > 1 {
                    let fit: Vec<_> =
                        cands.iter().filter(|p| self.scalars_fit(p)).cloned().collect();
                    if fit.len() == 1 {
                        return fit;
                    }
                }
                cands
            })
            .filter(|c| c.len() == 1)
            .map(|mut c| c.remove(0));
        let want = match by_args {
            Some(w) => w,
            None => self
                .pick_fn(Some(rec), name)
                .map(|f| f.ty.params.clone())
                .or_else(|| {
                    self.u()
                        .find_method(rec, name)
                        .map(|(m, _)| m.ty.params.clone())
                })?,
        };
        let want: String = if want.is_empty() {
            "v".into()
        } else {
            want.iter()
                .map(|t| self.mangle(t))
                .collect::<Option<String>>()?
        };
        let pool = if by_count.is_empty() {
            hits.iter().collect()
        } else {
            by_count
        };
        let m: Vec<_> = pool
            .into_iter()
            .filter(|(k, _)| params(k).is_some_and(|p| normalise_mangled(&p) == want))
            .collect();
        (m.len() == 1).then(|| *m[0].1)
    }

    /// GCC 2 / MWCC style mangling of a parameter type, normalised like
    /// [`normalise_mangled`].
    fn mangle(&self, t: &Ty) -> Option<String> {
        Some(match t {
            Ty::Void => "v".into(),
            Ty::Bool => "b".into(),
            Ty::Int(1, true) => "c".into(),
            Ty::Int(1, false) => "Uc".into(),
            Ty::Int(2, true) => "s".into(),
            Ty::Int(2, false) => "Us".into(),
            Ty::Int(4, true) => "i".into(),
            Ty::Int(4, false) => "Ui".into(),
            Ty::Int(8, true) => "x".into(),
            Ty::Int(8, false) => "Ux".into(),
            Ty::Float => "f".into(),
            Ty::Double => "d".into(),
            Ty::Ptr(t) | Ty::Array(t, _) => format!("P{}", self.mangle(t)?),
            Ty::Rec(r) => {
                let n = &self.u().records[*r].name;
                format!("{}{n}", n.len())
            }
            _ => return None,
        })
    }
}

/// Drops what this translator's types do not keep: `const`, explicit
/// `signed`, and reference-versus-pointer; `long` is 64-bit like `long long`.
fn normalise_mangled(p: &str) -> String {
    let b = p.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_ascii_digit() {
            // A class name: copy it whole.
            let mut j = i;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let len: usize = p[i..j].parse().unwrap_or(0);
            let end = (j + len).min(b.len());
            out.push_str(&p[i..end]);
            i = end;
            continue;
        }
        match c {
            'C' | 'S' => {}
            'R' => out.push('P'),
            'l' => out.push('x'),
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

/// Number of parameters in a mangled list (`v` alone is none).
fn mangled_count(p: &str) -> Option<usize> {
    if p == "v" {
        return Some(0);
    }
    let b = p.as_bytes();
    let mut i = 0;
    let mut n = 0;
    while i < b.len() {
        match b[i] {
            b'T' => {
                // Repeat of an earlier parameter: T<digit>.
                i += 2;
                n += 1;
                continue;
            }
            b'N' => {
                // N<count><index>: count repeats.
                let k = (b.get(i + 1)? - b'0') as usize;
                i += 3;
                n += k;
                continue;
            }
            b'e' => return Some(n),
            _ => {}
        }
        i = skip_type(b, i)?;
        n += 1;
    }
    Some(n)
}

fn skip_type(b: &[u8], mut i: usize) -> Option<usize> {
    loop {
        match *b.get(i)? {
            b'C' | b'S' | b'U' | b'V' | b'P' | b'R' => i += 1,
            b'A' => {
                i += 1;
                while b.get(i)?.is_ascii_digit() {
                    i += 1;
                }
                i += 1; // `_`
            }
            b'F' => {
                i += 1;
                while *b.get(i)? != b'_' {
                    i = skip_type(b, i)?;
                }
                return skip_type(b, i + 1);
            }
            b'Q' => {
                let k = (b.get(i + 1)? - b'0') as usize;
                i += 2;
                if *b.get(i)? == b'_' {
                    i += 1;
                }
                for _ in 0..k {
                    i = skip_name(b, i)?;
                }
                return Some(i);
            }
            c if c.is_ascii_digit() => return skip_name(b, i),
            _ => return Some(i + 1),
        }
    }
}

fn skip_name(b: &[u8], mut i: usize) -> Option<usize> {
    let s = i;
    while b.get(i)?.is_ascii_digit() {
        i += 1;
    }
    let len: usize = std::str::from_utf8(&b[s..i]).ok()?.parse().ok()?;
    Some(i + len)
}

pub fn sor_field_name(types: &SorTypes, ty: &str, name: &str) -> String {
    match types.fields.get(ty) {
        Some(m) if m.contains_key(name) => name.to_string(),
        _ => rust_ident(name),
    }
}

fn paren(s: &str) -> String {
    let simple = s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
        || (s.starts_with('(') && s.ends_with(')') && balanced_outer(s));
    if simple {
        s.to_string()
    } else {
        format!("({s})")
    }
}

fn balanced_outer(s: &str) -> bool {
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 && i + 1 != s.len() {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

fn truncate(x: i128, t: &Ty) -> i128 {
    match t {
        Ty::Int(1, true) => x as i8 as i128,
        Ty::Int(1, false) => x as u8 as i128,
        Ty::Int(2, true) => x as i16 as i128,
        Ty::Int(2, false) => x as u16 as i128,
        Ty::Int(4, true) => x as i32 as i128,
        Ty::Int(4, false) => x as u32 as i128,
        Ty::Int(8, true) => x as i64 as i128,
        Ty::Int(8, false) => x as u64 as i128,
        _ => x,
    }
}

pub fn promote(t: &Ty) -> Ty {
    match t {
        Ty::Bool | Ty::Int(1 | 2, _) => INT,
        o => o.clone(),
    }
}

pub fn arith_ty(a: &Ty, b: &Ty) -> Ty {
    if matches!(a, Ty::Double) || matches!(b, Ty::Double) {
        return Ty::Double;
    }
    if a.is_float() || b.is_float() {
        return Ty::Float;
    }
    let (a, b) = (promote(a), promote(b));
    match (&a, &b) {
        (Ty::Int(sa, ga), Ty::Int(sb, gb)) => {
            if sa == sb {
                Ty::Int(*sa, *ga && *gb)
            } else if sa > sb {
                a.clone()
            } else {
                b.clone()
            }
        }
        _ => INT,
    }
}

fn is_jump(s: &Stmt) -> bool {
    match s {
        Stmt::Break | Stmt::Return(_) | Stmt::Continue | Stmt::Goto(_) => true,
        Stmt::Block(b) => b.last().is_some_and(is_jump),
        _ => false,
    }
}

fn ends_in_return(b: &[Stmt]) -> bool {
    match b.last() {
        Some(Stmt::Return(_)) => true,
        Some(Stmt::Block(x)) => ends_in_return(x),
        Some(Stmt::If(_, t, Some(e))) => {
            ends_in_return(std::slice::from_ref(t)) && ends_in_return(std::slice::from_ref(e))
        }
        Some(Stmt::Label(_, s)) => ends_in_return(std::slice::from_ref(s)),
        Some(Stmt::For(_, None, _, _)) => true,
        Some(Stmt::While(Expr::Int(n, _), b)) => *n != 0 && !contains_break(b),
        Some(Stmt::While(Expr::Ident(t), b)) => t == "true" && !contains_break(b),
        _ => false,
    }
}

fn walk(s: &Stmt, f: &mut dyn FnMut(&Stmt) -> bool) -> bool {
    if f(s) {
        return true;
    }
    match s {
        Stmt::Block(b) => b.iter().any(|x| walk(x, f)),
        Stmt::If(_, t, e) => walk(t, f) || e.as_ref().is_some_and(|e| walk(e, f)),
        Stmt::While(_, b) | Stmt::DoWhile(b, _) | Stmt::Switch(_, b) => walk(b, f),
        Stmt::For(i, _, _, b) => i.as_ref().is_some_and(|i| walk(i, f)) || walk(b, f),
        Stmt::Case(_, _, b) | Stmt::Default(b) | Stmt::Label(_, b) => walk(b, f),
        _ => false,
    }
}

fn contains_goto(b: &[Stmt]) -> bool {
    b.iter()
        .any(|s| walk(s, &mut |x| matches!(x, Stmt::Goto(_))))
}

fn contains_label(s: &Stmt) -> bool {
    walk(s, &mut |x| matches!(x, Stmt::Label(..)))
}

fn contains_case(s: &Stmt) -> bool {
    // Cases of a nested switch are fine.
    match s {
        Stmt::Case(..) | Stmt::Default(_) => true,
        Stmt::Switch(..) => false,
        Stmt::Block(b) => b.iter().any(contains_case),
        Stmt::If(_, t, e) => contains_case(t) || e.as_ref().is_some_and(|e| contains_case(e)),
        Stmt::While(_, b) | Stmt::DoWhile(b, _) | Stmt::For(_, _, _, b) | Stmt::Label(_, b) => {
            contains_case(b)
        }
        _ => false,
    }
}

/// True when `s` holds a `break` that leaves `s` itself (not a nested loop's
/// or switch's).
fn contains_break(s: &Stmt) -> bool {
    match s {
        Stmt::Break => true,
        Stmt::Block(b) => b.iter().any(contains_break),
        Stmt::If(_, t, e) => contains_break(t) || e.as_ref().is_some_and(|e| contains_break(e)),
        Stmt::Label(_, b) => contains_break(b),
        _ => false,
    }
}

fn contains_continue(s: &Stmt) -> bool {
    match s {
        Stmt::Continue => true,
        Stmt::Block(b) => b.iter().any(contains_continue),
        Stmt::If(_, t, e) => {
            contains_continue(t) || e.as_ref().is_some_and(|e| contains_continue(e))
        }
        Stmt::Switch(_, b) | Stmt::Case(_, _, b) | Stmt::Default(b) | Stmt::Label(_, b) => {
            contains_continue(b)
        }
        // Nested loops own their continues.
        _ => false,
    }
}

fn collect_addr_taken(b: &[Stmt], out: &mut HashSet<String>) {
    fn ex(e: &Expr, out: &mut HashSet<String>) {
        match e {
            Expr::Unary("&", a) => {
                if let Expr::Ident(n) = &**a {
                    out.insert(n.clone());
                }
                ex(a, out);
            }
            Expr::Unary(_, a)
            | Expr::Postfix(_, a)
            | Expr::Cast(_, a)
            | Expr::SizeofExpr(a)
            | Expr::Member(a, _, _) => ex(a, out),
            Expr::Binary(_, a, b)
            | Expr::Assign(_, a, b)
            | Expr::Index(a, b)
            | Expr::Comma(a, b) => {
                ex(a, out);
                ex(b, out);
            }
            Expr::Cond(a, b, c) => {
                ex(a, out);
                ex(b, out);
                ex(c, out);
            }
            Expr::Call(f, args) => {
                ex(f, out);
                for a in args {
                    ex(a, out);
                }
            }
            _ => {}
        }
    }
    fn st(s: &Stmt, out: &mut HashSet<String>) {
        match s {
            Stmt::Expr(e) | Stmt::Switch(e, _) => {
                ex(e, out);
                if let Stmt::Switch(_, b) = s {
                    st(b, out);
                }
            }
            Stmt::Decl(ds) => {
                for d in ds {
                    if let Some(Init::Expr(e)) = &d.init {
                        ex(e, out);
                    }
                }
            }
            Stmt::Block(b) => b.iter().for_each(|x| st(x, out)),
            Stmt::If(c, t, e) => {
                ex(c, out);
                st(t, out);
                if let Some(e) = e {
                    st(e, out);
                }
            }
            Stmt::While(c, b) | Stmt::DoWhile(b, c) => {
                ex(c, out);
                st(b, out);
            }
            Stmt::For(i, c, s2, b) => {
                if let Some(i) = i {
                    st(i, out);
                }
                if let Some(c) = c {
                    ex(c, out);
                }
                if let Some(s2) = s2 {
                    ex(s2, out);
                }
                st(b, out);
            }
            Stmt::Case(_, _, b) | Stmt::Default(b) | Stmt::Label(_, b) => st(b, out),
            Stmt::Return(Some(e)) => ex(e, out),
            Stmt::Asm(a) => {
                // Memory operands ("m") take the address.
                for (c, e) in a.outputs.iter().chain(a.inputs.iter()) {
                    if c.contains('m') {
                        if let Expr::Ident(n) = e {
                            out.insert(n.clone());
                        }
                    }
                    ex(e, out);
                }
            }
            _ => {}
        }
    }
    for s in b {
        st(s, out);
    }
}

impl L {
    fn is_plain_mem(&self) -> bool {
        matches!(self, L::Mem(_, _, None))
    }
}

/// If `code` is exactly one `m.r_f32(..)` load (optionally wrapped in the
/// `{ let __a = ..; m.r_f32(__a) }` hoist form), returns the same load as
/// `m.r_u32(..)`.
fn raw_f32_load(code: &str) -> Option<String> {
    let tail_ok = |rest: &str| -> bool {
        // `rest` starts just after `m.r_f32(`; the call's `)` must be the end.
        let mut depth = 1i32;
        for (i, ch) in rest.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return rest[i + 1..].trim().is_empty() || rest[i + 1..].trim() == "}";
                    }
                }
                _ => {}
            }
        }
        false
    };
    if let Some(rest) = code.strip_prefix("m.r_f32(") {
        if tail_ok(rest) && !rest.trim_end().ends_with('}') {
            return Some(format!("m.r_u32({rest}"));
        }
    }
    if code.starts_with("{ let __a = ")
        && code.ends_with("m.r_f32(__a) }")
        && code.matches("m.r_f32(").count() == 1
    {
        return Some(code.replacen("m.r_f32(__a)", "m.r_u32(__a)", 1));
    }
    None
}

/// Whether evaluating `e` writes memory or a variable (an assignment or an
/// increment): the side effects whose order shows between arguments.
fn writes(e: &Expr) -> bool {
    match e {
        Expr::Assign(..) | Expr::Postfix(..) | Expr::Unary("++" | "--", _) => true,
        Expr::Unary(_, a) | Expr::Cast(_, a) | Expr::SizeofExpr(a) | Expr::New(a, _) => writes(a),
        Expr::Binary(_, a, b) | Expr::Index(a, b) | Expr::Comma(a, b) => writes(a) || writes(b),
        Expr::Cond(c, a, b) => writes(c) || writes(a) || writes(b),
        Expr::Call(f, xs) => writes(f) || xs.iter().any(writes),
        Expr::Member(a, ..) => writes(a),
        _ => false,
    }
}

/// A product with a constant factor: `2.0f * r`, `x * 0.5f`.
fn const_product(e: &Expr) -> bool {
    matches!(e, Expr::Binary("*", a, b) if mul_rank(a) == 0 || mul_rank(b) == 0)
}

/// Operand weight MWCC uses to order a float multiply's operands.
fn mul_rank(e: &Expr) -> u8 {
    match e {
        Expr::Int(..) | Expr::Float(..) => 0,
        Expr::Cast(_, x) if matches!(**x, Expr::Int(..) | Expr::Float(..)) => 0,
        Expr::Ident(_) | Expr::Member(..) | Expr::Index(..) | Expr::Unary("*", _) => 1,
        // `cvt.s.w` of a variable stays where it is (retail 0x131da0).
        Expr::Unary("-", x) | Expr::Cast(_, x) => mul_rank(x),
        _ => 3,
    }
}

/// Leaf count of an expression, MWCC's evaluation-order weight.
/// Leaves that are not constants: what the compiler weighs when it picks
/// which operand to evaluate first (constants fold away).
fn live_leaves(e: &Expr) -> usize {
    match e {
        Expr::Int(..) | Expr::Float(..) => 0,
        Expr::Binary(_, a, b) => live_leaves(a) + live_leaves(b),
        Expr::Unary(_, a) | Expr::Cast(_, a) => live_leaves(a),
        _ => 1,
    }
}

fn leaves(e: &Expr) -> usize {
    match e {
        Expr::Binary(_, a, b) => leaves(a) + leaves(b),
        Expr::Unary(_, a) | Expr::Cast(_, a) => leaves(a),
        _ => 1,
    }
}

/// The smallest naturally aligned unit (1, 2, 4 or 8 bytes) of a bitfield's
/// container that holds bits `sh..sh + w`: its address, size and the shift
/// of the field inside it.
fn narrow_bits(addr: &str, size: u8, sh: u8, w: u8) -> (String, u8, u8) {
    for k in [1u8, 2, 4, 8] {
        if k > size {
            break;
        }
        let bits = k as u32 * 8;
        let start = (sh as u32 / bits) * bits;
        if sh as u32 + w as u32 <= start + bits {
            let off = start / 8;
            let a = if off == 0 {
                addr.to_string()
            } else {
                format!("{}.wrapping_add({off})", paren(addr))
            };
            return (a, k, (sh as u32 - start) as u8);
        }
    }
    (addr.to_string(), size, sh)
}

/// Byte ranges (offset, length) of a record's members, bases included.
fn member_ranges(u: &Unit, r: usize, base: u32, out: &mut Vec<(u32, u32)>) {
    let rec = &u.records[r];
    if rec.is_union {
        out.push((base, rec.size));
        return;
    }
    for &(b, off) in &rec.bases {
        member_ranges(u, b, base + off, out);
    }
    for f in &rec.fields {
        if f.name == "__vptr" {
            // Assignment copies members, never the vtable pointer.
            continue;
        }
        match (&f.ty, f.bits) {
            (Ty::Rec(fr), None) => member_ranges(u, *fr, base + f.offset, out),
            _ => {
                let len = u.size_of(&f.ty).unwrap_or(0);
                if len > 0 {
                    out.push((base + f.offset, len));
                }
            }
        }
    }
}

/// Sorts and merges touching ranges, clipped to `size`.
fn coalesce(mut v: Vec<(u32, u32)>, size: u32) -> Vec<(u32, u32)> {
    v.sort_unstable();
    let mut out: Vec<(u32, u32)> = Vec::new();
    for (o, l) in v {
        let end = (o + l).min(size);
        if end <= o {
            continue;
        }
        match out.last_mut() {
            Some((po, pl)) if *po + *pl >= o => *pl = (*pl).max(end - *po),
            _ => out.push((o, end - o)),
        }
    }
    out
}

/// `code`, preceded by the statements `pre` in a block expression when
/// there are any.
fn with_pre(pre: &[String], code: String) -> String {
    if pre.is_empty() {
        code
    } else {
        let body: Vec<&str> = pre.iter().map(|l| l.trim()).collect();
        format!("{{\n{}\n{code}\n}}", body.join("\n"))
    }
}

/// The callee expression of the call `body` ends with, as `{:?}`, when that
/// callee is called nowhere else in the body.
fn tail_callee(body: &[Stmt]) -> Option<String> {
    let mut last = body.last()?;
    while let Stmt::Label(_, inner) = last {
        last = inner;
    }
    let mut e = match last {
        Stmt::Return(Some(e)) | Stmt::Expr(e) => e,
        _ => return None,
    };
    while let Expr::Cast(_, inner) = e {
        e = inner;
    }
    let Expr::Call(f, _) = e else { return None };
    let key = format!("{f:?}");
    let all = format!("{body:?}");
    (all.matches(&format!("Call({key}")).count() == 1).then_some(key)
}

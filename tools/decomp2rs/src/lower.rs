//! Lowers a function body whose labels sit inside nested blocks into a flat
//! list of statements, where every label is at the top level and structured
//! control flow that holds a label becomes `if (..) goto`. The emitter's goto
//! machine then handles it like any other function with top-level labels.
//!
//! Statements that hold no label stay structured; only their `break` and
//! `continue` that leave them are turned into gotos. Locals declared in a
//! lowered block that shadow an outer name are renamed, because the flat
//! list has a single scope.

use crate::ast::{Expr, Init, Stmt, Ty, VarDecl};
use std::collections::HashSet;

type E<T> = Result<T, String>;

/// True when a label sits anywhere below the top level of `body`.
pub fn has_nested_label(body: &[Stmt]) -> bool {
    body.iter().any(|s| {
        let mut s = s;
        while let Stmt::Label(_, inner) = s {
            s = inner;
        }
        holds_label(s)
    })
}

/// Flattens `body`. `params` are the names already in scope.
pub fn flatten(body: &[Stmt], params: &[String]) -> E<Vec<Stmt>> {
    let mut l = Lower {
        n: 0,
        scopes: vec![params.iter().cloned().collect()],
        out: Vec::new(),
    };
    l.list(body, None, None)?;
    Ok(l.out)
}

struct Lower {
    n: u32,
    scopes: Vec<HashSet<String>>,
    out: Vec<Stmt>,
}

fn not(e: &Expr) -> Expr {
    Expr::Unary("!", Box::new(e.clone()))
}

fn if_goto(c: Expr, l: &str) -> Stmt {
    Stmt::If(c, Box::new(Stmt::Goto(l.into())), None)
}

fn label(l: &str) -> Stmt {
    Stmt::Label(l.into(), Box::new(Stmt::Empty))
}

impl Lower {
    fn fresh(&mut self, what: &str) -> String {
        self.n += 1;
        format!("__{what}{}", self.n)
    }

    fn list(&mut self, stmts: &[Stmt], brk: Option<&str>, cont: Option<&str>) -> E<()> {
        let mut stmts = stmts.to_vec();
        let mut i = 0;
        while i < stmts.len() {
            if let Stmt::Decl(ds) = &mut stmts[i] {
                let mut renames = Vec::new();
                for d in ds.iter_mut() {
                    let outer = self.scopes[..self.scopes.len() - 1]
                        .iter()
                        .any(|s| s.contains(&d.name));
                    if outer {
                        let to = format!("{}__s{}", d.name, self.n + 1);
                        self.n += 1;
                        renames.push((d.name.clone(), to.clone()));
                        d.name = to;
                    }
                    self.scopes.last_mut().unwrap().insert(d.name.clone());
                }
                for (from, to) in renames {
                    for s in &mut stmts[i + 1..] {
                        rename_stmt(s, &from, &to);
                    }
                }
            }
            let s = stmts[i].clone();
            self.stmt(&s, brk, cont)?;
            i += 1;
        }
        Ok(())
    }

    fn scoped(&mut self, s: &Stmt, brk: Option<&str>, cont: Option<&str>) -> E<()> {
        self.scopes.push(HashSet::new());
        let r = match s {
            Stmt::Block(b) => self.list(b, brk, cont),
            other => self.list(std::slice::from_ref(other), brk, cont),
        };
        self.scopes.pop();
        r
    }

    fn stmt(&mut self, s: &Stmt, brk: Option<&str>, cont: Option<&str>) -> E<()> {
        if !holds_label(s) {
            if let Stmt::Decl(_) = s {
                self.out.push(s.clone());
            } else {
                self.out.push(escape(s, brk, cont, false, false));
            }
            return Ok(());
        }
        match s {
            Stmt::Label(l, inner) => {
                self.out.push(label(l));
                self.stmt(inner, brk, cont)?;
            }
            Stmt::Block(_) => self.scoped(s, brk, cont)?,
            Stmt::If(c, t, e) => {
                let le = self.fresh("else");
                self.out.push(if_goto(not(c), &le));
                self.scoped(t, brk, cont)?;
                if let Some(e) = e {
                    let lend = self.fresh("endif");
                    self.out.push(Stmt::Goto(lend.clone()));
                    self.out.push(label(&le));
                    self.scoped(e, brk, cont)?;
                    self.out.push(label(&lend));
                } else {
                    self.out.push(label(&le));
                }
            }
            Stmt::While(c, b) => {
                let lc = self.fresh("cont");
                let lb = self.fresh("brk");
                self.out.push(label(&lc));
                self.out.push(if_goto(not(c), &lb));
                self.scoped(b, Some(&lb), Some(&lc))?;
                self.out.push(Stmt::Goto(lc));
                self.out.push(label(&lb));
            }
            Stmt::DoWhile(b, c) => {
                let lt = self.fresh("top");
                let lc = self.fresh("cont");
                let lb = self.fresh("brk");
                self.out.push(label(&lt));
                self.scoped(b, Some(&lb), Some(&lc))?;
                self.out.push(label(&lc));
                self.out.push(if_goto(c.clone(), &lt));
                self.out.push(label(&lb));
            }
            Stmt::For(init, c, step, b) => {
                self.scopes.push(HashSet::new());
                if let Some(i) = init {
                    self.list(std::slice::from_ref(i), brk, cont)?;
                }
                let lt = self.fresh("top");
                let lc = self.fresh("cont");
                let lb = self.fresh("brk");
                self.out.push(label(&lt));
                if let Some(c) = c {
                    self.out.push(if_goto(not(c), &lb));
                }
                self.scoped(b, Some(&lb), Some(&lc))?;
                self.out.push(label(&lc));
                if let Some(st) = step {
                    self.out.push(Stmt::Expr(st.clone()));
                }
                self.out.push(Stmt::Goto(lt));
                self.out.push(label(&lb));
                self.scopes.pop();
            }
            Stmt::Switch(e, body) => self.switch(e, body, cont)?,
            Stmt::Case(..) | Stmt::Default(_) => {
                return Err("goto lowering: case label below a switch's top level".into())
            }
            _ => unreachable!("only compound statements hold labels"),
        }
        Ok(())
    }

    fn switch(&mut self, e: &Expr, body: &Stmt, cont: Option<&str>) -> E<()> {
        let Stmt::Block(stmts) = body else {
            return Err("goto lowering: switch without a block".into());
        };
        let v = match e {
            Expr::Ident(_) => e.clone(),
            _ => {
                let n = self.fresh("sw");
                self.out.push(Stmt::Decl(vec![VarDecl {
                    name: n.clone(),
                    ty: Ty::Int(8, true),
                    init: Some(Init::Expr(e.clone())),
                    is_static: false,
                    align: None,
                }]));
                Expr::Ident(n)
            }
        };
        let lb = self.fresh("brk");
        // Replace each top-level case or default with a label, and dispatch.
        let mut dflt = None;
        let mut flat = Vec::new();
        for s in stmts {
            let mut s = s.clone();
            loop {
                match s {
                    Stmt::Case(lo, hi, inner) => {
                        let l = self.fresh("case");
                        let c = if format!("{lo:?}") == format!("{hi:?}") {
                            Expr::Binary("==", Box::new(v.clone()), Box::new(lo))
                        } else {
                            Expr::Binary(
                                "&&",
                                Box::new(Expr::Binary(">=", Box::new(v.clone()), Box::new(lo))),
                                Box::new(Expr::Binary("<=", Box::new(v.clone()), Box::new(hi))),
                            )
                        };
                        self.out.push(if_goto(c, &l));
                        flat.push(label(&l));
                        s = *inner;
                    }
                    Stmt::Default(inner) => {
                        let l = self.fresh("default");
                        dflt = Some(l.clone());
                        flat.push(label(&l));
                        s = *inner;
                    }
                    other => {
                        if contains_case(&other) {
                            return Err(
                                "goto lowering: case label below a switch's top level".into()
                            );
                        }
                        flat.push(other);
                        break;
                    }
                }
            }
        }
        self.out
            .push(Stmt::Goto(dflt.unwrap_or_else(|| lb.clone())));
        self.scopes.push(HashSet::new());
        self.list(&flat, Some(&lb), cont)?;
        self.scopes.pop();
        self.out.push(label(&lb));
        Ok(())
    }
}

fn holds_label(s: &Stmt) -> bool {
    match s {
        Stmt::Label(..) => true,
        Stmt::Block(b) => b.iter().any(holds_label),
        Stmt::If(_, t, e) => holds_label(t) || e.as_ref().is_some_and(|e| holds_label(e)),
        Stmt::While(_, b) | Stmt::DoWhile(b, _) | Stmt::Switch(_, b) => holds_label(b),
        Stmt::For(i, _, _, b) => i.as_ref().is_some_and(|i| holds_label(i)) || holds_label(b),
        Stmt::Case(_, _, b) | Stmt::Default(b) => holds_label(b),
        _ => false,
    }
}

fn contains_case(s: &Stmt) -> bool {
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

/// Turns the `break` and `continue` that leave `s` into gotos. `in_loop`
/// and `in_switch` say whether a nested statement owns them.
fn escape(s: &Stmt, brk: Option<&str>, cont: Option<&str>, in_loop: bool, in_switch: bool) -> Stmt {
    let rec = |x: &Stmt, l: bool, w: bool| Box::new(escape(x, brk, cont, l, w));
    match s {
        Stmt::Break if !in_loop && !in_switch => match brk {
            Some(l) => Stmt::Goto(l.into()),
            None => Stmt::Break,
        },
        Stmt::Continue if !in_loop => match cont {
            Some(l) => Stmt::Goto(l.into()),
            None => Stmt::Continue,
        },
        Stmt::Block(b) => Stmt::Block(
            b.iter()
                .map(|x| escape(x, brk, cont, in_loop, in_switch))
                .collect(),
        ),
        Stmt::If(c, t, e) => Stmt::If(
            c.clone(),
            rec(t, in_loop, in_switch),
            e.as_ref().map(|e| rec(e, in_loop, in_switch)),
        ),
        Stmt::While(c, b) => Stmt::While(c.clone(), rec(b, true, in_switch)),
        Stmt::DoWhile(b, c) => Stmt::DoWhile(rec(b, true, in_switch), c.clone()),
        Stmt::For(i, c, st, b) => {
            Stmt::For(i.clone(), c.clone(), st.clone(), rec(b, true, in_switch))
        }
        Stmt::Switch(e, b) => Stmt::Switch(e.clone(), rec(b, in_loop, true)),
        Stmt::Case(lo, hi, b) => Stmt::Case(lo.clone(), hi.clone(), rec(b, in_loop, in_switch)),
        Stmt::Default(b) => Stmt::Default(rec(b, in_loop, in_switch)),
        Stmt::Label(l, b) => Stmt::Label(l.clone(), rec(b, in_loop, in_switch)),
        other => other.clone(),
    }
}

/// `rename_stmt` target that turns each use into `*name` instead.
const DEREF: &str = "\0deref";

/// Rewrites a reference parameter's uses as dereferences of the pointer
/// the port passes.
pub fn deref_param(body: &mut [Stmt], name: &str) {
    body.iter_mut().for_each(|s| rename_stmt(s, name, DEREF));
}

fn rename_stmt(s: &mut Stmt, from: &str, to: &str) {
    let re = |e: &mut Expr| rename_expr(e, from, to);
    match s {
        Stmt::Expr(e) => re(e),
        Stmt::Decl(ds) => {
            for d in ds {
                if let Some(i) = &mut d.init {
                    rename_init(i, from, to);
                }
            }
        }
        Stmt::Block(b) => b.iter_mut().for_each(|x| rename_stmt(x, from, to)),
        Stmt::If(c, t, e) => {
            re(c);
            rename_stmt(t, from, to);
            if let Some(e) = e {
                rename_stmt(e, from, to);
            }
        }
        Stmt::While(c, b) | Stmt::DoWhile(b, c) | Stmt::Switch(c, b) => {
            re(c);
            rename_stmt(b, from, to);
        }
        Stmt::For(i, c, st, b) => {
            if let Some(i) = i {
                rename_stmt(i, from, to);
            }
            if let Some(c) = c {
                re(c);
            }
            if let Some(st) = st {
                re(st);
            }
            rename_stmt(b, from, to);
        }
        Stmt::Case(_, _, b) | Stmt::Default(b) | Stmt::Label(_, b) => rename_stmt(b, from, to),
        Stmt::Return(Some(e)) => re(e),
        Stmt::Asm(a) => {
            for (_, e) in a.outputs.iter_mut().chain(a.inputs.iter_mut()) {
                re(e);
            }
        }
        _ => {}
    }
}

fn rename_init(i: &mut Init, from: &str, to: &str) {
    match i {
        Init::Expr(e) => rename_expr(e, from, to),
        Init::List(l) => l.iter_mut().for_each(|x| rename_init(x, from, to)),
    }
}

fn rename_expr(e: &mut Expr, from: &str, to: &str) {
    let r = |x: &mut Expr| rename_expr(x, from, to);
    match e {
        Expr::Ident(n) if n == from => {
            if to == DEREF {
                *e = Expr::Unary("*", Box::new(Expr::Ident(from.into())));
            } else {
                *n = to.into();
            }
        }
        Expr::New(a, _) => r(a),
        Expr::Unary(_, a) | Expr::Postfix(_, a) | Expr::Cast(_, a) | Expr::SizeofExpr(a) => r(a),
        Expr::Member(a, _, _) => r(a),
        Expr::Binary(_, a, b) | Expr::Assign(_, a, b) | Expr::Index(a, b) | Expr::Comma(a, b) => {
            r(a);
            r(b);
        }
        Expr::Cond(a, b, c) => {
            r(a);
            r(b);
            r(c);
        }
        Expr::Call(f, args) => {
            r(f);
            args.iter_mut().for_each(r);
        }
        _ => {}
    }
}

/// Drops labels from a body that has no `goto`: nothing can jump to them.
pub fn strip_labels(s: &Stmt) -> Stmt {
    let rec = |x: &Stmt| Box::new(strip_labels(x));
    match s {
        Stmt::Label(_, b) => strip_labels(b),
        Stmt::Block(b) => Stmt::Block(b.iter().map(strip_labels).collect()),
        Stmt::If(c, t, e) => Stmt::If(c.clone(), rec(t), e.as_ref().map(|e| rec(e))),
        Stmt::While(c, b) => Stmt::While(c.clone(), rec(b)),
        Stmt::DoWhile(b, c) => Stmt::DoWhile(rec(b), c.clone()),
        Stmt::For(i, c, st, b) => Stmt::For(i.clone(), c.clone(), st.clone(), rec(b)),
        Stmt::Switch(e, b) => Stmt::Switch(e.clone(), rec(b)),
        Stmt::Case(lo, hi, b) => Stmt::Case(lo.clone(), hi.clone(), rec(b)),
        Stmt::Default(b) => Stmt::Default(rec(b)),
        other => other.clone(),
    }
}

/// True when `body` holds inline assembly anywhere.
pub fn has_asm(body: &[Stmt]) -> bool {
    fn any(s: &Stmt) -> bool {
        match s {
            Stmt::Asm(a) => !asm_is_noop(a),
            Stmt::Block(b) => b.iter().any(any),
            Stmt::If(_, t, e) => any(t) || e.as_ref().is_some_and(|e| any(e)),
            Stmt::While(_, b) | Stmt::DoWhile(b, _) | Stmt::Switch(_, b) => any(b),
            Stmt::For(i, _, _, b) => i.as_ref().is_some_and(|i| any(i)) || any(b),
            Stmt::Case(_, _, b) | Stmt::Default(b) | Stmt::Label(_, b) => any(b),
            _ => false,
        }
    }
    body.iter().any(any)
}

/// The `vu0.h` helpers that run inline assembly in the retail game, and
/// their value-level ports in `sor_sim::vu0lib`. The recomp holds no
/// assembly (ADR 0001), so a helper with asm is called there, never
/// translated.
pub const VU0LIB: &[(&str, &str)] = &[
    ("Vu0AddVector", "vu0_add_vector"),
    ("Vu0SubVector", "vu0_sub_vector"),
    ("Vu0SubIntVector", "vu0_sub_int_vector"),
    ("Vu0SetUnitRow3", "vu0_set_unit_row3"),
    ("Vu0SetVectorXYZ1", "vu0_set_vector_xyz1"),
    ("Vu0ViewClipFlag", "vu0_view_clip_flag"),
    ("Vu0ViewClipFlagNeg", "vu0_view_clip_flag_neg"),
    // Same test with one more vnop before the flag read (timing only).
    ("Vu0ViewClipFlag5", "vu0_view_clip_flag"),
    ("Vu0ClipW2At64", "vu0_clip_w2_at64"),
    ("Vu0ApplyMatrixKeepW", "vu0_apply_matrix_keep_w"),
    ("Vu0VectorLength", "vu0_vector_length"),
    ("Vu0Distance", "vu0_distance"),
    ("FpuVectorLength", "fpu_vector_length"),
    ("FpuDistance", "fpu_distance"),
    ("FpuNormalize", "fpu_normalize"),
    ("sceVu0CopyVector", "vu0_copy_vector"),
    ("Vu0CopyVector", "vu0_copy_vector"),
    ("Vu0CopyVectorMove", "vu0_copy_vector"),
    ("Vu0CopyVectorMoveW", "vu0_copy_vector"),
    ("Vu0CopyVectorMoveI", "vu0_copy_vector"),
    ("Vu0CopyVectorSched", "vu0_copy_vector"),
    ("Vu0CopyVectorInPlace", "vu0_copy_vector"),
    ("sceVu0CopyMatrix", "vu0_copy_matrix"),
    ("Vu0CopyMatrixMove", "vu0_copy_matrix"),
    ("Vu0CopyMatrixMoveW", "vu0_copy_matrix"),
    ("Vu0CopyMatrixSrcRW", "vu0_copy_matrix"),
    ("Vu0CopyMatrixDstRW", "vu0_copy_matrix"),
    ("Vu0IntToFloat", "vu0_int_to_float"),
    ("Vu0FloatToInt", "vu0_float_to_int"),
    ("Vu0Min3", "vu0_min3"),
    ("Vu0Max3", "vu0_max3"),
];

/// True for inline asm that only masks interrupts or syncs the pipeline:
/// it has no effect in the port.
pub fn asm_is_noop(a: &crate::ast::AsmStmt) -> bool {
    a.template
        .replace("\\n", "\n")
        .split(['\n', ';'])
        .map(str::trim)
        .filter(|i| !i.is_empty())
        .all(|i| {
            matches!(
                i.split_whitespace().next(),
                Some("ei" | "di" | "sync" | "sync.l" | "sync.p" | "nop")
            )
        })
}

/// Calls `f` on every expression of `body`, children first.
pub fn visit_exprs(body: &mut [Stmt], f: &mut dyn FnMut(&mut Expr)) {
    body.iter_mut().for_each(|s| visit_stmt(s, f));
}

fn visit_stmt(s: &mut Stmt, f: &mut dyn FnMut(&mut Expr)) {
    match s {
        Stmt::Expr(e) => visit_expr(e, f),
        Stmt::Decl(ds) => {
            for d in ds {
                if let Some(i) = &mut d.init {
                    visit_init(i, f);
                }
            }
        }
        Stmt::Block(b) => b.iter_mut().for_each(|x| visit_stmt(x, f)),
        Stmt::If(c, t, e) => {
            visit_expr(c, f);
            visit_stmt(t, f);
            if let Some(e) = e {
                visit_stmt(e, f);
            }
        }
        Stmt::While(c, b) | Stmt::DoWhile(b, c) | Stmt::Switch(c, b) => {
            visit_expr(c, f);
            visit_stmt(b, f);
        }
        Stmt::For(i, c, st, b) => {
            if let Some(i) = i {
                visit_stmt(i, f);
            }
            if let Some(c) = c {
                visit_expr(c, f);
            }
            if let Some(st) = st {
                visit_expr(st, f);
            }
            visit_stmt(b, f);
        }
        Stmt::Case(_, _, b) | Stmt::Default(b) | Stmt::Label(_, b) => visit_stmt(b, f),
        Stmt::Return(Some(e)) => visit_expr(e, f),
        _ => {}
    }
}

fn visit_init(i: &mut Init, f: &mut dyn FnMut(&mut Expr)) {
    match i {
        Init::Expr(e) => visit_expr(e, f),
        Init::List(l) => l.iter_mut().for_each(|x| visit_init(x, f)),
    }
}

fn visit_expr(e: &mut Expr, f: &mut dyn FnMut(&mut Expr)) {
    match e {
        Expr::Unary(_, a)
        | Expr::Postfix(_, a)
        | Expr::Cast(_, a)
        | Expr::SizeofExpr(a)
        | Expr::Member(a, _, _)
        | Expr::New(a, _) => visit_expr(a, f),
        Expr::Binary(_, a, b) | Expr::Assign(_, a, b) | Expr::Index(a, b) | Expr::Comma(a, b) => {
            visit_expr(a, f);
            visit_expr(b, f);
        }
        Expr::Cond(a, b, c) => {
            visit_expr(a, f);
            visit_expr(b, f);
            visit_expr(c, f);
        }
        Expr::Call(g, args) => {
            visit_expr(g, f);
            args.iter_mut().for_each(|a| visit_expr(a, f));
        }
        _ => {}
    }
    f(e);
}

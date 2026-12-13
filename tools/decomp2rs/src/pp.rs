//! A small C preprocessor: conditionals, object- and function-like macros,
//! and `#include "..."` relative to the source root.

use crate::lex::{clean, lex_line, Tok};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
struct Macro {
    params: Option<Vec<String>>,
    body: Vec<Tok>,
}

pub struct Pp {
    macros: HashMap<String, Macro>,
    root: PathBuf,
    included: HashSet<PathBuf>,
    pub out: Vec<Tok>,
    pending: Vec<Tok>,
    /// Pragmas seen (`opt_propagation off` and so on); they change code
    /// generation in the original, so the translator reports them.
    pub pragmas: Vec<String>,
}

#[derive(Debug)]
pub struct PpError(pub String);

impl Pp {
    pub fn new(root: &Path) -> Pp {
        let mut macros = HashMap::new();
        for name in [
            "__cplusplus",
            "__MWERKS__",
            "__mips__",
            "__R5900__",
            "RECOVERED_TYPES_LAYOUT_CHECKS",
        ] {
            macros.insert(
                name.to_string(),
                Macro {
                    params: None,
                    body: vec![Tok::Int(1, false, 0, false)],
                },
            );
        }
        Pp {
            macros,
            root: root.to_path_buf(),
            included: HashSet::new(),
            out: Vec::new(),
            pending: Vec::new(),
            pragmas: Vec::new(),
        }
    }

    pub fn file(&mut self, path: &Path) -> Result<(), PpError> {
        let text = std::fs::read(path).map_err(|e| PpError(format!("{}: {e}", path.display())))?;
        let text = String::from_utf8_lossy(&text);
        self.text(&text, path)
    }

    fn flush(&mut self) -> Result<(), PpError> {
        let toks = std::mem::take(&mut self.pending);
        let mut hide = Vec::new();
        let ex = self.expand(&toks, &mut hide)?;
        self.out.extend(ex);
        Ok(())
    }

    pub fn finish(&mut self) -> Result<Vec<Tok>, PpError> {
        self.flush()?;
        Ok(std::mem::take(&mut self.out))
    }

    pub fn text(&mut self, text: &str, path: &Path) -> Result<(), PpError> {
        let cleaned = clean(text);
        // Stack of (active, taken-any-branch).
        let mut cond: Vec<(bool, bool)> = Vec::new();
        let active = |c: &Vec<(bool, bool)>| c.iter().all(|x| x.0);
        for (ln, line) in cleaned.lines().enumerate() {
            let t = line.trim_start();
            if let Some(d) = t.strip_prefix('#') {
                let d = d.trim_start();
                let (kw, rest) = d.split_once(|c: char| c.is_whitespace()).unwrap_or((d, ""));
                let rest = rest.trim();
                match kw {
                    "ifdef" | "ifndef" => {
                        let def = self
                            .macros
                            .contains_key(rest.split_whitespace().next().unwrap_or(""));
                        let v = if kw == "ifdef" { def } else { !def };
                        cond.push((v, v));
                    }
                    "if" => {
                        let v = active(&cond) && self.eval_if(rest)?;
                        cond.push((v, v));
                    }
                    "elif" => {
                        let outer = cond.len() > 1 && cond[..cond.len() - 1].iter().all(|x| x.0);
                        let top = cond
                            .last_mut()
                            .ok_or_else(|| PpError("#elif without #if".into()))?;
                        if top.1 {
                            top.0 = false;
                        } else {
                            let v = (outer || cond.len() == 1) && self.eval_if(rest)?;
                            let top = cond.last_mut().unwrap();
                            top.0 = v;
                            top.1 = v;
                        }
                    }
                    "else" => {
                        let top = cond
                            .last_mut()
                            .ok_or_else(|| PpError("#else without #if".into()))?;
                        top.0 = !top.1;
                        top.1 = true;
                    }
                    "endif" => {
                        cond.pop()
                            .ok_or_else(|| PpError("#endif without #if".into()))?;
                    }
                    _ if !active(&cond) => {}
                    "define" => {
                        self.flush()?;
                        self.define(rest).map_err(|e| {
                            PpError(format!("{}:{}: {}", path.display(), ln + 1, e.0))
                        })?;
                    }
                    "undef" => {
                        self.flush()?;
                        self.macros.remove(rest);
                    }
                    "include" => {
                        let name = rest.trim_matches(|c| c == '"' || c == '<' || c == '>');
                        let local = path.parent().map(|d| d.join(name));
                        let p = match local.filter(|p| p.exists()) {
                            Some(p) => p,
                            None if self.root.join(name).exists() => self.root.join(name),
                            None => self.root.join("include").join(name),
                        };
                        if self.included.insert(p.clone()) {
                            self.flush()?;
                            self.file(&p)?;
                        }
                    }
                    "pragma" => self.pragmas.push(rest.to_string()),
                    "error" => return Err(PpError(format!("#error {rest}"))),
                    "" => {}
                    other => return Err(PpError(format!("unknown directive #{other}"))),
                }
                continue;
            }
            if !active(&cond) {
                continue;
            }
            let toks = lex_line(line)
                .map_err(|e| PpError(format!("{}:{}: {}", path.display(), ln + 1, e.0)))?;
            self.pending.extend(toks);
        }
        Ok(())
    }

    fn define(&mut self, rest: &str) -> Result<(), PpError> {
        let name_end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let name = rest[..name_end].to_string();
        let after = &rest[name_end..];
        let (params, body) = if let Some(a) = after.strip_prefix('(') {
            let close = a
                .find(')')
                .ok_or_else(|| PpError("bad macro params".into()))?;
            let ps = a[..close]
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            (Some(ps), &a[close + 1..])
        } else {
            (None, after)
        };
        let body = lex_line(body).map_err(|e| PpError(e.0))?;
        if body
            .iter()
            .any(|t| *t == Tok::Punct("#") || *t == Tok::Punct("##"))
        {
            return Err(PpError(format!("macro {name} uses # or ##")));
        }
        self.macros.insert(name, Macro { params, body });
        Ok(())
    }

    fn eval_if(&self, expr: &str) -> Result<bool, PpError> {
        let toks = lex_line(expr).map_err(|e| PpError(e.0))?;
        // defined(X) / defined X / integer / ! / && / ||
        let mut vals: Vec<Tok> = Vec::new();
        let mut i = 0;
        while i < toks.len() {
            if toks[i] == Tok::Ident("defined".into()) {
                let (name, skip) = match (&toks.get(i + 1), &toks.get(i + 2)) {
                    (Some(Tok::Punct("(")), Some(Tok::Ident(n))) => (n.clone(), 4),
                    (Some(Tok::Ident(n)), _) => (n.clone(), 2),
                    _ => return Err(PpError("bad defined()".into())),
                };
                vals.push(Tok::Int(
                    self.macros.contains_key(&name) as u64,
                    false,
                    0,
                    false,
                ));
                i += skip;
            } else {
                vals.push(toks[i].clone());
                i += 1;
            }
        }
        let mut hide = Vec::new();
        let vals = self.expand(&vals, &mut hide)?;
        let mut v: Vec<Tok> = vals
            .into_iter()
            .map(|t| match t {
                Tok::Ident(_) => Tok::Int(0, false, 0, false),
                o => o,
            })
            .collect();
        v.push(Tok::Punct(";"));
        let mut p = 0;
        Ok(pp_or(&v, &mut p)? != 0)
    }

    fn expand(&self, toks: &[Tok], hide: &mut Vec<String>) -> Result<Vec<Tok>, PpError> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < toks.len() {
            let Tok::Ident(name) = &toks[i] else {
                out.push(toks[i].clone());
                i += 1;
                continue;
            };
            let Some(m) = self.macros.get(name).filter(|_| !hide.contains(name)) else {
                out.push(toks[i].clone());
                i += 1;
                continue;
            };
            match &m.params {
                None => {
                    hide.push(name.clone());
                    let ex = self.expand(&m.body, hide)?;
                    hide.pop();
                    out.extend(ex);
                    i += 1;
                }
                Some(params) => {
                    if toks.get(i + 1) != Some(&Tok::Punct("(")) {
                        out.push(toks[i].clone());
                        i += 1;
                        continue;
                    }
                    // Collect arguments.
                    let mut args: Vec<Vec<Tok>> = vec![Vec::new()];
                    let mut depth = 0;
                    let mut j = i + 2;
                    loop {
                        let t = toks
                            .get(j)
                            .ok_or_else(|| PpError(format!("unterminated call of macro {name}")))?;
                        match t {
                            Tok::Punct("(") => depth += 1,
                            Tok::Punct(")") if depth == 0 => break,
                            Tok::Punct(")") => depth -= 1,
                            Tok::Punct(",") if depth == 0 => {
                                args.push(Vec::new());
                                j += 1;
                                continue;
                            }
                            _ => {}
                        }
                        args.last_mut().unwrap().push(t.clone());
                        j += 1;
                    }
                    if params.is_empty() && args.len() == 1 && args[0].is_empty() {
                        args.clear();
                    }
                    if args.len() != params.len() {
                        return Err(PpError(format!("macro {name}: wrong argument count")));
                    }
                    let mut ex_args = Vec::new();
                    for a in &args {
                        ex_args.push(self.expand(a, hide)?);
                    }
                    let mut body = Vec::new();
                    for t in &m.body {
                        if let Tok::Ident(n) = t {
                            if let Some(k) = params.iter().position(|p| p == n) {
                                body.extend(ex_args[k].iter().cloned());
                                continue;
                            }
                        }
                        body.push(t.clone());
                    }
                    hide.push(name.clone());
                    let ex = self.expand(&body, hide)?;
                    hide.pop();
                    out.extend(ex);
                    i = j + 1;
                }
            }
        }
        Ok(out)
    }
}

fn pp_or(v: &[Tok], p: &mut usize) -> Result<i64, PpError> {
    let mut a = pp_and(v, p)?;
    while v[*p] == Tok::Punct("||") {
        *p += 1;
        let b = pp_and(v, p)?;
        a = (a != 0 || b != 0) as i64;
    }
    Ok(a)
}
fn pp_and(v: &[Tok], p: &mut usize) -> Result<i64, PpError> {
    let mut a = pp_cmp(v, p)?;
    while v[*p] == Tok::Punct("&&") {
        *p += 1;
        let b = pp_cmp(v, p)?;
        a = (a != 0 && b != 0) as i64;
    }
    Ok(a)
}
fn pp_cmp(v: &[Tok], p: &mut usize) -> Result<i64, PpError> {
    let a = pp_un(v, p)?;
    match &v[*p] {
        Tok::Punct(op @ ("==" | "!=" | "<" | ">" | "<=" | ">=")) => {
            *p += 1;
            let b = pp_un(v, p)?;
            Ok(match *op {
                "==" => a == b,
                "!=" => a != b,
                "<" => a < b,
                ">" => a > b,
                "<=" => a <= b,
                _ => a >= b,
            } as i64)
        }
        _ => Ok(a),
    }
}
fn pp_un(v: &[Tok], p: &mut usize) -> Result<i64, PpError> {
    match &v[*p] {
        Tok::Punct("!") => {
            *p += 1;
            Ok((pp_un(v, p)? == 0) as i64)
        }
        Tok::Punct("(") => {
            *p += 1;
            let a = pp_or(v, p)?;
            *p += 1;
            Ok(a)
        }
        Tok::Int(x, ..) => {
            *p += 1;
            Ok(*x as i64)
        }
        t => Err(PpError(format!("bad #if token {t}"))),
    }
}

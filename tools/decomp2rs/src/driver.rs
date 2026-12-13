//! Batch translation: picks functions from `retail-functions.json`, writes
//! `sor-sim/src/gen/`, the registry and the reports.

use crate::ast::{Function, Ty, Unit};
use crate::emit::{rust_ident, rust_ty, Candidate, Env, FnGen, HelperKey, SorTypes};
use crate::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub struct Entry {
    pub addr: u32,
    pub size: u32,
    pub symbol: String,
    /// Source path relative to `decomp/src`.
    pub source: String,
    pub syms: BTreeMap<String, u32>,
}

/// Reads `retail-functions.json`.
pub fn load_manifest(path: &Path) -> Result<Vec<Entry>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let j = json::parse(&text)?;
    let mut out = Vec::new();
    for f in j.get("functions").map(|x| x.arr()).unwrap_or(&[]) {
        let addr = f
            .get("address")
            .and_then(|a| a.str())
            .and_then(|a| u32::from_str_radix(a.trim_start_matches("0x"), 16).ok());
        let Some(addr) = addr else { continue };
        let size = f.get("size").and_then(|s| s.num()).unwrap_or(0.0) as u32;
        let symbol = f
            .get("symbol")
            .and_then(|s| s.str())
            .unwrap_or("")
            .to_string();
        let Some(var) = f.get("variants").and_then(|v| v.arr().first()) else {
            continue;
        };
        let source = var
            .get("source")
            .and_then(|s| s.str())
            .unwrap_or("")
            .trim_start_matches("../src/")
            .to_string();
        let mut syms = BTreeMap::new();
        let cmd = var.get("command").map(|c| c.arr()).unwrap_or(&[]);
        for (i, c) in cmd.iter().enumerate() {
            // `--data`/`--rodata`: where the unit's `.data` and `.rodata` start.
            let sect = match c.str() {
                Some("--data") => Some(crate::emit::DATA_SYM),
                Some("--rodata") => Some(crate::emit::RODATA_SYM),
                _ => None,
            };
            if let Some(key) = sect {
                if let Some(a) = cmd.get(i + 1).and_then(|x| x.str()) {
                    if let Ok(a) = u32::from_str_radix(a.trim_start_matches("0x"), 16) {
                        syms.insert(key.to_string(), a);
                    }
                }
            }
            // `--callee name=addr` names a callee's address like `--defsym`.
            if c.str() == Some("--defsym") || c.str() == Some("--callee") {
                if let Some((n, a)) = cmd
                    .get(i + 1)
                    .and_then(|x| x.str())
                    .and_then(|s| s.split_once('='))
                {
                    if let Ok(a) = u32::from_str_radix(a.trim_start_matches("0x"), 16) {
                        syms.insert(n.to_string(), a);
                    }
                }
            }
        }
        out.push(Entry {
            addr,
            size,
            symbol,
            source,
            syms,
        });
    }
    Ok(out)
}

/// `name__14classCHARACTERFiii` -> (Some("classCHARACTER"), "name").
pub fn demangle(sym: &str) -> (Option<String>, String) {
    if let Some(pos) = sym[1..].find("__").map(|p| p + 1) {
        let name = &sym[..pos];
        let rest = &sym[pos + 2..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<usize>() {
            let cls = &rest[digits.len()..];
            if cls.len() >= n {
                return (Some(cls[..n].to_string()), name.to_string());
            }
        }
        return (None, name.to_string());
    }
    (None, sym.to_string())
}

pub struct Translated {
    pub addr: u32,
    pub symbol: String,
    pub module: String,
    pub code: String,
    pub run_fn: String,
    pub cands: Vec<Candidate>,
    pub notes: Vec<String>,
    pub qual_name: String,
}

fn snake(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            o.push(c.to_ascii_lowercase());
        } else {
            o.push('_');
        }
    }
    o
}

pub fn module_name(source: &str) -> String {
    let dir = Path::new(source)
        .parent()
        .and_then(|p| p.to_str())
        .unwrap_or("");
    let base = if dir.is_empty() {
        "root".to_string()
    } else {
        snake(dir)
    };
    if base.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("m_{base}")
    } else {
        rust_ident(&base)
    }
}

fn find_entry<'u>(u: &'u Unit, class: &Option<String>, name: &str) -> Option<&'u Function> {
    let cands: Vec<&Function> = u
        .functions
        .iter()
        .filter(|f| f.name == name && f.class.map(|c| u.records[c].name.clone()) == *class)
        .collect();
    if cands.len() == 1 {
        return Some(cands[0]);
    }
    // Fall back to the only non-inline function.
    let non_inline: Vec<&Function> = u
        .functions
        .iter()
        .filter(|f| !f.is_inline && f.name == name)
        .collect();
    if non_inline.len() == 1 {
        return Some(non_inline[0]);
    }
    let any: Vec<&Function> = u.functions.iter().filter(|f| !f.is_inline).collect();
    (any.len() == 1).then(|| any[0])
}

pub fn translate_one(e: &Entry, src_root: &Path, types: &SorTypes) -> Result<Translated, String> {
    let unit = crate::parse_file(src_root, &src_root.join(&e.source))?;
    let (class, name) = demangle(&e.symbol);
    let f = find_entry(&unit, &class, &name)
        .ok_or_else(|| format!("function {name} not found in its source"))?;
    let qual = match f.class {
        Some(c) => format!("{}::{}", unit.records[c].name, f.name),
        None => f.name.clone(),
    };
    let base = format!("{}_{:x}", snake(&f.name).trim_start_matches('_'), e.addr);
    let env = Env {
        unit: &unit,
        syms: &e.syms,
        types,
    };
    // Rust names for every other function of the unit.
    let mut helper_names = BTreeMap::new();
    for g in &unit.functions {
        let key = HelperKey {
            class: g.class,
            name: g.name.clone(),
            arity: g.ty.params.len(),
        };
        let overloaded = unit
            .functions
            .iter()
            .filter(|h| h.class == g.class && h.name == g.name)
            .count()
            > 1;
        let cls = g
            .class
            .map(|c| {
                format!(
                    "{}_",
                    snake(unit.records[c].name.trim_start_matches("class"))
                )
            })
            .unwrap_or_default();
        let suffix = if overloaded {
            format!("_{}", g.ty.params.len())
        } else {
            String::new()
        };
        helper_names.insert(key, format!("{base}__{cls}{}{suffix}", snake(&g.name)));
    }
    let entry_key = HelperKey {
        class: f.class,
        name: f.name.clone(),
        arity: f.ty.params.len(),
    };
    let body_name = format!("{base}_body");
    helper_names.insert(entry_key.clone(), body_name.clone());
    let mut code = String::new();
    let mut cands = Vec::new();
    let mut notes = BTreeSet::new();
    let mut checks = BTreeSet::new();
    let gen = FnGen::new(&env, f, &helper_names);
    let (body, gen) = gen.function(&body_name, false)?;
    let mut todo: Vec<HelperKey> = gen.helpers.iter().cloned().collect();
    cands.extend(gen.cands.clone());
    notes.extend(gen.notes.clone());
    checks.extend(gen.offset_checks.clone());
    let mut done = BTreeSet::new();
    done.insert(entry_key);
    let mut helpers_code = String::new();
    while let Some(k) = todo.pop() {
        if !done.insert(k.clone()) {
            continue;
        }
        let hf = unit
            .functions
            .iter()
            .find(|g| g.class == k.class && g.name == k.name && g.ty.params.len() == k.arity)
            .ok_or_else(|| format!("helper {} has no body", k.name))?;
        if crate::lower::has_asm(&hf.body) {
            // Inline assembly in the retail game: call its value-level port.
            let port = crate::lower::VU0LIB
                .iter()
                .find(|(c, _)| *c == hf.name)
                .map(|(_, r)| *r)
                .ok_or_else(|| {
                    format!(
                        "in helper {}: inline assembly (needs a value-level port in sor_sim::vu0lib)",
                        k.name
                    )
                })?;
            let mut ps = Vec::new();
            let mut args = Vec::new();
            for (i, pt) in hf.ty.params.iter().enumerate() {
                ps.push(format!("p{i}: {}", rust_ty(pt)?));
                args.push(format!("p{i}"));
            }
            let ret = if hf.ty.ret == Ty::Void {
                String::new()
            } else {
                format!(" -> {}", rust_ty(&hf.ty.ret)?)
            };
            helpers_code.push_str(&format!(
                "/// `{}`: retail inline assembly, ported in `vu0lib`.\nfn {}(m: &mut Mem<'_>, {}){ret} {{\n    crate::vu0lib::{port}(m, {})\n}}\n\n",
                hf.name,
                helper_names[&k],
                ps.join(", "),
                args.join(", ")
            ));
            continue;
        }
        let hg = FnGen::new(&env, hf, &helper_names);
        let (hcode, hg) = hg
            .function(&helper_names[&k], false)
            .map_err(|e| format!("in helper {}: {e}", k.name))?;
        helpers_code.push_str(&hcode);
        helpers_code.push('\n');
        todo.extend(hg.helpers.iter().cloned());
        cands.extend(hg.cands.clone());
        notes.extend(hg.notes.clone());
        checks.extend(hg.offset_checks.clone());
    }
    // Public wrapper and adapter.
    let mut params = Vec::new();
    let mut pnames = Vec::new();
    let mut adapt = Vec::new();
    let mut int_i = 0;
    let mut flt_i = 0;
    let has_this = f.class.is_some() && !f.is_static_member;
    if has_this {
        params.push("this: u32".to_string());
        pnames.push("this".to_string());
        adapt.push(format!("rt_arg(int, {int_i}) as u32"));
        int_i += 1;
    }
    for (pn, pt) in f.params.iter().zip(&f.ty.params) {
        let rn = rust_ident(pn);
        let rt = rust_ty(pt)?;
        params.push(format!("{rn}: {rt}"));
        pnames.push(rn);
        adapt.push(match pt {
            Ty::Float => {
                let s = format!("float.get({flt_i}).copied().unwrap_or(Ps2F32::ZERO)");
                flt_i += 1;
                s
            }
            Ty::Bool => {
                let s = format!("rt_arg(int, {int_i}) as u8 != 0");
                int_i += 1;
                s
            }
            _ => {
                let s = format!("rt_arg(int, {int_i}) as {rt}");
                int_i += 1;
                s
            }
        });
    }
    let ret = &f.ty.ret;
    let ret_s = if *ret == Ty::Void {
        String::new()
    } else {
        format!(" -> {}", rust_ty(ret)?)
    };
    let pub_name = base.clone();
    let mut doc = String::new();
    writeln!(
        doc,
        "/// `{qual}` at `{:#x}` ({} bytes), from `{}`.",
        e.addr, e.size, e.source
    )
    .unwrap();
    writeln!(doc, "///").unwrap();
    writeln!(
        doc,
        "/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once"
    )
    .unwrap();
    writeln!(
        doc,
        "/// `tools/port-check` has matched it against the original machine code."
    )
    .unwrap();
    if !notes.is_empty() {
        writeln!(doc, "///\n/// Translator notes:").unwrap();
        for n in &notes {
            writeln!(doc, "/// - {n}").unwrap();
        }
    }
    write!(code, "{doc}").unwrap();
    writeln!(
        code,
        "pub fn {pub_name}(g: &mut dyn Guest{}{}){ret_s} {{",
        if params.is_empty() { "" } else { ", " },
        params.join(", ")
    )
    .unwrap();
    writeln!(code, "    let mut m = Mem::new(g);").unwrap();
    writeln!(
        code,
        "    {body_name}(&mut m{}{})",
        if pnames.is_empty() { "" } else { ", " },
        pnames.join(", ")
    )
    .unwrap();
    writeln!(code, "}}\n").unwrap();
    code.push_str(&body);
    code.push('\n');
    code.push_str(&helpers_code);
    let run_fn = format!("run_{:x}", e.addr);
    // The adapter enters the body directly so the body sees every argument
    // register the caller set, not only the declared ones.
    let call = format!(
        "{body_name}(&mut Mem::with_args(g, int, float){}{})",
        if adapt.is_empty() { "" } else { ", " },
        adapt.join(", ")
    );
    let ret_conv = match ret {
        Ty::Void => format!("{{\n    {call};\n    (0, Ps2F32::ZERO)\n}}"),
        Ty::Float => format!("(0, {call})"),
        Ty::Double => format!("({call}, Ps2F32::ZERO)"),
        Ty::Bool => format!("({call} as u64, Ps2F32::ZERO)"),
        Ty::Int(4, _) | Ty::Ptr(_) | Ty::Func(_) => {
            format!("(rt::sx({call} as u32), Ps2F32::ZERO)")
        }
        Ty::Int(_, true) => format!("({call} as i64 as u64, Ps2F32::ZERO)"),
        Ty::Int(..) => format!("({call} as u64, Ps2F32::ZERO)"),
        _ => return Err("unsupported return type".into()),
    };
    writeln!(code, "pub(super) fn {run_fn}(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {{").unwrap();
    writeln!(code, "    let _ = (&int, &float);").unwrap();
    writeln!(code, "    {}", ret_conv.replace('\n', "\n    ")).unwrap();
    writeln!(code, "}}").unwrap();
    if !checks.is_empty() {
        writeln!(
            code,
            "\n// The decomp's layout agrees with sor-types for every member used above."
        )
        .unwrap();
        writeln!(code, "const _: () = {{").unwrap();
        for (t, f, o) in &checks {
            writeln!(
                code,
                "    assert!(core::mem::offset_of!(sor_types::{t}, {f}) == {o:#x});"
            )
            .unwrap();
        }
        writeln!(code, "}};").unwrap();
    }
    Ok(Translated {
        addr: e.addr,
        symbol: e.symbol.clone(),
        module: module_name(&e.source),
        code,
        run_fn,
        cands,
        notes: notes.into_iter().collect(),
        qual_name: qual,
    })
}

pub struct Batch {
    pub ok: Vec<Translated>,
    pub failed: Vec<(u32, String, String, String)>,
}

pub fn translate_batch(entries: &[&Entry], src_root: &Path, types: &SorTypes) -> Batch {
    let mut ok = Vec::new();
    let mut failed = Vec::new();
    for e in entries {
        match translate_one(e, src_root, types) {
            Ok(t) => ok.push(t),
            Err(err) => failed.push((e.addr, e.symbol.clone(), e.source.clone(), err)),
        }
    }
    Batch { ok, failed }
}

const MOD_HEADER: &str = "// @generated by tools/decomp2rs from the matching decomp. Do not edit:
// fix the translator (or port the function by hand into its own module).
";

pub fn write_gen(batch: &Batch, out: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(out)?;
    // Remove old generated modules.
    for e in std::fs::read_dir(out)?.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "rs") {
            if let Ok(t) = std::fs::read_to_string(&p) {
                if t.starts_with("// @generated by tools/decomp2rs") {
                    std::fs::remove_file(&p)?;
                }
            }
        }
    }
    let mut mods: BTreeMap<String, Vec<&Translated>> = BTreeMap::new();
    for t in &batch.ok {
        mods.entry(t.module.clone()).or_default().push(t);
    }
    for (m, ts) in &mods {
        let mut s = String::from(MOD_HEADER);
        writeln!(
            s,
            "\n//! Draft translations of `{}` functions.\n",
            ts[0].module
        )
        .unwrap();
        s.push_str(
            "use crate::guest::Guest;\nuse crate::rt::{self, Mem};\nuse sor_ps2::Ps2F32;\n\n",
        );
        s.push_str("#[inline]\nfn rt_arg(int: &[u64], i: usize) -> u64 {\n    int.get(i).copied().unwrap_or(0)\n}\n");
        let mut ts = ts.clone();
        ts.sort_by_key(|t| t.addr);
        for t in ts {
            s.push('\n');
            s.push_str(&t.code);
        }
        // No trailing whitespace: rustfmt refuses to finish a file that has
        // some inside a line it cannot reflow.
        let s: String = s.lines().map(|l| format!("{}\n", l.trim_end())).collect();
        std::fs::write(out.join(format!("{m}.rs")), s)?;
    }
    // mod.rs
    let mut s = String::new();
    s.push_str(MOD_HEADER);
    s.push_str(
        "
//! Functions translated by `tools/decomp2rs`, one file per decomp source
//! directory, plus the registry `tools/port-check` tests them from.
//!
//! Everything here is a DRAFT: a function counts as ported only when
//! `port-check` has matched it against the original machine code (return
//! value and every store), and its row in `PORT_STATUS.md` says so.

#![allow(
    unused_mut,
    unused_labels,
    unreachable_patterns,
    unused_imports,
    unused_macros,
    while_true,
    unused_variables,
    unused_assignments,
    unused_parens,
    unused_braces,
    unreachable_code,
    unused_comparisons,
    dead_code,
    non_snake_case,
    clippy::all,
    clippy::pedantic
)]

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Offset of a member in its generated `sor-types` layout.
macro_rules! off {
    ($t:ident, $f:ident) => {
        core::mem::offset_of!(sor_types::$t, $f) as u32
    };
}
pub(crate) use off;

",
    );
    for m in mods.keys() {
        writeln!(s, "pub mod {m};").unwrap();
    }
    s.push_str(
        "
/// How a translated function is called from outside: integer arguments in
/// EABI order (a0-a3, t0-t3, then stack slots), float arguments in f12-f19
/// order. Returns `$v0` (sign-extended the way the EE leaves it) and `$f0`.
pub type GenFn = fn(&mut dyn Guest, &[u64], &[Ps2F32]) -> (u64, Ps2F32);

/// One translated function.
pub struct GenPort {
    pub addr: u32,
    pub name: &'static str,
    pub run: GenFn,
}

/// Every translated draft, by original address.
pub const GENERATED: &[GenPort] = &[
",
    );
    let mut all: Vec<&Translated> = batch.ok.iter().collect();
    all.sort_by_key(|t| t.addr);
    for t in all {
        writeln!(s, "    GenPort {{\n        addr: {:#x},\n        name: {:?},\n        run: {}::{},\n    }},", t.addr, t.symbol, t.module, t.run_fn).unwrap();
    }
    s.push_str(
        "];

const PARTS: &[&[GenPort]] = &[crate::ports::REGISTRY, GENERATED];
const ALL: [GenPort; crate::ports::total_len(PARTS)] = crate::ports::concat_ports(PARTS);

/// Every function `tools/port-check` tests: reviewed ports from
/// [`crate::ports`] first (they win at the same address), then drafts.
pub static REGISTRY: &[GenPort] = &ALL;
",
    );
    std::fs::write(out.join("mod.rs"), s)?;
    Ok(())
}

pub fn write_reports(batch: &Batch, dir: &Path, total: usize) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut t = String::from("address\tfunction\tvalue\tstatement\n");
    let mut p = String::from("address\tfunction\tstatement\n");
    for tr in &batch.ok {
        let mut seen = BTreeSet::new();
        for c in &tr.cands {
            let ctx = c.context.replace(['\t', '\n'], " ");
            if !seen.insert((c.kind, c.value.clone(), ctx.clone())) {
                continue;
            }
            match c.kind {
                "pad" => writeln!(p, "{:#x}\t{}\t{}", tr.addr, tr.qual_name, ctx).unwrap(),
                _ => writeln!(t, "{:#x}\t{}\t{}\t{}", tr.addr, tr.qual_name, c.value, ctx).unwrap(),
            }
        }
    }
    std::fs::write(dir.join("tunable-candidates.tsv"), t)?;
    std::fs::write(dir.join("pad-assumption-candidates.tsv"), p)?;
    let mut r = String::new();
    writeln!(r, "# decomp2rs translation report\n").unwrap();
    writeln!(
        r,
        "Translated {} of {} selected functions; {} failed.\n",
        batch.ok.len(),
        total,
        batch.failed.len()
    )
    .unwrap();
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for (_, _, _, e) in &batch.failed {
        let key: String = e
            .split(" near ")
            .next()
            .unwrap_or(e)
            .chars()
            .take(70)
            .collect();
        *reasons.entry(key).or_default() += 1;
    }
    let mut rv: Vec<_> = reasons.into_iter().collect();
    rv.sort_by_key(|x| std::cmp::Reverse(x.1));
    writeln!(
        r,
        "## Failure reasons\n\n| Count | Reason |\n| ---: | --- |"
    )
    .unwrap();
    for (k, n) in rv {
        writeln!(r, "| {n} | {} |", k.replace('|', "\\|")).unwrap();
    }
    writeln!(
        r,
        "\n## Failed functions\n\n| Address | Symbol | Source | Error |\n| --- | --- | --- | --- |"
    )
    .unwrap();
    for (a, s, src, e) in &batch.failed {
        writeln!(
            r,
            "| {a:#x} | `{s}` | `{src}` | {} |",
            e.replace('|', "\\|").chars().take(200).collect::<String>()
        )
        .unwrap();
    }
    let mut noted: Vec<&Translated> = batch.ok.iter().filter(|t| !t.notes.is_empty()).collect();
    noted.sort_by_key(|t| t.addr);
    writeln!(r, "\n## Translator notes on translated functions\n").unwrap();
    for t in noted {
        writeln!(
            r,
            "- `{:#x}` `{}`: {}",
            t.addr,
            t.qual_name,
            t.notes.join("; ")
        )
        .unwrap();
    }
    std::fs::write(dir.join("TRANSLATION_REPORT.md"), r)?;
    Ok(())
}

pub fn default_paths(workspace: &Path) -> (PathBuf, PathBuf, PathBuf) {
    (
        workspace.join("crates/sor-types/src"),
        workspace.join("crates/sor-sim/src/gen"),
        workspace.join("docs/porting"),
    )
}

//! Inline assembly (the retail VU0/FPU sequences in `vu0.h`) to Rust.
//!
//! Each instruction becomes one call into `sor_sim::rt` that does what
//! `ee-oracle` does for it, so the translated code runs the retail
//! instruction sequence, never the decomp's `VU0_PORTABLE` fallback.

use crate::ast::{AsmStmt, Ty};
use crate::emit::{FnGen, E};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Gpr,
    Fpr,
    Imm,
}

struct Operand {
    kind: Kind,
    /// Rust variable holding the register, or the immediate text.
    var: String,
}

const GPR_NAMES: &[&str] = &[
    "zero", "at", "v0", "v1", "a0", "a1", "a2", "a3", "t0", "t1", "t2", "t3", "t4", "t5", "t6",
    "t7", "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "t8", "t9", "k0", "k1", "gp", "sp", "fp",
    "ra",
];

enum Reg {
    Gpr(String),
    Fpr(String),
    Vf(usize, Option<usize>),
    Vi(usize),
    Q,
    Acc,
    Imm(i64),
    Mem(i64, String),
}

fn lane(c: char) -> Option<usize> {
    match c {
        'x' => Some(0),
        'y' => Some(1),
        'z' => Some(2),
        'w' => Some(3),
        _ => None,
    }
}

fn dest_mask(s: &str) -> E<u8> {
    let mut d = 0;
    for c in s.chars() {
        d |= match c {
            'x' => 8,
            'y' => 4,
            'z' => 2,
            'w' => 1,
            _ => return Err(format!("bad dest {s}")),
        };
    }
    Ok(d)
}

fn parse_int(s: &str) -> Option<i64> {
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let v = if let Some(h) = s.strip_prefix("0x") {
        i64::from_str_radix(h, 16).ok()?
    } else {
        s.parse().ok()?
    };
    Some(if neg { -v } else { v })
}

fn reg(tok: &str, ops: &[Operand]) -> E<Reg> {
    let t = tok.trim();
    if let Some(open) = t.find('(') {
        let off = &t[..open];
        let base = t[open + 1..].trim_end_matches(')');
        let off = if off.is_empty() {
            0
        } else {
            parse_int(off).ok_or_else(|| format!("bad offset {off}"))?
        };
        let Reg::Gpr(b) = reg(base, ops)? else {
            return Err(format!("bad base register {base}"));
        };
        return Ok(Reg::Mem(off, b));
    }
    if let Some(n) = t.strip_prefix('%') {
        let i: usize = n.parse().map_err(|_| format!("bad operand {t}"))?;
        let op = ops
            .get(i)
            .ok_or_else(|| format!("operand {t} out of range"))?;
        return Ok(match op.kind {
            Kind::Gpr => Reg::Gpr(op.var.clone()),
            Kind::Fpr => Reg::Fpr(op.var.clone()),
            Kind::Imm => Reg::Imm(parse_int(&op.var).ok_or("bad immediate")?),
        });
    }
    let t2 = t.trim_start_matches('$');
    if t2 == "Q" {
        return Ok(Reg::Q);
    }
    if t2 == "ACC" {
        return Ok(Reg::Acc);
    }
    if let Some(r) = t2.strip_prefix("vf") {
        let digits: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
        let n: usize = digits.parse().map_err(|_| format!("bad vf {t}"))?;
        let rest = &r[digits.len()..];
        let l = if rest.len() == 1 {
            lane(rest.chars().next().unwrap())
        } else {
            None
        };
        return Ok(Reg::Vf(n, l));
    }
    if let Some(r) = t2.strip_prefix("vi") {
        if let Ok(n) = r.parse() {
            return Ok(Reg::Vi(n));
        }
    }
    if let Some(r) = t2.strip_prefix('f') {
        if let Ok(n) = r.parse::<usize>() {
            return Ok(Reg::Fpr(format!("m.fpr[{n}]")));
        }
    }
    if tok.trim().starts_with('$') {
        if let Ok(n) = t2.parse::<usize>() {
            return Ok(Reg::Gpr(format!("m.gpr[{n}]")));
        }
        if let Some(n) = GPR_NAMES.iter().position(|g| *g == t2) {
            return Ok(Reg::Gpr(format!("m.gpr[{n}]")));
        }
    }
    if let Some(v) = parse_int(t) {
        return Ok(Reg::Imm(v));
    }
    Err(format!("unknown operand {t}"))
}

fn gpr_get(r: &Reg) -> E<String> {
    match r {
        Reg::Gpr(g) if g == "m.gpr[0]" => Ok("0u128".into()),
        Reg::Gpr(g) => Ok(g.clone()),
        _ => Err("expected a GPR".into()),
    }
}

fn gpr_set(r: &Reg, val: &str) -> E<String> {
    match r {
        Reg::Gpr(g) if g == "m.gpr[0]" => Ok(String::new()),
        Reg::Gpr(g) => Ok(format!("{g} = {val};")),
        _ => Err("expected a GPR".into()),
    }
}

fn fpr(r: &Reg) -> E<String> {
    match r {
        Reg::Fpr(f) => Ok(f.clone()),
        _ => Err("expected an FPU register".into()),
    }
}

fn fval(r: &Reg) -> E<String> {
    Ok(format!("Ps2F32::from_bits({})", fpr(r)?))
}

fn addr(r: &Reg) -> E<String> {
    match r {
        Reg::Mem(off, base) => {
            let b = if base == "m.gpr[0]" {
                "0u128".to_string()
            } else {
                base.clone()
            };
            Ok(if *off == 0 {
                format!("({b} as u32)")
            } else {
                format!("({b} as u32).wrapping_add({}u32)", *off as i32 as u32)
            })
        }
        _ => Err("expected a memory operand".into()),
    }
}

fn vf(r: &Reg) -> E<(usize, Option<usize>)> {
    match r {
        Reg::Vf(n, l) => Ok((*n, *l)),
        _ => Err("expected a VU0 register".into()),
    }
}

pub fn translate(g: &mut FnGen<'_>, a: &AsmStmt) -> E<String> {
    let mut out = Vec::new();
    let mut ops = Vec::new();
    let mut post = Vec::new();
    let n_out = a.outputs.len();
    for (i, (c, e)) in a.outputs.iter().chain(a.inputs.iter()).enumerate() {
        let is_out = i < n_out;
        let body = c.trim_start_matches(['=', '+', '&']);
        let kind = if body.contains('f') {
            Kind::Fpr
        } else if body.contains('r') || body.contains('d') {
            Kind::Gpr
        } else if body.contains('i') || body.contains('n') {
            Kind::Imm
        } else if body.chars().all(|ch| ch.is_ascii_digit()) && !body.is_empty() {
            // Matching constraint: same register as that output.
            let k: usize = body.parse().unwrap();
            let (code, ty) = g.asm_rv(e)?;
            let target = &ops[k];
            let Operand { kind, var } = target;
            let init = init_value(*kind, &code, &ty)?;
            out.push(format!("{var} = {init};"));
            ops.push(Operand {
                kind: *kind,
                var: var.clone(),
            });
            continue;
        } else {
            return Err(format!("asm constraint {c:?}"));
        };
        if kind == Kind::Imm {
            let (code, _) = g.asm_rv(e)?;
            let digits: String = code
                .chars()
                .take_while(|ch| ch.is_ascii_digit() || *ch == '-' || *ch == 'x')
                .collect();
            ops.push(Operand { kind, var: digits });
            continue;
        }
        let var = format!(
            "{}{}",
            if kind == Kind::Fpr { "f" } else { "r" },
            g.asm_tmp()
        );
        let (rt, zero) = if kind == Kind::Fpr {
            ("u32", "0u32")
        } else {
            ("u128", "0u128")
        };
        let init = if !is_out || c.contains('+') {
            let (code, ty) = g.asm_rv(e)?;
            init_value(kind, &code, &ty)?
        } else {
            zero.to_string()
        };
        out.push(format!("let mut {var}: {rt} = {init};"));
        if is_out {
            post.push(g.asm_store(e, &var, kind == Kind::Fpr)?);
        }
        ops.push(Operand { kind, var });
    }
    let text = a.template.replace("\\n", "\n").replace("\\t", " ");
    for raw in text.split(['\n', ';']) {
        let ins = raw.trim();
        if ins.is_empty() || ins.starts_with('#') {
            continue;
        }
        if ins.ends_with(':') {
            return Err("label in inline asm".into());
        }
        let (mn, rest) = ins.split_once(char::is_whitespace).unwrap_or((ins, ""));
        let args: Vec<&str> = if rest.trim().is_empty() {
            Vec::new()
        } else {
            rest.split(',').map(str::trim).collect()
        };
        let r = |i: usize| -> E<Reg> {
            reg(
                args.get(i)
                    .ok_or_else(|| format!("{mn}: missing operand"))?,
                &ops,
            )
        };
        out.push(format!("// {ins}"));
        let line: String = match mn {
            "nop" | "vnop" | "vwaitq" | "sync" | "sync.l" | "sync.p" | ".set" => continue,
            "ei" | "di" => {
                g.note("inline asm enables/disables interrupts (no effect in the port)");
                continue;
            }
            "lq" => gpr_set(&r(0)?, &format!("m.r_u128({})", addr(&r(1)?)?))?,
            "sq" => format!("m.w_u128({}, {});", addr(&r(1)?)?, gpr_get(&r(0)?)?),
            "lw" => gpr_set(&r(0)?, &format!("rt::sx(m.r_u32({})) as u128", addr(&r(1)?)?))?,
            "sw" => format!("m.w_u32({}, {} as u32);", addr(&r(1)?)?, gpr_get(&r(0)?)?),
            "ld" => gpr_set(&r(0)?, &format!("m.r_u64({}) as u128", addr(&r(1)?)?))?,
            "sd" => format!("m.w_u64({}, {} as u64);", addr(&r(1)?)?, gpr_get(&r(0)?)?),
            "lwc1" => format!("{} = m.r_u32({});", fpr(&r(0)?)?, addr(&r(1)?)?),
            "swc1" => format!("m.w_u32({}, {});", addr(&r(1)?)?, fpr(&r(0)?)?),
            "lqc2" => format!("m.lqc2({}, {});", vf(&r(0)?)?.0, addr(&r(1)?)?),
            "sqc2" => format!("m.sqc2({}, {});", vf(&r(0)?)?.0, addr(&r(1)?)?),
            "lui" => {
                let Reg::Imm(i) = r(1)? else { return Err("lui immediate".into()) };
                gpr_set(&r(0)?, &format!("rt::sx({:#x}u32) as u128", (i as u32) << 16))?
            }
            "addiu" => {
                let Reg::Imm(i) = r(2)? else { return Err("addiu immediate".into()) };
                gpr_set(&r(0)?, &format!("rt::sx(({} as u32).wrapping_add({}u32)) as u128", gpr_get(&r(1)?)?, i as i16 as i32 as u32))?
            }
            "addu" => gpr_set(&r(0)?, &format!("rt::sx(({} as u32).wrapping_add({} as u32)) as u128", gpr_get(&r(1)?)?, gpr_get(&r(2)?)?))?,
            "move" => gpr_set(&r(0)?, &gpr_get(&r(1)?)?)?,
            "mtc1" => format!("{} = {} as u32;", fpr(&r(1)?)?, gpr_get(&r(0)?)?),
            "mfc1" => gpr_set(&r(0)?, &format!("rt::sx({}) as u128", fpr(&r(1)?)?))?,
            "cfc2" => {
                let Reg::Vi(n) = r(1)? else { return Err("cfc2 operand".into()) };
                gpr_set(&r(0)?, &format!("m.cfc2({n})"))?
            }
            "ctc2" => {
                let Reg::Vi(n) = r(1)? else { return Err("ctc2 operand".into()) };
                format!("m.ctc2({n}, {});", gpr_get(&r(0)?)?)
            }
            "qmtc2" => format!("m.qmtc2({}, {});", vf(&r(1)?)?.0, gpr_get(&r(0)?)?),
            "qmfc2" => gpr_set(&r(0)?, &format!("m.vu.vf[{}]", vf(&r(1)?)?.0))?,
            "prot3w" => gpr_set(&r(0)?, &format!("{{ let __w = rt::words({}); rt::pack([__w[1], __w[2], __w[0], __w[3]]) }}", gpr_get(&r(1)?)?))?,
            "psubw" => gpr_set(
                &r(0)?,
                &format!(
                    "{{ let (__x, __y) = (rt::words({}), rt::words({})); rt::pack([0, 1, 2, 3].map(|__i| __x[__i].wrapping_sub(__y[__i]))) }}",
                    gpr_get(&r(1)?)?,
                    gpr_get(&r(2)?)?
                ),
            )?,
            "add.s" | "sub.s" | "mul.s" | "div.s" => {
                let op = &mn[..3];
                let sym = match op {
                    "add" => "+",
                    "sub" => "-",
                    "mul" => "*",
                    _ => "/",
                };
                format!("{} = ({} {sym} {}).to_bits();", fpr(&r(0)?)?, fval(&r(1)?)?, fval(&r(2)?)?)
            }
            "mula.s" => format!("m.facc = {} * {};", fval(&r(0)?)?, fval(&r(1)?)?),
            "madda.s" => format!("m.facc = {}.mul_add({}, m.facc);", fval(&r(0)?)?, fval(&r(1)?)?),
            "msuba.s" => format!("m.facc = {}.mul_sub({}, m.facc);", fval(&r(0)?)?, fval(&r(1)?)?),
            "madd.s" => format!("{} = {}.mul_add({}, m.facc).to_bits();", fpr(&r(0)?)?, fval(&r(1)?)?, fval(&r(2)?)?),
            "msub.s" => format!("{} = {}.mul_sub({}, m.facc).to_bits();", fpr(&r(0)?)?, fval(&r(1)?)?, fval(&r(2)?)?),
            "sqrt.s" => format!("{} = {}.sqrt().to_bits();", fpr(&r(0)?)?, fval(&r(1)?)?),
            "rsqrt.s" => format!("{} = {}.rsqrt({}).to_bits();", fpr(&r(0)?)?, fval(&r(1)?)?, fval(&r(2)?)?),
            "cvt.w.s" => format!("{} = {}.to_i32() as u32;", fpr(&r(0)?)?, fval(&r(1)?)?),
            "cvt.s.w" => format!("{} = Ps2F32::from_i32({} as i32).to_bits();", fpr(&r(0)?)?, fpr(&r(1)?)?),
            "max.s" => format!("{} = rt::fmax_bits({}, {});", fpr(&r(0)?)?, fpr(&r(1)?)?, fpr(&r(2)?)?),
            "min.s" => format!("{} = rt::fmin_bits({}, {});", fpr(&r(0)?)?, fpr(&r(1)?)?, fpr(&r(2)?)?),
            "mov.s" => format!("{} = {};", fpr(&r(0)?)?, fpr(&r(1)?)?),
            "neg.s" => format!("{} = {} ^ 0x8000_0000;", fpr(&r(0)?)?, fpr(&r(1)?)?),
            "abs.s" => format!("{} = {} & 0x7FFF_FFFF;", fpr(&r(0)?)?, fpr(&r(1)?)?),
            "vdiv" => {
                let (fs, fsf) = vf(&r(1)?)?;
                let (ft, ftf) = vf(&r(2)?)?;
                format!("m.vu.div({fs}, {}, {ft}, {});", fsf.ok_or("vdiv lane")?, ftf.ok_or("vdiv lane")?)
            }
            "vrsqrt" => {
                let (fs, fsf) = vf(&r(1)?)?;
                let (ft, ftf) = vf(&r(2)?)?;
                format!("m.vu.rsqrt({fs}, {}, {ft}, {});", fsf.ok_or("vrsqrt lane")?, ftf.ok_or("vrsqrt lane")?)
            }
            "vsqrt" => {
                let (ft, ftf) = vf(&r(1)?)?;
                format!("m.vu.sqrt({ft}, {});", ftf.ok_or("vsqrt lane")?)
            }
            _ if mn.starts_with('v') => vector(mn, &args, &ops)?,
            other => return Err(format!("asm instruction {other}")),
        };
        if !line.is_empty() {
            out.push(line);
        }
    }
    out.extend(post);
    Ok(format!("{{\n    {}\n}}", out.join("\n    ")))
}

fn init_value(kind: Kind, code: &str, ty: &Ty) -> E<String> {
    Ok(match kind {
        Kind::Fpr => match ty {
            Ty::Float | Ty::Double => format!("({code}).to_bits()"),
            _ => format!("({code}) as u32"),
        },
        _ => match ty {
            Ty::Int(16, _) => format!("({code}) as u128"),
            Ty::Int(8, _) => format!("({code}) as u64 as u128"),
            Ty::Int(_, true) => format!("({code}) as i64 as u64 as u128"),
            Ty::Bool => format!("({code}) as u128"),
            Ty::Float | Ty::Double => format!("({code}).to_bits() as u128"),
            _ => format!("rt::sx(({code}) as u32) as u128"),
        },
    })
}

/// VU0 macro-mode vector instructions: `v<op>[bc].<dest> ...`.
fn vector(mn: &str, args: &[&str], ops: &[Operand]) -> E<String> {
    let (name, dest) = mn.split_once('.').ok_or_else(|| format!("{mn}: no dest"))?;
    let dest = dest_mask(dest)?;
    let name = &name[1..];
    let r = |i: usize| -> E<Reg> {
        reg(
            args.get(i)
                .ok_or_else(|| format!("{mn}: missing operand"))?,
            ops,
        )
    };
    // Conversions and moves.
    for (pre, f) in [("itof", "itof"), ("ftoi", "ftoi")] {
        if let Some(n) = name.strip_prefix(pre) {
            let n: u32 = n.parse().map_err(|_| mn.to_string())?;
            return Ok(format!(
                "m.vu.{f}({n}, {dest}, {}, {});",
                vf(&r(0)?)?.0,
                vf(&r(1)?)?.0
            ));
        }
    }
    match name {
        "abs" => {
            return Ok(format!(
                "m.vu.abs({dest}, {}, {});",
                vf(&r(0)?)?.0,
                vf(&r(1)?)?.0
            ))
        }
        "move" => {
            return Ok(format!(
                "m.vu.mov({dest}, {}, {});",
                vf(&r(0)?)?.0,
                vf(&r(1)?)?.0
            ))
        }
        "mr32" => {
            return Ok(format!(
                "m.vu.mr32({dest}, {}, {});",
                vf(&r(0)?)?.0,
                vf(&r(1)?)?.0
            ))
        }
        "clipw" => return Ok(format!("m.vu.clipw({}, {});", vf(&r(0)?)?.0, vf(&r(1)?)?.0)),
        "opmula" => {
            return Ok(format!(
                "m.vu.opmula({dest}, {}, {});",
                vf(&r(1)?)?.0,
                vf(&r(2)?)?.0
            ))
        }
        "opmsub" => {
            return Ok(format!(
                "m.vu.opmsub({dest}, {}, {}, {});",
                vf(&r(0)?)?.0,
                vf(&r(1)?)?.0,
                vf(&r(2)?)?.0
            ))
        }
        _ => {}
    }
    // Arithmetic, with an optional broadcast suffix (x/y/z/w/q).
    const OPS: &[&str] = &[
        "madda", "msuba", "adda", "suba", "mula", "madd", "msub", "add", "sub", "mul", "max",
        "mini",
    ];
    for op in OPS {
        if let Some(suffix) = name.strip_prefix(op) {
            let bc = match suffix {
                "" => "None".to_string(),
                "q" => "Some(4)".to_string(),
                s if s.len() == 1 => format!(
                    "Some({})",
                    lane(s.chars().next().unwrap()).ok_or_else(|| mn.to_string())?
                ),
                _ => continue,
            };
            if matches!(*op, "madda" | "msuba" | "adda" | "suba" | "mula") {
                // ACC, fs, ft
                let (fs, _) = vf(&r(1)?)?;
                let ft = match r(2)? {
                    Reg::Q => 0,
                    other => vf(&other)?.0,
                };
                return Ok(format!(
                    "m.vu.arith_acc(\"{op}\", {dest}, {fs}, {ft}, {bc});"
                ));
            }
            let (fd, _) = vf(&r(0)?)?;
            let (fs, _) = vf(&r(1)?)?;
            let ft = match r(2)? {
                Reg::Q => 0,
                other => vf(&other)?.0,
            };
            return Ok(format!(
                "m.vu.arith(\"{op}\", {dest}, {fd}, {fs}, {ft}, {bc});"
            ));
        }
    }
    Err(format!("VU0 instruction {mn}"))
}

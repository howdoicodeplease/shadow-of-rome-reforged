//! Imports the real-PS2 results published by the ps2autotests project
//! (<https://github.com/unknownbrackets/ps2autotests>, ISC licence): the
//! `.expected` files under `tests/cpu/ee_fpu` were recorded on hardware.

use crate::cases::{Case, Op};
use crate::vectors::Record;

/// Named operands from ps2autotests' `ee_fpu/shared.h`.
fn named(s: &str) -> Option<u32> {
    Some(match s {
        "CF_ZERO" => 0x0000_0000,
        "CF_NEGZERO" => 0x8000_0000,
        "CF_MAX" => 0x7FFF_FFFF,
        "CF_MIN" => 0xFFFF_FFFF,
        "CF_MAX_MANTISSA" => 0x3FFF_FFFF,
        "CF_MAX_EXP" => 0x7F80_0001,
        "CF_MIN_EXP" => 0x0000_0001,
        "CF_NEGONE" => 0xBF80_0000,
        "CF_ONE" => 0x3F80_0000,
        "CF_GARBAGE1" => 0x0000_1337,
        "CF_GARBAGE2" => 0xDEAD_BEEF,
        _ => return None,
    })
}

/// `3f800000/+1.00` or `CF_ONE` (optionally wrapped in parentheses).
fn value(tok: &str) -> Option<u32> {
    let t = tok.trim().trim_start_matches('(').trim_end_matches(')');
    let t = t.split('/').next()?;
    named(t).or_else(|| {
        (t.len() == 8)
            .then(|| u32::from_str_radix(t, 16).ok())
            .flatten()
    })
}

/// Parse one `.expected` file into records. Lines for ops the probe does
/// not cover (abs, neg, mov, compares, ...) are skipped.
pub fn parse(text: &str) -> Result<Vec<Record>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let Some(body) = line.strip_prefix("  ") else {
            continue;
        };
        let Some((name, rest)) = body.split_once(' ') else {
            continue;
        };
        let op = match name {
            "add" => Op::Add,
            "sub" => Op::Sub,
            "mul" => Op::Mul,
            "div" => Op::Div,
            "sqrt" => Op::Sqrt,
            "rsqrt" => Op::Rsqrt,
            "adda" => Op::Adda,
            "suba" => Op::Suba,
            "mula" => Op::Mula,
            "madd" => Op::Madd,
            "msub" => Op::Msub,
            "madda" => Op::Madda,
            "msuba" => Op::Msuba,
            "max" => Op::Max,
            "min" => Op::Min,
            "cvt.w.s" => Op::CvtWS,
            "cvt.s.w" => Op::CvtSW,
            _ => continue,
        };
        let err = || format!("line {}: cannot read: {line}", n + 1);
        let (mut rest, acc_in) = if let Some(r) = rest.strip_prefix('(') {
            let (acc, r) = r.split_once(") ").ok_or_else(err)?;
            (r, Some(value(acc).ok_or_else(err)?))
        } else {
            (rest, None)
        };
        let (args, results) = rest.split_once(": ").ok_or_else(err)?;
        rest = args;
        let args: Vec<u32> = rest
            .split(", ")
            .map(value)
            .collect::<Option<_>>()
            .ok_or_else(err)?;
        let res: Vec<u32> = results
            .split_whitespace()
            .map(value)
            .collect::<Option<_>>()
            .ok_or_else(err)?;
        let (a, b) = match args.as_slice() {
            [x] => (*x, *x),
            [x, y] => (*x, *y),
            _ => return Err(err()),
        };
        let c = acc_in.unwrap_or(0);
        let output = match (op, res.as_slice()) {
            (Op::Adda | Op::Suba | Op::Mula | Op::Madda | Op::Msuba, [acc]) => {
                vec![None, Some(*acc), None]
            }
            (Op::Madd | Op::Msub, [fd, acc]) => vec![Some(*fd), Some(*acc), None],
            (_, [fd]) => vec![Some(*fd), None, None],
            _ => return Err(err()),
        };
        out.push(Record {
            case: Case {
                op,
                input: vec![a, b, c, crate::cases::SENTINEL],
            },
            output,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_all_line_shapes() {
        let text = "add:\n  add 3f800000/+1.00, CF_MAX_MANTISSA: 403fffff/+3.00\n\
                    madd:\n  madd (CF_ZERO) CF_ONE, CF_MAX_MANTISSA: 3ffffffe/+2.00 (00000000/+0.00)\n\
                    madda:\n  madda (80000000/-0.00) 00000000/+0.00, 80000000/-0.00: 80000000/-0.00\n\
                    sqrt:\n  sqrt 3f800000/+1.00: 3f800000/+1.00\n\
                    abs:\n  abs CF_ONE: 3f800000/+1.00\n";
        let r = parse(text).unwrap();
        assert_eq!(r.len(), 4);
        assert_eq!(r[0].case.input[..2], [0x3f80_0000, 0x3fff_ffff]);
        assert_eq!(r[1].output, vec![Some(0x3fff_fffe), Some(0), None]);
        assert_eq!(r[2].case.input[2], 0x8000_0000);
        assert_eq!(r[2].output, vec![None, Some(0x8000_0000), None]);
        assert_eq!(r[3].case.input[0], 0x3f80_0000);
    }
}

//! Reference vector files: one case per line, plain text, so they diff well
//! and can be committed next to the code (they hold hardware behaviour, not
//! game data).
//!
//! ```text
//! # source: <where the values came from>
//! add.s 3f800000 3fffffff 00000000 7fbadbad : 403fffff - -
//! ```
//!
//! Inputs and outputs follow [`crate::cases::Case`]. `-` marks an output
//! the source did not record.

use crate::cases::{Case, Op, Unit, FPU_IN, VU_IN};
use crate::model;
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub case: Case,
    pub output: Vec<Option<u32>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VectorFile {
    /// `# key: value` header lines, in order.
    pub meta: Vec<(String, String)>,
    pub records: Vec<Record>,
}

impl VectorFile {
    pub fn to_text(&self) -> String {
        let mut s = String::from("# fpu-probe vectors v1\n");
        for (k, v) in &self.meta {
            let _ = writeln!(s, "# {k}: {v}");
        }
        for r in &self.records {
            s += r.case.op.name();
            for w in &r.case.input {
                let _ = write!(s, " {w:08x}");
            }
            s += " :";
            for o in &r.output {
                match o {
                    Some(w) => {
                        let _ = write!(s, " {w:08x}");
                    }
                    None => s += " -",
                }
            }
            s += "\n";
        }
        s
    }

    pub fn parse(text: &str) -> Result<VectorFile, String> {
        let mut vf = VectorFile::default();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(c) = line.strip_prefix('#') {
                if let Some((k, v)) = c.split_once(':') {
                    vf.meta.push((k.trim().to_string(), v.trim().to_string()));
                }
                continue;
            }
            let err = |m: &str| format!("line {}: {m}: {line}", n + 1);
            let (lhs, rhs) = line.split_once(" : ").ok_or_else(|| err("no ' : '"))?;
            let mut t = lhs.split_whitespace();
            let op = t
                .next()
                .and_then(Op::from_name)
                .ok_or_else(|| err("unknown op"))?;
            let input: Vec<u32> = t
                .map(|x| u32::from_str_radix(x, 16))
                .collect::<Result<_, _>>()
                .map_err(|_| err("bad input"))?;
            let want_in = match op.unit() {
                Unit::Fpu => FPU_IN,
                Unit::Vu0 => VU_IN,
            };
            if input.len() != want_in {
                return Err(err("wrong number of inputs"));
            }
            let case = Case { op, input };
            let output: Vec<Option<u32>> = rhs
                .split_whitespace()
                .map(|x| {
                    if x == "-" {
                        Ok(None)
                    } else {
                        u32::from_str_radix(x, 16).map(Some)
                    }
                })
                .collect::<Result<_, _>>()
                .map_err(|_| err("bad output"))?;
            if output.len() != case.out_len() {
                return Err(err("wrong number of outputs"));
            }
            vf.records.push(Record { case, output });
        }
        Ok(vf)
    }
}

/// One output word that disagrees with the model.
#[derive(Clone, Debug)]
pub struct Mismatch {
    pub record: usize,
    pub slot: usize,
    pub expected: u32,
    pub model: u32,
}

#[derive(Clone, Debug, Default)]
pub struct OpReport {
    pub cases: usize,
    pub words: usize,
    pub mismatches: Vec<Mismatch>,
}

/// Compare every record with the current model, grouped by op.
pub fn check(vf: &VectorFile) -> BTreeMap<Op, OpReport> {
    let mut out: BTreeMap<Op, OpReport> = BTreeMap::new();
    for (i, r) in vf.records.iter().enumerate() {
        let pred = model::predict(&r.case);
        let rep = out.entry(r.case.op).or_default();
        rep.cases += 1;
        for (slot, (want, got)) in r.output.iter().zip(&pred).enumerate() {
            if let Some(w) = want {
                rep.words += 1;
                if w != got {
                    rep.mismatches.push(Mismatch {
                        record: i,
                        slot,
                        expected: *w,
                        model: *got,
                    });
                }
            }
        }
    }
    out
}

/// Human-readable name of an output slot.
pub fn slot_name(unit: Unit, slot: usize) -> String {
    match unit {
        Unit::Fpu => ["fd", "ACC", "ACC(before)"][slot].to_string(),
        Unit::Vu0 => {
            let lane = ["x", "y", "z", "w"][slot % 4];
            let what = ["fd", "ACC", "ACC(before)"][slot / 4];
            format!("{what}.{lane}")
        }
    }
}

/// Text report of [`check`].
pub fn report(vf: &VectorFile, max_examples: usize) -> (String, usize) {
    let res = check(vf);
    let mut s = String::new();
    let mut total_bad = 0;
    let _ = writeln!(
        s,
        "{:<10} {:>7} {:>8} {:>10}",
        "op", "cases", "checked", "mismatch"
    );
    for (op, rep) in &res {
        total_bad += rep.mismatches.len();
        let _ = writeln!(
            s,
            "{:<10} {:>7} {:>8} {:>10}",
            op.name(),
            rep.cases,
            rep.words,
            rep.mismatches.len()
        );
        for m in rep.mismatches.iter().take(max_examples) {
            let r = &vf.records[m.record];
            let ins: Vec<String> = r.case.input.iter().map(|w| format!("{w:08x}")).collect();
            let _ = writeln!(
                s,
                "    {} [{}] {}: reference {:08x}, model {:08x}",
                op.name(),
                ins.join(" "),
                slot_name(op.unit(), m.slot),
                m.expected,
                m.model
            );
        }
    }
    (s, total_bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let vf = VectorFile {
            meta: vec![("source".into(), "test".into())],
            records: vec![Record {
                case: Case {
                    op: Op::Add,
                    input: vec![0x3f80_0000, 0x3f80_0000, 0, 0x7fba_dbad],
                },
                output: vec![Some(0x4000_0000), None, Some(0)],
            }],
        };
        let t = vf.to_text();
        assert_eq!(VectorFile::parse(&t).unwrap(), vf);
        let res = check(&vf);
        assert_eq!(res[&Op::Add].words, 2);
        assert!(res[&Op::Add].mismatches.is_empty());
    }
}

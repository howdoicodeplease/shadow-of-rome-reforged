//! Inputs for functions that call through objects: hints from `tools/vcall`.
//!
//! `vcall` resolves each `jalr` of the original to the functions it can
//! reach and writes, per call site, what an argument must point to for the
//! call to reach real code (`vcall-hints.tsv`, addresses only):
//!
//! ```text
//! function  site      path             needs  values
//! 0x14b090  0x14b1d4  *(a0+0x21c)+0x0  vptr   0x4b09f0
//! 0x160790  0x1607b8  a0+0x580         fnptr  0x1b0610,0x1b0920,...
//! ```
//!
//! `a0+0x580` is the word at that offset of the object `a0` points to;
//! `*(a0+0x21c)+0x0` is the word at offset 0 of the object whose address
//! is at `a0+0x21c`. [`apply`] turns a function's hints into fields of its
//! pointer arguments: the inner object gets an arena of its own, and the
//! word holds one of the listed values (a function pointer may also be 0,
//! the null path the original checks for). The targets are game function
//! entries, which port-check isolates already, so the call reaches the
//! same responder on both sides.
//!
//! Paths rooted elsewhere (globals, which the image already fills, or a
//! function pointer passed directly) are left alone. A field a signature
//! declares wins over a hint for the same word.

use std::collections::BTreeMap;

use crate::sig::{Arg, Field, Fill, Pointee, Signature, MAX_POINTEE};

/// Where the word a call site needs lives, from the function's arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Path {
    /// `aN+off`: in the object integer argument `arg` points to.
    Member { arg: usize, off: u32 },
    /// `*(aN+off)+inner`: in the object whose address is at `aN+off`.
    Nested { arg: usize, off: u32, inner: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub path: Path,
    /// A function pointer (0 allowed) rather than a vtable.
    pub fnptr: bool,
    pub values: Vec<u32>,
}

/// Hints by function. Rows with a path that is not rooted at an argument,
/// or that do not parse, are skipped; the second value counts them.
pub fn parse_hints(text: &str) -> (BTreeMap<u32, Vec<Hint>>, usize) {
    let mut out: BTreeMap<u32, Vec<Hint>> = BTreeMap::new();
    let mut skipped = 0;
    for line in text.lines().skip_while(|l| l.starts_with("function")) {
        let cols: Vec<&str> = line.split('\t').collect();
        let parsed = (|| {
            let func = hex(cols.first()?)?;
            let path = parse_path(cols.get(2)?)?;
            let fnptr = match *cols.get(3)? {
                "fnptr" => true,
                "vptr" => false,
                _ => return None,
            };
            let values = cols
                .get(4)?
                .split(',')
                .map(hex)
                .collect::<Option<Vec<u32>>>()?;
            Some((
                func,
                Hint {
                    path,
                    fnptr,
                    values,
                },
            ))
        })();
        match parsed {
            Some((f, h)) => {
                let v = out.entry(f).or_default();
                if !v.contains(&h) {
                    v.push(h);
                }
            }
            None => skipped += 1,
        }
    }
    (out, skipped)
}

fn hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s.trim().strip_prefix("0x")?, 16).ok()
}

/// `aN+X` or `*(aN+X)+Y`.
fn parse_path(s: &str) -> Option<Path> {
    let s = s.trim();
    let member = |t: &str| -> Option<(usize, u32)> {
        let (reg, off) = t.split_once('+')?;
        let arg = reg.strip_prefix('a')?.parse::<usize>().ok()?;
        (arg < 8).then_some(())?;
        Some((arg, hex(off)?))
    };
    if let Some(rest) = s.strip_prefix("*(") {
        let (inside, inner) = rest.split_once(")+")?;
        let (arg, off) = member(inside)?;
        return Some(Path::Nested {
            arg,
            off,
            inner: hex(inner)?,
        });
    }
    let (arg, off) = member(s)?;
    Some(Path::Member { arg, off })
}

/// An object being shaped: a pointee with owned fields.
#[derive(Debug, Clone)]
struct Node {
    p: Pointee,
    fields: Vec<Field>,
}

impl Node {
    fn of(p: Pointee) -> Node {
        Node {
            fields: p.fields.to_vec(),
            p,
        }
    }

    fn fresh(size: u32) -> Node {
        Node::of(Pointee {
            size,
            fill: Fill::Mixed,
            nullable: false,
            fields: &[],
        })
    }

    fn grow(&mut self, end: u32) -> bool {
        if end > MAX_POINTEE {
            return false;
        }
        self.p.size = self.p.size.max(end.next_multiple_of(16));
        true
    }

    fn overlaps(&self, off: u32) -> bool {
        self.fields
            .iter()
            .any(|f| off < f.offset + u32::from(f.size) && f.offset < off + 4)
    }

    fn word(&mut self, off: u32, choices: &'static [u32]) {
        if off % 4 == 0 && !self.overlaps(off) && self.grow(off + 4) {
            self.fields.push(Field {
                offset: off,
                size: 4,
                lo: 0,
                hi: 0,
                target: None,
                choices,
            });
        }
    }

    fn into_pointee(mut self) -> Pointee {
        self.fields.sort_by_key(|f| f.offset);
        self.p.fields = Vec::leak(self.fields);
        self.p
    }
}

/// Objects at least this large back a nested pointer (the methods a call
/// reaches read the object's other members too).
const NESTED_SIZE: u32 = 0x100;

/// `sig` with `hints` applied to its pointer arguments.
pub fn apply(sig: &Signature, hints: &[Hint]) -> Signature {
    let mut out = sig.clone();
    // Integer argument n is the n-th argument that is not a float.
    let int_slots: Vec<usize> = (0..sig.args.len())
        .filter(|&i| !sig.args[i].is_float())
        .collect();
    let mut nodes: BTreeMap<usize, Node> = BTreeMap::new();
    for h in hints {
        let (Path::Member { arg, .. } | Path::Nested { arg, .. }) = h.path;
        let Some(&slot) = int_slots.get(arg) else {
            continue;
        };
        let node = match nodes.get_mut(&slot) {
            Some(n) => n,
            None => {
                let n = match sig.args[slot] {
                    Arg::Ptr(p) => Node::of(p),
                    // The decomp typed it as an integer, but the original
                    // dereferences it: it is an object pointer.
                    Arg::Int { bits: 32, .. } => Node::fresh(NESTED_SIZE),
                    _ => continue,
                };
                nodes.entry(slot).or_insert(n)
            }
        };
        let mut values = h.values.clone();
        if h.fnptr && !values.contains(&0) {
            values.push(0);
        }
        let choices: &'static [u32] = Vec::leak(values);
        match h.path {
            Path::Member { off, .. } => node.word(off, choices),
            Path::Nested { off, inner, .. } => {
                if off % 4 != 0 || !node.grow(off + 4) {
                    continue;
                }
                let existing = node.fields.iter().position(|f| f.offset == off);
                let mut inner_node = match existing {
                    Some(i) => match node.fields[i].target {
                        Some(t) => Node::of(*t),
                        None => continue,
                    },
                    None if node.overlaps(off) => continue,
                    None => Node::fresh(NESTED_SIZE),
                };
                inner_node.word(inner, choices);
                let target: &'static Pointee = Box::leak(Box::new(inner_node.into_pointee()));
                let field = Field {
                    offset: off,
                    size: 4,
                    lo: 0,
                    hi: 0,
                    target: Some(target),
                    choices: &[],
                };
                match existing {
                    Some(i) => node.fields[i] = field,
                    None => node.fields.push(field),
                }
            }
        }
    }
    for (slot, n) in nodes {
        out.args[slot] = Arg::Ptr(n.into_pointee());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sig::{parse_decl, Ret};

    const TSV: &str = "function\tsite\tpath\tneeds\tvalues\tsymbol\n\
        0x14b090\t0x14b1d4\t*(a0+0x21c)+0x0\tvptr\t0x4b09f0\tcore_move\n\
        0x14b090\t0x14b7a4\t*(a0+0x21c)+0x0\tvptr\t0x4b09f0\tcore_move\n\
        0x14b090\t0x14b7b0\t*(a0+0x21c)+0x8\tvptr\t0x4b0950\tcore_move\n\
        0x160790\t0x1607b8\ta0+0x580\tfnptr\t0x1b0610,0x1b0920\taux\n\
        0x35fbf0\t0x35fc90\t0x472d40+0x0\tfnptr\t0x356f70\ttable\n";

    #[test]
    fn parses_argument_paths_and_skips_the_rest() {
        let (h, skipped) = parse_hints(TSV);
        assert_eq!(skipped, 1, "the global table row");
        assert_eq!(h[&0x14b090].len(), 2, "duplicate rows merge");
        assert_eq!(
            h[&0x14b090][0].path,
            Path::Nested {
                arg: 0,
                off: 0x21c,
                inner: 0
            }
        );
        assert_eq!(h[&0x160790][0].path, Path::Member { arg: 0, off: 0x580 });
        assert!(h[&0x160790][0].fnptr);
    }

    #[test]
    fn hints_build_nested_objects_with_vtables() {
        let (h, _) = parse_hints(TSV);
        let sig = Signature::new(Ret::Void, vec![Arg::PTR]);
        let s = apply(&sig, &h[&0x14b090]);
        let Arg::Ptr(p) = s.args[0] else { panic!() };
        assert!(p.size >= 0x220);
        let f = p.fields.iter().find(|f| f.offset == 0x21c).unwrap();
        let t = f.target.unwrap();
        assert_eq!(t.fields.len(), 2);
        assert_eq!(t.fields[0].choices, [0x4b09f0]);
        assert_eq!(t.fields[1].choices, [0x4b0950]);
        let c = crate::inputs::generate(&s, 1, 0, true);
        let word = |a: u32| {
            let m = c
                .memory
                .iter()
                .find(|m| (m.addr..m.addr + m.bytes.len() as u32).contains(&a))
                .unwrap();
            let o = (a - m.addr) as usize;
            u32::from_le_bytes(m.bytes[o..o + 4].try_into().unwrap())
        };
        let obj = word(c.ints[0] as u32 + 0x21c);
        assert_eq!(word(obj), 0x4b09f0);
        assert_eq!(word(obj + 8), 0x4b0950);
    }

    #[test]
    fn function_pointers_may_be_null_and_declared_fields_win() {
        let (h, _) = parse_hints(TSV);
        let sig = Signature::new(Ret::Void, vec![Arg::PTR]);
        let s = apply(&sig, &h[&0x160790]);
        let Arg::Ptr(p) = s.args[0] else { panic!() };
        assert_eq!(p.fields[0].choices, [0x1b0610, 0x1b0920, 0]);
        let (declared, _) = parse_decl("void(data[0x600]*{0x580:u32=7..7})").unwrap();
        let s = apply(&declared, &h[&0x160790]);
        let Arg::Ptr(p) = s.args[0] else { panic!() };
        assert_eq!(p.fields.len(), 1);
        assert!(p.fields[0].choices.is_empty());
    }
}

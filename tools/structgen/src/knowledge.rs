//! Vtables by class, learned from the vcall hints: a hint says which
//! vtables a word of an argument's object (or of an object it points to)
//! must hold for a call site; the function's DWARF parameter types say
//! which class that object is. Every other function that takes that class
//! then gets the same vtables in the same place.

use std::collections::BTreeMap;

use port_check::hints::{parse_hints, Path};

use crate::build::Knowledge;
use crate::dwarf::{Db, Ty};

/// The record a pointer type points to.
fn pointee_record(ty: &Ty) -> Option<u32> {
    match ty {
        Ty::Ptr(Some(t)) => match **t {
            Ty::Record(r) => Some(r),
            _ => None,
        },
        _ => None,
    }
}

/// The type of the member at `off` of record `r` (searching base classes
/// and nested records).
fn member_at(db: &Db, r: u32, off: u32) -> Option<Ty> {
    let rec = db.record(r)?;
    for m in &rec.members {
        if m.offset == off && matches!(m.ty, Ty::Ptr(_)) {
            return Some(m.ty.clone());
        }
        if let Ty::Record(inner) = m.ty {
            let size = db.record(inner).map_or(0, |x| x.size);
            if off >= m.offset && off < m.offset + size {
                if let Some(t) = member_at(db, inner, off - m.offset) {
                    return Some(t);
                }
            }
        }
    }
    None
}

pub fn learn(db: &Db, hint_text: &str) -> Knowledge {
    let (hints, _) = parse_hints(hint_text);
    let mut vt: BTreeMap<String, BTreeMap<u32, Vec<u32>>> = BTreeMap::new();
    for (func, list) in &hints {
        let Some(f) = db.functions.get(func) else {
            continue;
        };
        // Integer argument n: the n-th parameter that is not a float.
        let ints: Vec<&Ty> = f
            .params
            .iter()
            .map(|p| &p.ty)
            .filter(|t| !matches!(t, Ty::Prim(crate::dwarf::Prim::F32)))
            .collect();
        for h in list {
            let (class, word) = match h.path {
                Path::Member { arg, off } => {
                    let Some(r) = ints.get(arg).and_then(|t| pointee_record(t)) else {
                        continue;
                    };
                    (r, off)
                }
                Path::Nested { arg, off, inner } => {
                    let Some(r) = ints.get(arg).and_then(|t| pointee_record(t)) else {
                        continue;
                    };
                    let Some(m) = member_at(db, r, off) else {
                        continue;
                    };
                    let Some(r2) = pointee_record(&m) else {
                        continue;
                    };
                    (r2, inner)
                }
            };
            let Some(rec) = db.record(class) else {
                continue;
            };
            let e = vt
                .entry(rec.name.clone())
                .or_default()
                .entry(word)
                .or_default();
            for &v in &h.values {
                if !e.contains(&v) {
                    e.push(v);
                }
            }
            if h.fnptr && !e.contains(&0) {
                e.push(0);
            }
        }
    }
    for words in vt.values_mut() {
        for v in words.values_mut() {
            v.sort_unstable();
            // Keep the declarations readable.
            v.truncate(32);
        }
    }
    Knowledge { vtables: vt }
}

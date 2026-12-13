//! DWARF types to `port-check` declarations: a pointer to a struct becomes
//! a sized arena whose pointer members point at arenas of their own (to a
//! depth and a byte budget, then null), whose enum and bool members hold
//! values the type names, and whose vtable pointer is a vtable of the
//! class when one is known.
//!
//! The result is ordinary declaration text (`sor_sim::port_sigs` syntax),
//! so it goes through `port_check::parse_decl` and the same generator and
//! comparison as every other signature: only the inputs change.

use std::collections::BTreeMap;

use crate::dwarf::{Db, Prim, Ty};

/// The largest pointee the declaration language takes.
pub const MAX_POINTEE: u32 = 0x4_0000;
/// Pointer nesting the declaration language takes below an argument.
pub const MAX_DEPTH: usize = 4;

/// Limits for one argument's object graph.
#[derive(Debug, Clone, Copy)]
pub struct Budget {
    /// Nested arenas (each takes at least 4 KB of the 8 MB test space).
    pub arenas: u32,
    /// Bytes of arenas.
    pub bytes: u32,
    /// Fields per pointee (keeps declarations readable).
    pub fields: usize,
    /// Follow pointer members to this depth below the argument (1..=4).
    pub depth: usize,
}

impl Default for Budget {
    fn default() -> Budget {
        Budget {
            arenas: 48,
            bytes: 0x6_0000,
            fields: 96,
            depth: 3,
        }
    }
}

/// What is known about classes beyond their layout.
#[derive(Debug, Default, Clone)]
pub struct Knowledge {
    /// Vtable (or function pointer) words of each class: class name, then
    /// offset of the word in the object, then the values seen there (from
    /// the vcall hints, mapped to classes through the DWARF parameter
    /// types).
    pub vtables: BTreeMap<String, BTreeMap<u32, Vec<u32>>>,
}

struct Ctx<'a> {
    db: &'a Db,
    k: &'a Knowledge,
    budget: Budget,
    arenas: u32,
    bytes: u32,
}

/// Declaration text for an argument of type `ty`, or `None` to keep the
/// decomp's kind (it is not a pointer to something we can describe).
pub fn arg_decl(db: &Db, k: &Knowledge, ty: &Ty, budget: Budget) -> Option<String> {
    let Ty::Ptr(Some(inner)) = ty else {
        return match ty {
            Ty::Enum { values, .. } => {
                enum_range(values).map(|(lo, hi)| format!("int{{{lo}..{hi}}}"))
            }
            Ty::Prim(Prim::Bool) => Some("bool".into()),
            _ => None,
        };
    };
    let mut c = Ctx {
        db,
        k,
        budget,
        arenas: 0,
        bytes: 0,
    };
    c.pointee(inner, 1)
}

/// An enum's values as one range, when they are few and close together.
fn enum_range(values: &[i64]) -> Option<(i64, i64)> {
    let (&lo, &hi) = (values.first()?, values.last()?);
    (hi - lo <= 0x400 && lo >= i64::from(i32::MIN) && hi <= i64::from(i32::MAX)).then_some((lo, hi))
}

impl Ctx<'_> {
    /// `data[N]*{...}` for what a pointer points at.
    fn pointee(&mut self, ty: &Ty, depth: usize) -> Option<String> {
        let size = match ty {
            Ty::Record(r) => self.db.record(*r)?.size,
            Ty::Opaque | Ty::Ptr(None) => 0x100,
            t => t.size(self.db),
        };
        let size = size.clamp(4, MAX_POINTEE).next_multiple_of(4);
        let mut fields = Vec::new();
        self.fields(ty, 0, size, depth, &mut fields);
        // Keep the first field claimed for each byte (a derived class's
        // vtable over its base's), dropping any that overlap it.
        let mut kept: Vec<(u32, u32, String)> = Vec::new();
        let mut order: Vec<usize> = (0..fields.len()).collect();
        order.sort_by_key(|&i| (fields[i].0, i));
        let mut claimed: Vec<(u32, u32)> = Vec::new();
        for i in order {
            let (o, n) = (fields[i].0, fields[i].1);
            if claimed.iter().any(|&(a, b)| o < b && a < o + n) {
                continue;
            }
            claimed.push((o, o + n));
            kept.push(fields[i].clone());
        }
        kept.sort_by_key(|f| f.0);
        kept.truncate(self.budget.fields);
        let fields = kept;
        let kind = match ty {
            Ty::Prim(Prim::F32) => return Some(format!("f32[{}]*", (size / 4).max(1))),
            Ty::Array(e, _) if matches!(**e, Ty::Prim(Prim::F32)) => {
                return Some(format!("f32[{}]*", (size / 4).max(1)))
            }
            _ => "data",
        };
        let mut s = format!("{kind}[{size:#x}]*");
        if !fields.is_empty() {
            let f: Vec<String> = fields.into_iter().map(|(_, _, t)| t).collect();
            s.push_str(&format!("{{{}}}", f.join(", ")));
        }
        Some(s)
    }

    /// Fields of an object of type `ty` placed at `base` inside a pointee
    /// of `limit` bytes.
    fn fields(
        &mut self,
        ty: &Ty,
        base: u32,
        limit: u32,
        depth: usize,
        out: &mut Vec<(u32, u32, String)>,
    ) {
        if out.len() >= self.budget.fields || base >= limit {
            return;
        }
        match ty {
            Ty::Record(r) => {
                let Some(rec) = self.db.record(*r) else {
                    return;
                };
                if rec.union {
                    return;
                }
                let rec = rec.clone();
                if let Some(words) = self.k.vtables.get(&rec.name) {
                    for (&off, v) in words {
                        let at = base + off;
                        if at % 4 == 0 && at + 4 <= limit && !v.is_empty() {
                            let v: Vec<String> = v.iter().map(|x| format!("{x:#x}")).collect();
                            out.push((at, 4, format!("{at:#x}:one={}", v.join("|"))));
                        }
                    }
                }
                for m in &rec.members {
                    if m.bitfield {
                        continue;
                    }
                    let at = base + m.offset;
                    self.fields(&m.ty, at, limit, depth, out);
                }
            }
            Ty::Array(e, n) => {
                let es = e.size(self.db);
                if es == 0 {
                    return;
                }
                // Scalars in arrays stay generated data; arrays of records
                // and pointers get their members, a few elements deep.
                if matches!(**e, Ty::Prim(_)) {
                    return;
                }
                let n = (*n).min(16);
                for i in 0..n {
                    self.fields(e, base + i * es, limit, depth, out);
                }
            }
            Ty::Enum { size, values } => {
                let Some((lo, hi)) = enum_range(values) else {
                    return;
                };
                let (t, min, max) = match size {
                    1 => ("i8", -0x80, 0xFF),
                    2 => ("i16", -0x8000, 0xFFFF),
                    _ => ("i32", i64::from(i32::MIN), i64::from(u32::MAX)),
                };
                if lo < min
                    || hi > max
                    || base + u32::from(*size) > limit
                    || base % u32::from(*size) != 0
                {
                    return;
                }
                let t = if lo >= 0 {
                    t.replacen('i', "u", 1)
                } else {
                    t.to_string()
                };
                out.push((base, u32::from(*size), format!("{base:#x}:{t}={lo}..{hi}")));
            }
            Ty::Prim(Prim::Bool) => out.push((base, 1, format!("{base:#x}:u8=0..1"))),
            Ty::Ptr(target) => {
                if base % 4 != 0 || base + 4 > limit {
                    return;
                }
                let follow = match target.as_deref() {
                    Some(t @ (Ty::Record(_) | Ty::Prim(_) | Ty::Array(..) | Ty::Enum { .. })) => {
                        Some(t)
                    }
                    // `void *` and function pointers: left to the vcall
                    // hints and the generated data.
                    _ => None,
                };
                let Some(t) = follow else { return };
                let size = match t {
                    Ty::Record(r) => self.db.record(*r).map_or(0x100, |r| r.size),
                    t => t.size(self.db),
                }
                .clamp(4, MAX_POINTEE)
                .next_multiple_of(4);
                let span = size.next_multiple_of(0x1000);
                if depth >= self.budget.depth.min(MAX_DEPTH)
                    || self.arenas >= self.budget.arenas
                    || self.bytes + span > self.budget.bytes
                {
                    // Out of depth or budget: a null link (lists end here).
                    out.push((base, 4, format!("{base:#x}:u32=0..0")));
                    return;
                }
                self.arenas += 1;
                self.bytes += span;
                if let Some(p) = self.pointee(t, depth + 1) {
                    out.push((base, 4, format!("{base:#x}:ptr={p}")));
                }
            }
            _ => {}
        }
    }
}

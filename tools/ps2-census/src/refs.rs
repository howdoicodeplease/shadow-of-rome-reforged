//! Which translated functions use a static address: every hex literal in
//! the game's translated source (`crates/sor-sim/src`), by the function it
//! appears in. Packets that live in the ELF's static data and were written
//! before the census began (the frame clear, display copies) can still be
//! traced to the code that sets them up.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Literals in this range count (the ELF's code and static data).
const LO: u32 = 0x0010_0000;
const HI: u32 = 0x0080_0000;
/// How far below an address a struct base may be.
const SPAN: u32 = 0x200;

#[derive(Default)]
pub struct Refs {
    by_value: BTreeMap<u32, BTreeSet<String>>,
}

impl Refs {
    /// Scans `dir` (recursively, `.rs` files). Missing directory: empty.
    pub fn load(dir: &Path) -> Refs {
        let mut r = Refs::default();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    if let Ok(text) = std::fs::read_to_string(&p) {
                        r.scan(&text);
                    }
                }
            }
        }
        r
    }

    fn scan(&mut self, text: &str) {
        let mut current = String::new();
        for line in text.lines() {
            let t = line.trim_start();
            // "/// `classX::name` at `0x1234`": the function below.
            if let Some(rest) = t.strip_prefix("/// `") {
                if let Some((name, tail)) = rest.split_once('`') {
                    if tail.starts_with(" at `0x") {
                        current = name.to_string();
                        continue;
                    }
                }
            }
            if t.starts_with("//") || current.is_empty() {
                continue;
            }
            let b = line.as_bytes();
            let mut i = 0;
            while i + 2 < b.len() {
                if b[i] == b'0' && b[i + 1] == b'x' && (i == 0 || !b[i - 1].is_ascii_alphanumeric()) {
                    let mut j = i + 2;
                    while j < b.len() && b[j].is_ascii_hexdigit() {
                        j += 1;
                    }
                    if let Ok(v) = u32::from_str_radix(&line[i + 2..j], 16) {
                        if (LO..HI).contains(&v) {
                            self.by_value.entry(v).or_default().insert(current.clone());
                        }
                    }
                    i = j;
                } else {
                    i += 1;
                }
            }
        }
    }

    /// Functions using the closest literals at or below `addr` (within a
    /// struct's reach): `name (0xLITERAL)`, nearest first, at most 6.
    pub fn near(&self, addr: u32) -> Vec<String> {
        if !(LO..HI).contains(&addr) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (v, fns) in self.by_value.range(addr.saturating_sub(SPAN)..=addr).rev() {
            for f in fns {
                if out.len() < 6 {
                    out.push(format!("{f} ({v:#x})"));
                }
            }
            if out.len() >= 6 {
                break;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_functions_by_nearby_literal() {
        let mut r = Refs::default();
        r.scan("/// `classA::f` at `0x100000`\nfn f() { let a = 0x4ec820u32; }\n/// `g` at `0x100100`\nfn g() { x(0x4ec858); }\n");
        assert_eq!(r.near(0x4ec86c), vec!["g (0x4ec858)".to_string(), "classA::f (0x4ec820)".to_string()]);
        assert!(r.near(0x4ed000).is_empty());
    }
}

//! Names of game functions by retail address, from the port registries
//! (`sor_sim::REGISTRY`, the library table), demangled to `class::method`.

use std::collections::HashMap;

pub struct Names {
    by_addr: HashMap<u32, String>,
}

impl Names {
    pub fn load() -> Names {
        let mut by_addr = HashMap::new();
        for p in sor_sim::sdk::LIBRARY.iter().chain(sor_sim::gen::REGISTRY.iter()).chain(sor_sim::ports::REGISTRY.iter()) {
            by_addr.entry(p.addr).or_insert_with(|| demangle(p.name));
        }
        Names { by_addr }
    }

    /// `class::method` (or the plain name), else the address.
    pub fn name(&self, addr: u32) -> String {
        match self.by_addr.get(&addr) {
            Some(n) => n.clone(),
            None => format!("{addr:#x}"),
        }
    }

    /// A call path, innermost first: `a < b < c`.
    pub fn path(&self, path: &[u32]) -> String {
        let parts: Vec<String> = path.iter().filter(|&&a| a != 0).map(|&a| format!("{} {a:#x}", self.name(a))).collect();
        if parts.is_empty() {
            return "(unknown: loaded, or written before the census began)".into();
        }
        parts.join(" < ")
    }
}

/// GCC 2.9x names: `draw_tag_make__12classPRIM_OTFP5QWORDP5QWORD` ->
/// `classPRIM_OT::draw_tag_make`; `Dma_tag_packing__FP5QWORD` ->
/// `Dma_tag_packing`; `__12classPRIM_OT` -> `classPRIM_OT::(ctor)`.
pub fn demangle(m: &str) -> String {
    let (base, rest) = match m.find("__") {
        Some(0) => {
            // Constructor / destructor / operator: `__12classX...`.
            let r = &m[2..];
            return match class_of(r) {
                Some(c) => format!("{c}::(ctor)"),
                None => m.to_string(),
            };
        }
        Some(i) => (&m[..i], &m[i + 2..]),
        None => return m.to_string(),
    };
    match class_of(rest) {
        Some(c) => format!("{c}::{base}"),
        None => base.to_string(),
    }
}

/// The class name at the start of a mangled tail (`12classPRIM_OTF...` or
/// `Q23Foo3Bar...`), if any.
fn class_of(s: &str) -> Option<String> {
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    if let Some(rest) = s.strip_prefix('Q') {
        // Qualified: Q<count><len><name>...
        let mut chars = rest.chars();
        let n = chars.next()?.to_digit(10)? as usize;
        let mut tail = &rest[1..];
        let mut names = Vec::new();
        for _ in 0..n {
            let d: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
            let len: usize = d.parse().ok()?;
            let name = tail.get(d.len()..d.len() + len)?;
            names.push(name.to_string());
            tail = &tail[d.len() + len..];
        }
        return Some(names.join("::"));
    }
    if digits.is_empty() {
        return None;
    }
    let len: usize = digits.parse().ok()?;
    s.get(digits.len()..digits.len() + len).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::demangle;

    #[test]
    fn gcc2_names() {
        assert_eq!(demangle("draw_tag_make__12classPRIM_OTFP5QWORDP5QWORD"), "classPRIM_OT::draw_tag_make");
        assert_eq!(demangle("draw__12classPRIM_OTFUi"), "classPRIM_OT::draw");
        assert_eq!(demangle("Dma_tag_packing__FP5QWORDP5QWORDP5QWORD"), "Dma_tag_packing");
        assert_eq!(demangle("sceGsSetDefLoadImage"), "sceGsSetDefLoadImage");
        assert_eq!(demangle("__12classPRIM_OT"), "classPRIM_OT::(ctor)");
        assert_eq!(demangle("move__Q23Foo3BarFv"), "Foo::Bar::move");
    }
}

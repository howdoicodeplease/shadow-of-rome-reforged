//! VU1 microcode disassembler for the retail ELF (SLES_529.50 v1.00).
//!
//! The game uploads a VU1 program with every model part it draws. All
//! programs are embedded in the ELF as VIF1 packets (`MPG ... MSCAL`) and are
//! referenced through DMA `ref` tags at 0x40c280-0x40c500. This crate reads
//! the user's own ELF at run time; it contains no game data.

#![forbid(unsafe_code)]

pub mod elf;
pub mod scene;
pub mod sim;
pub mod vif;
pub mod vu;

use elf::Image;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use vif::{Code, Vif};
use vu::Insn;

/// First and one-past-last DMA `ref` tag that points at a microcode packet.
pub const TAG_FIRST: u32 = 0x40c280;
pub const TAG_END: u32 = 0x40c510;
/// Character/object program table (`classMODEL`), 21 entries.
pub const MODEL_TABLE: (u32, usize) = (0x429040, 21);
/// Stage program table (`classMODEL_SCR`), 24 entries.
pub const STAGE_TABLE: (u32, usize) = (0x455090, 24);
/// Tags referenced directly from code, with the referencing function.
pub const DIRECT_USERS: [(u32, &str); 4] = [
    (0x40c4d0, "classWATER_SURFACE::draw 0x304740"),
    (
        0x40c4e0,
        "classSCRBLOOD::make_parts_tag 0x384310 / draw 0x384880",
    ),
    (0x40c4f0, "classSCRBLOOD::draw 0x384880"),
    (0x40c500, "classPARTICLE::tag_make 0x3ba1b0"),
];

/// A microcode packet reached through one DMA tag.
#[derive(Debug, Clone)]
pub struct Program {
    pub tag: u32,
    pub data: u32,
    pub qwc: u32,
    pub codes: Vec<Code>,
    /// Instructions by micro-memory slot (index = byte address / 8).
    pub code: Vec<(u32, u32)>,
    /// Table slots and direct users that select this tag.
    pub users: Vec<String>,
}

impl Program {
    /// FNV-1a 64 over the instruction words, to tell programs apart.
    pub fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for (l, u) in &self.code {
            for b in l.to_le_bytes().into_iter().chain(u.to_le_bytes()) {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
        h
    }

    pub fn insns(&self) -> impl Iterator<Item = (u32, Insn)> + '_ {
        self.code
            .iter()
            .enumerate()
            .map(|(i, &(l, u))| (i as u32, Insn::decode(l, u, i as u32)))
    }

    /// Count of each mnemonic (upper and lower), sorted by name.
    pub fn census(&self) -> Vec<(String, usize)> {
        let mut m = std::collections::BTreeMap::<String, usize>::new();
        for (_, i) in self.insns() {
            *m.entry(i.upper.mnemonic.clone()).or_default() += 1;
            let lower = i.lower.map_or("LOI".to_string(), |o| o.mnemonic);
            *m.entry(lower).or_default() += 1;
        }
        m.remove("NOP");
        m.into_iter().collect()
    }
}

fn dma_ref(img: &Image, tag: u32) -> Result<(u32, u32), String> {
    let t = img
        .u64(tag)
        .ok_or_else(|| format!("tag {tag:#x} outside image"))?;
    let id = (t >> 28) & 7;
    if id != 3 {
        return Err(format!("tag {tag:#x} is not a ref tag (id {id})"));
    }
    Ok(((t >> 32) as u32 & 0x7fff_fff0, (t & 0xffff) as u32))
}

/// Reads every microcode tag and the tables that select them.
pub fn programs(img: &Image) -> Result<Vec<Program>, String> {
    let mut out = Vec::new();
    for tag in (TAG_FIRST..TAG_END).step_by(16) {
        let (data, qwc) = dma_ref(img, tag)?;
        let mut codes = Vec::new();
        // The tag's upper 64 bits are VIF codes too (TTE is set in D1_CHCR).
        for va in [tag + 8, tag + 12] {
            let raw = img.u32(va).ok_or("tag truncated")?;
            if raw != 0 {
                return Err(format!(
                    "tag {tag:#x} carries VIF code {raw:#x}; not handled"
                ));
            }
        }
        codes.extend(vif::parse(img, data, qwc)?);
        let mut code = Vec::new();
        for c in &codes {
            if let Vif::Mpg { addr, code: chunk } = &c.vif {
                let a = *addr as usize;
                if code.len() < a + chunk.len() {
                    code.resize(a + chunk.len(), (0x8000_033c, 0x0000_02ff));
                }
                code[a..a + chunk.len()].copy_from_slice(chunk);
            }
        }
        out.push(Program {
            tag,
            data,
            qwc,
            codes,
            code,
            users: Vec::new(),
        });
    }
    for (name, (base, n)) in [("model", MODEL_TABLE), ("stage", STAGE_TABLE)] {
        for i in 0..n {
            let tag = img.u32(base + 4 * i as u32).ok_or("table outside image")?;
            if let Some(p) = out.iter_mut().find(|p| p.tag == tag) {
                p.users.push(format!("{name}[{i}]"));
            }
        }
    }
    for (tag, who) in DIRECT_USERS {
        if let Some(p) = out.iter_mut().find(|p| p.tag == tag) {
            p.users.push(who.to_string());
        }
    }
    Ok(out)
}

/// Full listing of one program: VIF header, then labelled instructions.
pub fn listing(p: &Program) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "; tag {:#x} -> data {:#x} qwc {:#x}; {} instructions; fnv64 {:016x}",
        p.tag,
        p.data,
        p.qwc,
        p.code.len(),
        p.hash()
    );
    let users = if p.users.is_empty() {
        "none found".to_string()
    } else {
        p.users.join(", ")
    };
    let _ = writeln!(s, "; selected by: {users}");
    for c in &p.codes {
        let _ = writeln!(s, ";   {:#x}: {}", c.va, c.summary());
        if let Vif::Unpack(u) = &c.vif {
            for (k, chunk) in u.data.chunks(4).enumerate() {
                let f: Vec<String> = chunk
                    .iter()
                    .map(|w| format!("{:?}", f32::from_bits(*w)))
                    .collect();
                let h: Vec<String> = chunk.iter().map(|w| format!("{w:08x}")).collect();
                let _ = writeln!(
                    s,
                    ";     [{:#x}] {}   ({})",
                    u.addr + k as u32,
                    f.join(", "),
                    h.join(" ")
                );
            }
        }
    }
    let labels: BTreeSet<u32> = p
        .insns()
        .filter_map(|(i, insn)| insn.branch_target(i))
        .collect();
    for (i, insn) in p.insns() {
        if labels.contains(&i) {
            let _ = writeln!(s, "L{i:04}:");
        }
        let _ = writeln!(
            s,
            "  {i:04} {:<38} {:<34} {}",
            insn.upper.text,
            insn.lower_text(),
            insn.flag_text()
        );
    }
    s
}

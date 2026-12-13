//! Loading the ELF, function map, signatures, hints and ports, and making
//! `port-check` checkers from them exactly as `port-check run` does.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ee_oracle::graph::{functions_from_manifest, Graph};
use ee_oracle::Machine;
use port_check::check::Checker;
use port_check::hints::{parse_hints, Hint};
use port_check::sig::parse_signatures;
use port_check::{ports, Port, Signature};

pub struct Env {
    pub elf: Vec<u8>,
    pub sigs: BTreeMap<u32, Signature>,
    pub callees: BTreeMap<u32, BTreeSet<u32>>,
    pub entries: BTreeSet<u32>,
    pub hints: BTreeMap<u32, Vec<Hint>>,
    /// Raw hint rows (all of them, including ones rooted at globals).
    pub hint_text: String,
    pub ports: Vec<Port>,
    pub seed: Option<u64>,
    pub steps: Option<u64>,
    /// Save-state memory for `state{ram}` tries.
    pub base_ram: Option<std::sync::Arc<port_check::base::BaseRam>>,
    /// (address, size) of every mapped function: code put back over a
    /// save state's RAM.
    pub code: Vec<(u32, u32)>,
}

impl Env {
    pub fn load(
        elf: &Path,
        manifest: &Path,
        signatures: &Path,
        hints: Option<&Path>,
    ) -> Result<Env, String> {
        let bytes = std::fs::read(elf).map_err(|e| format!("{}: {e}", elf.display()))?;
        let machine = Machine::from_elf_bytes(&bytes).map_err(|e| e.0)?;
        let text = std::fs::read_to_string(manifest)
            .map_err(|e| format!("{}: {e}", manifest.display()))?;
        let functions = functions_from_manifest(&text);
        let sig_text = std::fs::read_to_string(signatures)
            .map_err(|e| format!("{}: {e}", signatures.display()))?;
        let (sigs, _) = parse_signatures(&sig_text);
        let graph = Graph::build(&machine.mem, &functions);
        let callees = graph
            .mapped
            .keys()
            .map(|a| (*a, graph.bodies[a].calls.clone()))
            .collect();
        let entries = graph.mapped.keys().copied().collect();
        let code = functions.iter().map(|f| (f.addr, f.size)).collect();
        let (hints, hint_text) = match hints {
            Some(p) => {
                let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
                (parse_hints(&t).0, t)
            }
            None => (BTreeMap::new(), String::new()),
        };
        Ok(Env {
            elf: bytes,
            sigs,
            callees,
            entries,
            hints,
            hint_text,
            ports: ports::all(),
            seed: None,
            steps: None,
            base_ram: None,
            code,
        })
    }

    pub fn checker(&self) -> Checker {
        let m = Machine::from_elf_bytes(&self.elf).expect("loaded once already");
        let mut c = Checker::new(m, self.sigs.clone(), self.callees.clone(), &self.ports);
        c.entries = self.entries.clone();
        c.hints = self.hints.clone();
        if let Some(s) = self.seed {
            c.seed = s;
        }
        if let Some(s) = self.steps {
            c.max_steps = s;
        }
        c.base_ram = self.base_ram.clone();
        c
    }

    /// Load a base RAM image (raw, as `structgen ram` writes it).
    pub fn load_base_ram(&mut self, path: &Path) -> Result<(), String> {
        let m = Machine::from_elf_bytes(&self.elf).map_err(|e| e.0)?;
        let image = m
            .mem
            .read_bytes(0, ee_oracle::mem::RAM_SIZE)
            .map_err(|f| format!("{f:?}"))?;
        let b = port_check::base::BaseRam::read(path, &image, &self.code)?;
        self.base_ram = Some(std::sync::Arc::new(b));
        Ok(())
    }

    pub fn port(&self, addr: u32) -> Option<&Port> {
        self.ports.iter().find(|p| p.addr == addr)
    }
}

/// Addresses of the rows of a `port-check --tsv` file whose status is one
/// of `statuses`.
pub fn tsv_rows(path: &Path, statuses: &[&str]) -> Result<Vec<u32>, String> {
    let t = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut out = Vec::new();
    for l in t.lines().skip(1) {
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() < 8 || !statuses.contains(&c[7]) {
            continue;
        }
        if let Some(a) = c[0]
            .strip_prefix("0x")
            .and_then(|h| u32::from_str_radix(h, 16).ok())
        {
            out.push(a);
        }
    }
    Ok(out)
}

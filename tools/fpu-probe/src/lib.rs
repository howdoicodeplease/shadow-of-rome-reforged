//! `fpu-probe`: measures how the PS2's EE FPU and VU0 really round, so the
//! `sor-ps2` float model can be checked against reference values instead of
//! assumptions.
//!
//! * [`program::build`] writes a standalone PS2 ELF (hand-assembled R5900
//!   code, no C compiler) that runs every case in [`cases`] and prints the
//!   results as hex text through the EE SIO port.
//! * [`capture::parse`] reads that text back from a PCSX2 log.
//! * [`vectors`] stores reference results as plain-text vector files and
//!   compares them with the model ([`model`]).
//! * [`autotests`] imports the real-hardware results published by the
//!   ps2autotests project.

#![forbid(unsafe_code)]

pub mod asm;
pub mod autotests;
pub mod capture;
pub mod cases;
pub mod elf;
pub mod model;
pub mod program;
pub mod vectors;

use cases::Set;
use vectors::{Record, VectorFile};

/// Turn a captured log into a vector file. Checks that the capture came from
/// the same case table this build generates.
pub fn import_capture(log: &str, source: &str) -> Result<VectorFile, String> {
    let (h, words) = capture::parse(log).map_err(|e| e.to_string())?;
    let set = Set::from_name(&h.set).ok_or_else(|| format!("unknown case set '{}'", h.set))?;
    let cases = cases::generate(set);
    let hash = cases::table_hash(&cases);
    if hash != h.hash {
        return Err(capture::CaptureError::WrongTable {
            expected: hash,
            found: h.hash,
        }
        .to_string());
    }
    let outs = capture::split(&cases, &words);
    let records = cases
        .into_iter()
        .zip(outs)
        .map(|(case, out)| Record {
            case,
            output: out.into_iter().map(Some).collect(),
        })
        .collect();
    Ok(VectorFile {
        meta: vec![
            ("source".into(), source.into()),
            ("set".into(), h.set),
            ("table".into(), format!("{:016x}", h.hash)),
        ],
        records,
    })
}

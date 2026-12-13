//! The checked-in boundary table must match a fresh analysis of the ELF.
//!
//! `SOR_ELF=/path/to/SLES_529.50 SOR_FUNCTIONS=/path/to/retail-functions.json
//!  cargo test -p ee-oracle --test boundary`
//! Regenerate with `ee-oracle boundaries <ELF> <json> --write
//! tools/ee-oracle/src/boundary/table.rs`.

use ee_oracle::boundary;
use ee_oracle::graph::{functions_from_manifest, names_from_manifest, Graph};
use ee_oracle::Machine;

#[test]
fn boundary_table_is_current() {
    let (Some(elf), Some(json)) = (
        std::env::var_os("SOR_ELF"),
        std::env::var_os("SOR_FUNCTIONS"),
    ) else {
        eprintln!("SOR_ELF and SOR_FUNCTIONS not both set: skipping");
        return;
    };
    let m = Machine::from_elf_bytes(&std::fs::read(elf).unwrap()).unwrap();
    let text = std::fs::read_to_string(json).unwrap();
    let g = Graph::build(&m.mem, &functions_from_manifest(&text));
    let rows = boundary::rows(&g, &m.mem, &names_from_manifest(&text));
    assert_eq!(
        boundary::table_rows(),
        rows,
        "stale: rerun `ee-oracle boundaries ... --write tools/ee-oracle/src/boundary/table.rs`"
    );
}

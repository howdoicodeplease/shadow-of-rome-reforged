//! Every routine `ee-oracle` guards (reaches a syscall, hardware or an
//! instruction it cannot run) must be answered by the platform, except the
//! game's own hand-written assembly, which is ported in `sor-sim`.

use ee_oracle::boundary::ENTRIES;
use sor_platform::platform;

/// Guarded entries that are game code, not Sony code.
const GAME_ASM: &[u32] = &[0x305530]; // classWATER_SURFACE::move

#[test]
fn every_guarded_routine_has_a_platform_entry() {
    let mut missing = Vec::new();
    let mut covered = 0;
    for e in ENTRIES.iter().filter(|e| e.kind.guarded()) {
        if GAME_ASM.contains(&e.addr) {
            continue;
        }
        match platform::entry(e.addr) {
            Some(_) => covered += 1,
            None => missing.push(format!("{:#08x} {}", e.addr, e.name)),
        }
    }
    assert!(missing.is_empty(), "no platform entry for: {missing:?}");
    assert_eq!(
        covered,
        platform::ENTRIES.len(),
        "platform lists entries the oracle does not guard"
    );
}

#[test]
fn names_agree_where_the_oracle_has_one() {
    for e in ENTRIES
        .iter()
        .filter(|e| e.kind.guarded() && !e.name.starts_with("lib_"))
    {
        if let Some(p) = platform::entry(e.addr) {
            assert_eq!(p.name, e.name, "{:#08x}", e.addr);
        }
    }
}

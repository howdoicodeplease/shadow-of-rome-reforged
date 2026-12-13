//! structgen against the retail ELF. Skipped unless `SOR_ELF` is set.

use std::process::Command;

fn elf() -> Option<String> {
    std::env::var("SOR_ELF").ok()
}

#[test]
fn shows_typed_objects_that_port_check_accepts() {
    let Some(elf) = elf() else {
        eprintln!("SOR_ELF not set; skipped");
        return;
    };
    let out = Command::new(env!("CARGO_BIN_EXE_structgen"))
        .args(["show", &elf, "0x14b090", "0x12ca10"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
    // DWARF names the parameters and their classes.
    assert!(text.contains("this: classPLAYER*"), "{text}");
    assert!(text.contains("pData: PAD_DATA*"), "{text}");
    // classPLAYER is 0x1020 bytes, with member objects of its own.
    assert!(text.contains("data[0x1020]*{"), "{text}");
    assert!(text.contains(":ptr=data["), "{text}");
    assert!(!text.contains("does not parse"), "{text}");
}

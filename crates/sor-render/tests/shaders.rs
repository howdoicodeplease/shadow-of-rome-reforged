//! The WGSL shaders parse and validate (no GPU needed).

fn check(name: &str, src: &str) {
    let module = match naga::front::wgsl::parse_str(src) {
        Ok(m) => m,
        Err(e) => panic!("{name}: {}", e.emit_to_string(src)),
    };
    let mut v = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    );
    if let Err(e) = v.validate(&module) {
        panic!("{name}: {}", e.emit_to_string(src));
    }
}

#[test]
fn shaders_validate() {
    check("gs.wgsl", include_str!("../src/gs.wgsl"));
    check("present.wgsl", include_str!("../src/present.wgsl"));
    check("tonemap.wgsl", include_str!("../src/tonemap.wgsl"));
    check("atmos.wgsl", include_str!("../src/atmos.wgsl"));
    check("blur.wgsl", include_str!("../src/blur.wgsl"));
    check("dof.wgsl", include_str!("../src/dof.wgsl"));
    check("mist.wgsl", include_str!("../src/mist.wgsl"));
    check("lens.wgsl", include_str!("../src/lens.wgsl"));
}

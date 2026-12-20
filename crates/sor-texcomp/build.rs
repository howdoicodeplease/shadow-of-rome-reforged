// The ISPC kernels intel_tex_2 links are C++ objects: on Linux they need
// libstdc++ (MSVC links its runtime by itself).
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-lib=stdc++");
    }
}

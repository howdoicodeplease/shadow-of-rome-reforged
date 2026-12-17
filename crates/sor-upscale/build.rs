//! With the `dlss` feature: links NVIDIA's NGX static library from the DLSS
//! SDK (`DLSS_SDK` = the SDK's folder). No headers or bindgen are needed:
//! the few declarations used are written out in `src/ngx.rs`.

fn main() {
    println!("cargo:rerun-if-env-changed=DLSS_SDK");
    if std::env::var_os("CARGO_FEATURE_DLSS").is_none() {
        return;
    }
    let sdk = std::env::var("DLSS_SDK").unwrap_or_else(|_| {
        panic!(
            "the dlss feature needs the DLSS SDK: clone https://github.com/NVIDIA/DLSS (tag v310.9.1) \
             and set DLSS_SDK to its folder (see docs/BUILDING.md)"
        )
    });
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let (libdir, dlldir) = if os == "windows" {
        (format!("{sdk}/lib/Windows_x86_64/x64"), format!("{sdk}/lib/Windows_x86_64/rel"))
    } else {
        (format!("{sdk}/lib/Linux_x86_64"), format!("{sdk}/lib/Linux_x86_64/rel"))
    };
    if !std::path::Path::new(&libdir).is_dir() {
        panic!("DLSS SDK at {sdk} has no libraries in {libdir}");
    }
    println!("cargo:rustc-link-search=native={libdir}");
    if os == "windows" {
        // The /MD build (Rust links the dynamic C runtime by default).
        println!("cargo:rustc-link-lib=static=nvsdk_ngx_d");
        // NGX reads the driver's DLSS path from the registry.
        println!("cargo:rustc-link-lib=dylib=advapi32");
        // NGX's log setup calls GetWindowThreadProcessId; the game gets
        // user32 from its window code, headless tools (scene-test) do not.
        println!("cargo:rustc-link-lib=dylib=user32");
    } else {
        println!("cargo:rustc-link-lib=static=nvsdk_ngx");
        println!("cargo:rustc-link-lib=dylib=stdc++");
        println!("cargo:rustc-link-lib=dylib=dl");
    }
    // Where the DLSS library itself (nvngx_dlss.dll) is looked for at run
    // time, after the exe's folder.
    println!("cargo:rustc-env=SOR_DLSS_SDK_DLLS={dlldir}");
}

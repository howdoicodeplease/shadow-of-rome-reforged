//! Shaders: WGSL (shared with the wgpu and Vulkan backends) translated to
//! HLSL by naga, then compiled to DXIL by DXC (shader model 6, needed for
//! ray queries) or, when no DXC is found, to DXBC by FXC (shader model 5.1,
//! always on Windows).
//!
//! Register convention (the root signatures in [`crate::pipeline`] follow
//! it, and it is naga's default, so nothing has to be mapped by hand):
//! - `@group(g) @binding(b)` buffers and textures: register `b`, space `g`
//!   (`b#` uniforms, `t#` read-only, `u#` read-write).
//! - Samplers: naga indexes one global sampler heap (`s0, space0`, and
//!   `s0, space1` for comparison samplers) through a per-group index buffer
//!   at `t{g}, space255`, entry `b` for `@binding(b)`.
//! - `var<immediate>` (push constants): root constants at `b0, space254`.

/// Which stage an entry point is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Vertex,
    Fragment,
    Compute,
}

impl Stage {
    fn naga(self) -> naga::ShaderStage {
        match self {
            Stage::Vertex => naga::ShaderStage::Vertex,
            Stage::Fragment => naga::ShaderStage::Fragment,
            Stage::Compute => naga::ShaderStage::Compute,
        }
    }

    /// HLSL profile prefix.
    pub fn profile(self) -> &'static str {
        match self {
            Stage::Vertex => "vs",
            Stage::Fragment => "ps",
            Stage::Compute => "cs",
        }
    }
}

/// Space of the root constants that hold `var<immediate>`.
pub const IMMEDIATES_SPACE: u8 = 254;
/// Space of the per-group sampler index buffers (register = group).
pub const SAMPLER_INDEX_SPACE: u8 = 255;
/// Size naga gives each sampler heap array.
pub const SAMPLER_HEAP_SIZE: u32 = 2048;

/// Which HLSL dialect to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    /// Shader model 5.1 (FXC).
    Sm51,
    /// Shader model 6.x (DXC); the number is the minor version.
    Sm6(u8),
}

impl Model {
    fn naga(self) -> naga::back::hlsl::ShaderModel {
        use naga::back::hlsl::ShaderModel as M;
        match self {
            Model::Sm51 => M::V5_1,
            Model::Sm6(0) => M::V6_0,
            Model::Sm6(1) => M::V6_1,
            Model::Sm6(2) => M::V6_2,
            Model::Sm6(3) => M::V6_3,
            Model::Sm6(4) => M::V6_4,
            Model::Sm6(5) => M::V6_5,
            Model::Sm6(6) => M::V6_6,
            Model::Sm6(_) => M::V6_7,
        }
    }

    /// Compiler target, e.g. `vs_6_0`.
    pub fn target(self, stage: Stage) -> String {
        match self {
            Model::Sm51 => format!("{}_5_1", stage.profile()),
            Model::Sm6(m) => format!("{}_6_{}", stage.profile(), m.min(7)),
        }
    }
}

/// HLSL for one entry point, and the name the entry point has in it (naga
/// may rename entry points that clash with HLSL keywords).
#[derive(Clone, Debug)]
pub struct Hlsl {
    pub source: String,
    pub entry: String,
}

/// Translates one entry point of a WGSL source to HLSL.
pub fn wgsl_to_hlsl(src: &str, stage: Stage, entry: &str, model: Model) -> Result<Hlsl, String> {
    let module = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&module)
        .map_err(|e| e.emit_to_string(src))?;
    let options = naga::back::hlsl::Options {
        shader_model: model.naga(),
        fake_missing_bindings: true,
        immediates_target: Some(naga::back::hlsl::BindTarget {
            space: IMMEDIATES_SPACE,
            register: 0,
            ..Default::default()
        }),
        ..Default::default()
    };
    let pipeline = naga::back::hlsl::PipelineOptions {
        entry_point: Some((stage.naga(), entry.to_string())),
        multisampled: false,
    };
    let mut source = String::new();
    let mut w = naga::back::hlsl::Writer::new(&mut source, &options, &pipeline);
    let reflection = w.write(&module, &info, None).map_err(|e| e.to_string())?;
    let mut names = reflection.entry_point_names;
    // One name per entry point of the module, or only the one asked for.
    let at = if names.len() == module.entry_points.len() {
        module
            .entry_points
            .iter()
            .position(|ep| ep.name == entry && ep.stage == stage.naga())
            .ok_or_else(|| format!("no {stage:?} entry point {entry}"))?
    } else {
        0
    };
    if at >= names.len() {
        return Err(format!("no {stage:?} entry point {entry}"));
    }
    let entry = names.swap_remove(at).map_err(|e| e.to_string())?;
    Ok(Hlsl { source, entry })
}

#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
mod win {
    use super::*;
    use crate::{Context, Error, Result};
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, OnceLock};
    use windows::core::{Interface, PCSTR, PCWSTR};
    use windows::Win32::Graphics::Direct3D::Dxc::*;
    use windows::Win32::Graphics::Direct3D::Fxc::*;
    use windows::Win32::Graphics::Direct3D::ID3DBlob;

    /// A loaded DXC (`dxcompiler.dll` with `dxil.dll` beside it, so the
    /// output is signed and D3D12 accepts it).
    pub struct Dxc {
        _lib: libloading::Library,
        _dxil: libloading::Library,
        pub path: PathBuf,
        create: unsafe extern "system" fn(*const windows::core::GUID, *const windows::core::GUID, *mut *mut std::ffi::c_void) -> windows::core::HRESULT,
    }

    // SAFETY: DxcCreateInstance is thread-safe; each compile makes its own
    // compiler object.
    unsafe impl Send for Dxc {}
    unsafe impl Sync for Dxc {}

    fn candidates() -> Vec<PathBuf> {
        let mut out = Vec::new();
        if let Some(d) = std::env::var_os("RHI_DX12_DXC") {
            out.push(PathBuf::from(d));
        }
        if let Some(d) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
            out.push(d);
        }
        // Windows SDK installs (MSVC build tools bring one): newest first.
        for root in [r"C:\Program Files (x86)\Windows Kits\10\bin", r"C:\Program Files\Windows Kits\10\bin"] {
            if let Ok(rd) = std::fs::read_dir(root) {
                let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path().join("x64")).collect();
                v.sort();
                v.reverse();
                out.extend(v);
            }
        }
        out
    }

    impl Dxc {
        /// Finds DXC: `RHI_DX12_DXC` (a folder), the exe's folder, then the
        /// Windows SDKs. `RHI_DX12_FXC=1` forces FXC.
        pub fn find() -> Option<Self> {
            if std::env::var("RHI_DX12_FXC").is_ok_and(|v| v == "1") {
                return None;
            }
            for dir in candidates() {
                let (dll, dxil) = (dir.join("dxcompiler.dll"), dir.join("dxil.dll"));
                if !dll.is_file() || !dxil.is_file() {
                    continue;
                }
                // SAFETY: loading Microsoft's shader compiler DLLs, whose
                // initialisers have no requirements on us. dxil.dll first,
                // so DXC finds the validator already loaded.
                let loaded = unsafe {
                    libloading::Library::new(&dxil).and_then(|d| libloading::Library::new(&dll).map(|l| (l, d)))
                };
                let Ok((lib, dxil_lib)) = loaded else { continue };
                // SAFETY: DxcCreateInstance has this signature (dxcapi.h).
                let create = unsafe {
                    lib.get::<unsafe extern "system" fn(*const windows::core::GUID, *const windows::core::GUID, *mut *mut std::ffi::c_void) -> windows::core::HRESULT>(b"DxcCreateInstance\0")
                        .map(|s| *s)
                };
                if let Ok(create) = create {
                    return Some(Dxc { _lib: lib, _dxil: dxil_lib, path: dll, create });
                }
            }
            None
        }

        fn instance<T: Interface>(&self, clsid: &windows::core::GUID) -> Result<T> {
            let mut p = std::ptr::null_mut();
            // SAFETY: valid CLSID and IID; on success `p` holds a T we own.
            unsafe {
                (self.create)(clsid, &T::IID, &mut p).ok().map_err(|e| Error::Shader(format!("DxcCreateInstance: {e}")))?;
                Ok(T::from_raw(p))
            }
        }

        /// Loads `dxcompiler.dll` (and `dxil.dll`) by name from the DLL
        /// search path, as wgpu's default (`Dx12Compiler::Auto`) does.
        pub fn load_like_wgpu() -> Option<Self> {
            // SAFETY: as in `find`.
            let loaded = unsafe {
                libloading::Library::new("dxil.dll").and_then(|d| libloading::Library::new("dxcompiler.dll").map(|l| (l, d)))
            };
            let (lib, dxil_lib) = loaded.ok()?;
            // SAFETY: as in `find`.
            let create = unsafe {
                lib.get::<unsafe extern "system" fn(*const windows::core::GUID, *const windows::core::GUID, *mut *mut std::ffi::c_void) -> windows::core::HRESULT>(b"DxcCreateInstance\0")
                    .map(|s| *s)
            }
            .ok()?;
            Some(Dxc { _lib: lib, _dxil: dxil_lib, path: PathBuf::from("dxcompiler.dll"), create })
        }

        /// Compiles HLSL to DXIL (HLSL 2018 as wgpu: naga writes vector
        /// ternaries, which HLSL 2021 rejects; -O3).
        pub fn compile(&self, hlsl: &str, entry: &str, target: &str) -> Result<Vec<u8>> {
            self.compile_args(hlsl, entry, target, &["-HV", "2018", "-O3"])
        }

        /// Compiles HLSL to DXIL with wgpu's arguments.
        pub fn compile_like_wgpu(&self, hlsl: &str, entry: &str, target: &str) -> Result<Vec<u8>> {
            self.compile_args(hlsl, entry, target, &["-HV", "2018", "-no-warnings", "-Ges"])
        }

        fn compile_args(&self, hlsl: &str, entry: &str, target: &str, extra: &[&str]) -> Result<Vec<u8>> {
            let compiler: IDxcCompiler3 = self.instance(&CLSID_DxcCompiler)?;
            let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
            let args_owned: Vec<Vec<u16>> = ["-E", entry, "-T", target].iter().chain(extra).map(|s| wide(s)).collect();
            let args: Vec<PCWSTR> = args_owned.iter().map(|a| PCWSTR(a.as_ptr())).collect();
            let buf = DxcBuffer {
                Ptr: hlsl.as_ptr() as *const _,
                Size: hlsl.len(),
                Encoding: DXC_CP_UTF8.0,
            };
            // SAFETY: `buf` and `args` outlive the call.
            let result: IDxcResult = unsafe { compiler.Compile(&buf, Some(&args), None) }.map_err(|e| Error::Shader(format!("DXC: {e}")))?;
            // SAFETY: plain queries on the result object.
            unsafe {
                let status = result.GetStatus().map_err(|e| Error::Shader(e.to_string()))?;
                if status.is_err() {
                    let mut errors: Option<IDxcBlobUtf8> = None;
                    let _ = result.GetOutput(DXC_OUT_ERRORS, &mut None, &mut errors);
                    let text = errors.map(|b| blob_text(b.GetBufferPointer(), b.GetBufferSize())).unwrap_or_default();
                    return Err(Error::Shader(format!("DXC ({target}): {text}\n--- HLSL ---\n{hlsl}")));
                }
                let mut object: Option<IDxcBlob> = None;
                result
                    .GetOutput(DXC_OUT_OBJECT, &mut None, &mut object)
                    .map_err(|e| Error::Shader(e.to_string()))?;
                let object = object.ok_or_else(|| Error::Shader("DXC gave no object".into()))?;
                Ok(std::slice::from_raw_parts(object.GetBufferPointer() as *const u8, object.GetBufferSize()).to_vec())
            }
        }
    }

    fn blob_text(p: *const std::ffi::c_void, n: usize) -> String {
        if p.is_null() {
            return String::new();
        }
        // SAFETY: a compiler blob of `n` bytes.
        String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(p as *const u8, n) }).into_owned()
    }

    /// The process-wide DXC, found once.
    pub fn dxc() -> Option<&'static Dxc> {
        static DXC: OnceLock<Option<Dxc>> = OnceLock::new();
        DXC.get_or_init(|| {
            let d = Dxc::find();
            match &d {
                Some(d) => log::info!("rhi-dx12: DXC at {}", d.path.display()),
                None => log::info!("rhi-dx12: DXC off (RHI_DX12_FXC=1) or not found (dxcompiler.dll + dxil.dll); using FXC, shader model 5.1"),
            }
            d
        })
        .as_ref()
    }

    static WGPU_FOUND_DXC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// The DXC [`dxc`] finds (Windows SDK, exe folder, `RHI_DX12_DXC`), as
    /// the folder to hand wgpu (`Dx12Compiler::DynamicDxc`), so wgpu
    /// compiles shader model 6.5+ (ray queries) even when dxcompiler.dll is
    /// not on the DLL path. Once called with a result, [`dxc_like_wgpu`]
    /// answers with the same DXC. `SOR_DX12_WGPU_FXC=1` keeps wgpu's own
    /// choice (None).
    pub fn dxc_for_wgpu() -> Option<PathBuf> {
        if std::env::var("SOR_DX12_WGPU_FXC").is_ok_and(|v| v == "1") {
            return None;
        }
        let d = dxc()?;
        WGPU_FOUND_DXC.store(true, std::sync::atomic::Ordering::Release);
        Some(d.path.clone())
    }

    /// The DXC wgpu's compiler setting finds, if any (else wgpu uses FXC).
    pub fn dxc_like_wgpu() -> Option<&'static Dxc> {
        if WGPU_FOUND_DXC.load(std::sync::atomic::Ordering::Acquire) {
            return dxc();
        }
        static DXC: OnceLock<Option<Dxc>> = OnceLock::new();
        DXC.get_or_init(|| {
            let d = Dxc::load_like_wgpu();
            eprintln!(
                "rhi-dx12: compiling shaders like wgpu: {}",
                if d.is_some() { "DXC (dxcompiler.dll on the DLL path)" } else { "FXC, shader model 5.1" }
            );
            d
        })
        .as_ref()
    }

    /// Compiles HLSL to DXBC with FXC (`d3dcompiler_47.dll`, part of Windows).
    pub fn fxc_compile(hlsl: &str, entry: &str, target: &str) -> Result<Vec<u8>> {
        fxc_compile_flags(hlsl, entry, target, D3DCOMPILE_OPTIMIZATION_LEVEL3)
    }

    /// [`fxc_compile`] with wgpu's flags (strict, default optimisation).
    pub fn fxc_compile_like_wgpu(hlsl: &str, entry: &str, target: &str) -> Result<Vec<u8>> {
        fxc_compile_flags(hlsl, entry, target, D3DCOMPILE_ENABLE_STRICTNESS)
    }

    fn fxc_compile_flags(hlsl: &str, entry: &str, target: &str, flags: u32) -> Result<Vec<u8>> {
        let entry_c = std::ffi::CString::new(entry).map_err(|e| Error::Shader(e.to_string()))?;
        let target_c = std::ffi::CString::new(target).map_err(|e| Error::Shader(e.to_string()))?;
        let mut code: Option<ID3DBlob> = None;
        let mut errors: Option<ID3DBlob> = None;
        // SAFETY: all pointers are valid for the call; blobs are ours after.
        let r = unsafe {
            D3DCompile(
                hlsl.as_ptr() as *const _,
                hlsl.len(),
                PCSTR::null(),
                None,
                None,
                PCSTR(entry_c.as_ptr() as *const u8),
                PCSTR(target_c.as_ptr() as *const u8),
                flags,
                0,
                &mut code,
                Some(&mut errors),
            )
        };
        if let Err(e) = r {
            // SAFETY: the error blob holds text.
            let text = errors.map(|b| unsafe { blob_text(b.GetBufferPointer(), b.GetBufferSize()) }).unwrap_or_default();
            return Err(Error::Shader(format!("FXC ({target}): {e}: {text}\n--- HLSL ---\n{hlsl}")));
        }
        let code = code.ok_or_else(|| Error::Shader("FXC gave no code".into()))?;
        // SAFETY: the code blob is `GetBufferSize` bytes.
        Ok(unsafe { std::slice::from_raw_parts(code.GetBufferPointer() as *const u8, code.GetBufferSize()) }.to_vec())
    }

    /// A compiled entry point: DXIL or DXBC bytecode.
    pub struct Shader {
        pub bytecode: Vec<u8>,
        pub stage: Stage,
        pub model: Model,
        pub hlsl: String,
    }

    impl Shader {
        /// Translates and compiles one entry point, with DXC (shader model
        /// 6.x, the device's highest up to 6.7) or FXC (5.1).
        pub fn from_wgsl(ctx: &Arc<Context>, src: &str, stage: Stage, entry: &str) -> Result<Self> {
            if ctx.like_wgpu {
                let dxc = dxc_like_wgpu();
                let model = match dxc {
                    Some(_) => Model::Sm6(ctx.info.shader_model_minor.min(7)),
                    None => Model::Sm51,
                };
                let h = wgsl_to_hlsl(src, stage, entry, model).map_err(Error::Shader)?;
                let target = model.target(stage);
                let bytecode = match dxc {
                    Some(d) => d.compile_like_wgpu(&h.source, &h.entry, &target)?,
                    None => fxc_compile_like_wgpu(&h.source, &h.entry, &target)?,
                };
                return Ok(Shader { bytecode, stage, model, hlsl: h.source });
            }
            let model = match dxc() {
                Some(_) => Model::Sm6(ctx.info.shader_model_minor.min(7)),
                None => Model::Sm51,
            };
            let h = wgsl_to_hlsl(src, stage, entry, model).map_err(Error::Shader)?;
            let target = model.target(stage);
            let bytecode = match dxc() {
                Some(d) => d.compile(&h.source, &h.entry, &target)?,
                None => fxc_compile(&h.source, &h.entry, &target)?,
            };
            Ok(Shader { bytecode, stage, model, hlsl: h.source })
        }

        /// Wraps bytecode compiled elsewhere.
        pub fn from_bytecode(bytecode: Vec<u8>, stage: Stage, model: Model) -> Self {
            Shader { bytecode, stage, model, hlsl: String::new() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"
struct Push { tint: vec4<f32> }
var<immediate> push: Push;
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(1) @binding(2) var<storage, read_write> data: array<u32>;
struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs(@location(0) p: vec3<f32>, @location(1) uv: vec2<f32>) -> V {
    var o: V; o.pos = vec4<f32>(p, 1.0); o.uv = uv; return o;
}
@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    data[0] = 1u;
    return textureSample(tex, smp, v.uv) * push.tint;
}
"#;

    #[test]
    fn registers_follow_the_convention() {
        for model in [Model::Sm51, Model::Sm6(0)] {
            let v = wgsl_to_hlsl(SRC, Stage::Vertex, "vs", model).unwrap();
            assert!(v.source.contains("LOC0") && v.source.contains("LOC1"), "{}", v.source);
            let f = wgsl_to_hlsl(SRC, Stage::Fragment, "fs", model).unwrap();
            let s = &f.source;
            assert!(s.contains("tex : register(t0)") || s.contains("register(t0, space0)"), "{s}");
            assert!(s.contains("register(u2, space1)"), "{s}");
            assert!(s.contains("register(s0, space0)"), "{s}");
            assert!(s.contains("register(t0, space255)"), "sampler index buffer of group 0: {s}");
            assert!(s.contains("nagaGroup0SamplerIndexArray[1]"), "sampler at its binding number: {s}");
            assert!(s.contains("register(b0, space254)"), "immediates: {s}");
        }
    }

    #[test]
    fn compute_translates() {
        let src = "@group(0) @binding(0) var<storage, read_write> d: array<u32>;\n@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3<u32>) { d[id.x] = id.x; }";
        let h = wgsl_to_hlsl(src, Stage::Compute, "main", Model::Sm6(0)).unwrap();
        assert!(h.source.contains("[numthreads(64, 1, 1)]"), "{}", h.source);
    }

    #[test]
    fn targets() {
        assert_eq!(Model::Sm51.target(Stage::Fragment), "ps_5_1");
        assert_eq!(Model::Sm6(6).target(Stage::Compute), "cs_6_6");
    }
}

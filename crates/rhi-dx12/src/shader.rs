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

/// 64-bit FNV-1a over several byte strings (each followed by a separator).
#[cfg_attr(not(windows), allow(dead_code))]
fn key(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for &b in p.iter().chain(&[0xffu8]) {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

type Slot = std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<Vec<u8>>>>>;

/// Compiled shaders by [`key`], kept for the process and, with a folder, on
/// disk. Two threads asking for one shader compile it once.
struct Bytecodes(std::sync::Mutex<Option<sor_fast::HashMap<u64, Slot>>>);

#[cfg_attr(not(windows), allow(dead_code))]
impl Bytecodes {
    const fn new() -> Self {
        Bytecodes(std::sync::Mutex::new(None))
    }

    /// A failed compile is not kept: the next caller gets its own error.
    fn get<E>(&self, key: u64, dir: Option<&std::path::Path>, make: impl FnOnce() -> Result<Vec<u8>, E>) -> Result<Vec<u8>, E> {
        let slot = {
            let mut map = self.0.lock().unwrap_or_else(|p| p.into_inner());
            map.get_or_insert_default().entry(key).or_default().clone()
        };
        let mut have = slot.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(code) = have.as_ref() {
            return Ok(code.to_vec());
        }
        let file = dir.map(|d| d.join(format!("{key:016x}.bin")));
        // DXIL and DXBC both start with "DXBC" and hold their size: a cut
        // or foreign file is compiled again.
        let whole = |c: &Vec<u8>| c.len() >= 28 && &c[..4] == b"DXBC" && c[24..28] == (c.len() as u32).to_le_bytes();
        let code = match file.as_ref().and_then(|f| std::fs::read(f).ok()).filter(whole) {
            Some(code) => code,
            None => {
                let code = make()?;
                if let Some(f) = &file {
                    let _ = f.parent().map(std::fs::create_dir_all);
                    // Written whole under a temporary name, then renamed: a
                    // reader never sees half a file.
                    let tmp = f.with_extension(format!("tmp{}", std::process::id()));
                    if std::fs::write(&tmp, &code).is_ok() && std::fs::rename(&tmp, f).is_err() {
                        let _ = std::fs::remove_file(&tmp);
                    }
                }
                code
            }
        };
        *have = Some(std::sync::Arc::new(code.clone()));
        Ok(code)
    }
}

/// `<exe>\shader-cache\dx12\native` (`SOR_SHADER_CACHE` = another base
/// folder, or `off`), beside sor-gpu's and the ray tracing's.
#[cfg_attr(not(windows), allow(dead_code))]
fn cache_dir() -> Option<std::path::PathBuf> {
    let base = match sor_fast::env::var("SOR_SHADER_CACHE") {
        Ok(v) if v.eq_ignore_ascii_case("off") => return None,
        Ok(v) if !v.is_empty() => std::path::PathBuf::from(v),
        _ => std::env::current_exe().ok()?.parent()?.join("shader-cache"),
    };
    Some(base.join("dx12").join("native"))
}

/// A shader to have ready: WGSL source, stage and entry point.
pub type WarmShader = (std::borrow::Cow<'static, str>, Stage, String);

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
        if let Some(d) = sor_fast::env::var_os("RHI_DX12_DXC") {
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
            if sor_fast::env::var("RHI_DX12_FXC").is_ok_and(|v| v == "1") {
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
        if sor_fast::env::var("SOR_DX12_WGPU_FXC").is_ok_and(|v| v == "1") {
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

    /// The bytecode of one entry point, its shader model and HLSL. DXC takes
    /// tens to hundreds of milliseconds a shader, so its output is kept
    /// ([`Bytecodes`]), keyed by the HLSL text and how it is compiled.
    fn compile_wgsl(like_wgpu: bool, minor: u8, src: &str, stage: Stage, entry: &str) -> Result<(Vec<u8>, Model, String)> {
        static KEPT: Bytecodes = Bytecodes::new();
        static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
        let dxc = if like_wgpu { dxc_like_wgpu() } else { dxc() };
        let model = match dxc {
            Some(_) => Model::Sm6(minor.min(7)),
            None => Model::Sm51,
        };
        let h = wgsl_to_hlsl(src, stage, entry, model).map_err(Error::Shader)?;
        let target = model.target(stage);
        let how: &[u8] = if like_wgpu { b"like wgpu" } else { b"own" };
        let k = key(&[b"rhi-dx12 v1", h.source.as_bytes(), h.entry.as_bytes(), target.as_bytes(), how]);
        let bytecode = KEPT.get(k, DIR.get_or_init(cache_dir).as_deref(), || match (dxc, like_wgpu) {
            (Some(d), true) => d.compile_like_wgpu(&h.source, &h.entry, &target),
            (Some(d), false) => d.compile(&h.source, &h.entry, &target),
            (None, true) => fxc_compile_like_wgpu(&h.source, &h.entry, &target),
            (None, false) => fxc_compile(&h.source, &h.entry, &target),
        })?;
        Ok((bytecode, model, h.source))
    }

    /// Has the shaders `jobs` lists compiled on a thread of their own, in
    /// order, before they are asked for ([`Shader::from_wgsl`] then finds them). Errors are left
    /// to the caller that asks for the shader. `SOR_PIPE_WARM=0`: not done.
    pub fn warm(ctx: &Context, jobs: impl FnOnce() -> Vec<WarmShader> + Send + 'static) {
        if sor_fast::env::var("SOR_PIPE_WARM").is_ok_and(|v| v == "0") {
            return;
        }
        let (like_wgpu, minor) = (ctx.like_wgpu, ctx.info.shader_model_minor);
        let spawned = std::thread::Builder::new().name("shader warm".into()).spawn(move || {
            let t0 = std::time::Instant::now();
            let jobs = jobs();
            let n = jobs.len();
            let bad = jobs.into_iter().filter(|(src, stage, entry)| compile_wgsl(like_wgpu, minor, src, *stage, entry).is_err()).count();
            eprintln!("rhi-dx12: {n} shaders prepared in the background in {:.1} ms ({bad} failed)", t0.elapsed().as_secs_f64() * 1000.0);
        });
        if let Err(e) = spawned {
            eprintln!("rhi-dx12: no warm-up thread ({e}); shaders are made when first used");
        }
    }

    impl Shader {
        /// Translates and compiles one entry point, with DXC (shader model
        /// 6.x, the device's highest up to 6.7) or FXC (5.1).
        pub fn from_wgsl(ctx: &Arc<Context>, src: &str, stage: Stage, entry: &str) -> Result<Self> {
            let t0 = std::time::Instant::now();
            let (bytecode, model, hlsl) = compile_wgsl(ctx.like_wgpu, ctx.info.shader_model_minor, src, stage, entry)?;
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if ms > 20.0 {
                eprintln!("rhi-dx12: shader {entry} took {ms:.0} ms when asked for");
            }
            Ok(Shader { bytecode, stage, model, hlsl })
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

    fn blob(n: u8) -> Vec<u8> {
        let mut c = vec![n; 64];
        c[..4].copy_from_slice(b"DXBC");
        c[24..28].copy_from_slice(&64u32.to_le_bytes());
        c
    }

    #[test]
    fn bytecode_is_made_once_and_kept_on_disk() {
        let dir = std::env::temp_dir().join(format!("rhi-dx12-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let b = Bytecodes::new();
        assert_eq!(b.get(1, Some(&dir), || Err::<Vec<u8>, _>("no")), Err("no"));
        assert_eq!(b.get(1, Some(&dir), || Ok::<_, ()>(blob(7))), Ok(blob(7)));
        assert_eq!(b.get(1, Some(&dir), || Err("asked twice")), Ok(blob(7)));
        // Another run finds the file; a cut one is made again.
        assert_eq!(Bytecodes::new().get(1, Some(&dir), || Err("not on disk")), Ok(blob(7)));
        let f = dir.join(format!("{:016x}.bin", 1));
        std::fs::write(&f, &blob(7)[..40]).unwrap();
        assert_eq!(Bytecodes::new().get(1, Some(&dir), || Ok::<_, ()>(blob(8))), Ok(blob(8)));
        assert_eq!(std::fs::read(&f).unwrap(), blob(8));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keys_tell_parts_apart() {
        assert_ne!(key(&[b"ab", b"c"]), key(&[b"a", b"bc"]));
    }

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

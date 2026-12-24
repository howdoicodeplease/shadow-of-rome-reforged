//! Shader work for the ray-tracing backends ([`crate::rt_vk`],
//! [`crate::rt_dx12`]) done once per process and, where it can, before it is
//! needed.
//!
//! Making a pipeline from WGSL is mostly CPU work with no device in it:
//! parsing and validating the source with naga, reflecting its bindings and
//! writing SPIR-V, or HLSL that DXC compiles to DXIL. Path tracing's shaders
//! are large (every pass includes the PBR, ray-tracing and light code), and
//! that work for its 11 pipelines took 1.2-3.2 s on the render thread on the
//! first traced frame after a load (real game, Dec 21: "pt: pipelines made in
//! 3170.0 ms"). Here it is
//!
//! - memoised: each source is parsed once however many entry points it has,
//!   and a pipeline asked for twice (a second view, a backend made again)
//!   reuses the result;
//! - started early: [`spawn_warm`] runs it on a worker thread as soon as path
//!   tracing is switched on, so the first traced frame only makes the device
//!   objects (root signature, pipeline state);
//! - for DX12, DXIL is also kept on disk beside sor-gpu's
//!   (`shader-cache\dx12\rt\`, `SOR_SHADER_CACHE` = another folder or `off`),
//!   keyed by the HLSL text, so later launches skip DXC.
//!
//! `SOR_PIPE_WARM=0`: no worker thread (everything is made when first asked
//! for, as before; the memo and disk cache still apply).
//!
//! A caller that asks for a pipeline the worker is still making waits for that
//! one result instead of making it a second time.

use sor_fast::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// 64-bit FNV-1a over several byte strings (each followed by a separator).
pub(crate) fn key(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for &b in p.iter().chain(&[0xffu8]) {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

type Slot<T> = Arc<OnceLock<Result<Arc<T>, String>>>;

/// Results by key; one computation per key even when two threads ask at once.
pub(crate) struct Memo<T> {
    map: OnceLock<Mutex<HashMap<u64, Slot<T>>>>,
}

impl<T> Memo<T> {
    pub(crate) const fn new() -> Self {
        Memo { map: OnceLock::new() }
    }

    fn slot(&self, key: u64) -> Slot<T> {
        let map = self.map.get_or_init(|| Mutex::new(HashMap::new()));
        map.lock().unwrap_or_else(|p| p.into_inner()).entry(key).or_default().clone()
    }

    /// The result for `key`, computing it with `make` if nobody has (or
    /// waiting for the thread that is).
    pub(crate) fn get(&self, key: u64, make: impl FnOnce() -> Result<T, String>) -> Result<Arc<T>, String> {
        self.slot(key).get_or_init(|| make().map(Arc::new)).clone()
    }

    /// `key` has a result (made, not being made). Never waits.
    pub(crate) fn ready(&self, key: u64) -> bool {
        let map = self.map.get_or_init(|| Mutex::new(HashMap::new()));
        let slot = map.lock().unwrap_or_else(|p| p.into_inner()).get(&key).cloned();
        slot.is_some_and(|s| s.get().is_some())
    }

    /// `key` has a result or is being computed.
    pub(crate) fn known(&self, key: u64) -> bool {
        let map = self.map.get_or_init(|| Mutex::new(HashMap::new()));
        map.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&key)
    }
}

/// A parsed and validated WGSL source.
pub(crate) struct Parsed {
    pub module: naga::Module,
    pub info: naga::valid::ModuleInfo,
}

static PARSED: Memo<Parsed> = Memo::new();

/// `src` parsed and validated (all capabilities, ray queries included), once
/// per process.
pub(crate) fn parse(src: &str) -> Result<Arc<Parsed>, String> {
    PARSED.get(key(&[src.as_bytes()]), || {
        let module = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
        let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
            .validate(&module)
            .map_err(|e| e.emit_to_string(src))?;
        Ok(Parsed { module, info })
    })
}

pub use sor_native::rt::gpu::WarmEntry;

/// Runs `job` for each (source, entry) on one worker thread, in order (the
/// first are needed first). Errors are left in the memo for the caller that
/// asks for that pipeline, which panics with them as it always did.
/// A warm-up job panicked (see [`spawn_warm`]).
static WARM_FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a warm-up job failed: callers waiting on the worker stop waiting.
pub(crate) fn warm_failed() -> bool {
    WARM_FAILED.load(std::sync::atomic::Ordering::Acquire)
}

/// Returns whether the thread started (false: no jobs, `SOR_PIPE_WARM=0` or
/// no thread).
pub(crate) fn spawn_warm(label: &'static str, jobs: Vec<(Arc<str>, WarmEntry)>, job: impl Fn(&str, WarmEntry) + Send + 'static) -> bool {
    if jobs.is_empty() || sor_fast::env::var("SOR_PIPE_WARM").is_ok_and(|v| v == "0") {
        return false;
    }
    let spawned = std::thread::Builder::new().name(format!("{label} warm")).spawn(move || {
        let t0 = std::time::Instant::now();
        let n = jobs.len();
        for (src, e) in jobs {
            // A job that panics is noted and skipped: the caller then makes
            // that pipeline itself (`warm_failed`).
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&src, e))).is_err() {
                WARM_FAILED.store(true, std::sync::atomic::Ordering::Release);
                eprintln!("{label}: a warm-up job failed; that pipeline is made when first used");
            }
        }
        eprintln!("{label}: {n} pipelines' shaders prepared in the background in {:.1} ms", t0.elapsed().as_secs_f64() * 1000.0);
    });
    match spawned {
        Ok(_) => true,
        Err(e) => {
            eprintln!("{label}: no warm-up thread ({e}); shaders are made when first used");
            false
        }
    }
}

/// Folder for compiled ray-tracing shaders: `<exe>\shader-cache\<api>\rt`
/// (`SOR_SHADER_CACHE` = another base folder, or `off`), as sor-gpu's.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn cache_dir(api: &str) -> Option<std::path::PathBuf> {
    let base = match sor_fast::env::var("SOR_SHADER_CACHE") {
        Ok(v) if v.eq_ignore_ascii_case("off") => return None,
        Ok(v) if !v.is_empty() => std::path::PathBuf::from(v),
        _ => std::env::current_exe().ok()?.parent()?.join("shader-cache"),
    };
    Some(base.join(api).join("rt"))
}

/// Reads `key`'s file from `dir`, or makes it with `make` and writes it
/// (whole, under a temporary name, then renamed: a reader never sees half a
/// file).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn disk_cached(dir: Option<&std::path::Path>, key: u64, make: impl FnOnce() -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    let file = dir.map(|d| d.join(format!("{key:016x}.bin")));
    if let Some(code) = file.as_ref().and_then(|f| std::fs::read(f).ok()).filter(|c| !c.is_empty()) {
        return Ok(code);
    }
    let code = make()?;
    if let Some(f) = &file {
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = f.with_extension(format!("tmp{}", std::process::id()));
        if std::fs::write(&tmp, &code).is_ok() && std::fs::rename(&tmp, f).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
    Ok(code)
}

/// DX12: reflection and DXIL per pipeline.
#[cfg(windows)]
pub(crate) mod dx {
    use super::*;
    use rhi_dx12::rt::{self as dxr, GroupLayout};
    use rhi_dx12::shader::{Model, Stage};
    use rhi_dx12::windows::Win32::Graphics::Direct3D12::ID3D12PipelineState;

    /// A pipeline's binding tables and one DXIL blob per entry point (in the
    /// order asked).
    pub(crate) struct Prepared {
        pub groups: Vec<GroupLayout>,
        pub code: Vec<Vec<u8>>,
    }

    static PREPARED: Memo<Prepared> = Memo::new();

    fn tag(s: Stage) -> &'static [u8] {
        match s {
            Stage::Vertex => b"vs",
            Stage::Fragment => b"ps",
            Stage::Compute => b"cs",
        }
    }

    fn prep_key(wgsl: &str, entries: &[(Stage, &str)], minor: u8) -> u64 {
        let m = [minor];
        let mut parts: Vec<&[u8]> = vec![b"rt_dx12 v1", wgsl.as_bytes(), &m];
        for (s, e) in entries {
            parts.push(tag(*s));
            parts.push(e.as_bytes());
        }
        key(&parts)
    }

    pub(crate) fn entries(e: WarmEntry) -> Vec<(Stage, &'static str)> {
        match e {
            WarmEntry::Compute(c) => vec![(Stage::Compute, c)],
            WarmEntry::Raster(v, f) => vec![(Stage::Vertex, v), (Stage::Fragment, f)],
        }
    }

    /// The pipeline's shaders (`minor`: the device's shader model 6.x).
    pub(crate) fn prepare(wgsl: &str, entries: &[(Stage, &str)], minor: u8) -> Result<Arc<Prepared>, String> {
        PREPARED.get(prep_key(wgsl, entries, minor), || {
            let p = parse(wgsl)?;
            let refl = dxr::reflect(&p.module, &p.info, entries)?;
            let groups = dxr::group_layouts(&refl);
            let code = entries.iter().map(|&(s, e)| compile_entry(&p.module, s, e, minor)).collect::<Result<Vec<_>, String>>()?;
            Ok(Prepared { groups, code })
        })
    }

    /// A compute pipeline's device objects made on the warm-up thread.
    struct Built(ID3D12PipelineState, dxr::RootLayout);
    // SAFETY: D3D12 pipeline states and root signatures are free-threaded
    // COM objects; `Built` only moves them from the warm-up thread to the
    // render thread (behind `BUILT`'s lock), never used by both at once.
    unsafe impl Send for Built {}

    /// Compute pipelines made by the warm-up thread, by `prep_key`, until
    /// `take_built` hands them out.
    static BUILT: Mutex<Option<HashMap<u64, Built>>> = Mutex::new(None);
    /// Warm-up jobs still making device objects.
    static BUILDING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    /// The device objects the warm-up thread made for this compute entry.
    pub(crate) fn take_built(wgsl: &str, entry: &str, minor: u8) -> Option<(ID3D12PipelineState, dxr::RootLayout)> {
        let k = prep_key(wgsl, &[(Stage::Compute, entry)], minor);
        let b = BUILT.lock().unwrap_or_else(|p| p.into_inner()).as_mut()?.remove(&k)?;
        Some((b.0, b.1))
    }

    /// Whether every pipeline of `jobs` has its shaders and the warm-up
    /// thread is done making device objects (see `RtGpu::pipelines_ready`).
    /// Never waits.
    pub(crate) fn ready(jobs: &[(String, Vec<WarmEntry>)], minor: u8) -> bool {
        if warm_failed() {
            return true;
        }
        BUILDING.load(std::sync::atomic::Ordering::Acquire) == 0
            && jobs.iter().all(|(src, es)| es.iter().all(|e| PREPARED.ready(prep_key(src, &entries(*e), minor))))
    }

    /// Starts [`prepare`] for the jobs not prepared yet; for compute entries
    /// it also makes the root signature and pipeline state there (`ctx`),
    /// so the render thread makes none (`SOR_PT_ASYNC=0`: shaders only).
    pub(crate) fn warm(jobs: Vec<(String, Vec<WarmEntry>)>, minor: u8, ctx: Arc<rhi_dx12::Context>) {
        let mut todo = Vec::new();
        for (src, es) in jobs {
            let src: Arc<str> = src.into();
            for e in es {
                if !PREPARED.known(prep_key(&src, &entries(e), minor)) {
                    todo.push((src.clone(), e));
                }
            }
        }
        let objects = sor_native::rt::pt::async_on();
        let n = todo.len();
        if objects {
            BUILDING.fetch_add(n, std::sync::atomic::Ordering::AcqRel);
        }
        let started = spawn_warm("rt_dx12", todo, move |src, e| {
            // Counted down even if this job panics (the thread ends; the
            // render thread then makes what is left itself).
            struct Done(bool);
            impl Drop for Done {
                fn drop(&mut self) {
                    if self.0 {
                        BUILDING.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
                    }
                }
            }
            let _done = Done(objects);
            let p = prepare(src, &entries(e), minor);
            if let (true, Ok(p), WarmEntry::Compute(c)) = (objects, p.as_ref(), e) {
                if let Ok(b) = crate::rt_dx12::compute_pso(&ctx, p) {
                    let k = prep_key(src, &[(Stage::Compute, c)], minor);
                    BUILT.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert_with(HashMap::new).insert(k, Built(b.0, b.1));
                }
            }
        });
        if objects && !started {
            BUILDING.fetch_sub(n, std::sync::atomic::Ordering::AcqRel);
        }
    }

    /// `rhi_dx12::rt::compile_entry` with DXC's output kept on disk.
    fn compile_entry(module: &naga::Module, stage: Stage, entry: &str, minor: u8) -> Result<Vec<u8>, String> {
        let rq = dxr::uses_ray_query(module);
        match rhi_dx12::shader::dxc() {
            Some(d) => {
                let model = Model::Sm6(if rq { minor.max(5) } else { minor }.min(7));
                let h = dxr::entry_hlsl(module, stage, entry, model)?;
                let target = model.target(stage);
                let how: &[u8] = if rq { b"dxc like wgpu" } else { b"dxc" };
                let k = key(&[b"rt_dx12 dxil v1", h.source.as_bytes(), h.entry.as_bytes(), target.as_bytes(), how]);
                disk_cached(cache_dir("dx12").as_deref(), k, || {
                    let r = if rq { d.compile_like_wgpu(&h.source, &h.entry, &target) } else { d.compile(&h.source, &h.entry, &target) };
                    r.map_err(|e| e.to_string())
                })
            }
            None if rq => Err(format!("{entry}: ray queries need DXC (dxcompiler.dll + dxil.dll from the Windows SDK, or RHI_DX12_DXC), shader model 6.5")),
            None => {
                let h = dxr::entry_hlsl(module, stage, entry, Model::Sm51)?;
                rhi_dx12::shader::fxc_compile(&h.source, &h.entry, &Model::Sm51.target(stage)).map_err(|e| e.to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn memo_ready_only_once_made() {
        static M: Memo<u32> = Memo::new();
        assert!(!M.ready(1));
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let h = std::thread::spawn(move || *M.get(1, || {
            let _ = rx.recv();
            Ok(5)
        }).unwrap());
        while !M.known(1) {
            std::thread::yield_now();
        }
        assert!(!M.ready(1), "being made is not ready");
        tx.send(()).unwrap();
        assert_eq!(h.join().unwrap(), 5);
        assert!(M.ready(1));
    }

    #[test]
    fn memo_computes_once_across_threads() {
        static M: Memo<u32> = Memo::new();
        static CALLS: AtomicU32 = AtomicU32::new(0);
        let hs: Vec<_> = (0..8)
            .map(|_| {
                std::thread::spawn(|| {
                    *M.get(7, || {
                        CALLS.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        Ok(42)
                    })
                    .unwrap()
                })
            })
            .collect();
        for h in hs {
            assert_eq!(h.join().unwrap(), 42);
        }
        assert_eq!(CALLS.load(Ordering::SeqCst), 1);
        assert!(M.known(7) && !M.known(8));
    }

    #[test]
    fn parse_is_shared_and_errors_are_kept() {
        let a = parse("@compute @workgroup_size(1) fn main() {}").unwrap();
        let b = parse("@compute @workgroup_size(1) fn main() {}").unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        assert!(parse("fn (").is_err());
        assert!(parse("fn (").is_err());
    }

    #[test]
    fn disk_cache_round_trip() {
        let dir = std::env::temp_dir().join(format!("sor-pipe-memo-{}", std::process::id()));
        let mut made = 0;
        let a = disk_cached(Some(&dir), 1, || {
            made += 1;
            Ok(vec![1, 2, 3])
        })
        .unwrap();
        let b = disk_cached(Some(&dir), 1, || {
            made += 1;
            Ok(vec![9])
        })
        .unwrap();
        assert_eq!((a, b, made), (vec![1, 2, 3], vec![1, 2, 3], 1));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

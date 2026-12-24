//! The driver's compiled Direct3D 12 pipelines, kept on disk by us.
//!
//! The driver has a cache of its own, but it does not promise to find its
//! work again after the game's exe changes (see `rhi_vk::pipe_cache`, the
//! same for Vulkan): in a new build every pipeline is compiled again the
//! first time something that needs it comes into view. On the PC one took
//! 20 to 412 ms, on the render thread, in the middle of play. What the
//! driver made is asked for once (`ID3D12PipelineState::GetCachedBlob`) and
//! written to `<exe>\shader-cache\dx12\pso\`; it depends only on the shaders,
//! the pipeline state, the graphics card and its driver, so after an update
//! only the changed pipelines are compiled. The driver refuses a blob of
//! another driver version or card, and the pipeline is then made as before.
//!
//! `SOR_DX12_PIPE_CACHE=0` turns it off; `SOR_SHADER_CACHE` = another base
//! folder, or `off`, as for the shaders.

use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"SORDXPS1";
/// Magic, length and checksum, in front of the driver's data.
const HEAD: usize = 24;
/// Blobs of old versions are never looked for again: a folder this big is
/// emptied and started again.
const MAX_BYTES: u64 = 256 << 20;

/// What a pipeline is made from, hashed.
#[derive(Clone, Copy)]
pub struct Key(u64);

impl Key {
    pub fn new(kind: &str) -> Key {
        Key(0xcbf2_9ce4_8422_2325).bytes(kind.as_bytes())
    }

    /// Adds `b` and its length.
    #[must_use]
    pub fn bytes(self, b: &[u8]) -> Key {
        let mut h = self.num(b.len() as u64).0;
        let words = b.chunks_exact(8);
        let rest = words.remainder();
        for w in words {
            let w = w.try_into().map_or(0, u64::from_le_bytes);
            h = (h ^ w).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23);
        }
        for &b in rest {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        Key(h ^ (h >> 29))
    }

    #[must_use]
    pub fn num(self, n: u64) -> Key {
        let h = (self.0 ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        Key(h ^ (h >> 32))
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

/// The base folder, or `None` when turned off.
#[cfg_attr(not(windows), allow(dead_code))]
fn cache_dir() -> Option<PathBuf> {
    if sor_fast::env::var("SOR_DX12_PIPE_CACHE").is_ok_and(|v| v.trim() == "0") {
        return None;
    }
    let base = match sor_fast::env::var("SOR_SHADER_CACHE") {
        Ok(v) if v.eq_ignore_ascii_case("off") => return None,
        Ok(v) if !v.is_empty() => PathBuf::from(v),
        _ => std::env::current_exe().ok()?.parent()?.join("shader-cache"),
    };
    Some(base.join("dx12").join("pso"))
}

fn file(dir: &Path, key: u64) -> PathBuf {
    dir.join(format!("{key:016x}.bin"))
}

/// A whole blob, or nothing: a cut or foreign file is not handed to the
/// driver.
#[cfg_attr(not(windows), allow(dead_code))]
fn load(dir: &Path, key: u64) -> Option<Vec<u8>> {
    let mut data = std::fs::read(file(dir, key)).ok()?;
    if data.len() <= HEAD || &data[..8] != MAGIC {
        return None;
    }
    let num = |at: usize| data[at..at + 8].try_into().map_or(0, u64::from_le_bytes);
    if num(8) != (data.len() - HEAD) as u64 || num(16) != Key::new("blob").bytes(&data[HEAD..]).value() {
        return None;
    }
    data.drain(..HEAD);
    Some(data)
}

#[cfg_attr(not(windows), allow(dead_code))]
fn store(dir: &Path, key: u64, blob: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut data = Vec::with_capacity(HEAD + blob.len());
    data.extend_from_slice(MAGIC);
    data.extend_from_slice(&(blob.len() as u64).to_le_bytes());
    data.extend_from_slice(&Key::new("blob").bytes(blob).value().to_le_bytes());
    data.extend_from_slice(blob);
    // Written whole under a temporary name, then renamed: a reader never
    // sees half a file.
    let f = file(dir, key);
    let tmp = f.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, &data)?;
    std::fs::rename(&tmp, &f).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Empties the folder once it holds more than `max` bytes.
#[cfg_attr(not(windows), allow(dead_code))]
fn trim(dir: &Path, max: u64) {
    let Ok(list) = std::fs::read_dir(dir) else { return };
    let files: Vec<(PathBuf, u64)> = list.flatten().filter_map(|e| Some((e.path(), e.metadata().ok().filter(|m| m.is_file())?.len()))).collect();
    if files.iter().map(|f| f.1).sum::<u64>() > max {
        for (f, _) in files {
            let _ = std::fs::remove_file(f);
        }
    }
}

#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
mod win {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc::Sender;
    use std::sync::{Mutex, OnceLock};
    use windows::core::GUID;
    use windows::Win32::Graphics::Direct3D12::*;

    /// Our hash of a root signature's serialized form, kept on the object.
    const ROOT_KEY: GUID = GUID::from_u128(0x5f0c_1a52_7b1e_4c39_9d55_6b2f_0e83_a7c1);

    static MADE: AtomicU64 = AtomicU64::new(0);
    static MADE_NS: AtomicU64 = AtomicU64::new(0);

    /// (ns, count) the driver has spent making pipelines on the render thread.
    pub fn made() -> (u64, u64) {
        (MADE_NS.load(Ordering::Relaxed), MADE.load(Ordering::Relaxed))
    }

    fn dir() -> Option<&'static PathBuf> {
        static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
        DIR.get_or_init(|| {
            let d = cache_dir()?;
            trim(&d, MAX_BYTES);
            Some(d)
        })
        .as_ref()
    }

    /// Notes what a root signature was made from, for the key of the
    /// pipelines made with it.
    pub fn note_root(root: &ID3D12RootSignature, serialized: &[u8]) {
        let k = Key::new("root").bytes(serialized).value().to_le_bytes();
        // SAFETY: eight bytes at `k`, copied by the call.
        let _ = unsafe { root.SetPrivateData(&ROOT_KEY, k.len() as u32, Some(k.as_ptr() as *const _)) };
    }

    fn root_key(root: &Option<ID3D12RootSignature>) -> Option<u64> {
        let mut k = [0u8; 8];
        let mut n = k.len() as u32;
        // SAFETY: at most `n` bytes are written to `k`.
        unsafe { root.as_ref()?.GetPrivateData(&ROOT_KEY, &mut n, Some(k.as_mut_ptr() as *mut _)) }.ok()?;
        (n == 8).then(|| u64::from_le_bytes(k))
    }

    /// SAFETY: `b` must point at its length of live bytes (or be null).
    unsafe fn code(k: Key, b: &D3D12_SHADER_BYTECODE) -> Key {
        if b.pShaderBytecode.is_null() {
            return k.num(0);
        }
        // SAFETY: the caller's.
        k.bytes(unsafe { std::slice::from_raw_parts(b.pShaderBytecode as *const u8, b.BytecodeLength) })
    }

    /// `None`: a root signature nothing is noted about; not cached.
    ///
    /// SAFETY: everything `d` points at must be live.
    unsafe fn graphics_key(d: &D3D12_GRAPHICS_PIPELINE_STATE_DESC) -> Option<Key> {
        let mut k = Key::new("graphics").num(root_key(&d.pRootSignature)?);
        // SAFETY: the caller's.
        for b in [&d.VS, &d.PS, &d.DS, &d.HS, &d.GS] {
            k = unsafe { code(k, b) };
        }
        let b = &d.BlendState;
        k = k.num(b.AlphaToCoverageEnable.0 as u64).num(b.IndependentBlendEnable.0 as u64);
        for t in &b.RenderTarget {
            k = [
                t.BlendEnable.0 as u64,
                t.LogicOpEnable.0 as u64,
                t.SrcBlend.0 as u64,
                t.DestBlend.0 as u64,
                t.BlendOp.0 as u64,
                t.SrcBlendAlpha.0 as u64,
                t.DestBlendAlpha.0 as u64,
                t.BlendOpAlpha.0 as u64,
                t.LogicOp.0 as u64,
                u64::from(t.RenderTargetWriteMask),
            ]
            .into_iter()
            .fold(k, Key::num);
        }
        let r = &d.RasterizerState;
        let z = &d.DepthStencilState;
        k = [
            u64::from(d.SampleMask),
            r.FillMode.0 as u64,
            r.CullMode.0 as u64,
            r.FrontCounterClockwise.0 as u64,
            r.DepthBias as u64,
            u64::from(r.DepthBiasClamp.to_bits()),
            u64::from(r.SlopeScaledDepthBias.to_bits()),
            r.DepthClipEnable.0 as u64,
            r.MultisampleEnable.0 as u64,
            r.AntialiasedLineEnable.0 as u64,
            u64::from(r.ForcedSampleCount),
            r.ConservativeRaster.0 as u64,
            z.DepthEnable.0 as u64,
            z.DepthWriteMask.0 as u64,
            z.DepthFunc.0 as u64,
            z.StencilEnable.0 as u64,
            u64::from(z.StencilReadMask),
            u64::from(z.StencilWriteMask),
            d.IBStripCutValue.0 as u64,
            d.PrimitiveTopologyType.0 as u64,
            u64::from(d.NumRenderTargets),
            d.DSVFormat.0 as u64,
            u64::from(d.SampleDesc.Count),
            u64::from(d.SampleDesc.Quality),
            d.Flags.0 as u64,
        ]
        .into_iter()
        .fold(k, Key::num);
        for f in [&z.FrontFace, &z.BackFace] {
            k = k.num(f.StencilFailOp.0 as u64).num(f.StencilDepthFailOp.0 as u64).num(f.StencilPassOp.0 as u64).num(f.StencilFunc.0 as u64);
        }
        k = d.RTVFormats.iter().fold(k, |k, f| k.num(f.0 as u64));
        k = k.num(u64::from(d.InputLayout.NumElements));
        if d.InputLayout.NumElements > 0 {
            // SAFETY: the caller's; names are NUL-terminated.
            for e in unsafe { std::slice::from_raw_parts(d.InputLayout.pInputElementDescs, d.InputLayout.NumElements as usize) } {
                k = k
                    .bytes(unsafe { e.SemanticName.as_bytes() })
                    .num(u64::from(e.SemanticIndex))
                    .num(e.Format.0 as u64)
                    .num(u64::from(e.InputSlot))
                    .num(u64::from(e.AlignedByteOffset))
                    .num(e.InputSlotClass.0 as u64)
                    .num(u64::from(e.InstanceDataStepRate));
            }
        }
        Some(k)
    }

    /// Hands a new pipeline to the thread that asks the driver for its data
    /// and writes it.
    fn keep(key: u64, pso: &ID3D12PipelineState) {
        type Item = (u64, ID3D12PipelineState);
        static TX: OnceLock<Option<Mutex<Sender<Item>>>> = OnceLock::new();
        let tx = TX.get_or_init(|| {
            let d = dir()?;
            let (tx, rx) = std::sync::mpsc::channel::<Item>();
            std::thread::Builder::new()
                .name("sor-dx12-pso".into())
                .spawn(move || {
                    for (key, pso) in rx {
                        // SAFETY: a live pipeline; the blob is read while held.
                        let Ok(blob) = (unsafe { pso.GetCachedBlob() }) else { continue };
                        let bytes = unsafe { std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()) };
                        let _ = store(d, key, bytes);
                    }
                })
                .ok()
                .map(|_| Mutex::new(tx))
        });
        if let Some(tx) = tx {
            let _ = tx.lock().unwrap_or_else(|p| p.into_inner()).send((key, pso.clone()));
        }
    }

    fn make(key: Option<Key>, what: &str, create: impl Fn(D3D12_CACHED_PIPELINE_STATE) -> windows::core::Result<ID3D12PipelineState>) -> windows::core::Result<ID3D12PipelineState> {
        let t0 = std::time::Instant::now();
        let key = key.map(Key::value).filter(|_| dir().is_some());
        let blob = key.and_then(|k| load(dir()?, k));
        let kept = blob.as_ref().and_then(|b| {
            // Another driver version or card: an error, and made anew below.
            create(D3D12_CACHED_PIPELINE_STATE { pCachedBlob: b.as_ptr() as *const _, CachedBlobSizeInBytes: b.len() }).ok()
        });
        let from_disk = kept.is_some();
        let pso = match kept {
            Some(p) => p,
            None => create(D3D12_CACHED_PIPELINE_STATE::default())?,
        };
        let took = t0.elapsed();
        if let (Some(k), false) = (key, from_disk) {
            keep(k, &pso);
        }
        // Only what the picture waited for: other threads make them ahead.
        if std::thread::current().name() == Some("sor-render") {
            MADE_NS.fetch_add(took.as_nanos() as u64, Ordering::Relaxed);
            MADE.fetch_add(1, Ordering::Relaxed);
        }
        let ms = took.as_secs_f64() * 1000.0;
        if ms > 20.0 {
            let th = std::thread::current();
            let src = if from_disk { "read from disk" } else { "made" };
            eprintln!("rhi-dx12: the driver took {ms:.0} ms for a {what} pipeline ({src}, thread {})", th.name().unwrap_or("?"));
        }
        Ok(pso)
    }

    /// `CreateGraphicsPipelineState` through the cache.
    ///
    /// # Safety
    /// As the device's own: every pointer in `d` is live through the call.
    pub unsafe fn graphics(dev: &ID3D12Device, d: &mut D3D12_GRAPHICS_PIPELINE_STATE_DESC) -> windows::core::Result<ID3D12PipelineState> {
        // SAFETY: the caller's.
        let key = unsafe { graphics_key(d) };
        let d = std::cell::RefCell::new(d);
        make(key, "graphics", |cached| {
            let mut d = d.borrow_mut();
            d.CachedPSO = cached;
            // SAFETY: the caller's; the blob lives in `make`.
            let r = unsafe { dev.CreateGraphicsPipelineState(&**d) };
            d.CachedPSO = Default::default();
            r
        })
    }

    /// `CreateComputePipelineState` through the cache.
    ///
    /// # Safety
    /// As [`graphics`].
    pub unsafe fn compute(dev: &ID3D12Device, d: &mut D3D12_COMPUTE_PIPELINE_STATE_DESC) -> windows::core::Result<ID3D12PipelineState> {
        // SAFETY: the caller's.
        let key = root_key(&d.pRootSignature).map(|r| unsafe { code(Key::new("compute").num(r).num(d.Flags.0 as u64), &d.CS) });
        let d = std::cell::RefCell::new(d);
        make(key, "compute", |cached| {
            let mut d = d.borrow_mut();
            d.CachedPSO = cached;
            // SAFETY: the caller's; the blob lives in `make`.
            let r = unsafe { dev.CreateComputePipelineState(&**d) };
            d.CachedPSO = Default::default();
            r
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sor-pso-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn blobs_come_back_whole_or_not_at_all() {
        let d = temp("whole");
        assert!(load(&d, 7).is_none());
        store(&d, 7, b"what the driver made").unwrap();
        assert_eq!(load(&d, 7).as_deref(), Some(&b"what the driver made"[..]));
        assert!(load(&d, 8).is_none());
        // Cut short, then a changed byte.
        let f = file(&d, 7);
        let good = std::fs::read(&f).unwrap();
        std::fs::write(&f, &good[..good.len() - 1]).unwrap();
        assert!(load(&d, 7).is_none());
        let mut bad = good.clone();
        *bad.last_mut().unwrap() ^= 1;
        std::fs::write(&f, &bad).unwrap();
        assert!(load(&d, 7).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_full_folder_starts_again() {
        let d = temp("trim");
        for k in 0..4 {
            store(&d, k, &[k as u8; 1000]).unwrap();
        }
        trim(&d, 10_000);
        assert!((0..4).all(|k| load(&d, k).is_some()));
        trim(&d, 3_000);
        assert!((0..4).all(|k| load(&d, k).is_none()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn keys_tell_parts_apart() {
        let k = |a: &[u8], b: &[u8]| Key::new("graphics").bytes(a).bytes(b).value();
        assert_eq!(k(b"vs", b"ps"), k(b"vs", b"ps"));
        assert_ne!(k(b"vs", b"ps"), k(b"vsp", b"s"));
        assert_ne!(k(b"vs", b""), k(b"", b"vs"));
        assert_ne!(Key::new("a").num(1).num(2).value(), Key::new("a").num(2).num(1).value());
        assert_ne!(Key::new("compute").value(), Key::new("graphics").value());
    }
}

//! The driver's compiled pipelines, kept on disk by us.
//!
//! The driver has a cache of its own, but it does not promise to find its
//! work again after the game's exe changes: the first Vulkan start of the
//! Dec 22 build stood still for about 5 s in the town and in the arena while
//! every pipeline was compiled again. A `VkPipelineCache` written to
//! `<exe>\shader-cache\vk\` depends only on the shaders, the pipeline state,
//! the graphics card and its driver, so after an update only the changed
//! pipelines are compiled.
//!
//! `SOR_VK_PIPE_CACHE=0` turns it off; `SOR_SHADER_CACHE` = another base
//! folder, or `off`, as for the Direct3D 12 shaders.

use crate::Context;
use ash::vk;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

const MAGIC: &[u8; 8] = b"SORVKPC1";
/// Magic, length and checksum, in front of the driver's data.
const HEAD: usize = 24;
/// Pipelines of old versions are never dropped from the data, so a file this
/// big is left behind and started again.
const MAX_BYTES: u64 = 256 << 20;
/// Written once no pipeline has been made for this long.
const QUIET: Duration = Duration::from_secs(3);

pub(crate) struct PipeCache {
    pub raw: vk::PipelineCache,
    file: Option<PathBuf>,
    /// Pipelines made since the start.
    made: AtomicU64,
    /// `made` at the last look, and the checksum of the data on disk.
    saved: Mutex<(u64, u64)>,
}

fn file_for(p: &vk::PhysicalDeviceProperties) -> Option<PathBuf> {
    if sor_fast::env::var("SOR_VK_PIPE_CACHE").as_deref() == Ok("0") {
        return None;
    }
    let base = match sor_fast::env::var("SOR_SHADER_CACHE") {
        Ok(v) if v.eq_ignore_ascii_case("off") => return None,
        Ok(v) if !v.is_empty() => PathBuf::from(v),
        _ => std::env::current_exe().ok()?.parent()?.join("shader-cache"),
    };
    Some(base.join("vk").join(format!("pipelines-{:04x}-{:04x}.bin", p.vendor_id, p.device_id)))
}

fn checksum(data: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let words = data.chunks_exact(8);
    let rest = words.remainder();
    for w in words {
        let w = w.try_into().map_or(0, u64::from_le_bytes);
        h = (h ^ w).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23);
    }
    for &b in rest {
        h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn pack(data: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(HEAD + data.len());
    v.extend_from_slice(MAGIC);
    v.extend_from_slice(&(data.len() as u64).to_le_bytes());
    v.extend_from_slice(&checksum(data).to_le_bytes());
    v.extend_from_slice(data);
    v
}

/// The driver's data out of a file, if the file is whole and was made by this
/// card and driver. Drivers check their own header but not the rest, so a
/// damaged file must not reach them.
fn unpack<'a>(file: &'a [u8], vendor: u32, device: u32, uuid: &[u8; vk::UUID_SIZE]) -> Option<&'a [u8]> {
    let data = file.get(HEAD..)?;
    let word = |at: usize| file[at..at + 8].try_into().map(u64::from_le_bytes).ok();
    if &file[..8] != MAGIC || word(8)? != data.len() as u64 || word(16)? != checksum(data) {
        return None;
    }
    // VkPipelineCacheHeaderVersionOne: size, version, vendor, device, UUID.
    let id = |at: usize| data.get(at..at + 4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes);
    (id(8)? == vendor && id(12)? == device && data.get(16..32)? == uuid).then_some(data)
}

fn write_whole(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    let done = std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, file));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

impl PipeCache {
    /// No cache: every pipeline is made as if there were none.
    fn none() -> Self {
        PipeCache { raw: vk::PipelineCache::null(), file: None, made: AtomicU64::new(0), saved: Mutex::new((0, 0)) }
    }

    pub fn open(device: &ash::Device, props: &vk::PhysicalDeviceProperties) -> Self {
        let Some(file) = file_for(props) else { return Self::none() };
        let t = Instant::now();
        let bytes = match std::fs::metadata(&file) {
            Ok(m) if m.len() <= MAX_BYTES => std::fs::read(&file).unwrap_or_default(),
            _ => Vec::new(),
        };
        let data = unpack(&bytes, props.vendor_id, props.device_id, &props.pipeline_cache_uuid).unwrap_or(&[]);
        let make = |data: &[u8]| {
            let ci = vk::PipelineCacheCreateInfo::default().initial_data(data);
            // SAFETY: a valid device; the data is whole and this driver's own.
            unsafe { device.create_pipeline_cache(&ci, None) }
        };
        let Ok(raw) = make(data).or_else(|_| make(&[])) else { return Self::none() };
        eprintln!("vk pipelines kept on disk: {} KB read in {:.1} ms", data.len() >> 10, t.elapsed().as_secs_f64() * 1e3);
        PipeCache { raw, file: Some(file), made: AtomicU64::new(0), saved: Mutex::new((0, checksum(data))) }
    }

    /// A pipeline was made through the cache.
    pub fn note(&self) {
        self.made.fetch_add(1, Ordering::Relaxed);
    }

    /// Writes the pipelines made since the last time, if any.
    pub fn save(&self, device: &ash::Device) {
        let Some(file) = &self.file else { return };
        let mut saved = self.saved.lock().unwrap();
        let made = self.made.load(Ordering::Relaxed);
        if made == saved.0 {
            return;
        }
        // Tried once per batch, whether or not it works.
        saved.0 = made;
        // SAFETY: the cache is alive as long as `self`; reading it is allowed
        // while other threads make pipelines with it.
        let Ok(data) = (unsafe { device.get_pipeline_cache_data(self.raw) }) else { return };
        let sum = checksum(&data);
        if sum == saved.1 {
            return; // every one of them came from the file
        }
        match write_whole(file, &pack(&data)) {
            Ok(()) => {
                saved.1 = sum;
                log::info!("vk pipelines kept on disk: {} KB written", data.len() >> 10);
            }
            Err(e) => eprintln!("vk pipelines not kept on disk ({}): {e}", file.display()),
        }
    }
}

/// See [`Context::keep_pipelines`].
pub(crate) fn start_saver(ctx: &Arc<Context>) {
    if ctx.pipe_cache.file.is_none() {
        return;
    }
    let weak: Weak<Context> = Arc::downgrade(ctx);
    let run = move || {
        let mut last = 0;
        loop {
            std::thread::sleep(QUIET);
            let Some(ctx) = weak.upgrade() else { return };
            let made = ctx.pipe_cache.made.load(Ordering::Relaxed);
            if made == last {
                ctx.pipe_cache.save(&ctx.device);
            }
            last = made;
        }
    };
    if let Err(e) = std::thread::Builder::new().name("vk-pipelines-save".into()).spawn(run) {
        eprintln!("vk pipelines are kept on disk only on exit ({e})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: [u8; 16] = [7; 16];

    fn driver_data(body: &[u8]) -> Vec<u8> {
        let mut d = Vec::new();
        for v in [32u32, 1, 0x10de, 0x2c02] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        d.extend_from_slice(&UUID);
        d.extend_from_slice(body);
        d
    }

    #[test]
    fn whole_files_from_this_driver_only() {
        let data = driver_data(b"compiled code, not a multiple of 8");
        let file = pack(&data);
        assert_eq!(unpack(&file, 0x10de, 0x2c02, &UUID), Some(&data[..]));
        assert_eq!(unpack(&file, 0x1002, 0x2c02, &UUID), None);
        assert_eq!(unpack(&file, 0x10de, 0x2c02, &[8; 16]), None, "another driver version");
        for cut in [0, 5, HEAD, HEAD + 10, file.len() - 1] {
            assert_eq!(unpack(&file[..cut], 0x10de, 0x2c02, &UUID), None, "cut at {cut}");
        }
        for at in [0, 9, 17, HEAD + 40, file.len() - 1] {
            let mut bad = file.clone();
            bad[at] ^= 1;
            assert_eq!(unpack(&bad, 0x10de, 0x2c02, &UUID), None, "damaged at {at}");
        }
    }
}

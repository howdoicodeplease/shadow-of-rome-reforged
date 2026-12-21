//! GPU block compression for texture-pack textures (F1 > Advanced >
//! Renderer > "Texture compression", display.ini `texture_compression`).
//!
//! Pack textures (upscaled colours, material map layers) are 2x-4x the
//! game's size, so their RGBA8 copies are most of the native renderer's
//! texture memory. BC7 keeps 4 channels in 1 byte per texel instead of 4:
//! a quarter of the video memory, sampled directly by every desktop GPU
//! (Vulkan `textureCompressionBC`, every Direct3D 12 device; the Steam
//! Deck's too).
//!
//! Encoding is slow (tenths of a second per megapixel), so it never runs
//! on the render thread. A texture's first upload stays RGBA8 and is
//! queued for the encoder threads ([`request`]); the result is written to
//! the cache folder (`texture-cache/` beside the exe, zstd on disk), and
//! renderers swap it in when [`finished`] names it. Every later upload of
//! the same texels reads the cache ([`get`]). Entries are keyed by a hash
//! of the RGBA8 texels, size, mips and layer, so any change to a pack
//! file or a setting that changes texels (texture set, edge repair) simply
//! makes a new entry. The folder is capped ([`cap_bytes`]); the oldest
//! entries go first.
//!
//! `tools`: `--prebuild` fills the cache ahead of play (see the
//! `sor-texcomp` binary).

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// Texture compression on (the setting). Off: renderers upload RGBA8 as
/// before and drop their compressed copies.
pub static ON: AtomicBool = AtomicBool::new(true);

/// Bumped each time [`ON`] changes, so renderers notice and redo uploads.
pub static GEN: AtomicU64 = AtomicU64::new(0);

/// Turns compression on or off (renderers redo their pack uploads).
pub fn set_on(on: bool) {
    if ON.swap(on, Relaxed) != on {
        GEN.fetch_add(1, Relaxed);
    }
}

pub fn on() -> bool {
    ON.load(Relaxed) && std::env::var("SOR_TEXCOMP").map_or(true, |v| v.trim() != "0")
}

/// What a texture holds: picks the encoder settings. All are BC7 (four
/// channels: the native renderer packs normal + strand angle and
/// roughness/metal/AO/subsurface into RGBA layers).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    /// A pack colour (alpha in the GS range, 0x80 opaque).
    Colour,
    /// Material normal layer (xyz + strand angle in alpha).
    Normal,
    /// Material roughness/metal/AO/subsurface layer.
    Rmas,
}

impl Layer {
    fn code(self) -> u8 {
        match self {
            Layer::Colour => 0,
            Layer::Normal => 1,
            Layer::Rmas => 2,
        }
    }
}

/// Encoder effort. The cache is keyed by texels only, so either fills it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effort {
    /// In-game background threads.
    Fast,
    /// The prebuild tool (about twice as slow, ~0.3-0.5 dB better).
    Best,
}

/// Bytes per 4x4 BC7 block.
pub const BLOCK: usize = 16;

/// Mip levels as BC7 blocks: (width, height, blocks) from level 0 down.
/// Block rows are tightly packed, `ceil(w/4)` blocks per row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compressed {
    pub width: u32,
    pub height: u32,
    pub levels: Vec<(u32, u32, Vec<u8>)>,
}

impl Compressed {
    pub fn bytes(&self) -> usize {
        self.levels.iter().map(|l| l.2.len()).sum()
    }
}

/// Builds RGBA8 mip levels (level 0 first) the way the renderer does, so
/// compressed and plain uploads hold the same picture.
pub type MipFn = fn(u32, u32, &[u8], bool) -> Vec<(u32, u32, Vec<u8>)>;

/// Whether a texture of this size can be compressed: BC needs level 0 in
/// whole 4x4 blocks (Direct3D 12 requires it). Small ones gain nothing.
pub fn eligible(width: u32, height: u32) -> bool {
    width % 4 == 0 && height % 4 == 0 && width * height >= 32 * 32
}

/// The cache key of a texture's texels.
pub fn key(layer: Layer, width: u32, height: u32, rgba: &[u8], mips: bool) -> u64 {
    let h = twox_hash::XxHash3_64::oneshot(rgba);
    let meta = (u64::from(width) << 40)
        ^ (u64::from(height) << 16)
        ^ (u64::from(layer.code()) << 4)
        ^ u64::from(mips)
        ^ (FORMAT_VERSION << 60);
    h ^ meta.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// Changes when the encoding or file format changes (old entries miss).
const FORMAT_VERSION: u64 = 1;

/// Encodes RGBA8 mip levels to BC7.
pub fn encode_levels(levels: &[(u32, u32, Vec<u8>)], layer: Layer, effort: Effort) -> Compressed {
    let settings = match (effort, layer) {
        (Effort::Fast, _) => intel_tex_2::bc7::alpha_fast_settings(),
        (Effort::Best, Layer::Normal) => intel_tex_2::bc7::alpha_slow_settings(),
        (Effort::Best, _) => intel_tex_2::bc7::alpha_basic_settings(),
    };
    let out = levels
        .iter()
        .map(|(w, h, data)| {
            let (pw, ph, padded) = pad4(*w, *h, data);
            let surf = intel_tex_2::RgbaSurface {
                data: &padded,
                width: pw,
                height: ph,
                stride: pw * 4,
            };
            let mut blocks = intel_tex_2::bc7::compress_blocks(&settings, &surf);
            if layer == Layer::Colour {
                let n = alpha::repair(pw, ph, &padded, &mut blocks);
                STATS.alpha_fixed.fetch_add(n as u64, Relaxed);
            }
            (*w, *h, blocks)
        })
        .collect();
    Compressed {
        width: levels[0].0,
        height: levels[0].1,
        levels: out,
    }
}

/// Encodes a texture (mips built by `mips_fn` when `mips`).
pub fn encode(
    width: u32,
    height: u32,
    rgba: &[u8],
    mips: bool,
    mips_fn: MipFn,
    layer: Layer,
    effort: Effort,
) -> Compressed {
    encode_levels(&mips_fn(width, height, rgba, mips), layer, effort)
}

/// A level grown to whole 4x4 blocks by repeating its last row/column
/// (mips below 4x4 still take one whole block).
fn pad4(w: u32, h: u32, data: &[u8]) -> (u32, u32, std::borrow::Cow<'_, [u8]>) {
    let (pw, ph) = (w.next_multiple_of(4).max(4), h.next_multiple_of(4).max(4));
    if (pw, ph) == (w, h) {
        return (w, h, std::borrow::Cow::Borrowed(data));
    }
    let mut out = vec![0u8; (pw * ph * 4) as usize];
    for y in 0..ph {
        for x in 0..pw {
            let (sx, sy) = (x.min(w - 1), y.min(h - 1));
            let s = ((sy * w + sx) * 4) as usize;
            let d = ((y * pw + x) * 4) as usize;
            out[d..d + 4].copy_from_slice(&data[s..s + 4]);
        }
    }
    (pw, ph, std::borrow::Cow::Owned(out))
}

// ---------------------------------------------------------------- cache

const MAGIC: &[u8; 8] = b"SORBC7\x00\x01";

fn to_file(c: &Compressed) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&c.width.to_le_bytes());
    out.extend_from_slice(&c.height.to_le_bytes());
    out.extend_from_slice(&(c.levels.len() as u32).to_le_bytes());
    for (w, h, b) in &c.levels {
        out.extend_from_slice(&w.to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes());
        out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    }
    let mut all = Vec::with_capacity(c.bytes());
    for l in &c.levels {
        all.extend_from_slice(&l.2);
    }
    out.extend(zstd::bulk::compress(&all, 9).unwrap_or_default());
    out
}

fn from_file(data: &[u8]) -> Option<Compressed> {
    let rd = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
    };
    if data.get(..8)? != MAGIC {
        return None;
    }
    let (width, height, n) = (rd(8)?, rd(12)?, rd(16)? as usize);
    if n == 0 || n > 16 {
        return None;
    }
    let mut dims = Vec::with_capacity(n);
    let mut total = 0usize;
    for i in 0..n {
        let at = 20 + i * 12;
        let (w, h, len) = (rd(at)?, rd(at + 4)?, rd(at + 8)? as usize);
        if len != (w.div_ceil(4) * h.div_ceil(4)) as usize * BLOCK {
            return None;
        }
        total += len;
        dims.push((w, h, len));
    }
    let all = zstd::bulk::decompress(&data[20 + n * 12..], total).ok()?;
    if all.len() != total {
        return None;
    }
    let mut at = 0;
    let levels = dims
        .into_iter()
        .map(|(w, h, len)| {
            at += len;
            (w, h, all[at - len..at].to_vec())
        })
        .collect();
    Some(Compressed {
        width,
        height,
        levels,
    })
}

/// The cache folder: `SOR_TEXCACHE_DIR`, else `texture-cache` beside the
/// exe.
pub fn cache_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("SOR_TEXCACHE_DIR") {
        return PathBuf::from(d);
    }
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("texture-cache")
}

/// Cache size cap in bytes: `SOR_TEXCACHE_MB`, default 3 GB (the oldest
/// entries go when it is passed).
pub fn cap_bytes() -> u64 {
    std::env::var("SOR_TEXCACHE_MB")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(3072)
        << 20
}

fn file_of(dir: &Path, key: u64) -> PathBuf {
    dir.join(format!("{:02x}", key >> 56))
        .join(format!("{key:016x}.bc7"))
}

struct Index {
    dir: PathBuf,
    /// Key -> (bytes on disk, write order for eviction).
    have: HashMap<u64, (u64, u64)>,
    total: u64,
    order: u64,
}

impl Index {
    fn load(dir: PathBuf) -> Index {
        let mut files = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for sub in rd.flatten() {
                let Ok(inner) = std::fs::read_dir(sub.path()) else {
                    continue;
                };
                for f in inner.flatten() {
                    let name = f.file_name();
                    let Some(k) = name
                        .to_str()
                        .and_then(|n| n.strip_suffix(".bc7"))
                        .and_then(|n| u64::from_str_radix(n, 16).ok())
                    else {
                        continue;
                    };
                    let Ok(m) = f.metadata() else { continue };
                    let t = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_secs());
                    files.push((t, k, m.len()));
                }
            }
        }
        files.sort();
        let mut ix = Index {
            dir,
            have: HashMap::new(),
            total: 0,
            order: 0,
        };
        for (_, k, len) in files {
            ix.order += 1;
            ix.have.insert(k, (len, ix.order));
            ix.total += len;
        }
        ix
    }

    fn evict(&mut self, cap: u64) {
        if self.total <= cap {
            return;
        }
        let mut by_age: Vec<(u64, u64, u64)> = self
            .have
            .iter()
            .map(|(&k, &(len, o))| (o, k, len))
            .collect();
        by_age.sort();
        for (_, k, len) in by_age {
            if self.total <= cap / 10 * 9 {
                break;
            }
            let _ = std::fs::remove_file(file_of(&self.dir, k));
            self.have.remove(&k);
            self.total -= len;
        }
    }
}

fn index() -> &'static Mutex<Index> {
    static IX: OnceLock<Mutex<Index>> = OnceLock::new();
    IX.get_or_init(|| Mutex::new(Index::load(cache_dir())))
}

/// Writes an entry into the cache folder (whole file, then renamed, so a
/// reader never sees half of one).
pub fn store(key: u64, c: &Compressed) -> std::io::Result<()> {
    let data = to_file(c);
    let dir = index()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .dir
        .clone();
    let path = file_of(&dir, key);
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&data)?;
    }
    std::fs::rename(&tmp, &path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    let mut ix = index().lock().unwrap_or_else(|e| e.into_inner());
    ix.order += 1;
    let o = ix.order;
    if let Some((old, _)) = ix.have.insert(key, (data.len() as u64, o)) {
        ix.total -= old;
    }
    ix.total += data.len() as u64;
    ix.evict(cap_bytes());
    Ok(())
}

/// Whether the cache holds `key` (no disk access).
pub fn has(key: u64) -> bool {
    index()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .have
        .contains_key(&key)
}

/// A cached texture, if the cache holds it and it reads back whole.
pub fn get(key: u64) -> Option<Compressed> {
    let path = {
        let ix = index().lock().unwrap_or_else(|e| e.into_inner());
        ix.have.contains_key(&key).then(|| file_of(&ix.dir, key))?
    };
    let c = std::fs::read(&path).ok().and_then(|d| from_file(&d));
    if c.is_none() {
        // Damaged or gone: forget it, so it is made again.
        let mut ix = index().lock().unwrap_or_else(|e| e.into_inner());
        if let Some((len, _)) = ix.have.remove(&key) {
            ix.total -= len;
        }
        let _ = std::fs::remove_file(&path);
    }
    STATS.hits.fetch_add(c.is_some() as u64, Relaxed);
    c
}

/// (entries, bytes on disk) in the cache now.
pub fn cache_size() -> (usize, u64) {
    let ix = index().lock().unwrap_or_else(|e| e.into_inner());
    (ix.have.len(), ix.total)
}

// --------------------------------------------------------------- encoder

struct Job {
    key: u64,
    layer: Layer,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    mips: bool,
    mips_fn: MipFn,
}

struct Queue {
    jobs: Mutex<(VecDeque<Job>, HashSet<u64>)>,
    ready: Condvar,
    done: Mutex<Vec<u64>>,
}

fn queue() -> &'static Arc<Queue> {
    static Q: OnceLock<Arc<Queue>> = OnceLock::new();
    Q.get_or_init(|| {
        let q = Arc::new(Queue {
            jobs: Mutex::new((VecDeque::new(), HashSet::new())),
            ready: Condvar::new(),
            done: Mutex::new(Vec::new()),
        });
        let n = std::env::var("SOR_TEXCOMP_THREADS")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or_else(|| {
                std::thread::available_parallelism()
                    .map_or(2, |n| n.get() / 4)
                    .clamp(1, 6)
            });
        for i in 0..n {
            let q = Arc::clone(&q);
            let _ = std::thread::Builder::new()
                .name(format!("texture compress {i}"))
                .spawn(move || worker(&q));
        }
        q
    })
}

fn worker(q: &Queue) {
    loop {
        let job = {
            let mut g = q.jobs.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(j) = g.0.pop_front() {
                    break j;
                }
                g = q.ready.wait(g).unwrap_or_else(|e| e.into_inner());
            }
        };
        let t = std::time::Instant::now();
        let c = encode(
            job.width,
            job.height,
            &job.rgba,
            job.mips,
            job.mips_fn,
            job.layer,
            Effort::Fast,
        );
        let ok = store(job.key, &c);
        STATS.encoded.fetch_add(1, Relaxed);
        STATS
            .encode_us
            .fetch_add(t.elapsed().as_micros() as u64, Relaxed);
        if let Err(e) = &ok {
            eprintln!("texture compression: cannot write the cache ({e})");
        }
        // Done before it leaves the queue, so `queued() == 0` means every
        // key is in `finished`.
        if ok.is_ok() {
            q.done
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(job.key);
        }
        q.jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .1
            .remove(&job.key);
    }
}

/// Queues a texture for compression (once per key; nothing if cached).
/// Its key shows up in [`finished`] when the cache holds it.
#[allow(clippy::too_many_arguments)]
pub fn request(
    key: u64,
    layer: Layer,
    width: u32,
    height: u32,
    rgba: &[u8],
    mips: bool,
    mips_fn: MipFn,
) {
    if has(key) {
        return;
    }
    let q = queue();
    let mut g = q.jobs.lock().unwrap_or_else(|e| e.into_inner());
    if g.1.insert(key) {
        g.0.push_back(Job {
            key,
            layer,
            width,
            height,
            rgba: rgba.to_vec(),
            mips,
            mips_fn,
        });
        q.ready.notify_one();
    }
}

/// Keys compressed since `cursor` (start at 0; each reader keeps its
/// own, so two renderers never take each other's).
pub fn finished_since(cursor: &mut usize) -> Vec<u64> {
    if !QUEUE_STARTED.load(Relaxed) {
        return Vec::new();
    }
    let done = queue().done.lock().unwrap_or_else(|e| e.into_inner());
    let new = done.get(*cursor..).map(<[u64]>::to_vec).unwrap_or_default();
    *cursor = done.len();
    new
}

static QUEUE_STARTED: AtomicBool = AtomicBool::new(false);

/// Textures waiting for or being compressed.
pub fn queued() -> usize {
    if !QUEUE_STARTED.load(Relaxed) {
        return 0;
    }
    queue()
        .jobs
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .1
        .len()
}

/// Looks `rgba` up: the compressed copy if cached, else queues it and
/// gives None (upload RGBA8 now, swap when [`finished`] names the key).
#[allow(clippy::too_many_arguments)]
pub fn lookup(
    layer: Layer,
    width: u32,
    height: u32,
    rgba: &[u8],
    mips: bool,
    mips_fn: MipFn,
) -> (u64, Option<Compressed>) {
    let k = key(layer, width, height, rgba, mips);
    (k, lookup_keyed(k, layer, width, height, rgba, mips, mips_fn))
}

/// [`lookup`] with the key already worked out ([`key`]).
#[allow(clippy::too_many_arguments)]
pub fn lookup_keyed(
    k: u64,
    layer: Layer,
    width: u32,
    height: u32,
    rgba: &[u8],
    mips: bool,
    mips_fn: MipFn,
) -> Option<Compressed> {
    if let Some(c) = get(k) {
        return Some(c);
    }
    QUEUE_STARTED.store(true, Relaxed);
    request(k, layer, width, height, rgba, mips, mips_fn);
    STATS.misses.fetch_add(1, Relaxed);
    None
}

#[derive(Default)]
pub struct Stats {
    pub hits: AtomicU64,
    pub misses: AtomicU64,
    pub encoded: AtomicU64,
    pub encode_us: AtomicU64,
    /// Bytes of compressed textures uploaded / RGBA8 bytes they replace.
    pub gpu_bytes: AtomicU64,
    pub rgba_bytes: AtomicU64,
    /// Bytes of pack textures uploaded uncompressed (RGBA8, all levels).
    pub plain_bytes: AtomicU64,
    /// Colour blocks rewritten so their alpha comes back exact.
    pub alpha_fixed: AtomicU64,
}

pub static STATS: Stats = Stats {
    hits: AtomicU64::new(0),
    misses: AtomicU64::new(0),
    encoded: AtomicU64::new(0),
    encode_us: AtomicU64::new(0),
    gpu_bytes: AtomicU64::new(0),
    rgba_bytes: AtomicU64::new(0),
    plain_bytes: AtomicU64::new(0),
    alpha_fixed: AtomicU64::new(0),
};

/// Renderers call this per compressed upload (for the stats line).
pub fn note_upload(c: &Compressed) {
    STATS.gpu_bytes.fetch_add(c.bytes() as u64, Relaxed);
    let rgba: u64 = c
        .levels
        .iter()
        .map(|(w, h, _)| u64::from(*w) * u64::from(*h) * 4)
        .sum();
    STATS.rgba_bytes.fetch_add(rgba, Relaxed);
}

/// Renderers call this per pack texture uploaded as RGBA8.
pub fn note_plain(width: u32, height: u32, mips: bool) {
    let (mut w, mut h, mut b) = (u64::from(width), u64::from(height), 0u64);
    loop {
        b += w * h * 4;
        if !mips || (w == 1 && h == 1) {
            break;
        }
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
    }
    STATS.plain_bytes.fetch_add(b, Relaxed);
}

/// One line for logs (`SOR_TEXCOMP_LOG=1`).
pub fn stats_line() -> String {
    let s = &STATS;
    let (n, b) = cache_size();
    format!(
        "texture compression: {} cache hits, {} queued ({} waiting), {} encoded ({:.1} s), BC7 uploads {:.0} MB instead of {:.0} MB, plain pack uploads {:.0} MB, cache {n} entries {:.0} MB",
        s.hits.load(Relaxed),
        s.misses.load(Relaxed),
        queued(),
        s.encoded.load(Relaxed),
        s.encode_us.load(Relaxed) as f64 / 1e6,
        s.gpu_bytes.load(Relaxed) as f64 / 1e6,
        s.rgba_bytes.load(Relaxed) as f64 / 1e6,
        s.plain_bytes.load(Relaxed) as f64 / 1e6,
        b as f64 / 1e6
    )
}

/// Decodes BC7 blocks back to RGBA8 (tests and the comparison tool).
pub fn decode_bc7(w: u32, h: u32, blocks: &[u8]) -> Vec<u8> {
    let bw = w.div_ceil(4) as usize;
    let mut out = vec![0u8; (w * h * 4) as usize];
    for (i, b) in blocks.chunks_exact(BLOCK).enumerate() {
        let mut px = [0u8; 64];
        bcdec_rs::bc7(b, &mut px, 16);
        let (bx, by) = (i % bw, i / bw);
        for j in 0..16 {
            let (x, y) = (bx * 4 + j % 4, by * 4 + j / 4);
            if x < w as usize && y < h as usize {
                let o = (y * w as usize + x) * 4;
                out[o..o + 4].copy_from_slice(&px[j * 4..j * 4 + 4]);
            }
        }
    }
    out
}

pub mod alpha;

#[cfg(test)]
mod tests;

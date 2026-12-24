//! Texture-pack textures uploaded BC7-compressed (`sor-texcomp`, F1 >
//! Advanced > Renderer > "Texture compression").
//!
//! Both backends keep one [`PackTex`]: an upload into a slot (a pack
//! colour or one of a texture's two material layers) takes the cached
//! compressed copy when there is one; otherwise the slot gets RGBA8 now
//! and its texels go to the encoder threads. [`PackTex::poll`] (each
//! frame) hands back the slots whose compressed copy is ready, to swap in,
//! and says when the setting changed so every pack slot is uploaded again
//! the new way.

use sor_fast::{HashMap, HashSet};

use sor_texcomp::{Compressed, Layer};

/// Where a pack texture goes in a backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    /// A pack colour under a texture key.
    Texture(u64),
    /// A material normal layer under a texture key.
    Normal(u64),
    /// A material roughness/metal/AO/subsurface layer under a texture key.
    Rmas(u64),
}

#[derive(Default)]
pub struct PackTex {
    gen: u64,
    /// The cache key each slot shows or waits for.
    current: HashMap<Slot, u64>,
    /// Slots waiting for a cache key.
    waiting: HashMap<u64, Vec<Slot>>,
    /// Texture keys with pack uploads (colour or material), to upload again
    /// when the setting changes.
    keys: HashSet<u64>,
    frames: u64,
    /// Read position in `sor_texcomp::finished_since`.
    cursor: usize,
    /// Cached copies read from the disk cache on a thread of its own
    /// (`SOR_TEXCOMP_SYNC=1`: read in `take`, as before).
    fetch: Option<Fetch>,
    /// Cache entries the read thread found unreadable (logged once each).
    unreadable: HashSet<u64>,
}

/// The cache-read thread: keys in, compressed copies out.
struct Fetch {
    tx: std::sync::mpsc::Sender<u64>,
    rx: std::sync::mpsc::Receiver<(u64, Option<Compressed>)>,
}

impl Fetch {
    fn new() -> Option<Fetch> {
        let (tx, jobs) = std::sync::mpsc::channel::<u64>();
        let (done, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("texture cache read".into())
            .spawn(move || {
                while let Ok(k) = jobs.recv() {
                    if done.send((k, sor_texcomp::get(k))).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Fetch { tx, rx })
    }
}

/// `SOR_TEXCOMP_SYNC=1`: a cached copy is read in [`PackTex::take`] and
/// uploaded at once (the old way; read per call so tests can switch).
fn sync_reads() -> bool {
    sor_fast::env::var("SOR_TEXCOMP_SYNC").is_ok_and(|v| v.trim() == "1")
}

/// What [`PackTex::poll`] found.
#[derive(Default)]
pub struct Polled {
    /// The setting changed: drop these texture keys (their colour and
    /// material layers); the renderer uploads them again when drawn.
    pub drop: Vec<u64>,
    /// Compressed copies ready to replace the RGBA8 ones in these slots.
    pub ready: Vec<(Slot, Compressed)>,
}

impl PackTex {
    /// For an upload into `slot`: the compressed copy when the setting is
    /// on, the device can sample BC7 and it is cached; None = upload RGBA8
    /// (queued for compression when it can be compressed).
    #[allow(clippy::too_many_arguments)]
    pub fn take(
        &mut self,
        slot: Slot,
        layer: Layer,
        w: u32,
        h: u32,
        rgba: &[u8],
        mips: bool,
        device_bc: bool,
    ) -> Option<Compressed> {
        self.take_keyed(slot, layer, w, h, rgba, mips, device_bc, None)
    }

    /// [`Self::take`] for a texture prepared on another thread
    /// ([`crate::prepare_rgba`]: its cache key is already worked out).
    pub fn take_prepared(&mut self, slot: Slot, p: &crate::PreparedRgba, device_bc: bool) -> Option<Compressed> {
        self.take_keyed(slot, p.layer, p.width, p.height, &p.levels[0].2, p.mips, device_bc, p.key)
    }

    #[allow(clippy::too_many_arguments)]
    fn take_keyed(
        &mut self,
        slot: Slot,
        layer: Layer,
        w: u32,
        h: u32,
        rgba: &[u8],
        mips: bool,
        device_bc: bool,
        known: Option<u64>,
    ) -> Option<Compressed> {
        self.current.remove(&slot);
        self.keys.insert(match slot {
            Slot::Texture(k) | Slot::Normal(k) | Slot::Rmas(k) => k,
        });
        if !device_bc
            || !sor_texcomp::on()
            || !sor_texcomp::eligible(w, h)
            || rgba.len() < (w * h * 4) as usize
        {
            sor_texcomp::note_plain(w, h, mips);
            return None;
        }
        if !sync_reads() {
            // The cache file is read on a thread of its own: RGBA8 now, the
            // compressed copy swapped in by `poll` when it has been read
            // (or encoded, as on a miss).
            let k = known.unwrap_or_else(|| sor_texcomp::key(layer, w, h, rgba, mips));
            self.current.insert(slot, k);
            if sor_texcomp::has(k) {
                if self.fetch.is_none() {
                    self.fetch = Fetch::new();
                }
                if self.fetch.as_ref().is_some_and(|f| f.tx.send(k).is_ok()) {
                    sor_texcomp::note_plain(w, h, mips);
                    self.waiting.entry(k).or_default().push(slot);
                    return None;
                }
            }
            // A miss, or no read thread: looked up here as before (a hit is
            // uploaded compressed at once; a miss goes to the encoder).
            let c = sor_texcomp::lookup_keyed(k, layer, w, h, rgba, mips, crate::texture_levels);
            if c.is_none() {
                sor_texcomp::note_plain(w, h, mips);
                self.waiting.entry(k).or_default().push(slot);
            }
            return c;
        }
        let k = known.unwrap_or_else(|| sor_texcomp::key(layer, w, h, rgba, mips));
        let c = sor_texcomp::lookup_keyed(k, layer, w, h, rgba, mips, crate::texture_levels);
        self.current.insert(slot, k);
        if c.is_none() {
            sor_texcomp::note_plain(w, h, mips);
            self.waiting.entry(k).or_default().push(slot);
        }
        c
    }

    /// A plain (game texture) upload replaces whatever `slot` showed.
    pub fn clear(&mut self, slot: Slot) {
        self.current.remove(&slot);
    }

    /// A texture key is gone (its slots too).
    pub fn forget(&mut self, key: u64) {
        for s in [Slot::Texture(key), Slot::Normal(key), Slot::Rmas(key)] {
            self.current.remove(&s);
        }
        self.keys.remove(&key);
    }

    /// Once a frame.
    pub fn poll(&mut self) -> Polled {
        let mut out = Polled::default();
        self.frames += 1;
        // SOR_TEXCOMP_LOG=1 (every 600 frames) or =N frames.
        let every = sor_fast::env::var("SOR_TEXCOMP_LOG").ok().map(|v| {
            v.trim()
                .parse::<u64>()
                .ok()
                .filter(|&n| n > 1)
                .unwrap_or(600)
        });
        if every.is_some_and(|n| self.frames % n == 0) {
            eprintln!("{}", sor_texcomp::stats_line());
        }
        let gen = sor_texcomp::GEN.load(std::sync::atomic::Ordering::Relaxed);
        if gen != self.gen {
            self.gen = gen;
            out.drop = self.keys.drain().collect();
            self.current.clear();
            self.waiting.clear();
            return out;
        }
        // Cache files read meanwhile: swapped in like finished encodes, for
        // the slots that still show that key.
        let fetched: Vec<(u64, Option<Compressed>)> = self.fetch.as_ref().map(|f| f.rx.try_iter().collect()).unwrap_or_default();
        for (k, c) in fetched {
            let Some(c) = c else {
                // Listed but unreadable (damaged or deleted; `get` dropped
                // it from the index, so the next upload encodes it again).
                if self.unreadable.insert(k) {
                    eprintln!("texture cache: {k:016x} unreadable, kept RGBA8");
                }
                self.waiting.remove(&k);
                continue;
            };
            let Some(slots) = self.waiting.remove(&k) else { continue };
            if !sor_texcomp::on() {
                continue;
            }
            out.ready.extend(slots.into_iter().filter(|s| self.current.get(s) == Some(&k)).map(|s| (s, c.clone())));
        }
        for k in sor_texcomp::finished_since(&mut self.cursor) {
            let Some(slots) = self.waiting.remove(&k) else {
                continue;
            };
            let live: Vec<Slot> = slots
                .into_iter()
                .filter(|s| self.current.get(s) == Some(&k))
                .collect();
            if live.is_empty() || !sor_texcomp::on() {
                continue;
            }
            if let Some(c) = sor_texcomp::get(k) {
                out.ready.extend(live.into_iter().map(|s| (s, c.clone())));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cached copy is read off the calling thread: RGBA8 first, the BC7
    /// copy handed back by `poll`; a slot uploaded again before then drops
    /// the late copy.
    #[test]
    fn cache_hit_is_read_in_the_background() {
        let dir = std::env::temp_dir().join(format!("sor-packtex-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::env::set_var("SOR_TEXCACHE_DIR", &dir);
        let rgba: Vec<u8> = (0..64 * 64 * 4).map(|i| (i * 7 % 251) as u8).collect();
        let k = sor_texcomp::key(Layer::Colour, 64, 64, &rgba, true);
        let c = sor_texcomp::encode(64, 64, &rgba, true, crate::texture_levels, Layer::Colour, sor_texcomp::Effort::Fast);
        sor_texcomp::store(k, &c).expect("cache write");
        let mut p = PackTex::default();
        assert!(p.take(Slot::Texture(1), Layer::Colour, 64, 64, &rgba, true, true).is_none(), "RGBA8 now");
        // Same texels in a second slot, which is then re-uploaded plain.
        assert!(p.take(Slot::Texture(2), Layer::Colour, 64, 64, &rgba, true, true).is_none());
        p.clear(Slot::Texture(2));
        let t = std::time::Instant::now();
        let mut ready = Vec::new();
        while ready.is_empty() && t.elapsed().as_secs() < 10 {
            ready = p.poll().ready;
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let slots: Vec<Slot> = ready.iter().map(|(s, _)| *s).collect();
        assert_eq!(slots, vec![Slot::Texture(1)], "only the slot still showing it");
        assert_eq!(ready[0].1.levels, c.levels);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn off_or_unsupported_gives_rgba() {
        let mut p = PackTex::default();
        let rgba = vec![0x80u8; 64 * 64 * 4];
        assert!(
            p.take(Slot::Texture(1), Layer::Colour, 64, 64, &rgba, true, false)
                .is_none(),
            "device without BC"
        );
        assert!(
            p.take(Slot::Texture(2), Layer::Colour, 62, 64, &rgba, true, true)
                .is_none(),
            "not whole blocks"
        );
        assert!(p.waiting.is_empty(), "nothing queued");
        assert!(
            p.keys.contains(&1) && p.keys.contains(&2),
            "kept for a setting change"
        );
    }
}

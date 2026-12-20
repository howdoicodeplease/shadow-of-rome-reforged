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

use std::collections::{HashMap, HashSet};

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
        let (k, c) = sor_texcomp::lookup(layer, w, h, rgba, mips, crate::texture_levels);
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
        let every = std::env::var("SOR_TEXCOMP_LOG").ok().map(|v| {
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

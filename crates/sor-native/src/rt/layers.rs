//! Which layers of a ray tracing texture array hold what.
//!
//! The arrays (the path tracer's colours, the texture packs' maps) are over a
//! megabyte a layer, and used to go from 32 slots straight to every slot
//! there can be, most of them never drawn. Here an array grows in small steps,
//! copied on the graphics card, and past [`KEEP`] slots the ones an earlier
//! area left are taken again first. What a slot held is still kept in main
//! memory, and is sent again in the frame that draws it, so no picture
//! changes. `SOR_RT_LAYERS_KEEP=1`: as before.

use super::gpu::{Format, Image, ImageDesc, ImageUsage, RtGpu};
use std::collections::HashMap;

/// Slots kept whatever they hold: walking back into an area needs no upload.
const KEEP: u32 = 64;
/// Slots an array grows by past that.
const STEP: u32 = 32;
/// Frames undrawn after which a slot is taken before the array grows.
const IDLE: u64 = 3600;

fn keep_all() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_LAYERS_KEEP").is_ok_and(|v| v.trim() == "1"))
}

/// Slots an array is made with to hold `n`: 8, 32, 64, then 32 more at a
/// time. `all`: 8, 32, then all of them.
fn grown(n: u32, max: u32, all: bool) -> u32 {
    let small = if all { &[8, 32][..] } else { &[8, 32, KEEP][..] };
    let step = if all { max } else { n.next_multiple_of(STEP) };
    small.iter().copied().find(|&c| n <= c).unwrap_or(step).min(max)
}

pub(super) struct Slots {
    label: &'static str,
    /// Array layers a slot takes.
    layers: u32,
    max: u32,
    all: bool,
    slot_of: HashMap<u64, u32>,
    /// What each slot holds, and the frame it was last drawn.
    keys: Vec<u64>,
    last_used: Vec<u64>,
    frame: u64,
    /// The first frame of the area shown.
    area_from: u64,
    image: Option<Image>,
    image_cap: u32,
    /// Slots to send.
    dirty: Vec<u32>,
    full_warned: bool,
}

impl Slots {
    pub fn new(label: &'static str, layers: u32, max: u32) -> Self {
        Slots {
            label,
            layers,
            max,
            all: keep_all(),
            slot_of: HashMap::new(),
            keys: Vec::new(),
            last_used: Vec::new(),
            frame: 0,
            area_from: 0,
            image: None,
            image_cap: 0,
            dirty: Vec::new(),
            full_warned: false,
        }
    }

    pub fn begin_frame(&mut self, frame: u64) {
        self.frame = frame;
    }

    /// Another area is shown from `frame` on.
    pub fn new_area(&mut self, frame: u64) {
        self.area_from = frame;
    }

    /// The slot of `key`, marked drawn this frame. None: every slot is.
    pub fn slot(&mut self, key: u64) -> Option<u32> {
        if let Some(&slot) = self.slot_of.get(&key) {
            self.last_used[slot as usize] = self.frame;
            return Some(slot);
        }
        let n = self.keys.len() as u32;
        // The least recently drawn, if not drawn this frame.
        let oldest = || self.last_used.iter().copied().enumerate().min_by_key(|&(_, f)| f).filter(|&(_, f)| f < self.frame);
        let left = |f: u64| f < self.area_from || f + IDLE < self.frame;
        let again = if n >= self.max {
            oldest()
        } else if n >= KEEP && n >= self.image_cap && !self.all {
            oldest().filter(|&(_, f)| left(f))
        } else {
            None
        };
        let slot = match again {
            Some((k, _)) => {
                self.slot_of.remove(&self.keys[k]);
                self.keys[k] = key;
                self.last_used[k] = self.frame;
                k as u32
            }
            None if n < self.max => {
                self.keys.push(key);
                self.last_used.push(self.frame);
                n
            }
            None => {
                if !self.full_warned {
                    eprintln!("ray tracing: more than {} textures in one frame for the {}; the rest go without", self.max, self.label);
                    self.full_warned = true;
                }
                return None;
            }
        };
        self.slot_of.insert(key, slot);
        self.dirty.push(slot);
        Some(slot)
    }

    /// What `key` stands for changed: sent again if it has a slot.
    pub fn changed(&mut self, key: u64) {
        self.dirty.extend(self.slot_of.get(&key));
    }

    /// The array, big enough for every slot, and what to write to it: slots
    /// with their keys.
    pub fn sync(&mut self, gpu: &mut dyn RtGpu, side: u32, mips: u32) -> (Image, Vec<(u32, u64)>) {
        let n = self.keys.len() as u32;
        let want = grown(n, self.max, self.all);
        let image = match self.image {
            Some(i) if self.image_cap >= want => i,
            old => {
                let desc = ImageDesc {
                    label: self.label,
                    width: side,
                    height: side,
                    layers: want * self.layers,
                    format: Format::Rgba8Unorm,
                    usage: ImageUsage { sampled: true, ..Default::default() },
                };
                let new = gpu.create_image_mips(&desc, mips);
                match old {
                    Some(old) if !self.all => {
                        gpu.copy_layers(old, new);
                        gpu.destroy_image(old);
                    }
                    old => {
                        if let Some(old) = old {
                            gpu.destroy_image(old);
                        }
                        self.dirty = (0..n).collect();
                    }
                }
                self.image = Some(new);
                self.image_cap = want;
                new
            }
        };
        self.dirty.sort_unstable();
        self.dirty.dedup();
        let todo = self.dirty.drain(..).map(|s| (s, self.keys[s as usize])).collect();
        (image, todo)
    }

    /// Gives the array back (made and filled again if drawn again).
    pub fn destroy(&mut self, gpu: &mut dyn RtGpu) {
        if let Some(i) = self.image.take() {
            gpu.destroy_image(i);
        }
        self.image_cap = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots(max: u32) -> Slots {
        Slots { all: false, ..Slots::new("test", 1, max) }
    }

    /// Draws `keys` in one frame, as if the array were then made.
    fn draw(s: &mut Slots, frame: u64, keys: std::ops::Range<u64>) -> Vec<u32> {
        s.begin_frame(frame);
        let out = keys.map(|k| s.slot(k).expect("a slot")).collect();
        s.image_cap = s.image_cap.max(grown(s.keys.len() as u32, s.max, false));
        out
    }

    #[test]
    fn arrays_grow_in_small_steps() {
        assert_eq!([0, 8, 9, 33, 65, 97, 192].map(|n| grown(n, 192, false)), [8, 8, 32, 64, 96, 128, 192]);
        assert_eq!([64, 97, 120].map(|n| grown(n, 120, false)), [64, 120, 120]);
        assert_eq!([0, 8, 9, 32, 33, 192].map(|n| grown(n, 192, true)), [8, 8, 32, 32, 192, 192]);
        assert_eq!([1, 4].map(|n| grown(n, 4, false)), [4, 4]);
    }

    #[test]
    fn another_area_takes_the_last_ones_slots() {
        let mut s = slots(192);
        draw(&mut s, 1, 0..60);
        s.new_area(100);
        draw(&mut s, 100, 50..110);
        // 50..60 are in both; 4 free slots, then the first area's.
        assert_eq!(s.keys.len(), 64);
        assert!((50..110).all(|k| s.slot_of.contains_key(&k)));
        // Each slot belongs to one texture.
        assert!(s.slot_of.iter().all(|(k, &v)| s.keys[v as usize] == *k));
        // A texture that comes back is sent again.
        s.dirty.clear();
        s.new_area(200);
        let back = draw(&mut s, 200, 0..1);
        assert_eq!(s.dirty, back);
    }

    #[test]
    fn one_area_keeps_what_it_drew_lately() {
        let mut s = slots(192);
        draw(&mut s, 1, 0..64);
        draw(&mut s, 2, 64..70);
        assert_eq!(s.keys.len(), 70);
        assert_eq!(s.image_cap, 96);
        // Looked away from for long, then more is needed than there is room.
        draw(&mut s, 2 + IDLE + 10, 100..126);
        assert_eq!(s.keys.len(), 96);
        draw(&mut s, 2 + IDLE + 11, 200..210);
        assert_eq!(s.keys.len(), 96);
    }

    #[test]
    fn full_in_one_frame() {
        let mut s = slots(4);
        draw(&mut s, 1, 0..4);
        assert_eq!(s.slot(9), None);
        s.begin_frame(2);
        assert_eq!(s.slot(9), Some(0));
        assert!(!s.slot_of.contains_key(&0));
    }
}

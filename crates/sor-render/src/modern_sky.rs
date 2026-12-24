//! The modern sky (F1 "Sky"), the renderer's part: the picture of a sky's
//! clouds is asked for when the game first draws a painted sky that has a
//! modern look (`sor_native::sky`), worked out on threads of its own
//! (`sor_native::sky_bake`) and kept in the cache folder, so it is made
//! once. Until it is there the game's own sky is drawn: first a small
//! picture (a second or two), then the full one (some 15 seconds).
//!
//! The draw itself stays the game's: only its texture is swapped for the
//! clouds, and the level shader draws the sky for draws that carry them
//! (`stage.wgsl` `modern_sky`). Vulkan and Direct3D 12 alike.
//!
//! Environment: `SOR_SKY=modern`; `SOR_SKY_SYNC=1` waits for the full
//! picture (tests).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use sor_native::items::{Blend, DepthTest, Filter, Mat4, Material, TexRef};
use sor_native::sky;
use sor_native::sky_bake::{self, Clouds};

use crate::Renderer;

/// One picture: what it shows (`Clouds::key`), one level of RGBA8.
struct Picture {
    key: u64,
    full: bool,
    level: Vec<(u32, u32, Vec<u8>)>,
}

/// The picture being made; dropped, it stops.
struct Making {
    key: u64,
    from: mpsc::Receiver<Picture>,
    stop: Arc<AtomicBool>,
    /// The full one has come, or never will.
    done: bool,
}

impl Drop for Making {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub(crate) struct ModernSky {
    making: Option<Making>,
    /// The newest picture, kept for when its texture is dropped.
    held: Option<Picture>,
}

/// The small picture's size, as a share of the full one's.
const SMALL: usize = 4;

/// Texture ids of the clouds: apart from the game's and the packs'.
fn texture_id(key: u64, full: bool) -> u64 {
    key ^ 0x5b1e_c10d_0000_0000 ^ full as u64
}

fn file(key: u64) -> PathBuf {
    sor_texcomp::cache_dir().join(format!("sky-{key:016x}.bin"))
}

const BYTES: usize = sky_bake::WIDTH * sky_bake::HEIGHT * 4;

fn load(key: u64) -> Option<Vec<u8>> {
    std::fs::read(file(key)).ok().filter(|b| b.len() == BYTES)
}

/// Written beside its place and moved there, so a half-written one is never
/// read. Without a cache folder it is only made again next time.
fn save(key: u64, bytes: &[u8]) {
    let to = file(key);
    let tmp = to.with_extension("tmp");
    let _ = std::fs::create_dir_all(sor_texcomp::cache_dir());
    if std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, &to)).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

fn make(key: u64, clouds: Clouds, up: f32) -> Making {
    let (tx, from) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let halt = stop.clone();
    let send = move |full, w: usize, h: usize, bytes| tx.send(Picture { key, full, level: vec![(w as u32, h as u32, bytes)] }).is_ok();
    let work = move || {
        let (w, h) = (sky_bake::WIDTH, sky_bake::HEIGHT);
        if let Some(b) = load(key) {
            send(true, w, h, b);
            return;
        }
        // The game goes on meanwhile, so it gets few of the cores.
        let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 8).clamp(1, 3));
        let noise = sky_bake::Noise::new(threads);
        let (sw, sh) = (w / SMALL, h / SMALL);
        let Some(small) = sky_bake::bake(&noise, &clouds, up, sw, sh, threads, &halt) else { return };
        if !send(false, sw, sh, small) {
            return;
        }
        let Some(b) = sky_bake::bake(&noise, &clouds, up, w, h, threads, &halt) else { return };
        save(key, &b);
        send(true, w, h, b);
    };
    let started = std::thread::Builder::new().name("sky clouds".into()).spawn(work).is_ok();
    Making { key, from, stop, done: !started }
}

fn wait() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_SKY_SYNC").is_ok_and(|v| v.trim() == "1"))
}

impl ModernSky {
    /// The best picture of these clouds so far.
    fn picture(&mut self, clouds: &Clouds, up: f32) -> Option<&Picture> {
        let key = clouds.key(sky::height_step(up));
        if self.making.as_ref().is_none_or(|m| m.key != key) {
            self.held = None;
            self.making = Some(make(key, *clouds, up));
        }
        let m = self.making.as_mut()?;
        while !m.done {
            let got = if wait() { m.from.recv().map_err(|_| mpsc::TryRecvError::Disconnected) } else { m.from.try_recv() };
            match got {
                Ok(p) => {
                    m.done = p.full;
                    self.held = Some(p);
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => m.done = true,
            }
        }
        self.held.as_ref().filter(|p| p.key == key)
    }
}

impl Renderer {
    pub(crate) fn modern_sky_on(&self) -> bool {
        self.sky.mode() == crate::sky::SKY_MODERN
    }

    /// Draws the modern sky with `m`, a level group whose texture is a
    /// painted sky with a modern look. False: it is none, or its clouds are
    /// not ready yet (the painted sky is drawn).
    pub(crate) fn modern_sky_for(&mut self, m: &mut Material, frame: u64) -> bool {
        let Some(TexRef::Native(painted)) = m.texture else { return false };
        let Some((look, tint)) = sky::look(painted) else { return false };
        let area = self.native.values().next_back().map_or(0, |f| f.area);
        let up = sky::to_sun(look, area)[1];
        let Some(p) = self.modern_sky.picture(&look.clouds, up) else { return false };
        let id = texture_id(p.key, p.full);
        let Some(r) = self.scene.rhi.as_mut() else { return false };
        if !r.has_texture(id) {
            r.upload_texture_levels(id, &p.level);
        }
        let skies = &mut r.prep().skies;
        // One sky at a time: the last one's go.
        skies.retain(|k, _| *k == id);
        skies.insert(id, sky::params(look, tint, area, self.movie_clock as f64 / 60.0));
        self.scene.textures.insert(id, frame);
        // Ray tracing's lists of skies go by the painted one.
        if let Some(rt) = self.scene.rt.as_mut() {
            rt.stands_for_sky(id, painted);
        }
        m.texture = Some(TexRef::Native(id));
        (m.filter, m.repeat) = (Filter::Linear, true);
        true
    }
}

impl crate::native_scene::NativeScene {
    /// The draw that lays the land in a painted sky's picture, `m` as the
    /// game (or a texture pack) has it, over the modern sky.
    pub(crate) fn sky_land(&mut self, m: Material, land: Mat4) -> Option<Material> {
        let Some(TexRef::Native(id)) = m.texture else { return None };
        self.rhi.as_mut()?.prep().lands.insert(id, land);
        Some(Material { blend: Blend::Alpha, depth_test: DepthTest::GreaterEqual, depth_write: false, alpha_ref: None, alpha_fail: true, ..m })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clouds_come_small_first_then_whole() {
        let dir = std::env::temp_dir().join(format!("sor-sky-{}", std::process::id()));
        std::env::set_var("SOR_TEXCACHE_DIR", &dir);
        let c = Clouds { cover: 0.05, base: 1.0, top: 1.2, dense: 4.0, sheet: 0.0, size: 1.0, high: 0.0, seed: 1 };
        let key = c.key(sky::height_step(0.5));
        let m = make(key, c, 0.5);
        let small = m.from.recv().unwrap();
        assert!(!small.full && small.key == key && small.level[0].2.len() == BYTES / (SMALL * SMALL));
        let whole = m.from.recv().unwrap();
        assert!(whole.full && whole.level[0].2.len() == BYTES);
        // The next time it is read back.
        let again = make(key, c, 0.5);
        let first = again.from.recv().unwrap();
        assert!(first.full && first.level[0].2 == whole.level[0].2);
        let _ = std::fs::remove_dir_all(dir);
    }
}

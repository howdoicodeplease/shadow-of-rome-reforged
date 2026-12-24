//! Pack textures' CPU work off the render thread (hitch-free-loads-v2).
//!
//! When a texture pack's colour, its material maps or a parallax variant
//! is first drawn, the renderer used to build everything it uploads on
//! the render thread: mip levels and the texture-cache key
//! (`sor_native_rhi::prepare_rgba`), ray tracing's copies and material
//! guesses (`sor_native::rt::game::prepare_texture`), the resampled map
//! layers (`prepare_maps`, `material_layers`) and the parallax height
//! packing: up to ~28 ms for one 1024x1024 texture with all its maps.
//!
//! Now the render thread asks for that work ([`TexPrep::ask`]) and keeps
//! drawing the game's own texture; two "texture prep" threads do it, and a
//! later frame takes the finished buffers ([`TexPrep::take`]) and only
//! copies them to the GPU (still within the per-frame load budget,
//! `crate::hd_load`). A result is for the replacement it was made from:
//! when the pack choice changes (another `Arc<Replacement>`), a late
//! result is dropped and the work asked again.
//!
//! `SOR_TEX_PREP_SYNC=1`: everything on the render thread, as before.

use sor_fast::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, Weak};

use sor_gs::tex::{Replacement, Texture};
use sor_native::rt::game::{PreparedMaps, PreparedTexture};
use sor_native_rhi::PreparedRgba;

/// `SOR_TEX_PREP_SYNC=1`: no worker; the old render-thread path.
pub(crate) fn sync() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_TEX_PREP_SYNC").is_ok_and(|v| v.trim() == "1"))
}

/// Results nobody took for this many frames are dropped (the texture went
/// out of view before its turn).
const KEEP_FRAMES: u64 = 600;
const THREADS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    /// A pack's colour (`pack_colour`), by the replacement's id.
    Colour,
    /// Ray tracing's map layers (`rt_pack_maps`), by the game texture's id.
    RtMaps,
    /// Material shading's layers (`material_maps_for`), by material key.
    Material,
    /// A parallax variant (`parallax_for`), by the game texture's id.
    Parallax,
}

/// What a job is made from: results are only taken for the same source.
#[derive(Clone)]
pub(crate) struct Source {
    rep: Option<Arc<Replacement>>,
}

impl Source {
    pub(crate) fn new(rep: Option<&Arc<Replacement>>) -> Self {
        Source { rep: rep.cloned() }
    }

    /// Whether `seen` was noted for this source.
    fn was(&self, seen: &Option<Weak<Replacement>>) -> bool {
        match (&self.rep, seen) {
            (Some(a), Some(b)) => std::ptr::eq(Arc::as_ptr(a), b.as_ptr()),
            (None, None) => true,
            _ => false,
        }
    }

    fn same(&self, other: &Source) -> bool {
        match (&self.rep, &other.rep) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

pub(crate) enum Job {
    /// `mips`: build the native backend's copy with that mip setting;
    /// `rt`: ray tracing's copies too.
    Colour { mips: Option<bool>, rt: bool },
    RtMaps,
    Material,
    Parallax { game: Arc<Texture>, mips: Option<bool>, rt: bool },
}

/// A finished parallax variant and its copies.
pub(crate) struct ParallaxDone {
    pub tex: Arc<crate::native_scene::ParallaxTex>,
    /// The native backend's copy (pack variants only: compressed like the
    /// pack; a game texture's variant is small and uploaded as before).
    pub rhi: Option<PreparedRgba>,
    /// Ray tracing's copy of the plain colour.
    pub rt: Option<PreparedTexture>,
}

pub(crate) enum Done {
    Colour { rhi: Option<PreparedRgba>, rt: Option<PreparedTexture> },
    RtMaps(Option<PreparedMaps>),
    Material(Option<(PreparedRgba, PreparedRgba)>),
    /// None: the texture gets no variant (not opaque).
    Parallax(Option<ParallaxDone>),
}

type Msg = (Kind, u64, Source, Job);
type Answer = (Kind, u64, Source, Done);

/// Ray tracing's copies of a texture, its albedo layer too: it is drawn as
/// soon as it is ready.
fn traced(w: u32, h: u32, rgba: &[u8]) -> Option<PreparedTexture> {
    let mut p = sor_native::rt::game::prepare_texture(w, h, rgba)?;
    p.make_layer(false);
    Some(p)
}

/// Does one job (any thread).
pub(crate) fn run(kind: Kind, src: &Source, job: Job) -> Done {
    let rep = src.rep.as_deref();
    match (kind, job) {
        (_, Job::Colour { mips, rt }) => {
            let Some(r) = rep else { return Done::Colour { rhi: None, rt: None } };
            let bytes: &[u8] = bytemuck::cast_slice(&r.texels);
            Done::Colour {
                rhi: mips.map(|m| sor_native_rhi::prepare_rgba(sor_texcomp::Layer::Colour, r.width, r.height, bytes, m)),
                rt: if rt { traced(r.width, r.height, bytes) } else { None },
            }
        }
        (_, Job::RtMaps) => {
            let full: Vec<_> = rep.map(|r| r.maps.iter().map(|m| (m, m.rgba())).collect()).unwrap_or_default();
            let maps: Vec<_> = full.iter().map(|(m, t)| sor_native::rt::game::PackMap { kind: m.kind, width: m.width, height: m.height, texels: t }).collect();
            Done::RtMaps(sor_native::rt::game::prepare_maps(&maps))
        }
        (_, Job::Material) => {
            let Some(r) = rep else { return Done::Material(None) };
            let full: Vec<_> = r.maps.iter().map(|m| (m.kind, m.width, m.height, m.rgba())).collect();
            let maps: Vec<(&str, u32, u32, &[u32])> = full.iter().map(|m| (m.0, m.1, m.2, &*m.3)).collect();
            Done::Material(sor_native_rhi::material_layers(&maps).map(|(w, h, normal, rmas)| {
                (
                    sor_native_rhi::prepare_rgba(sor_texcomp::Layer::Normal, w, h, &normal, true),
                    sor_native_rhi::prepare_rgba(sor_texcomp::Layer::Rmas, w, h, &rmas, true),
                )
            }))
        }
        (_, Job::Parallax { game, mips, rt }) => {
            let Some(tex) = crate::native_scene::make_parallax(&game, rep) else { return Done::Parallax(None) };
            let bytes: &[u8] = bytemuck::cast_slice(tex.texels());
            let rhi = mips.filter(|_| tex.from_pack()).map(|m| sor_native_rhi::prepare_rgba(sor_texcomp::Layer::Colour, tex.w(), tex.h(), bytes, m));
            let rt = rt.then(|| {
                let plain: Vec<u32> = tex.texels().iter().map(|&c| (c & 0x00ff_ffff) | 0x8000_0000).collect();
                traced(tex.w(), tex.h(), bytemuck::cast_slice(&plain))
            });
            Done::Parallax(Some(ParallaxDone { tex: Arc::new(tex), rhi, rt: rt.flatten() }))
        }
    }
}

/// The render thread's side of the texture prep threads.
pub(crate) struct TexPrep {
    tx: Option<Sender<Msg>>,
    rx: Option<Receiver<Answer>>,
    /// Asked and not answered yet, with the source each was asked for.
    asked: HashMap<(Kind, u64), Source>,
    /// Answers waiting to be taken: source, result, frame it arrived.
    ready: HashMap<(Kind, u64), (Source, Done, u64)>,
    /// Asked and found to give nothing (no maps usable): not asked again
    /// for the same source (which this does not keep alive).
    nothing: HashMap<(Kind, u64), Option<Weak<Replacement>>>,
    started: bool,
    /// Tests: jobs run in `ask`.
    inline: bool,
}

impl Default for TexPrep {
    fn default() -> Self {
        TexPrep { tx: None, rx: None, asked: HashMap::new(), ready: HashMap::new(), nothing: HashMap::new(), started: false, inline: false }
    }
}

impl TexPrep {
    #[cfg(test)]
    pub(crate) fn inline_for_tests() -> Self {
        TexPrep { inline: true, ..Default::default() }
    }

    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        let (tx, jobs) = channel::<Msg>();
        let (done, rx) = channel::<Answer>();
        let jobs = Arc::new(Mutex::new(jobs));
        let mut any = false;
        for i in 0..THREADS {
            let jobs = Arc::clone(&jobs);
            let done = done.clone();
            any |= std::thread::Builder::new()
                .name(format!("texture prep {i}"))
                .spawn(move || loop {
                    let msg = jobs.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    let Ok((kind, id, src, job)) = msg else { break };
                    let d = run(kind, &src, job);
                    if done.send((kind, id, src, d)).is_err() {
                        break;
                    }
                })
                .is_ok();
        }
        if any {
            self.tx = Some(tx);
            self.rx = Some(rx);
        }
    }

    /// Takes in what the threads finished (answers for a source no longer
    /// asked for are dropped) and forgets results left untaken too long.
    pub(crate) fn pump(&mut self, frame: u64) {
        if let Some(rx) = &self.rx {
            for (kind, id, src, d) in rx.try_iter() {
                if self.asked.get(&(kind, id)).is_some_and(|s| s.same(&src)) {
                    self.asked.remove(&(kind, id));
                    self.ready.insert((kind, id), (src, d, frame));
                }
            }
        }
        if frame % 120 == 0 {
            self.ready.retain(|_, (_, _, f)| *f + KEEP_FRAMES >= frame);
        }
    }

    /// Whether a result for `src` is waiting.
    pub(crate) fn is_ready(&self, kind: Kind, id: u64, src: &Source) -> bool {
        self.ready.get(&(kind, id)).is_some_and(|(s, _, _)| s.same(src))
    }

    /// Asks for `job` (once per source; nothing when it is already asked,
    /// waiting, or known to give nothing). False: no thread could start
    /// (the caller does the work itself).
    pub(crate) fn ask(&mut self, kind: Kind, id: u64, src: &Source, job: Job, frame: u64) -> bool {
        let k = (kind, id);
        if self.asked.get(&k).is_some_and(|s| s.same(src)) || self.is_ready(kind, id, src) || self.nothing.get(&k).is_some_and(|s| src.was(s)) {
            return true;
        }
        if self.inline {
            let d = run(kind, src, job);
            self.ready.insert(k, (src.clone(), d, frame));
            return true;
        }
        self.start();
        let Some(tx) = &self.tx else { return false };
        if tx.send((kind, id, src.clone(), job)).is_err() {
            return false;
        }
        self.asked.insert(k, src.clone());
        true
    }

    /// The result for `src`, if it is ready (a result for another source is
    /// dropped).
    pub(crate) fn take(&mut self, kind: Kind, id: u64, src: &Source) -> Option<Done> {
        let (s, d, _) = self.ready.remove(&(kind, id))?;
        s.same(src).then_some(d)
    }

    /// Puts a taken result back (no room for it this frame).
    pub(crate) fn put_back(&mut self, kind: Kind, id: u64, src: &Source, d: Done, frame: u64) {
        self.ready.insert((kind, id), (src.clone(), d, frame));
    }

    /// `src` gives nothing for this kind: not asked again.
    pub(crate) fn note_nothing(&mut self, kind: Kind, id: u64, src: &Source) {
        self.nothing.insert((kind, id), src.rep.as_ref().map(Arc::downgrade));
    }

    /// Ids still being worked on (stats).
    pub(crate) fn busy(&self) -> usize {
        self.asked.len()
    }

    #[cfg(test)]
    fn keys(&self) -> sor_fast::HashSet<(Kind, u64)> {
        self.ready.keys().copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rep(id: u64, w: u32, h: u32, maps: bool) -> Arc<Replacement> {
        let texels: Vec<u32> = (0..w * h).map(|i| 0x8000_0000 | (i.wrapping_mul(2_654_435_761) & 0x00ff_ffff)).collect();
        let mk = |kind: &'static str| sor_gs::tex::MaterialMap::new(kind, w, h, (0..w * h).map(|i| 0xff00_0000 | (i * 7 % 255)).collect());
        Arc::new(Replacement { id, width: w, height: h, texels, maps: if maps { vec![mk("normal"), mk("roughness"), mk("ao")] } else { Vec::new() } })
    }

    /// The prepared copies equal what the render thread used to make.
    #[test]
    fn prepared_matches_the_old_work() {
        let r = rep(7, 64, 32, true);
        let src = Source::new(Some(&r));
        let Done::Colour { rhi: Some(p), rt: Some(_) } = run(Kind::Colour, &src, Job::Colour { mips: Some(true), rt: true }) else { panic!("colour") };
        let bytes: &[u8] = bytemuck::cast_slice(&r.texels);
        assert_eq!(p.levels, sor_native_rhi::texture_levels(64, 32, bytes, true));
        assert_eq!(p.key, Some(sor_texcomp::key(sor_texcomp::Layer::Colour, 64, 32, bytes, true)));
        let Done::Material(Some((n, m))) = run(Kind::Material, &src, Job::Material) else { panic!("material") };
        let maps: Vec<(&str, u32, u32, &[u32])> = r.maps.iter().map(|m| (m.kind, m.width, m.height, m.texels.as_slice())).collect();
        let (w, h, normal, rmas) = sor_native_rhi::material_layers(&maps).unwrap();
        assert_eq!(n.levels, sor_native_rhi::texture_levels(w, h, &normal, true));
        assert_eq!(m.levels, sor_native_rhi::texture_levels(w, h, &rmas, true));
        assert!(matches!(run(Kind::RtMaps, &src, Job::RtMaps), Done::RtMaps(Some(_))));
        let none = Source::new(Some(&rep(8, 16, 16, false)));
        assert!(matches!(run(Kind::RtMaps, &none, Job::RtMaps), Done::RtMaps(None)));
    }

    /// Worker threads: the answer arrives; an answer for an older source
    /// (the pack choice changed) is dropped, and asking twice runs once.
    #[test]
    fn answers_arrive_and_stale_ones_drop() {
        let mut p = TexPrep::default();
        let (a, b) = (rep(1, 64, 64, false), rep(1, 64, 64, false));
        let (sa, sb) = (Source::new(Some(&a)), Source::new(Some(&b)));
        assert!(p.ask(Kind::Colour, 1, &sa, Job::Colour { mips: Some(false), rt: false }, 0));
        assert!(p.ask(Kind::Colour, 1, &sa, Job::Colour { mips: Some(false), rt: false }, 0));
        assert_eq!(p.busy(), 1);
        let t = std::time::Instant::now();
        while !p.is_ready(Kind::Colour, 1, &sa) {
            assert!(t.elapsed().as_secs() < 10, "never answered");
            std::thread::sleep(std::time::Duration::from_millis(2));
            p.pump(1);
        }
        assert!(p.take(Kind::Colour, 1, &sb).is_none(), "another source's answer is not taken");
        assert!(!p.is_ready(Kind::Colour, 1, &sa), "and is dropped");
        // Asked for a, then b: a's late answer is dropped, b's kept.
        p.ask(Kind::Colour, 2, &sa, Job::Colour { mips: Some(false), rt: false }, 2);
        p.asked.insert((Kind::Colour, 2), sb.clone());
        p.ask(Kind::Colour, 3, &sb, Job::Colour { mips: Some(false), rt: false }, 2);
        let t = std::time::Instant::now();
        while !p.is_ready(Kind::Colour, 3, &sb) {
            assert!(t.elapsed().as_secs() < 10, "never answered");
            std::thread::sleep(std::time::Duration::from_millis(2));
            p.pump(3);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        p.pump(4);
        assert!(!p.keys().contains(&(Kind::Colour, 2)), "stale answer dropped");
        assert!(matches!(p.take(Kind::Colour, 3, &sb), Some(Done::Colour { rhi: Some(_), rt: None })));
        // Nothing to give: not asked again.
        p.note_nothing(Kind::RtMaps, 9, &sa);
        assert!(p.ask(Kind::RtMaps, 9, &sa, Job::RtMaps, 5));
        // Only key 2 (still waiting for b's answer) is out.
        assert_eq!(p.busy(), 1);
    }
}

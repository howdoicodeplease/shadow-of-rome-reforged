//! The area's textures made ready before they are first drawn.
//!
//! The game registers all of an area's textures when it loads
//! (`sor_native::textab`), but each was decoded and turned into the graphics
//! card's levels and ray tracing's copies on the render thread in the
//! picture that first drew it: about 6 ms for one of 256x512, whenever the
//! camera turned to something new. Now one worker does that for every
//! texture in the table; the first draw only copies the result out. It is
//! made by the same functions, so the picture is the same. Nothing goes to
//! video memory before it is drawn. `SOR_TEX_AHEAD=0`: the old way.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use sor_native::rt::game::PreparedTexture;
use sor_native::textab::{Entry, Table, Texa};

fn on() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_TEX_AHEAD").as_deref() != Ok("0"))
}

/// Most of a set's textures that also get ray tracing's full-size layer
/// (1.4 MB of system memory each until drawn).
const LAYERS: usize = 96;

/// A texture's levels, as the native backends' `upload_texture_levels`
/// takes them.
pub(crate) type Levels = Vec<(u32, u32, Vec<u8>)>;

/// What the copies are made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Want {
    /// The backend's mip setting.
    pub mips: bool,
    /// Ray tracing is on; with a layer for every texture (path tracing) or
    /// for cut-out ones only.
    pub rt: Option<bool>,
}

struct Ready {
    levels: Option<Levels>,
    traced: Option<PreparedTexture>,
}

struct Job {
    round: u64,
    entry: Arc<Entry>,
    want: Want,
    layer: bool,
}

#[derive(Default)]
pub(crate) struct TexAhead {
    tx: Option<Sender<Job>>,
    rx: Option<Receiver<(u64, u64, Ready)>>,
    /// The newest round: the worker passes over older ones' jobs.
    round: Arc<AtomicU64>,
    table: Option<Arc<Table>>,
    want: Option<Want>,
    /// The entries asked for, by address (`table` keeps them alive).
    asked: HashSet<usize>,
    layers: usize,
    ready: HashMap<u64, Ready>,
}

fn make(j: &Job) -> (u64, Ready) {
    let t = j.entry.texture(Texa(0));
    let bytes: &[u8] = bytemuck::cast_slice(&t.texels);
    let traced = j.want.rt.and_then(|every| {
        let mut p = sor_native::rt::game::prepare_texture(t.width, t.height, bytes)?;
        if j.layer {
            p.make_layer(!every);
        }
        Some(p)
    });
    (t.id, Ready { levels: Some(sor_native_rhi::texture_levels(t.width, t.height, bytes, j.want.mips)), traced })
}

impl TexAhead {
    fn start(&mut self) -> bool {
        if self.tx.is_some() {
            return true;
        }
        let (tx, jobs) = channel::<Job>();
        let (done, rx) = channel();
        let round = Arc::clone(&self.round);
        let ok = std::thread::Builder::new()
            .name("textures ahead".into())
            .spawn(move || {
                for j in jobs {
                    if j.round != round.load(Relaxed) {
                        continue;
                    }
                    let (id, r) = make(&j);
                    if done.send((j.round, id, r)).is_err() {
                        break;
                    }
                }
            })
            .is_ok();
        if ok {
            (self.tx, self.rx) = (Some(tx), Some(rx));
        }
        ok
    }

    /// Once a frame: asks for the textures `table` has that were not asked
    /// for yet, and takes what is done.
    pub(crate) fn pump(&mut self, table: Option<&Arc<Table>>, want: Want) {
        let Some(table) = table.filter(|_| on()) else { return };
        let same = self.table.as_ref().is_some_and(|t| Arc::ptr_eq(t, table));
        if !same || self.want != Some(want) {
            if !self.start() {
                return;
            }
            let now: HashSet<usize> = table.entries().map(|(_, e)| Arc::as_ptr(e) as usize).collect();
            // Another area (or setting): what is left of the old one goes.
            if self.want != Some(want) || self.asked.is_disjoint(&now) {
                self.round.fetch_add(1, Relaxed);
                self.asked.clear();
                self.ready.clear();
                self.layers = 0;
            }
            self.asked.retain(|a| now.contains(a));
            let round = self.round.load(Relaxed);
            for (_, e) in table.entries() {
                // (16- and 24-bit pictures depend on the draw's TEXA.)
                if e.uses_texa() || !self.asked.insert(Arc::as_ptr(e) as usize) {
                    continue;
                }
                self.layers += 1;
                let job = Job { round, entry: Arc::clone(e), want, layer: self.layers <= LAYERS };
                if self.tx.as_ref().is_none_or(|tx| tx.send(job).is_err()) {
                    return;
                }
            }
            (self.table, self.want) = (Some(Arc::clone(table)), Some(want));
        }
        if let Some(rx) = &self.rx {
            let round = self.round.load(Relaxed);
            self.ready.extend(rx.try_iter().filter(|d| d.0 == round).map(|(_, id, r)| (id, r)));
        }
    }

    /// Texture `id`'s levels, if they are made with this mip setting. (Kept
    /// here: a texture out of sight leaves video memory and comes back.)
    pub(crate) fn levels(&self, id: u64, mips: bool) -> Option<&Levels> {
        self.ready.get(&id).filter(|_| self.want.is_some_and(|w| w.mips == mips))?.levels.as_ref()
    }

    /// Ray tracing's copy of texture `id` (once: it keeps it).
    pub(crate) fn traced(&mut self, id: u64) -> Option<PreparedTexture> {
        self.ready.get_mut(&id)?.traced.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_native::textab::{psm, Pixels};

    fn table(seed: u32) -> Arc<Table> {
        let mut t = Table::default();
        for k in 0..3u32 {
            let data: Vec<u8> = (0..32 * 16 * 4).map(|i: u32| (i * 7 + k + seed) as u8).collect();
            let px = Arc::new(Pixels { psm: psm::CT32, width: 32, height: 16, data: data.into() });
            t.insert(u64::from(k + 1) | u64::from(seed) << 14, Entry::new(px, None, 0, k, 0));
        }
        Arc::new(t)
    }

    #[test]
    fn an_areas_textures_are_ready_before_they_are_drawn() {
        let want = Want { mips: true, rt: Some(true) };
        let mut a = TexAhead::default();
        for seed in [1, 2] {
            let t = table(seed);
            let texs: Vec<_> = t.entries().map(|(_, e)| e.texture(Texa(0))).collect();
            let at = std::time::Instant::now();
            while texs.iter().any(|x| a.levels(x.id, true).is_none()) {
                assert!(at.elapsed().as_secs() < 20, "never ready");
                a.pump(Some(&t), want);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            assert_eq!(a.ready.len(), 3, "the area before is gone");
            for x in &texs {
                assert!(a.levels(x.id, true) == Some(&sor_native_rhi::texture_levels(32, 16, bytemuck::cast_slice(&x.texels), true)));
                assert!(a.levels(x.id, false).is_none(), "another mip setting");
                assert!(a.traced(x.id).is_some() && a.traced(x.id).is_none());
            }
        }
    }
}

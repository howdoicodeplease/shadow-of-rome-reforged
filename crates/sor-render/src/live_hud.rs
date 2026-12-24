//! Pictures between the game's steps: the HUD where it is at that moment
//! (`sor_native::live_hud`).
//!
//! The tick's draws into the HUD layer are kept. For a picture between
//! steps in which part of the HUD moves, they are drawn again into a layer
//! of its own, which stands in for the tick's until the picture is shown.
//! How a draw moved is worked out on the game's own shapes and added to the
//! draw as it was placed (wide pictures, HUD layout), at the size it was
//! placed with. A HUD that stands still costs nothing: the tick's layer is
//! shown, as without this.

use sor_fast::HashMap;
use std::sync::Arc;

use sor_gs::draw::{Command, Draw, NativeCtx};
use sor_gs::tex::Replacement;
use sor_gs::LocalMemory;
use sor_native::items::{HudList, HudRec};
use sor_native::live_hud::Labels;
use sor_native::textab::Table;

use crate::{ui_layer::Layer, Batch, Renderer};

/// Ticks without a picture between them after which nothing is kept.
const IDLE: u64 = 30;

/// The gameplay HUD's list: the labels are in it.
const GAME_HUD: u32 = 0x4f0800;

/// The HUD for a picture between steps.
pub struct LiveHud {
    /// The newest steps' HUD with their numbers, oldest first.
    pub steps: Vec<(u64, sor_native::live_hud::Lists)>,
    /// The picture's moment (12.3: a share 0.3 after step 12).
    pub moment: f64,
    /// Its world-to-screen matrix.
    pub ws: sor_native::items::Mat4,
}

/// One of the tick's HUD lists: its draws are `first..` of the commands.
struct Kept {
    list: HudList,
    ctx: NativeCtx,
    table: Option<Arc<Table>>,
    first: usize,
    draws: Vec<Command>,
}

#[derive(Default)]
pub(crate) struct State {
    /// What the next picture between steps shows.
    now: Option<LiveHud>,
    /// How far the HUD is behind the pictures.
    behind: sor_native::live_hud::Behind,
    /// Ticks' HUD draws are kept.
    watched: bool,
    lists: Vec<Kept>,
    /// The tick's draws into the layer, as drawn, by command.
    draws: Vec<(usize, Draw, Option<Arc<Replacement>>)>,
    /// The tick that last had a picture after it.
    used: u64,
    /// The tick's commands are being drawn.
    pub open: bool,
    /// The layer of pictures between steps, while it is not in use.
    layer: Option<Layer>,
    /// Pictures with a HUD of their own.
    pub pictures: u64,
}

/// `d`, drawn from `from`, moved as `to` moved from `from`.
fn moved(d: &Draw, from: &Draw, to: &Draw) -> Draw {
    let mut out = d.clone();
    let (v, w) = (&from.vertices, &to.vertices);
    if v.len() != w.len() || v.len() != d.vertices.len() || v.is_empty() {
        return out;
    }
    // How large it was placed, along x and y.
    let size = |at: fn(&sor_gs::draw::Vertex) -> f32| {
        let by = |a: &usize, b: &usize| at(&v[*a]).total_cmp(&at(&v[*b]));
        let (lo, hi) = ((0..v.len()).min_by(by).unwrap_or(0), (0..v.len()).max_by(by).unwrap_or(0));
        let raw = at(&v[hi]) - at(&v[lo]);
        if raw > 0.01 { (at(&d.vertices[hi]) - at(&d.vertices[lo])) / raw } else { 1.0 }
    };
    let (kx, ky) = (size(|v| v.x), size(|v| v.y));
    for (o, (f, t)) in out.vertices.iter_mut().zip(v.iter().zip(w)) {
        o.x += (t.x - f.x) * kx;
        o.y += (t.y - f.y) * ky;
        o.s += t.s - f.s;
        o.t += t.t - f.t;
        for c in 0..4 {
            o.rgba[c] = (o.rgba[c] as i32 + t.rgba[c] as i32 - f.rgba[c] as i32).clamp(0, 255) as u8;
        }
    }
    out
}

impl Renderer {
    /// The HUD for the pictures between steps drawn next. `None`: as its
    /// step drew it.
    pub fn set_live_hud(&mut self, hud: Option<LiveHud>) {
        if hud.is_some() {
            self.live_hud.used = self.frame;
            self.live_hud.watched = true;
        }
        self.live_hud.now = hud;
    }

    /// Whether the HUD drawn now is kept: a tick is being drawn, and there
    /// are pictures between steps.
    pub(crate) fn live_hud_on(&self) -> bool {
        self.live_hud.open
    }

    /// Off: nothing is kept, and the HUD stays as its step drew it.
    fn live_hud_off(&mut self) {
        let layer = self.live_hud.layer.take();
        self.live_hud = State { layer, pictures: self.live_hud.pictures, ..Default::default() };
    }

    /// Before a tick's commands.
    pub(crate) fn live_hud_begin(&mut self) {
        if self.replay.alpha.is_some() {
            return;
        }
        if self.frame.saturating_sub(self.live_hud.used) > IDLE {
            self.live_hud_off();
            self.live_cloth_on(false);
        }
        self.live_hud.lists.clear();
        self.live_hud.draws.clear();
        self.live_hud.open = self.live_hud.watched;
    }

    pub(crate) fn live_hud_list(&mut self, list: &HudList, ctx: &NativeCtx, table: Option<Arc<Table>>, first: usize, draws: &[Command]) {
        self.live_hud.lists.push(Kept { list: list.clone(), ctx: ctx.clone(), table, first, draws: draws.to_vec() });
    }

    /// Draw `i` of the tick goes into the HUD layer as `d`.
    pub(crate) fn live_hud_draw(&mut self, i: usize, d: &Draw) {
        let art = self.art_now.clone();
        self.live_hud.draws.push((i, d.clone(), art));
    }

    /// The HUD's draws that moved by now, by command. Empty: it stands
    /// still.
    fn live_hud_moved(&mut self, now: &LiveHud) -> HashMap<usize, Draw> {
        let mut out = HashMap::new();
        let late = now.steps.last().map_or(now.moment, |s| self.live_hud.behind.time(now.moment, s.0 as f64));
        let lists = std::mem::take(&mut self.live_hud.lists);
        let mut tex = std::mem::take(&mut self.ui_table_tex);
        for k in &lists {
            let steps: Vec<(u64, &[HudRec])> = now.steps.iter().filter_map(|(n, l)| l.lists.iter().find(|l| l.0 == k.list.ot).map(|l| (*n, l.1.as_slice()))).collect();
            let labels = match now.steps.as_slice() {
                [.., (_, b), (n, l)] if k.list.ot == GAME_HUD => Some(Labels { step: *n, now: &l.labels, before: &b.labels, ws: now.ws }),
                _ => None,
            };
            let Some(recs) = sor_native::live_hud::at(&k.list.recs, &steps, now.moment, late, labels.as_ref()) else { continue };
            let list = HudList { ot: k.list.ot, recs };
            let (draws, _, _) = crate::native_ui::assemble_hud(&list, &k.ctx, k.table.as_deref().map(|t| (t, &mut tex)));
            if draws.len() != k.draws.len() {
                continue;
            }
            for (n, (f, t)) in k.draws.iter().zip(draws).enumerate() {
                let (Command::Draw(f), Command::Draw(t)) = (f, t) else { continue };
                if f.vertices != t.vertices {
                    if let Some((_, d, _)) = self.live_hud.draws.iter().find(|d| d.0 == k.first + n) {
                        out.insert(k.first + n, moved(d, f, &t));
                    }
                }
            }
        }
        self.ui_table_tex = tex;
        self.live_hud.lists = lists;
        out
    }

    /// Draws the HUD of this moment into a layer of its own, which takes
    /// the place of target `key`'s. Returns the tick's, for
    /// [`Renderer::live_hud_end`].
    pub(crate) fn live_hud_replay(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, key: u32, mem: &LocalMemory) -> Option<Layer> {
        let now = self.live_hud.now.take()?;
        let layer = self.live_hud_drawn(enc, b, key, mem, &now);
        self.live_hud.now = Some(now);
        layer
    }

    fn live_hud_drawn(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, key: u32, mem: &LocalMemory, now: &LiveHud) -> Option<Layer> {
        if sor_fast::env::var_os("SOR_LIVE_HUD_LOG").is_some() {
            let s = &self.live_hud;
            eprintln!("live hud: tick {} lists {:x?} draws {} buffers {:x?} key {key:x} layers {:x?} stopped {:?}", self.frame, s.lists.iter().map(|l| l.list.ot).collect::<Vec<_>>(), s.draws.len(), s.draws.iter().map(|d| d.1.state.frame.fbp()).collect::<std::collections::BTreeSet<_>>(), self.ui.layers.keys().collect::<Vec<_>>(), self.ui.stopped);
        }
        // Part of the tick's HUD went into the scene: it cannot be redrawn.
        if self.live_hud.draws.is_empty() || self.ui.stopped == Some(self.frame) || !self.ui.layers.contains_key(&key) {
            return None;
        }
        if self.live_hud.draws.iter().any(|d| crate::tkey(d.1.state.frame.fbp(), d.1.state.frame.fbw()) != key) {
            return None;
        }
        let mut moved = self.live_hud_moved(now);
        if sor_fast::env::var_os("SOR_LIVE_HUD_LOG").is_some() {
            let s = &self.live_hud;
            let all: Vec<_> = s.lists.iter().map(|l| (l.list.ot, l.draws.len())).collect();
            eprintln!("live hud: frame {} moment {:.3} lists {all:x?} draws {} steps {:?}: {} moved", self.frame, now.moment, s.draws.len(), now.steps.iter().map(|s| s.0).collect::<Vec<_>>(), moved.len());
        }
        if moved.is_empty() {
            return None;
        }
        let tick = self.ui.layers.remove(&key)?;
        if let Some(mut l) = self.live_hud.layer.take() {
            // Any other frame's: it starts cleared.
            l.frame = self.frame.wrapping_sub(1);
            self.ui.layers.insert(key, l);
        }
        let draws = std::mem::take(&mut self.live_hud.draws);
        self.ui.route = true;
        for (i, d, art) in &draws {
            self.art_now = art.clone();
            let m = moved.remove(i);
            self.draw(enc, b, m.as_ref().unwrap_or(d), mem);
        }
        self.art_now = None;
        self.ui.route = false;
        self.flush(enc, b);
        self.live_hud.draws = draws;
        self.live_hud.pictures += 1;
        Some(tick)
    }

    /// After the picture is shown: the tick's layer is back.
    pub(crate) fn live_hud_end(&mut self, key: u32, tick: Option<Layer>) {
        let Some(tick) = tick else { return };
        self.live_hud.layer = self.ui.layers.insert(key, tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draw_moves_at_the_size_it_was_placed_with() {
        let v = |x: f32, y: f32| sor_gs::draw::Vertex { x, y, z: 0, rgba: [100; 4], s: 0.0, t: 0.0, q: 1.0, fog: 255 };
        let draw = |v: Vec<sor_gs::draw::Vertex>| Draw {
            state: Default::default(),
            vertices: v,
            kind: sor_gs::draw::DrawKind::Triangles,
            texture: None,
            palette: None,
            path: 2,
        };
        let from = draw(vec![v(0.0, 0.0), v(10.0, 20.0)]);
        let to = draw(vec![v(4.0, 2.0), v(14.0, 22.0)]);
        // Three quarters as wide, to the right; the height as it is.
        let placed = draw(vec![v(300.0, 0.0), v(307.5, 20.0)]);
        let m = moved(&placed, &from, &to);
        assert_eq!([m.vertices[0].x, m.vertices[0].y, m.vertices[1].x, m.vertices[1].y], [303.0, 2.0, 310.5, 22.0]);
    }
}

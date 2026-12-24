//! Wide screens: keeping 2D art its true shape.
//!
//! With `Settings::widescreen`, VU1 draws the 3D with a wider view squeezed
//! horizontally into the PS2's 512-pixel frame buffer (`sor_vu1::Vif1`), and
//! the picture is stretched back out when presented. Everything else the
//! game draws into that frame buffer (HUD, menus, text, fades, its own
//! post-processing) was laid out for 4:3, so the stretch would widen it too:
//! by a third at 16:9, by 2.7 times at 32:9.
//!
//! This module plans, per frame, how to undo that for the 2D:
//!
//! - Draws that cover (nearly) the whole width stay as they are: fades,
//!   letterbox bars and the game's full-screen post passes are meant to fill
//!   the screen.
//! - Other 2D draws into the scene's frame buffer are squeezed by the same
//!   amount as the 3D, so they come out their original shape. Pieces that
//!   touch each other (a frame and the bar or text inside it) are grouped,
//!   and each group keeps its place relative to the screen: groups at the
//!   left edge of the 4:3 frame go to the left edge of the HUD area, those
//!   at the right edge to its right edge, the rest stay centred.
//! - Depth-tested draws that did not come from VU1 are 3D the game projected
//!   on the EE (effects): they are squeezed about the centre like VU1's 3D,
//!   so they line up with it.
//! - Screens with no 3D at all (menus, title, loading screens, movies) are
//!   presented at 4:3 with bars at the sides (see [`WideState::flat`]).

use sor_fast::{HashMap, HashSet};

use sor_gs::draw::{Draw, DrawKind};
use sor_native::items::HudPlace;
use sor_gs::Command;

/// Frames in a row without any 3D before the picture is shown at 4:3: a
/// fade or a loading frame between two 3D scenes must not make the picture
/// jump. Only frames that draw a picture of their own count (a textured
/// draw that does not read a frame buffer): fades, clears, wipes, copies of
/// the last frame and frames that draw nothing keep the picture as it was,
/// so the last 3D frame fading out never shrinks to 4:3.
const FLAT_AFTER: u32 = 12;

/// Pieces at least this share of the display wide are full-screen (fades,
/// bars, the game's screen passes) and stay as drawn.
const FULL: f32 = 0.97;

/// `x' = to + (x - from) * k`, `y' = cy + (y - cy) * ky`, in
/// frame-buffer pixels (`ky` is 1 but for 3D with a changed field of view).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Map {
    pub from: f32,
    pub to: f32,
    pub k: f32,
    pub cy: f32,
    pub ky: f32,
    /// The 3D squeeze: the draw keeps its own scissor (see [`apply`]).
    pub world: bool,
}

const IDENT: Map = Map {
    from: 0.0,
    to: 0.0,
    k: 1.0,
    cy: 0.0,
    ky: 1.0,
    world: false,
};

impl Map {
    fn x(from: f32, to: f32, k: f32) -> Map {
        Map {
            from,
            to,
            k,
            ..IDENT
        }
    }

    pub fn apply(&self, x: f32) -> f32 {
        self.to + (x - self.from) * self.k
    }

    pub fn apply_y(&self, y: f32) -> f32 {
        self.cy + (y - self.cy) * self.ky
    }

    fn is_ident(&self) -> bool {
        self.k == 1.0 && self.ky == 1.0
    }

    /// A real reshaping (not the identity).
    fn is_some_map(&self) -> bool {
        !self.is_ident()
    }
}

/// What a frame's draws are, carried from frame to frame.
#[derive(Debug, Default)]
pub struct WideState {
    /// Frames in a row with no 3D.
    flat_run: u32,
    /// No 3D for a while: present the picture at 4:3 and leave the 2D as
    /// the game drew it.
    pub flat: bool,
    /// The frame buffer the 3D was last drawn into.
    scene_fbp: Option<(u32, u32)>,
    /// Frames since the last one with cutscene bars (black bands across
    /// the top and bottom).
    since_bars: u32,
    /// An in-game cutscene is showing (bars seen in the last few frames).
    pub cutscene: bool,
    /// The bars were taken out of the commands being planned
    /// ([`WideState::take_bars`]): still a cutscene. Set before each `plan`.
    pub bars_hidden: bool,
    /// Native renderer marks (`Command::Native` frame, anchor) of models
    /// and levels in the commands being planned: 3D whose VU1 draws are
    /// off. Filled by the renderer before each `plan`.
    pub native_3d: HashSet<(u64, u32)>,
    /// Marks of the native frame clear, likewise.
    pub native_clears: HashSet<(u64, u32)>,
    /// The last 3D picture is still in the frame buffer: the 3D stopped,
    /// but nothing has cleared or covered it since. The game freezes the
    /// scene like this and draws over it ("You Failed!" when Octavianus is
    /// caught): that is still a wide picture, not a 4:3 screen.
    frozen_3d: bool,
    /// Frames planned (for traces).
    planned: u64,
    /// Command indices of a full-screen picture drawn from its wide
    /// version (`Renderer::scan_wide_art`): left full width, and the frame
    /// is not flat.
    pub art_draws: HashSet<usize>,
    /// Thin lines drawn over such a picture that visibly run off the left
    /// or right side of the screen, by (command index, primitive), as
    /// `Renderer::scan_wide_art` saw them.
    pub edge_lines: HashMap<(usize, usize), [bool; 2]>,
    /// The 3D camera's centre line in frame-buffer lines (GS 2048 less the
    /// camera's offset), as last seen: where VU1's field of view scales
    /// about, so EE-projected 3D (flames, glows) scales about it too.
    pub centre_y: Option<f32>,
    /// Command index -> HUD element (`sor_native::items::HudRec::elem`)
    /// of the PC HUD's draws: pieces of two elements never group, and an
    /// element whose place is known (`hud_elem`) goes there.
    pub hud_elems: HashMap<usize, u32>,
}

/// The shape changes for one frame: per command index, one map per
/// primitive (six vertices for sprites, lines and points, three for
/// triangles), or a single map for the whole draw.
pub type Plan = HashMap<usize, Vec<Map>>;

/// Vertices per primitive of a draw.
pub fn prim_len(d: &Draw) -> usize {
    match d.kind {
        DrawKind::Triangles => 3,
        _ => 6,
    }
}

/// Geometry of the wide picture, in frame-buffer pixels.
#[derive(Debug, Clone, Copy)]
pub struct Layout {
    /// Width of the game's display (512).
    pub width: f32,
    /// Vertical centre of the picture in frame-buffer lines.
    pub cy: f32,
    /// Lines of the scene's buffer that are shown.
    pub height: f32,
    /// Field of view over the game's (1 = unchanged): EE-drawn 3D is
    /// scaled by 1/fov about the centre, like VU1's.
    pub fov: f32,
    /// The line that field of view scales about: the 3D camera's centre
    /// (`WideState::centre_y`), else `cy`.
    pub world_cy: Option<f32>,
    /// Cutscenes shown at the game's 4:3 framing: the 2D all stays in the
    /// middle 4:3 part, the part that is shown.
    pub cutscenes_43: bool,
    /// Keep the 2D its true shape (off: stretched with the picture).
    pub fix_2d: bool,
    /// The squeeze: 4:3 over the picture's shape.
    pub k: f32,
    /// Half-width of the HUD area over half the display width (from `k`
    /// for a 4:3 HUD to 1 for one at the screen's edges).
    pub hud: f32,
    /// HUD size (`access::set_hud_scale`): the HUD pieces at the screen's
    /// corners grow or shrink about their corner (1 = as drawn).
    pub hud_scale: f32,
}

impl Layout {
    pub fn new(width: u32, aspect: f32, hud_aspect: f32) -> Self {
        let aspect = aspect.max(4.0 / 3.0);
        let k = (4.0 / 3.0) / aspect;
        let hud = (hud_aspect.max(4.0 / 3.0).min(aspect)) / aspect;
        Layout {
            width: width.max(1) as f32,
            cy: 224.0,
            height: 448.0,
            fov: 1.0,
            world_cy: None,
            cutscenes_43: false,
            fix_2d: true,
            k,
            hud,
            hud_scale: 1.0,
        }
    }

    /// `m` (the map of a group spanning `x0..x1`, `y0..y1`) with the HUD
    /// size applied: pieces anchored to the left or right edge, and small
    /// ones near a corner (the crowd meter's "Total"), are scaled about the
    /// HUD's corner nearest them (`h` the screen's height). Pieces in the
    /// middle (text boxes, subtitles, banners) keep their size.
    pub fn corner(&self, m: Map, x: [f32; 2], y: [f32; 2], h: f32) -> Map {
        let s = self.hud_scale;
        let w = self.width;
        if (s - 1.0).abs() < 1e-3 || m.world || !m.is_some_map() {
            return m;
        }
        let mid = (x[0] + x[1]) * 0.5;
        let edge = m.from == 0.0 || m.from == w;
        let cornerish = x[1] - x[0] < 0.3 * w
            && (mid < w / 3.0 || mid > 2.0 * w / 3.0)
            && (y[1] < 0.2 * h || y[0] > 0.8 * h);
        if !edge && !cornerish {
            return m;
        }
        let c = w / 2.0;
        let half = c * self.hud;
        let p = if mid < c { c - half } else { c + half };
        let top = (y[0] + y[1]) * 0.5 < h * 0.5;
        Map { to: p + (m.to - p) * s, k: m.k * s, cy: if top { 0.0 } else { h }, ky: s, ..m }
    }

    fn centre(&self) -> Map {
        let c = self.width / 2.0;
        Map::x(c, c, self.k)
    }

    /// Kept at the left edge of the HUD area.
    fn left(&self) -> Map {
        let c = self.width / 2.0;
        Map::x(0.0, c - c * self.hud, self.k)
    }

    /// Kept at the right edge of the HUD area.
    fn right(&self) -> Map {
        let c = self.width / 2.0;
        Map::x(self.width, c + c * self.hud, self.k)
    }

    /// A HUD piece centred on `mid` over something in the 3D: its middle
    /// goes where the 3D puts that point, its shape squeezed like other 2D.
    fn over_world(&self, mid: f32) -> Map {
        let c = self.width / 2.0;
        let f = self.fov.max(0.1);
        let to = c + (mid - c) * self.k / f;
        Map { from: mid, to, k: self.k, cy: self.cy, ky: 1.0, world: false }
    }

    /// EE-projected 3D: squeezed like VU1's, field of view included.
    pub(crate) fn world(&self) -> Map {
        let c = self.width / 2.0;
        let f = self.fov.max(0.1);
        Map {
            from: c,
            to: c,
            k: self.k / f,
            cy: self.world_cy.unwrap_or(self.cy),
            ky: 1.0 / f,
            world: true,
        }
    }

    /// 2D over a wide picture: where it was on the 4:3 picture, in the
    /// middle. `from_edge` = a line seen to run in from the screen's left
    /// or right side (`WideState::edge_lines`): it still starts at that
    /// side, not where the 4:3 picture ended.
    fn on_picture(&self, x0: f32, x1: f32, from_edge: [bool; 2]) -> Map {
        let c = self.centre();
        if from_edge == [false, false] || x1 - x0 < 1.0 {
            return c;
        }
        let to0 = if from_edge[0] { x0 } else { c.apply(x0) };
        let to1 = if from_edge[1] { x1 } else { c.apply(x1) };
        Map::x(x0, to0, (to1 - to0) / (x1 - x0))
    }

    /// The map for a group spanning `x0..x1`, or `None` to leave it.
    pub fn group(&self, x0: f32, x1: f32) -> Option<Map> {
        let w = self.width;
        let c = w / 2.0;
        if !self.fix_2d {
            return None;
        }
        // Layers are taken out piece by piece; a group that spans the
        // screen is tiles of one (left alone), unless it hangs far off one
        // side: then it is a box sliding in, kept centred below.
        let off = 0.06 * w;
        if covers(x0, x1, w) && x0 >= -off && x1 <= w + off {
            return None;
        }
        // Wide elements (text boxes, a banner sliding across) stay centred:
        // anchoring them would make them jump as they move.
        // So do pieces hanging off the screen: they are sliding in or out,
        // and anchoring them would move them when they stop.
        if x1 - x0 > 0.6 * w || x0 < -2.0 || x1 > w + 2.0 {
            return Some(self.centre());
        }
        let mid = (x0 + x1) / 2.0;
        let half = c * self.hud;
        Some(if x0 <= 0.25 * w && x1 <= 0.6 * w && mid < c {
            Map::x(0.0, c - half, self.k)
        } else if x1 >= 0.75 * w && x0 >= 0.4 * w && mid > c {
            Map::x(w, c + half, self.k)
        } else {
            self.centre()
        })
    }
}

/// Whether `x0..x1` spans the whole display (a fade, a bar, a screen
/// pass), as opposed to something wide that slides partly off it.
pub(crate) fn covers(x0: f32, x1: f32, w: f32) -> bool {
    // The dialogue box runs 14..498 of 512: close to the edges, but a
    // box. A screen pass starts and ends within a few pixels of them, and
    // may run well past them (haze, light shafts, a dimming panel): it is
    // still a layer over the whole screen, and must not join the HUD.
    let inside = 0.01 * w;
    x0 <= inside && x1 >= w - inside
}

/// Whether a draw not from VU1 is 3D the game projected itself (effects,
/// trails): depth that varies across it, or perspective texturing. The
/// HUD is flat: one depth, and texel coordinates (`FST`) or a constant Q.
/// A flat draw laid into the scene by depth: tested against the depth
/// buffer (`GEQUAL` / `GREATER`) at one depth well in front of the far end,
/// where the HUD sits (its depth is within a few steps of the maximum).
/// Fog and dust layers, and screen-space particles.
pub fn scene_layer(d: &Draw) -> bool {
    let t = d.state.test;
    let Some(v0) = d.vertices.first() else {
        return false;
    };
    d.path != 1 && t.zte() && t.ztst() >= 2 && v0.z < 0x00ff_0000 && d.vertices.iter().all(|v| v.z == v0.z)
}

/// A [`scene_layer`] spanning much of the picture's width `w` (fog and dust
/// layers): what the PC "haze" option leaves out, with the drifting sand
/// ([`without_haze`]).
pub fn is_haze(d: &Draw, w: f32) -> bool {
    if !d.state.tme || !d.state.abe || !scene_layer(d) {
        return false;
    }
    let (x0, x1) = d
        .vertices
        .iter()
        .fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v.x), a.1.max(v.x)));
    x1 - x0 >= 0.4 * w
}

/// Draw `d` with the "haze" option off: without its haze, `None` if that
/// was all of it. `effect`: a draw of the game's effect list, where a wide
/// flat draw is a splash or puff near the camera rather than a layer.
///
/// The sand drifting through the arenas is told by its look, triangle by
/// triangle ([`is_sand`]). Its draw's width must not matter: the game's
/// effects reach us merged by texture and state, so foam, splashes and
/// blood spray spread over the picture make as wide a draw as the sand
/// does, and dropping those made them blink as the camera turned.
pub fn without_haze(d: &Draw, w: f32, effect: bool) -> Option<std::borrow::Cow<'_, Draw>> {
    use std::borrow::Cow;
    if !effect && is_haze(d, w) {
        return None;
    }
    if !sand_state(d) || !d.vertices.chunks_exact(3).any(is_sand) {
        return Some(Cow::Borrowed(d));
    }
    let vertices: Vec<_> = d.vertices.chunks_exact(3).filter(|t| !is_sand(t)).flatten().copied().collect();
    (!vertices.is_empty()).then(|| Cow::Owned(Draw { vertices, ..d.clone() }))
}

/// A triangle of the arena's drifting sand: a faint film (alpha 34 of 128
/// at most) in the sand's own colour (133, 119, 95 and darker shades of
/// it). Kicked up dust is redder and denser, foam and smoke are grey.
fn is_sand(t: &[sor_gs::draw::Vertex]) -> bool {
    t.iter().all(|v| {
        let [r, g, b, a] = v.rgba.map(u32::from);
        a <= 40 && r >= g && 100 * g >= 85 * r && 100 * b >= 65 * r && 100 * b <= 80 * r
    })
}

/// How the game's CPU code draws the sand (and most of its effects):
/// palettised (8- or 4-bit) texture, blended `(Cs - Cd) * As + Cd` over the
/// scene with the alpha channel kept.
fn sand_state(d: &Draw) -> bool {
    let st = &d.state;
    let a = st.alpha;
    st.tme
        && st.abe
        && d.path == 2
        && d.kind == DrawKind::Triangles
        && matches!(st.tex0.psm(), 0x13 | 0x14)
        && st.frame.fbmsk() == 0xff00_0000
        && (a.a(), a.b(), a.c(), a.d()) == (0, 1, 0, 1)
}

/// A [`scene_layer`] spanning much of the picture's width `w`, however it
/// is blended: the haze itself, and the depth-tested passes that build its
/// mask (the arena's sand haze writes one with blending off). Squeezed
/// like the 3D, a mask left the haze in a 4:3 box in the middle.
fn wide_layer(d: &Draw, w: f32) -> bool {
    let (x0, x1) = d
        .vertices
        .iter()
        .fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v.x), a.1.max(v.x)));
    x1 - x0 >= 0.4 * w
}

pub(crate) fn is_world(d: &Draw) -> bool {
    let Some(v0) = d.vertices.first() else {
        return false;
    };
    let z_varies = d.vertices.iter().any(|v| v.z != v0.z);
    let q_varies = d.state.tme
        && !d.state.fst
        && d.vertices
            .iter()
            .any(|v| (v.q - v0.q).abs() > 1e-4 * v0.q.abs().max(1e-6));
    (z_varies && d.state.test.zte()) || q_varies
}

/// One of the black bands the game slides over the top and bottom of the
/// picture in its cutscenes, with the line where the picture begins or ends.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Bar {
    Top(f32),
    Bottom(f32),
}

/// Which cutscene bar the primitive `v` of `d` is, if any: a full-width,
/// untextured, dark band at an edge of the scene's buffer `scene`, `width`
/// wide and `height` lines high.
fn bar_of(d: &Draw, v: &[sor_gs::draw::Vertex], scene: (u32, u32), width: f32, height: f32) -> Option<Bar> {
    let f = d.state.frame;
    if d.path == 1 || (f.fbp(), f.fbw()) != scene || d.state.tme {
        return None;
    }
    if !v.iter().all(|p| p.rgba[0] < 16 && p.rgba[1] < 16 && p.rgba[2] < 16) {
        return None;
    }
    let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for p in v {
        x0 = x0.min(p.x);
        x1 = x1.max(p.x);
        y0 = y0.min(p.y);
        y1 = y1.max(p.y);
    }
    let h = y1 - y0;
    if x1 - x0 < FULL * width || h > 0.3 * height || h < 0.5 {
        return None;
    }
    if y0 <= 2.0 {
        Some(Bar::Top(y1))
    } else if y1 >= height - 2.0 {
        Some(Bar::Bottom(y0))
    } else {
        None
    }
}

/// How much closer the picture is shown so that what the game left between
/// its cutscene bars fills a screen of shape `aspect` (1 = no bars): the
/// picture's height over the height left. Never so close that more than a
/// twentieth of the game's own 4:3 width is lost at the sides.
pub fn bars_zoom(top: f32, bottom: f32, height: f32, aspect: f32) -> f32 {
    let left = 1.0 - 2.0 * (top / height).max((height - bottom) / height);
    let sides = aspect / (4.0 / 3.0) * 1.05;
    (1.0 / left.max(0.4)).min(sides).max(1.0)
}

fn trace() -> bool {
    use std::sync::OnceLock;
    static T: OnceLock<bool> = OnceLock::new();
    *T.get_or_init(|| std::env::var_os("SOR_WIDE_TRACE").is_some())
}

struct Dsu(Vec<usize>);
impl Dsu {
    fn find(&mut self, mut a: usize) -> usize {
        while self.0[a] != a {
            self.0[a] = self.0[self.0[a]];
            a = self.0[a];
        }
        a
    }
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.0[a.max(b)] = a.min(b);
        }
    }
}

/// Above this many 2D primitives in a frame, whole draws are grouped
/// instead (the pairwise grouping is quadratic).
const MAX_PRIMS: usize = 3000;
/// Pieces closer than this (GS pixels) belong together.
const PAD: f32 = 6.0;

impl WideState {
    /// The lines the game's cutscene bars leave of the picture in `cmds`
    /// (its last frame with both), and the primitives that are bars, by
    /// (command index, primitive). `None` without a bar at each edge.
    fn find_bars(&self, cmds: &[Command], width: f32, height: f32) -> Option<([f32; 2], Vec<(usize, usize)>)> {
        // A 2D screen (`flat`) has no picture between bars.
        let scene = self.scene_fbp.filter(|_| !self.flat)?;
        let (mut top, mut bottom) = (None, None);
        let mut prims = Vec::new();
        for (i, c) in cmds.iter().enumerate() {
            let Command::Draw(d) = c else { continue };
            for (n, v) in d.vertices.chunks(prim_len(d)).enumerate() {
                match bar_of(d, v, scene, width, height) {
                    Some(Bar::Top(y)) => top = Some(y),
                    Some(Bar::Bottom(y)) => bottom = Some(y),
                    None => continue,
                }
                prims.push((i, n));
            }
        }
        Some(([top?, bottom?], prims))
    }

    /// Takes the game's cutscene bars out of `cmds` and says which lines of
    /// the picture they left. The commands keep their indices.
    pub fn take_bars(&self, cmds: &[Command], width: f32, height: f32) -> Option<([f32; 2], Vec<Command>)> {
        let (lines, prims) = self.find_bars(cmds, width, height)?;
        let mut out = cmds.to_vec();
        for &(i, n) in prims.iter().rev() {
            if let Command::Draw(d) = &mut out[i] {
                let len = prim_len(d);
                let end = ((n + 1) * len).min(d.vertices.len());
                d.vertices.drain(n * len..end);
            }
        }
        Some((lines, out))
    }

    /// Plans the frames in `cmds` (one or more, each ended by a VSync) and
    /// moves the state on. `is_target` tells whether a draw samples one of
    /// the renderer's frame buffers (post-processing and screen copies: left
    /// alone, their texture coordinates are tied to where they draw).
    pub fn plan(
        &mut self,
        cmds: &[Command],
        lay: Layout,
        is_target: &dyn Fn(&Draw) -> bool,
    ) -> Plan {
        let mut plan = Plan::new();
        let mut start = 0;
        for (i, c) in cmds.iter().enumerate() {
            if matches!(c, Command::VSync { .. }) {
                self.plan_frame(cmds, start, i, lay, is_target, &mut plan);
                start = i + 1;
            }
        }
        if start < cmds.len() {
            self.plan_frame(cmds, start, cmds.len(), lay, is_target, &mut plan);
        }
        plan
    }

    #[allow(clippy::needless_range_loop)]
    fn plan_frame(
        &mut self,
        cmds: &[Command],
        a: usize,
        b: usize,
        lay: Layout,
        is_target: &dyn Fn(&Draw) -> bool,
        plan: &mut Plan,
    ) {
        self.planned += 1;
        let draws = || {
            cmds[a..b]
                .iter()
                .enumerate()
                .filter_map(move |(j, c)| match c {
                    Command::Draw(d) => Some((a + j, d)),
                    _ => None,
                })
        };
        // The scene's buffer: where most of VU1's 3D went this frame.
        let mut counts: HashMap<(u32, u32), usize> = HashMap::new();
        for (_, d) in draws().filter(|(_, d)| d.path == 1) {
            let f = d.state.frame;
            if f.fbw() >= 8 {
                *counts.entry((f.fbp(), f.fbw())).or_default() += d.vertices.len();
            }
        }
        // With the native renderer on, models and levels turn VU1's draws
        // off and leave a `Command::Native` mark: 3D all the same (without
        // this every gameplay frame looked flat and was shown at 4:3).
        for c in &cmds[a..b] {
            if let Command::Native { frame, anchor, ctx } = c {
                let f = ctx.frame;
                if f.fbw() >= 8 && self.native_3d.contains(&(*frame, *anchor)) {
                    *counts.entry((f.fbp(), f.fbw())).or_default() += 64;
                }
            }
        }
        let scene = counts.into_iter().max_by_key(|e| e.1).map(|e| e.0);
        let art = draws().any(|(i, _)| self.art_draws.contains(&i));
        if art {
            // A wide picture fills the screen: as wide as the 3D, and its
            // buffer is the scene's.
            if let Some((_, d)) = draws().find(|(i, _)| self.art_draws.contains(i)) {
                self.scene_fbp = Some((d.state.frame.fbp(), d.state.frame.fbw()));
            }
            self.flat_run = 0;
            self.flat = false;
        } else if scene.is_some() {
            self.scene_fbp = scene;
            self.flat_run = 0;
            if self.flat && trace() {
                eprintln!("wide: flat off at plan frame {}", self.planned);
            }
            self.flat = false;
            self.frozen_3d = true;
        } else if self.frozen_3d && !self.wiped(cmds, a, b, lay.width, is_target) {
            self.flat_run = 0;
        } else if draws().any(|(_, d)| d.state.tme && !is_target(d)) {
            self.frozen_3d = false;
            self.flat_run = self.flat_run.saturating_add(1);
            if self.flat_run >= FLAT_AFTER && lay.fix_2d {
                if !self.flat && trace() {
                    eprintln!("wide: flat on at plan frame {}", self.planned);
                }
                self.flat = true;
            }
        }
        if art {
            self.frozen_3d = false;
        }
        // Cutscene bars: full-width, untextured, dark bands at the top and
        // the bottom of the scene's buffer.
        if let Some(sc) = scene {
            let (mut top, mut bottom) = (self.bars_hidden, self.bars_hidden);
            for (_, d) in draws() {
                for v in d.vertices.chunks(prim_len(d)) {
                    let bar = bar_of(d, v, sc, lay.width, lay.height);
                    top |= matches!(bar, Some(Bar::Top(y)) if y >= 8.0);
                    bottom |= matches!(bar, Some(Bar::Bottom(y)) if lay.height - y >= 8.0);
                }
            }
            if top && bottom {
                self.since_bars = 0;
                self.cutscene = true;
            } else {
                self.since_bars = self.since_bars.saturating_add(1);
                if self.since_bars > 6 {
                    self.cutscene = false;
                }
            }
        }
        let Some(scene) = self.scene_fbp.filter(|_| !self.flat) else {
            return;
        };
        // Over a wide picture the 2D stays where it was on the picture.
        let centred = lay.cutscenes_43 && self.cutscene || art;
        if lay.k >= 0.999 && lay.fov == 1.0 {
            return;
        }
        // 2D pieces to group: (command index, primitive, rect).
        let mut pieces: Vec<(usize, usize, [f32; 4])> = Vec::new();
        for (i, d) in draws() {
            let f = d.state.frame;
            if d.path == 1 || (f.fbp(), f.fbw()) != scene || d.vertices.is_empty() {
                continue;
            }
            let t = d.state.test;
            if trace() {
                let r = d
                    .vertices
                    .iter()
                    .fold([f32::MAX, f32::MIN], |a, v| [a[0].min(v.x), a[1].max(v.x)]);
                let z = d
                    .vertices
                    .iter()
                    .fold([u32::MAX, 0], |a, v| [a[0].min(v.z), a[1].max(v.z)]);
                let q = d
                    .vertices
                    .iter()
                    .fold([f32::MAX, f32::MIN], |a, v| [a[0].min(v.q), a[1].max(v.q)]);
                eprintln!(
                    "wide: draw {i} path {} zte {} ztst {} tme {} fst {} tgt {} kind {:?} n {} x {:.0}..{:.0} z {:x}..{:x} q {:.3}..{:.3} zmsk {}",
                    d.path, t.zte(), t.ztst(), d.state.tme, d.state.fst, d.state.tme && is_target(d), d.kind, d.vertices.len(), r[0], r[1], z[0], z[1], q[0], q[1], d.state.zbuf.zmsk()
                );
            }
            if d.state.tme && is_target(d) || self.art_draws.contains(&i) {
                continue;
            }
            if is_world(d) {
                // EE-projected 3D: squeezed like VU1's.
                plan.insert(i, vec![lay.world()]);
                continue;
            }
            if scene_layer(d) {
                // Haze, dust and fog laid in the scene's depth: large ones
                // cover the picture (left as drawn, stretched with it);
                // small ones are particles, squeezed like the 3D. Never
                // part of the HUD.
                if !wide_layer(d, lay.width) {
                    plan.insert(i, vec![lay.world()]);
                }
                continue;
            }
            let n = prim_len(d);
            for (p, v) in d.vertices.chunks(n).enumerate() {
                let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                for v in v {
                    r[0] = r[0].min(v.x);
                    r[1] = r[1].min(v.y);
                    r[2] = r[2].max(v.x);
                    r[3] = r[3].max(v.y);
                }
                // Full-width pieces (clears, fades, bars) stay as drawn and
                // must not tie everything they cover into one group.
                // Over a wide picture only layers do: a line or a caption
                // across the whole 4:3 screen (the blood line under "Game
                // Over") belongs to the picture and keeps its place on it.
                let sc = d.state.scissor;
                let on_picture = art && d.state.tme && r[3] - r[1] < 0.5 * (sc.y1() as f32 + 1.0 - sc.y0() as f32);
                if covers(r[0], r[2], lay.width) && !on_picture {
                    continue;
                }
                pieces.push((i, p, r));
            }
        }
        // Full-screen layers drawn as a grid of equal tiles (film grain,
        // the game's screen filters): left as drawn, like a full-width
        // piece. Keyed by the texture they repeat.
        {
            let mut tiles: HashMap<u64, ([f32; 2], usize, [f32; 2], bool)> = HashMap::new();
            for (i, _, r) in &pieces {
                let Command::Draw(d) = &cmds[*i] else {
                    continue;
                };
                let key = if d.state.tme {
                    d.state.tex0.0
                } else {
                    u64::MAX
                };
                let wh = [r[2] - r[0], r[3] - r[1]];
                let e = tiles
                    .entry(key)
                    .or_insert(([f32::MAX, f32::MIN], 0, wh, true));
                e.0 = [e.0[0].min(r[0]), e.0[1].max(r[2])];
                e.1 += 1;
                e.3 &= (wh[0] - e.2[0]).abs() <= 1.0 && (wh[1] - e.2[1]).abs() <= 1.0;
            }
            let layer = |d: &Draw| {
                let key = if d.state.tme {
                    d.state.tex0.0
                } else {
                    u64::MAX
                };
                tiles
                    .get(&key)
                    .is_some_and(|e| e.3 && e.1 >= 4 && e.0[1] - e.0[0] >= FULL * lay.width)
            };
            pieces.retain(|(i, _, _)| match &cmds[*i] {
                Command::Draw(d) => art || !layer(d),
                _ => false,
            });
        }
        if trace() {
            for (i, p, r) in &pieces {
                eprintln!(
                    "wide: piece {i}/{p} {:.0},{:.0}..{:.0},{:.0}",
                    r[0], r[1], r[2], r[3]
                );
            }
        }
        if pieces.is_empty() {
            return;
        }
        // Too many to pair up: one rect per draw.
        if pieces.len() > MAX_PRIMS {
            let mut per: Vec<(usize, usize, [f32; 4])> = Vec::new();
            for (i, _, r) in pieces {
                match per.last_mut() {
                    Some(l) if l.0 == i => {
                        l.2 = [
                            l.2[0].min(r[0]),
                            l.2[1].min(r[1]),
                            l.2[2].max(r[2]),
                            l.2[3].max(r[3]),
                        ];
                    }
                    _ => per.push((i, usize::MAX, r)),
                }
            }
            pieces = per;
        }
        let n = pieces.len();
        let mut dsu = Dsu((0..n).collect());
        let tex = |i: usize| match &cmds[i] {
            Command::Draw(d) if d.state.tme => d.state.tex0.0,
            _ => u64::MAX,
        };
        // Pieces hanging off screen that are mostly off it or wider than
        // the HUD (sheets and banners sweeping across) never join others:
        // they would make the health bar's group hang off the edge, and it
        // would be centred.
        let w = lay.width;
        let off = |r: [f32; 4]| {
            let rw = r[2] - r[0];
            (r[0] < -2.0 || r[2] > w + 2.0)
                && (rw > 0.6 * w || r[2].min(w) - r[0].max(0.0) < 0.5 * rw)
        };
        // Screen wipes: a draw of plain (untextured) shapes that together
        // reach from the top of the screen to the bottom and hang past one
        // of its sides, such as the game's area change wipe (a ragged black
        // edge sweeping across, made of many thin bands, and the solid part
        // behind it). Like fades they are meant to cover the screen, so they
        // stay as drawn and stretch with the picture to its full width, and
        // they join nothing.
        let mut by_draw: HashMap<usize, [f32; 4]> = HashMap::new();
        for (i, _, r) in &pieces {
            let e = by_draw.entry(*i).or_insert([f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
            *e = [e[0].min(r[0]), e[1].min(r[1]), e[2].max(r[2]), e[3].max(r[3])];
        }
        // Top to bottom of the draw's own scissor (the 2D is often drawn to
        // a half-height field buffer, 0..224).
        by_draw.retain(|i, r| {
            let Command::Draw(d) = &cmds[*i] else {
                return false;
            };
            let sc = d.state.scissor;
            let (y0, y1) = (sc.y0() as f32, sc.y1() as f32 + 1.0);
            let h = y1 - y0;
            tex(*i) == u64::MAX && h >= 100.0 && r[1] <= y0 + 0.05 * h && r[3] >= y1 - 0.05 * h
        });
        // The ragged edge may be a draw of its own that does not reach past
        // the side yet: it goes with the solid part it touches. Told apart,
        // the edge was squeezed to the middle and a bar opened between them.
        let solid: Vec<[f32; 4]> = by_draw.values().copied().filter(|r| r[0] < -2.0 || r[2] > w + 2.0).collect();
        let wipes: HashSet<usize> = by_draw
            .iter()
            .filter(|(_, r)| solid.iter().any(|s| *r == s || (r[2] - s[0]).abs() <= 1.0 || (s[2] - r[0]).abs() <= 1.0))
            .map(|(i, _)| *i)
            .collect();
        if trace() && !wipes.is_empty() {
            eprintln!("wide: wipe draws {wipes:?}");
        }
        // What a pair is judged by, looked up once per piece: a page of text
        // is some hundred pieces, and each meets every other.
        let bits: Vec<Piece> = pieces
            .iter()
            .map(|&(i, _, r)| {
                let elem = self.hud_elems.get(&i).map(|&e| hud_family(e));
                Piece {
                    draw: i,
                    r,
                    tex: tex(i),
                    elem,
                    known: elem.is_some_and(|e| sor_native::items::hud_elem(e) != HudPlace::Auto),
                    wipe: wipes.contains(&i),
                    off: off(r),
                }
            })
            .collect();
        join_pieces(&bits, &mut dsu);
        let mut span: HashMap<usize, [f32; 4]> = HashMap::new();
        for x in 0..n {
            let g = dsu.find(x);
            let r = pieces[x].2;
            let e = span.entry(g).or_insert([f32::MAX, f32::MIN, f32::MAX, f32::MIN]);
            e[0] = e[0].min(r[0]);
            e[1] = e[1].max(r[2]);
            e[2] = e[2].min(r[1]);
            e[3] = e[3].max(r[3]);
        }
        let ident = IDENT;
        if lay.k >= 0.999 {
            // Only the field of view changed: the 2D stays as drawn.
            plan.retain(|_, v| v.iter().any(|m| !m.is_ident()));
            return;
        }
        if trace() {
            for (g, s) in &span {
                eprintln!(
                    "wide: group {g} x {:.0}..{:.0} -> {:?}",
                    s[0],
                    s[1],
                    lay.group(s[0], s[1])
                );
            }
        }
        for x in 0..n {
            let g0 = dsu.find(x);
            let s = span[&g0];
            let place = self.hud_elems.get(&pieces[x].0).map(|&e| sor_native::items::hud_elem(e));
            let m = match (lay.group(s[0], s[1]), place) {
                _ if wipes.contains(&pieces[x].0) => ident,
                _ if art => {
                    let p = &pieces[x];
                    lay.on_picture(p.2[0], p.2[2], self.edge_lines.get(&(p.0, p.1)).copied().unwrap_or_default())
                }
                (Some(_), _) if centred => lay.centre(),
                (_, Some(HudPlace::Left)) if lay.fix_2d => lay.left(),
                (_, Some(HudPlace::Right)) if lay.fix_2d => lay.right(),
                // Over the 3D: its middle moves with the 3D, its shape
                // stays true.
                (_, Some(HudPlace::World)) if lay.fix_2d => lay.over_world((s[0] + s[1]) * 0.5),
                (g, _) => g.unwrap_or(ident),
            };
            let (i, p) = (pieces[x].0, pieces[x].1);
            let Command::Draw(d) = &cmds[i] else {
                continue;
            };
            let m = lay.corner(m, [s[0], s[1]], [s[2], s[3]], d.state.scissor.y1() as f32 + 1.0);
            if trace() && lay.hud_scale != 1.0 {
                eprintln!("wide: hud piece {i}/{p} group y {:.0}..{:.0} h {} -> {m:?}", s[2], s[3], d.state.scissor.y1() + 1);
            }
            let prims = d.vertices.len().div_ceil(prim_len(d));
            let e = plan.entry(i).or_insert_with(|| vec![ident; prims]);
            if p == usize::MAX {
                e.iter_mut().for_each(|q| *q = m);
            } else if let Some(q) = e.get_mut(p) {
                *q = m;
            }
        }
        plan.retain(|_, v| v.iter().any(|m| !m.is_ident()));
    }
}

impl WideState {
    /// A frame that clears the screen or covers it with a picture.
    fn wiped(&self, cmds: &[Command], a: usize, b: usize, w: f32, is_target: &dyn Fn(&Draw) -> bool) -> bool {
        cmds[a..b].iter().any(|c| match c {
            Command::Native { frame, anchor, .. } => self.native_clears.contains(&(*frame, *anchor)),
            Command::Draw(d) => {
                let (picture, fill) = (d.state.tme && !is_target(d), !d.state.tme && !d.state.abe);
                let r = d.vertices.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, v| {
                    [r[0].min(v.x), r[1].min(v.y), r[2].max(v.x), r[3].max(v.y)]
                });
                let sc = d.state.scissor;
                let (y0, y1) = (sc.y0() as f32, sc.y1() as f32 + 1.0);
                let edge = 0.1 * (y1 - y0);
                (picture || fill) && covers(r[0], r[2], w) && r[1] <= y0 + edge && r[3] >= y1 - edge
            }
            _ => false,
        })
    }
}

/// A 2D piece as [`join_pieces`] sees it.
#[derive(Clone, Copy, Debug)]
struct Piece {
    /// Its draw (command index).
    draw: usize,
    r: [f32; 4],
    /// The draw's texture (`u64::MAX`: none).
    tex: u64,
    /// The PC HUD element it is part of.
    elem: Option<u32>,
    /// That element has a place of its own (not `HudPlace::Auto`).
    known: bool,
    /// Part of a screen wipe: joins nothing.
    wipe: bool,
    /// Hangs off the screen: joins only its like.
    off: bool,
}

/// Pieces belong together when one mostly covers the other (a bar in
/// its frame, text on its box), or when they touch and were drawn
/// one after the other (the parts of one frame). Two elements that
/// only brush each other (a banner over the end of the health bar)
/// stay apart.
fn join_pieces(pieces: &[Piece], dsu: &mut Dsu) {
    let area = |r: [f32; 4]| ((r[2] - r[0]).max(1.0)) * ((r[3] - r[1]).max(1.0));
    for (x, a) in pieces.iter().enumerate() {
        if a.wipe {
            continue;
        }
        let r = a.r;
        for (y, b) in pieces.iter().enumerate().skip(x + 1) {
            let s = b.r;
            // No rule below joins pieces further apart than this.
            if r[1] - 4.0 * PAD > s[3] || s[1] - 4.0 * PAD > r[3] {
                continue;
            }
            if b.wipe || a.off != b.off {
                continue;
            }
            // The PC HUD knows its elements: one with a known place
            // (edge, over the 3D) never joins another. Elements with no
            // known place (a message box and its text, menus) join by
            // where they sit, as before.
            if a.elem != b.elem && (a.known || b.known) {
                continue;
            }
            if a.elem == b.elem && a.elem.is_some() && a.draw != b.draw {
                // Same element: one piece of it, wherever its parts are.
                if r[0] - 4.0 * PAD <= s[2] && s[0] - 4.0 * PAD <= r[2] && r[1] - 4.0 * PAD <= s[3] && s[1] - 4.0 * PAD <= r[3] {
                    dsu.join(x, y);
                }
                continue;
            }
            // One draw's pieces on the same band are one element: a text
            // box's left and right corners come in one draw, its middle
            // pieces in later ones.
            if a.draw == b.draw && r[1] < s[3] && s[1] < r[3] {
                dsu.join(x, y);
                continue;
            }
            if !(r[0] - PAD <= s[2] && s[0] - PAD <= r[2] && r[1] - PAD <= s[3] && s[1] - PAD <= r[3]) {
                continue;
            }
            let iw = r[2].min(s[2]) - r[0].max(s[0]);
            let ih = r[3].min(s[3]) - r[1].max(s[1]);
            let covered = iw > 0.0 && ih > 0.0 && iw * ih >= 0.5 * area(r).min(area(s));
            // Touching pieces drawn one after the other, or cut from
            // the same texture (the parts of one frame), belong together.
            if covered || a.draw.abs_diff(b.draw) <= 2 || a.tex == b.tex {
                dsu.join(x, y);
            }
        }
    }
}

/// The PC HUD element a record goes with for placement: a message's
/// button icons (`classMESSAGE::button_disp`) sit inside its text
/// (`classMESSAGE` text 0x215120), so they move as one; else itself.
fn hud_family(e: u32) -> u32 {
    match e {
        0x216150 => 0x215120,
        e => e,
    }
}

/// An effect-list draw placed as [`WideState::plan`] places one: what stands
/// in the scene by `world` ([`Layout::world`]), a layer or overlay across the
/// picture as it is.
pub(crate) fn placed(d: &Draw, world: Map, w: f32) -> Draw {
    if is_world(d) || (scene_layer(d) && !wide_layer(d, w)) {
        apply(d, &[world])
    } else {
        d.clone()
    }
}

/// `d` with `maps` applied (one per primitive, or one for all), its scissor
/// widened to cover where the pieces went.
pub fn apply(d: &Draw, maps: &[Map]) -> Draw {
    let mut out = d.clone();
    let n = prim_len(d);
    let sc = d.state.scissor;
    let (mut x0, mut x1) = (f32::MAX, f32::MIN);
    for (p, v) in out.vertices.chunks_mut(n).enumerate() {
        let m = maps.get(p).or(maps.first()).copied().unwrap_or(IDENT);
        for v in v.iter_mut() {
            v.x = m.apply(v.x);
            v.y = m.apply_y(v.y);
        }
        x0 = x0.min(m.apply(sc.x0() as f32));
        x1 = x1.max(m.apply(sc.x1() as f32 + 1.0) - 1.0);
        if m.world {
            // 3D squeezed into the wider view still reaches the screen's
            // edges: the game's scissor (the screen) stays. Squeezing it
            // too cut the arena's sand haze off at the 4:3 edges.
            x0 = x0.min(sc.x0() as f32);
            x1 = x1.max(sc.x1() as f32);
        }
    }
    if x0 <= x1 {
        let x0 = (x0.floor().max(0.0) as u64).min(2047);
        let x1 = (x1.ceil().max(0.0) as u64).min(2047);
        let s = sc.0 & !(0x7ff | (0x7ff << 16));
        out.state.scissor = sor_gs::regs::Scissor(s | x0 | (x1 << 16));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Quads of the game's effects as they reach the renderer: palettised,
    /// alpha blended, one quad per (x, width, colour).
    fn effect_draw(quads: &[(f32, f32, [u8; 4])]) -> Draw {
        let mut d = sprite(true, 512.0);
        d.kind = DrawKind::Triangles;
        d.state.abe = true;
        d.state.tex0 = sor_gs::regs::Tex0(0x13 << 20);
        d.state.frame = sor_gs::regs::Frame(0xff00_0000 << 32);
        d.state.alpha = sor_gs::regs::Alpha(0x44);
        let v0 = d.vertices[0];
        d.vertices = quads
            .iter()
            .flat_map(|&(x, w, rgba)| {
                let at = move |x: f32, y: f32, z: u32| sor_gs::draw::Vertex { x, y, z, rgba, ..v0 };
                [at(x, 0.0, 9000), at(x + w, 0.0, 9100), at(x, 40.0, 9200), at(x + w, 0.0, 9100), at(x, 40.0, 9200), at(x + w, 40.0, 9300)]
            })
            .collect();
        d
    }

    #[test]
    fn haze_off_keeps_foam_and_blood_however_wide() {
        let foam = [78, 79, 79, 47];
        for d in [
            effect_draw(&[(0.0, 100.0, foam)]),
            effect_draw(&[(-200.0, 300.0, foam), (500.0, 400.0, foam)]),
            effect_draw(&[(-700.0, 2000.0, foam)]),
            effect_draw(&[(-50.0, 60.0, [127, 0, 0, 127]), (500.0, 60.0, [127, 0, 0, 20])]),
            effect_draw(&[(-50.0, 60.0, [166, 139, 113, 118]), (500.0, 60.0, [116, 97, 79, 7])]),
        ] {
            assert_eq!(without_haze(&d, 512.0, true).as_deref(), Some(&d));
            assert_eq!(without_haze(&d, 512.0, false).as_deref(), Some(&d));
        }
    }

    #[test]
    fn haze_off_takes_the_sand_out_of_a_shared_draw() {
        let (sand, blood) = ([133, 119, 95, 34], [127, 0, 0, 127]);
        let mixed = effect_draw(&[(10.0, 90.0, sand), (100.0, 50.0, blood), (300.0, 600.0, [71, 61, 50, 13])]);
        assert_eq!(without_haze(&mixed, 512.0, true).as_deref(), Some(&effect_draw(&[(100.0, 50.0, blood)])));
        assert!(without_haze(&effect_draw(&[(10.0, 20.0, sand)]), 512.0, true).is_none());
    }

    #[test]
    fn haze_off_drops_a_flat_layer_but_not_a_near_splash() {
        let mut d = effect_draw(&[(0.0, 400.0, [90, 99, 98, 79])]);
        d.state.test = sor_gs::regs::Test(1 << 16 | 2 << 17);
        d.vertices.iter_mut().for_each(|v| v.z = 9000);
        assert!(without_haze(&d, 512.0, false).is_none());
        assert_eq!(without_haze(&d, 512.0, true).as_deref(), Some(&d));
    }

    #[test]
    fn hud_size_scales_about_the_corner() {
        let mut l = Layout::new(512, 16.0 / 9.0, f32::INFINITY);
        l.hud_scale = 1.5;
        // Health bar, top left: its top-left corner (the screen's) stays.
        let m = l.corner(l.group(10.0, 200.0).unwrap(), [10.0, 200.0], [10.0, 40.0], 448.0);
        assert!(m.apply(0.0).abs() < 1e-4 && m.apply_y(0.0).abs() < 1e-4);
        assert!((m.apply_y(40.0) - 60.0).abs() < 1e-4);
        // Bottom right: grows up and left from the corner.
        let m = l.corner(l.group(400.0, 502.0).unwrap(), [400.0, 502.0], [400.0, 440.0], 448.0);
        assert!((m.apply(512.0) - 512.0).abs() < 1e-4 && (m.apply_y(448.0) - 448.0).abs() < 1e-4);
        assert!(m.apply_y(400.0) < 400.0);
        // Centred boxes keep their size.
        let c = l.group(200.0, 300.0).unwrap();
        assert_eq!(l.corner(c, [200.0, 300.0], [300.0, 400.0], 448.0), c);
        // A small piece near the bottom-right corner but mapped as centred
        // still scales about that corner, so it keeps its place beside the
        // meter.
        let t = l.group(350.0, 384.0).unwrap();
        let ts = l.corner(t, [350.0, 384.0], [420.0, 440.0], 448.0);
        let p = 256.0 + 256.0 * l.hud;
        assert!(((ts.apply(384.0) - p) - (t.apply(384.0) - p) * 1.5).abs() < 1e-3);
    }

    #[test]
    fn groups_go_to_their_edge() {
        // 32:9, HUD at the screen's edges.
        let l = Layout::new(512, 32.0 / 9.0, f32::INFINITY);
        assert!((l.k - 0.375).abs() < 1e-6);
        // A box at the left edge keeps touching the left edge.
        let m = l.group(10.0, 200.0).unwrap();
        assert!((m.apply(10.0) - 10.0 * 0.375).abs() < 1e-4);
        // At the right edge, the right edge.
        let m = l.group(400.0, 502.0).unwrap();
        assert!((m.apply(512.0) - 512.0).abs() < 1e-4);
        // In the middle, squeezed about the centre.
        let m = l.group(200.0, 300.0).unwrap();
        assert!((m.apply(256.0) - 256.0).abs() < 1e-4);
        assert!((m.apply(200.0) - (256.0 - 56.0 * 0.375)).abs() < 1e-4);
        // A box sliding in from the right stays centred, as does a wide
        // one partly off screen, instead of jumping or being left alone.
        let m = l.group(377.0, 572.0).unwrap();
        assert!((m.apply(256.0) - 256.0).abs() < 1e-4);
        let m = l.group(10.0, 572.0).unwrap();
        assert!((m.apply(256.0) - 256.0).abs() < 1e-4);
        // A wide box across the middle stays centred.
        let m = l.group(10.0, 498.0).unwrap();
        assert!((m.apply(256.0) - 256.0).abs() < 1e-4);
        // Full width: left alone.
        assert!(l.group(0.0, 512.0).is_none());
        // A layer running past both edges (haze, light shafts): left alone.
        assert!(covers(-60.0, 600.0, 512.0));
    }

    #[test]
    fn native_3d_is_not_flat() {
        // Gameplay with the native renderer: no VU1 draws, only marks.
        let l = Layout::new(512, 16.0 / 9.0, f32::INFINITY);
        let mark = |f: u64| Command::Native {
            frame: f,
            anchor: 0,
            ctx: Box::new(sor_gs::draw::NativeCtx {
                frame: sor_gs::regs::Frame(8 << 16),
                ..Default::default()
            }),
        };
        let vs = Command::VSync { field: 0 };
        let mut w = WideState::default();
        for f in 0..30 {
            w.native_3d.clear();
            w.native_3d.insert((f, 0));
            w.plan(&[mark(f), vs.clone()], l, &|_| false);
        }
        assert!(!w.flat);
        // The same marks when they are not models or levels, with the
        // menu's own pictures: a menu. It clears the screen first.
        for f in 30..60 {
            w.native_3d.clear();
            w.native_clears.insert((f, 0));
            w.plan(
                &[mark(f), Command::Draw(sprite(true, 100.0)), vs.clone()],
                l,
                &|_| false,
            );
        }
        assert!(w.flat);
    }

    fn sprite(tme: bool, w: f32) -> Draw {
        let v = |x: f32, y: f32| sor_gs::draw::Vertex {
            x,
            y,
            ..Default::default()
        };
        let mut st = sor_gs::draw::DrawState::default();
        st.frame.0 = 8 << 16;
        st.tme = tme;
        Draw {
            state: st,
            vertices: vec![
                v(0.0, 0.0),
                v(w, 0.0),
                v(0.0, 224.0),
                v(w, 0.0),
                v(w, 224.0),
                v(0.0, 224.0),
            ],
            kind: DrawKind::Sprites,
            texture: None,
            palette: None,
            path: 2,
        }
    }

    #[test]
    fn fades_after_3d_stay_wide() {
        // The last 3D frame fading out (black sprites, a wipe), then frames
        // that draw nothing or only copy the last frame: never 4:3.
        let l = Layout::new(512, 16.0 / 9.0, f32::INFINITY);
        let mark = |f: u64| Command::Native {
            frame: f,
            anchor: 0,
            ctx: Box::new(sor_gs::draw::NativeCtx {
                frame: sor_gs::regs::Frame(8 << 16),
                ..Default::default()
            }),
        };
        let vs = Command::VSync { field: 0 };
        let mut w = WideState::default();
        for f in 0..10 {
            w.native_3d.clear();
            w.native_3d.insert((f, 0));
            w.plan(&[mark(f), vs.clone()], l, &|_| false);
        }
        let copy = sprite(true, 512.0);
        for _ in 0..60 {
            w.plan(
                &[Command::Draw(sprite(false, 512.0)), vs.clone()],
                l,
                &|_| false,
            );
            w.plan(&[vs.clone()], l, &|_| false);
            w.plan(&[Command::Draw(copy.clone()), vs.clone()], l, &|d| {
                d.state.tme
            });
        }
        assert!(!w.flat);
        // A screen with pictures of its own (title, menu, briefing): 4:3
        // (or its wide art) as before. It clears the screen first.
        for f in 100..100 + FLAT_AFTER as u64 {
            w.native_clears.insert((f, 0));
            w.plan(
                &[mark(f), Command::Draw(sprite(true, 200.0)), vs.clone()],
                l,
                &|_| false,
            );
        }
        assert!(w.flat);
        // Fades on it keep it so.
        for _ in 0..30 {
            w.plan(
                &[Command::Draw(sprite(false, 512.0)), vs.clone()],
                l,
                &|_| false,
            );
        }
        assert!(w.flat);
    }

    /// An untextured quad (two triangles) as a GIF-path draw.
    fn quad(x0: f32, y0: f32, x1: f32, y1: f32, path: u8) -> Command {
        let v = |x: f32, y: f32| sor_gs::draw::Vertex { x, y, rgba: [0, 0, 0, 0x80], q: 1.0, ..Default::default() };
        Command::Draw(Draw {
            state: sor_gs::draw::DrawState { frame: sor_gs::regs::Frame(8 << 16), scissor: sor_gs::regs::Scissor(511 << 16 | 447 << 48), ..Default::default() },
            vertices: vec![v(x0, y0), v(x1, y0), v(x0, y1), v(x1, y0), v(x1, y1), v(x0, y1)],
            kind: DrawKind::Triangles,
            texture: None,
            palette: None,
            path,
        })
    }

    #[test]
    fn screen_wipe_stays_full_screen() {
        let l = Layout::new(512, 16.0 / 9.0, f32::INFINITY);
        let mut cmds = vec![quad(100.0, 100.0, 300.0, 300.0, 1)];
        // The area-change wipe (fade_trans01): one draw of thin black bands
        // from a ragged edge to past the right of the screen, top to
        // bottom, and a solid quad from past the left up to the edge.
        let mut strips = quad(0.0, 0.0, 0.0, 0.0, 3);
        if let Command::Draw(d) = &mut strips {
            d.vertices.clear();
            for i in 0..128 {
                let y = i as f32 * 3.5;
                let x = 300.0 + 20.0 * (i as f32 * 0.2).sin();
                if let Command::Draw(q) = quad(x, y, 572.0, y + 3.5, 3) {
                    d.vertices.extend(q.vertices);
                }
            }
        }
        cmds.push(strips);
        cmds.push(quad(-60.0, 0.0, 300.0, 448.0, 3));
        // A HUD box at the left edge.
        cmds.push(quad(10.0, 20.0, 100.0, 40.0, 3));
        let boxed = cmds.len() - 1;
        cmds.push(Command::VSync { field: 0 });
        let mut w = WideState::default();
        let plan = w.plan(&cmds, l, &|_| false);
        // The wipe is left as drawn (stretched with the picture)...
        let kept = |i: usize| plan.get(&i).is_none_or(|v| v.iter().all(|m| m.is_ident()));
        assert!((1..boxed).all(kept), "wipe was reshaped");
        // ...while the HUD still keeps its shape.
        assert!(plan.contains_key(&boxed));
    }

    #[test]
    fn hud_area_can_be_narrower() {
        // 32:9 with a 16:9 HUD: the left edge of the HUD area is a quarter
        // of the way in.
        let l = Layout::new(512, 32.0 / 9.0, 16.0 / 9.0);
        let m = l.group(0.0, 100.0).unwrap();
        assert!((m.apply(0.0) - 128.0).abs() < 1e-4);
        // A 4:3 HUD is the old frame, squeezed about the centre.
        let l = Layout::new(512, 21.0 / 9.0, 4.0 / 3.0);
        let m = l.group(0.0, 100.0).unwrap();
        assert!((m.apply(0.0) - (256.0 - 256.0 * l.k)).abs() < 1e-3);
    }

    #[test]
    fn pc_hud_elements_go_where_the_game_means() {
        // 32:9. A talk icon over a character near the left of the screen
        // (classITEM_DISP::entry_arrow_icon, 0x204dc0) and the life gauge
        // touching it (0x20f400).
        let l = Layout::new(512, 32.0 / 9.0, f32::INFINITY);
        let cmds = vec![
            quad(100.0, 100.0, 300.0, 300.0, 1),
            quad(40.0, 60.0, 70.0, 80.0, 3),
            quad(10.0, 20.0, 200.0, 62.0, 3),
            Command::VSync { field: 0 },
        ];
        // Guessed from the picture: both are one group at the left edge.
        let mut w = WideState::default();
        let plan = w.plan(&cmds, l, &|_| false);
        assert_eq!(plan[&1][0].apply(55.0), plan[&2][0].apply(55.0), "joined as one piece");
        // The PC HUD: the icon stays over the character (where the 3D puts
        // x 55), the gauge goes to the left edge.
        let mut w = WideState::default();
        w.hud_elems.insert(1, 0x204dc0);
        w.hud_elems.insert(2, 0x20f400);
        let plan = w.plan(&cmds, l, &|_| false);
        let at = 256.0 + (55.0 - 256.0) * l.k;
        assert!((plan[&1][0].apply(55.0) - at).abs() < 1e-3, "icon follows the 3D");
        assert!((plan[&1][0].apply(70.0) - plan[&1][0].apply(40.0) - 30.0 * l.k).abs() < 1e-3, "icon keeps its shape");
        assert!(plan[&2][0].apply(10.0).abs() < 10.0 * l.k + 1e-3, "gauge at the left edge");
    }

    #[test]
    fn pc_hud_text_stays_in_its_message_box() {
        // 16:9. A message box across the bottom (0x217200) and its text in
        // the box's left half (0x215120): neither has a known place, so the
        // text moves with its box.
        let l = Layout::new(512, 16.0 / 9.0, f32::INFINITY);
        let cmds = vec![
            quad(100.0, 100.0, 300.0, 140.0, 1),
            quad(40.0, 160.0, 472.0, 220.0, 3),
            quad(60.0, 170.0, 200.0, 190.0, 3),
            Command::VSync { field: 0 },
        ];
        let mut w = WideState::default();
        w.hud_elems.insert(1, 0x217200);
        w.hud_elems.insert(2, 0x215120);
        let plan = w.plan(&cmds, l, &|_| false);
        let (b, t) = (plan.get(&1).map(|v| v[0]).unwrap_or(IDENT), plan.get(&2).map(|v| v[0]).unwrap_or(IDENT));
        assert!(!t.is_ident(), "the 2D is fixed up at all");
        assert!((b.apply(60.0) - t.apply(60.0)).abs() < 1e-3, "text keeps its place in the box");
    }

    /// The game's cutscene bars come out with the lines they left, without
    /// moving the other commands; one bar alone, or a fade, is not a pair.
    #[test]
    fn cutscene_bars_are_taken_out() {
        let mut l = Layout::new(512, 16.0 / 9.0, f32::INFINITY);
        l.height = 224.0;
        l.cy = 224.0;
        let vs = Command::VSync { field: 0 };
        let mut w = WideState::default();
        w.plan(&[quad(100.0, 100.0, 300.0, 200.0, 1), vs.clone()], l, &|_| false);
        let fade = quad(0.0, 0.0, 512.0, 224.0, 2);
        let (top, bottom) = (quad(0.0, 0.0, 512.0, 32.0, 2), quad(0.0, 192.0, 512.0, 224.0, 2));
        let world = quad(100.0, 100.0, 300.0, 200.0, 1);
        let cmds = [bottom.clone(), fade.clone(), top.clone(), world, vs.clone()];
        let (lines, out) = w.take_bars(&cmds, 512.0, 224.0).unwrap();
        assert_eq!(lines, [32.0, 192.0]);
        assert_eq!(out.len(), cmds.len());
        assert_eq!(out[1], fade);
        for i in [0, 2] {
            assert!(matches!(&out[i], Command::Draw(d) if d.vertices.is_empty()));
        }
        assert!(w.take_bars(&[top.clone(), fade, vs.clone()], 512.0, 224.0).is_none());
        // Bars at the edges of a 224 line buffer are a cutscene; so is a
        // frame they were taken out of.
        w.plan(&cmds, l, &|_| false);
        assert!(w.cutscene);
        w.cutscene = false;
        w.bars_hidden = true;
        w.plan(&out, l, &|_| false);
        assert!(w.cutscene);
    }

    /// The bars leave 160 of 224 lines: the camera comes closer until those
    /// fill the screen, sliding with them, and never crops much of the
    /// sides on a narrow screen.
    #[test]
    fn cutscene_zoom_follows_the_bars() {
        let z = |t: f32, a: f32| bars_zoom(t, 224.0 - t, 224.0, a);
        assert_eq!(z(0.0, 16.0 / 9.0), 1.0);
        assert!((z(32.0, 16.0 / 9.0) - 1.4).abs() < 1e-4);
        assert!((z(32.0, 21.0 / 9.0) - 1.4).abs() < 1e-4);
        assert!((z(32.0, 1.6) - 1.26).abs() < 1e-4);
        assert!(z(16.0, 16.0 / 9.0) > z(8.0, 16.0 / 9.0));
    }

    /// "You Failed!" (Octavianus caught): the scene freezes under a white
    /// fade and the words, with no 3D and no clear: it stays wide until the
    /// next screen clears it.
    #[test]
    fn frozen_scene_is_not_flat() {
        let l = Layout::new(512, 16.0 / 9.0, f32::INFINITY);
        let words = || {
            let mut c = quad(128.0, 200.0, 384.0, 256.0, 2);
            if let Command::Draw(d) = &mut c {
                d.state.tme = true;
            }
            c
        };
        let fade = || {
            let mut c = quad(0.0, 0.0, 512.0, 448.0, 2);
            if let Command::Draw(d) = &mut c {
                d.state.abe = true;
            }
            c
        };
        let mut w = WideState::default();
        w.plan(&[quad(100.0, 100.0, 300.0, 300.0, 1), Command::VSync { field: 0 }], l, &|_| false);
        for _ in 0..3 * FLAT_AFTER {
            let plan = w.plan(&[words(), fade(), Command::VSync { field: 0 }], l, &|_| false);
            assert!(!w.flat && w.frozen_3d);
            assert!((plan[&0][0].apply(256.0) - 256.0).abs() < 1e-3, "words in the middle");
            assert!(!plan.contains_key(&1), "the fade covers the screen");
        }
        // A screen that clears first is a 4:3 screen again after a while.
        for _ in 0..FLAT_AFTER {
            w.plan(&[quad(0.0, 0.0, 512.0, 448.0, 2), words(), Command::VSync { field: 0 }], l, &|_| false);
        }
        assert!(w.flat);
    }

    /// "Game Over" at 16:9: the blood line runs in from the screen's left
    /// side. Drawn as one full-width piece while it grows (its right end
    /// clear), then as two: it must not jump between them.
    #[test]
    fn game_over_line_does_not_jump() {
        let l = Layout::new(512, 16.0 / 9.0, f32::INFINITY);
        let tex = |x0, y0, x1, y1| {
            let mut c = quad(x0, y0, x1, y1, 2);
            if let Command::Draw(d) = &mut c {
                d.state.tme = true;
            }
            c
        };
        let run = |lines: Vec<Command>, edge: [bool; 2]| {
            let mut cmds = vec![tex(0.0, 0.0, 512.0, 448.0)];
            cmds.extend(lines);
            cmds.push(Command::VSync { field: 0 });
            let mut w = WideState::default();
            w.art_draws.insert(0);
            for p in 0..2 {
                w.edge_lines.insert((1, p), edge);
            }
            let plan = w.plan(&cmds, l, &|_| false);
            assert!(!w.flat);
            assert!(!plan.contains_key(&0), "the picture fills the screen");
            plan
        };
        let growing = run(vec![tex(0.0, 168.0, 512.0, 176.0)], [true, false]);
        let done = run(vec![tex(0.0, 168.0, 344.0, 176.0), tex(344.0, 168.0, 512.0, 176.0)], [true, false]);
        for p in [&growing, &done] {
            assert!(p[&1][0].apply(0.0).abs() < 1e-3, "starts at the screen's side");
        }
        let end = 256.0 + 256.0 * l.k;
        assert!((growing[&1][0].apply(512.0) - end).abs() < 1e-2);
        assert!((done[&2][0].apply(512.0) - end).abs() < 1e-2);
        assert!((done[&1][0].apply(344.0) - done[&2][0].apply(344.0)).abs() < 1e-2, "no gap");
    }

    /// A wipe's ragged edge goes with the solid part behind it before it
    /// reaches the screen's side itself.
    #[test]
    fn wipe_edge_and_solid_stay_together() {
        let l = Layout::new(512, 16.0 / 9.0, f32::INFINITY);
        let cmds = vec![
            quad(100.0, 100.0, 300.0, 300.0, 1),
            quad(210.0, 0.0, 405.0, 448.0, 2),
            quad(405.0, 0.0, 572.0, 448.0, 2),
            Command::VSync { field: 0 },
        ];
        let plan = WideState::default().plan(&cmds, l, &|_| false);
        assert!(!plan.contains_key(&1) && !plan.contains_key(&2), "both as drawn");
    }

    /// The quick way out (too far apart up or down) changes no group: the
    /// same pieces joined with every pair judged by the full rules.
    #[test]
    fn far_pieces_are_skipped_without_changing_groups() {
        let mut seed = 7u32;
        let mut rnd = |n: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % n
        };
        let mut joined = 0;
        for round in 0..300 {
            let pieces: Vec<Piece> = (0..60)
                .map(|i| {
                    let (x, y) = (rnd(700) as f32 - 60.0, rnd(440) as f32);
                    let elem = [None, None, Some(1), Some(2)][rnd(4) as usize];
                    Piece {
                        draw: i / (1 + round % 4),
                        r: [x, y, x + 1.0 + rnd(90) as f32, y + 1.0 + rnd(30) as f32],
                        tex: [u64::MAX, 1, 2, 3][rnd(4) as usize],
                        elem,
                        known: elem == Some(2),
                        wipe: rnd(20) == 0,
                        off: rnd(8) == 0,
                    }
                })
                .collect();
            let mut quick = Dsu((0..pieces.len()).collect());
            join_pieces(&pieces, &mut quick);
            let mut full = Dsu((0..pieces.len()).collect());
            let area = |r: [f32; 4]| ((r[2] - r[0]).max(1.0)) * ((r[3] - r[1]).max(1.0));
            let near = |r: [f32; 4], s: [f32; 4], p: f32| r[0] - p <= s[2] && s[0] - p <= r[2] && r[1] - p <= s[3] && s[1] - p <= r[3];
            for (x, a) in pieces.iter().enumerate() {
                for (y, b) in pieces.iter().enumerate().skip(x + 1) {
                    if a.wipe || b.wipe || a.off != b.off || a.elem != b.elem && (a.known || b.known) {
                        continue;
                    }
                    let (r, s) = (a.r, b.r);
                    let ov = (r[2].min(s[2]) - r[0].max(s[0])).max(0.0) * (r[3].min(s[3]) - r[1].max(s[1])).max(0.0);
                    let join = if a.elem == b.elem && a.elem.is_some() && a.draw != b.draw {
                        near(r, s, 4.0 * PAD)
                    } else {
                        a.draw == b.draw && r[1] < s[3] && s[1] < r[3]
                            || near(r, s, PAD) && (ov > 0.0 && ov >= 0.5 * area(r).min(area(s)) || a.draw.abs_diff(b.draw) <= 2 || a.tex == b.tex)
                    };
                    if join {
                        full.join(x, y);
                    }
                }
            }
            for i in 0..pieces.len() {
                assert_eq!(quick.find(i), full.find(i), "round {round} piece {i}");
                joined += usize::from(quick.find(i) != i);
            }
        }
        assert!(joined > 1000, "{joined}");
    }
}

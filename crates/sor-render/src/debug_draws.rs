//! Draw inspector and pass views for the debug tools.
//!
//! Off unless the host attaches a [`DrawDebug`] with
//! [`crate::Renderer::set_draw_debug`]; with none attached `execute` takes
//! exactly the path it always did.
//!
//! While attached, every draw is sorted into a [`Class`] (the game's 3D, the
//! HUD, a known full-screen effect, a screen pass that samples a frame
//! buffer but is not one of the known effects, work-buffer draws, plain
//! 2D...), listed with its texture, blend, depth test and screen rectangle
//! ([`Report`]), and can be shown in a [`View`]: each class washed in its own
//! colour, one class alone, classes hidden, wireframe, or overdraw. A point
//! on the picture lists the draws covering it ("pick"), and one draw can be
//! outlined or hidden by its [`DrawInfo::sig`], which stays the same frame
//! to frame while the draw does.

use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use sor_gs::draw::{Draw, DrawKind};

use crate::effects::{self, Effect};

/// What a draw is, for colouring and filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Class {
    /// VU1 3D (the world, characters).
    Scene3D,
    /// One of the known full-screen effects (`effects::Effect`).
    Effect(Effect),
    /// A screen pass reading a frame buffer that is not a known effect
    /// (light rays, flares, haze layers yet to be named).
    ScreenPass,
    /// HUD and menus (the UI layer's split).
    Hud,
    /// Untextured sprites over most of the screen (clears, fades).
    Fill,
    /// Other 2D and EE-built geometry on the picture (particles, sprites).
    Other2D,
    /// Draws into work buffers, not the picture (effect stages, shadows).
    Offscreen,
}

impl Class {
    /// All classes in menu order (effects in `Effect::ALL` order).
    pub fn all() -> Vec<Class> {
        let mut v = vec![Class::Scene3D, Class::Hud, Class::ScreenPass, Class::Fill, Class::Other2D, Class::Offscreen];
        v.extend(Effect::ALL.iter().map(|&e| Class::Effect(e)));
        v
    }

    /// Bit for [`DrawDebug::hidden_classes`].
    pub fn bit(self) -> u32 {
        match self {
            Class::Scene3D => 1 << 0,
            Class::Hud => 1 << 1,
            Class::ScreenPass => 1 << 2,
            Class::Fill => 1 << 3,
            Class::Other2D => 1 << 4,
            Class::Offscreen => 1 << 5,
            Class::Effect(e) => 1 << (8 + e as u32),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Class::Scene3D => "3D scene",
            Class::Hud => "HUD/menus",
            Class::ScreenPass => "screen pass (unknown)",
            Class::Fill => "fill/fade",
            Class::Other2D => "2D/particles",
            Class::Offscreen => "offscreen",
            Class::Effect(e) => match e {
                Effect::Afterimage => "fx afterimage",
                Effect::Bloom => "fx bloom",
                Effect::LightHaze => "fx light haze",
                Effect::MotionBlur => "fx motion blur",
                Effect::EdgeSmoothing => "fx edge smoothing",
                Effect::FilmGrain => "fx film grain",
                Effect::ColourGrading => "fx colour grade",
                Effect::Haze => "fx haze",
                Effect::LightRays => "fx light rays",
                Effect::LensFlare => "fx lens flare",
            },
        }
    }

    /// The colour the class is washed in (RGB).
    pub fn colour(self) -> [u8; 3] {
        match self {
            Class::Scene3D => [40, 120, 255],
            Class::Hud => [255, 220, 0],
            Class::ScreenPass => [255, 0, 200],
            Class::Fill => [140, 140, 140],
            Class::Other2D => [0, 230, 120],
            Class::Offscreen => [90, 60, 30],
            Class::Effect(e) => match e {
                Effect::Afterimage => [255, 120, 0],
                Effect::Bloom => [255, 255, 255],
                Effect::LightHaze => [255, 40, 40],
                Effect::MotionBlur => [0, 255, 255],
                Effect::EdgeSmoothing => [160, 80, 255],
                Effect::FilmGrain => [120, 255, 0],
                Effect::ColourGrading => [255, 160, 180],
                Effect::Haze => [200, 180, 140],
                Effect::LightRays => [255, 240, 120],
                Effect::LensFlare => [255, 0, 80],
            },
        }
    }
}

/// How the picture is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Normal,
    /// Each draw on the picture washed in its class colour.
    Tint,
    /// Only draws of this class reach the picture (work buffers still
    /// build, so effects keep their inputs).
    Isolate(Class),
    /// Triangle edges over the picture, in class colours.
    Wire,
    /// How many times each pixel is drawn (brighter = more).
    Overdraw,
}

impl View {
    pub fn name(self) -> String {
        match self {
            View::Normal => "normal".into(),
            View::Tint => "colour by pass".into(),
            View::Isolate(c) => format!("only {}", c.name()),
            View::Wire => "wireframe".into(),
            View::Overdraw => "overdraw".into(),
        }
    }
}

/// What the host sets.
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub view: View,
    /// Fill [`Report::draws`] each frame (the inspector list).
    pub capture: bool,
    /// Classes kept off the picture ([`Class::bit`]).
    pub hidden_classes: u32,
    /// Draws kept off the picture, by signature.
    pub hidden: HashSet<u64>,
    /// Draw outlined in magenta, by signature.
    pub selected: Option<u64>,
    /// List the draws covering this point (GS picture pixels).
    pub pick: Option<[f32; 2]>,
}

/// One draw as listed.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawInfo {
    /// Order in the frame (0 = first).
    pub index: u32,
    pub class: Class,
    /// Stays the same frame to frame for the same draw.
    pub sig: u64,
    pub kind: DrawKind,
    /// GIF path: 1 VU1, 2 VIF direct, 3 GIF (EE / 2D).
    pub path: u8,
    pub tris: u32,
    /// Bounds in GS pixels: x0, y0, x1, y1.
    pub rect: [f32; 4],
    /// Frame buffer page and format drawn into.
    pub fbp: u32,
    pub fpsm: u8,
    /// Texture block, format and size (0 when untextured).
    pub tbp: u32,
    pub tpsm: u8,
    pub tw: u32,
    pub th: u32,
    /// Blend: enabled, then A, B, C, D selectors and FIX.
    pub abe: bool,
    pub blend: [u32; 5],
    /// Depth: test on, test (0 never, 1 always, 2 >=, 3 >), writes.
    pub zte: bool,
    pub ztst: u32,
    pub zwrite: bool,
    /// The draw reads a frame buffer the game drew (a screen pass).
    pub samples_target: bool,
}

impl DrawInfo {
    /// One line for the console and the dump file.
    pub fn line(&self) -> String {
        let tex = if self.tbp != 0 || self.tw != 0 {
            format!("tex {:05x} psm{:02x} {}x{}", self.tbp, self.tpsm, self.tw, self.th)
        } else {
            "untextured".into()
        };
        let blend = if self.abe {
            let [a, b, c, d, fix] = self.blend;
            let n = |v: u32, cs: &'static str, cd: &'static str| match v {
                0 => cs,
                1 => cd,
                _ => "0",
            };
            let cc = match c {
                0 => "As".to_string(),
                1 => "Ad".to_string(),
                _ => format!("{fix}"),
            };
            format!("({}-{})*{}+{}", n(a, "Cs", "Cd"), n(b, "Cs", "Cd"), cc, n(d, "Cs", "Cd"))
        } else {
            "opaque".into()
        };
        let z = match (self.zte, self.ztst) {
            (false, _) | (true, 1) => "z:none",
            (true, 0) => "z:never",
            (true, 2) => "z:>=",
            _ => "z:>",
        };
        format!(
            "#{:<4} {:<22} {:?}/p{} {:>5} tri  [{:4.0},{:4.0}-{:4.0},{:4.0}]  fb {:03x}  {}  {}  {}{}{}  sig {:016x}",
            self.index,
            self.class.name(),
            self.kind,
            self.path,
            self.tris,
            self.rect[0],
            self.rect[1],
            self.rect[2],
            self.rect[3],
            self.fbp,
            tex,
            blend,
            z,
            if self.zwrite { "+w" } else { "" },
            if self.samples_target { "  reads-fb" } else { "" },
            self.sig
        )
    }
}

/// One frame's draws, for the host.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub frame: u64,
    pub draws: Vec<DrawInfo>,
    /// Indices into `draws` covering [`Config::pick`], topmost last.
    pub picked: Vec<usize>,
    /// Draws per class (all of them, even with `capture` off).
    pub counts: Vec<(Class, u32)>,
    /// GS read-out size of the picture.
    pub display: (u32, u32),
}

/// The link between the host and the renderer.
#[derive(Debug, Clone, Default)]
pub struct DrawDebug {
    pub config: Arc<Mutex<Config>>,
    pub report: Arc<Mutex<Report>>,
}

/// What `execute` does with one draw.
#[derive(Default)]
pub struct Plan {
    /// Leave the draw out.
    pub skip: bool,
    /// Draw this instead.
    pub replace: Option<Draw>,
    /// Then these.
    pub after: Vec<Draw>,
}

/// The renderer's side: this frame's config and what it has seen so far.
#[derive(Default)]
pub struct State {
    link: DrawDebug,
    cfg: Config,
    index: u32,
    draws: Vec<DrawInfo>,
    counts: Vec<(Class, u32)>,
    picked: Vec<usize>,
    cleared: bool,
}

impl State {
    pub fn new(link: DrawDebug) -> State {
        let cfg = link.config.lock().map(|c| c.clone()).unwrap_or_default();
        State { link, cfg, ..State::default() }
    }

    /// Sorts a draw into its class.
    pub fn classify(d: &Draw, hud: bool, samples_target: bool) -> Class {
        if let Some(e) = effects::classify(d) {
            return Class::Effect(e);
        }
        if d.state.frame.fbp() != 0 {
            return Class::Offscreen;
        }
        if hud {
            return Class::Hud;
        }
        if d.path == 1 {
            return Class::Scene3D;
        }
        if samples_target && d.state.tme {
            return Class::ScreenPass;
        }
        if !d.state.tme && d.kind == DrawKind::Sprites && rect_of(d).map_or(false, |r| (r[2] - r[0]) >= 400.0) {
            return Class::Fill;
        }
        Class::Other2D
    }

    /// Looks at one draw (after the widescreen reshaping) and says what to
    /// draw for it.
    pub fn plan(&mut self, d: &Draw, hud: bool, samples_target: bool) -> Plan {
        let class = Self::classify(d, hud, samples_target);
        let index = self.index;
        self.index += 1;
        match self.counts.iter_mut().find(|c| c.0 == class) {
            Some(c) => c.1 += 1,
            None => self.counts.push((class, 1)),
        }
        let rect = rect_of(d).unwrap_or([0.0; 4]);
        let sig = signature(d, class, rect);
        let on_picture = class != Class::Offscreen;
        if self.cfg.capture || self.cfg.pick.is_some() {
            let st = &d.state;
            let info = DrawInfo {
                index,
                class,
                sig,
                kind: d.kind,
                path: d.path,
                tris: (d.vertices.len() / 3) as u32,
                rect,
                fbp: st.frame.fbp(),
                fpsm: st.frame.psm(),
                tbp: if st.tme { st.tex0.tbp0() } else { 0 },
                tpsm: if st.tme { st.tex0.psm() } else { 0 },
                tw: if st.tme { st.tex0.width() } else { 0 },
                th: if st.tme { st.tex0.height() } else { 0 },
                abe: st.abe,
                blend: [st.alpha.a(), st.alpha.b(), st.alpha.c(), st.alpha.d(), st.alpha.fix()],
                zte: st.test.zte(),
                ztst: st.test.ztst(),
                zwrite: !st.zbuf.zmsk(),
                samples_target,
            };
            if let Some(p) = self.cfg.pick {
                if on_picture && covers(d, p) {
                    self.picked.push(self.draws.len());
                }
            }
            if self.cfg.capture || self.cfg.pick.is_some() {
                self.draws.push(info);
            }
        }
        let mut plan = Plan::default();
        if !on_picture {
            return plan;
        }
        if self.cfg.hidden_classes & class.bit() != 0 || self.cfg.hidden.contains(&sig) {
            plan.skip = true;
            return plan;
        }
        let colour = class.colour();
        match self.cfg.view {
            View::Normal => {}
            View::Tint => plan.after.push(flat(d, colour, Blend::Mix(0x50), Depth::Same)),
            View::Isolate(c) => {
                if c != class {
                    plan.skip = true;
                    return plan;
                }
            }
            View::Wire => plan.after.push(wire(d, colour)),
            View::Overdraw => {
                if !self.cleared {
                    self.cleared = true;
                    plan.after.push(clear(d));
                }
                plan.skip = true;
                plan.after.push(flat(d, [18, 10, 4], Blend::Add, Depth::Off));
            }
        }
        if self.cfg.selected == Some(sig) {
            plan.after.push(wire(d, [255, 0, 255]));
        }
        plan
    }

    /// End of a frame: hands the report over and picks up the host's
    /// latest settings.
    pub fn end_frame(&mut self, frame: u64, display: (u32, u32)) {
        if let Ok(mut r) = self.link.report.lock() {
            r.frame = frame;
            r.display = display;
            r.counts = std::mem::take(&mut self.counts);
            if self.cfg.capture || self.cfg.pick.is_some() {
                r.draws = std::mem::take(&mut self.draws);
                r.picked = std::mem::take(&mut self.picked);
            } else {
                r.draws.clear();
                r.picked.clear();
            }
        }
        self.draws.clear();
        self.picked.clear();
        self.counts.clear();
        self.index = 0;
        self.cleared = false;
        if let Ok(c) = self.link.config.lock() {
            self.cfg = c.clone();
        }
    }
}

fn rect_of(d: &Draw) -> Option<[f32; 4]> {
    let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for v in &d.vertices {
        r[0] = r[0].min(v.x);
        r[1] = r[1].min(v.y);
        r[2] = r[2].max(v.x);
        r[3] = r[3].max(v.y);
    }
    (r[0] <= r[2]).then_some(r)
}

/// Stable identity: what is drawn and roughly where, not its order.
fn signature(d: &Draw, class: Class, rect: [f32; 4]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    class.hash(&mut h);
    d.kind.hash(&mut h);
    d.path.hash(&mut h);
    let st = &d.state;
    st.frame.fbp().hash(&mut h);
    st.tme.hash(&mut h);
    if st.tme {
        st.tex0.tbp0().hash(&mut h);
        st.tex0.psm().hash(&mut h);
        st.tex0.tw().hash(&mut h);
        st.tex0.th().hash(&mut h);
        st.clut_hash.hash(&mut h);
    }
    st.abe.hash(&mut h);
    st.alpha.0.hash(&mut h);
    st.test.0.hash(&mut h);
    // 3D moves with the camera: keep its place out of it. 2D keeps its
    // place to tell same-textured pieces apart (to 16 pixels).
    if d.path == 1 {
        // Which part of the mesh: its first texture coordinates.
        if let Some(v) = d.vertices.first() {
            ((v.s * 64.0).round() as i32).hash(&mut h);
            ((v.t * 64.0).round() as i32).hash(&mut h);
        }
    } else {
        for v in rect {
            ((v / 16.0).round() as i32).hash(&mut h);
        }
        (d.vertices.len() as u32).hash(&mut h);
    }
    h.finish()
}

fn covers(d: &Draw, p: [f32; 2]) -> bool {
    d.vertices.chunks_exact(3).any(|t| {
        let s = |a: &sor_gs::draw::Vertex, b: &sor_gs::draw::Vertex| {
            (b.x - a.x) * (p[1] - a.y) - (b.y - a.y) * (p[0] - a.x)
        };
        let (d0, d1, d2) = (s(&t[0], &t[1]), s(&t[1], &t[2]), s(&t[2], &t[0]));
        (d0 >= 0.0 && d1 >= 0.0 && d2 >= 0.0) || (d0 <= 0.0 && d1 <= 0.0 && d2 <= 0.0)
    })
}

enum Blend {
    /// (Cs - Cd) * fix/128 + Cd.
    Mix(u32),
    /// Cs + Cd.
    Add,
}

enum Depth {
    /// The draw's own test, passing at its own depth, no writes.
    Same,
    /// No test, no writes.
    Off,
}

/// The draw as flat colour, blended over the picture.
fn flat(d: &Draw, rgb: [u8; 3], blend: Blend, depth: Depth) -> Draw {
    let mut x = d.clone();
    x.texture = None;
    x.palette = None;
    let st = &mut x.state;
    st.tme = false;
    st.fge = false;
    st.abe = true;
    st.pabe = false;
    st.fba = false;
    st.colclamp = true;
    // ALPHA: A bits 0-1, B 2-3, C 4-5, D 6-7, FIX 32-39.
    st.alpha.0 = match blend {
        Blend::Mix(fix) => (1 << 2) | (2 << 4) | (1 << 6) | (u64::from(fix) << 32),
        Blend::Add => (2 << 2) | (2 << 4) | (1 << 6) | (0x80u64 << 32),
    };
    // TEST: no alpha or destination-alpha test; ZTE bit 16, ZTST 17-18.
    let zte_on = st.test.zte();
    let ztst = match depth {
        Depth::Same if zte_on && st.test.ztst() == 3 => 2,
        Depth::Same if zte_on => st.test.ztst(),
        _ => 1,
    };
    st.test.0 = (1 << 16) | (u64::from(ztst) << 17);
    st.zbuf.0 |= 1 << 32;
    // Every channel written.
    st.frame.0 &= 0xffff_ffff;
    for v in &mut x.vertices {
        v.rgba = [rgb[0], rgb[1], rgb[2], 0x80];
    }
    x
}

/// A black full-screen fill under the overdraw view, sized by the draw's
/// scissor.
fn clear(d: &Draw) -> Draw {
    let sc = d.state.scissor;
    let (x0, y0, x1, y1) = (sc.x0() as f32, sc.y0() as f32, sc.x1() as f32 + 1.0, sc.y1() as f32 + 1.0);
    let mut x = flat(d, [0, 0, 0], Blend::Mix(0x80), Depth::Off);
    x.state.abe = false;
    x.kind = DrawKind::Triangles;
    let v = |px: f32, py: f32| sor_gs::draw::Vertex { x: px, y: py, rgba: [0, 0, 0, 0x80], ..Default::default() };
    x.vertices = vec![v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y0), v(x1, y1), v(x0, y1)];
    x
}

/// The draw's triangle edges as thin quads.
fn wire(d: &Draw, rgb: [u8; 3]) -> Draw {
    let mut x = flat(d, rgb, Blend::Mix(0x80), Depth::Off);
    x.state.abe = false;
    x.kind = DrawKind::Triangles;
    let mut out = Vec::with_capacity(d.vertices.len() * 6);
    let w = 0.6;
    for t in d.vertices.chunks_exact(3) {
        for (a, b) in [(&t[0], &t[1]), (&t[1], &t[2]), (&t[2], &t[0])] {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 0.01 {
                continue;
            }
            let (nx, ny) = (-dy / len * w, dx / len * w);
            let mut p = |px: f32, py: f32, z: u32| {
                out.push(sor_gs::draw::Vertex { x: px, y: py, z, rgba: [rgb[0], rgb[1], rgb[2], 0x80], ..Default::default() })
            };
            p(a.x - nx, a.y - ny, a.z);
            p(b.x - nx, b.y - ny, b.z);
            p(b.x + nx, b.y + ny, b.z);
            p(a.x - nx, a.y - ny, a.z);
            p(b.x + nx, b.y + ny, b.z);
            p(a.x + nx, a.y + ny, a.z);
        }
    }
    x.vertices = out;
    x
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_gs::draw::Vertex;

    fn tri(path: u8, fbp: u64) -> Draw {
        let v = |x: f32, y: f32| Vertex { x, y, ..Default::default() };
        let mut st = sor_gs::draw::DrawState::default();
        st.frame.0 = fbp;
        Draw {
            state: st,
            vertices: vec![v(0.0, 0.0), v(100.0, 0.0), v(0.0, 100.0)],
            kind: DrawKind::Triangles,
            texture: None,
            palette: None,
            path,
        }
    }

    #[test]
    fn classes_and_pick() {
        assert_eq!(State::classify(&tri(1, 0), false, false), Class::Scene3D);
        assert_eq!(State::classify(&tri(1, 0), true, false), Class::Hud);
        assert_eq!(State::classify(&tri(1, 0x78), false, false), Class::Offscreen);
        assert_eq!(State::classify(&tri(3, 0), false, false), Class::Other2D);
        assert!(covers(&tri(1, 0), [10.0, 10.0]));
        assert!(!covers(&tri(1, 0), [90.0, 90.0]));
    }

    #[test]
    fn normal_view_changes_nothing_and_hiding_skips() {
        let link = DrawDebug::default();
        let mut s = State::new(link.clone());
        let p = s.plan(&tri(1, 0), false, false);
        assert!(!p.skip && p.replace.is_none() && p.after.is_empty());
        link.config.lock().unwrap().hidden_classes = Class::Scene3D.bit();
        link.config.lock().unwrap().capture = true;
        s.end_frame(1, (640, 448));
        let p = s.plan(&tri(1, 0), false, false);
        assert!(p.skip);
        s.end_frame(2, (640, 448));
        assert_eq!(link.report.lock().unwrap().draws.len(), 1);
    }

    #[test]
    fn wire_makes_two_triangles_per_edge() {
        let w = wire(&tri(1, 0), [1, 2, 3]);
        assert_eq!(w.vertices.len(), 3 * 6);
    }
}

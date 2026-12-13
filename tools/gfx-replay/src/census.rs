//! `--census`: which of the game's rendering systems each frame's GS
//! primitives belong to, and how much of that the native renderer can
//! already take. This is the measure behind the plan's "native share".
//!
//! A recording holds only what the front end is fed, so systems are told
//! apart by what reaches the GS:
//!
//! * PATH1 primitives by the VU1 program that kicked them (characters,
//!   level geometry, particles, water, blood, shadow casters/receivers);
//! * everything else by where it draws: into a work buffer, or a
//!   full-screen pass over the picture, is a post effect; screen-space
//!   draws after the last full-screen pass are the HUD; the rest (EE-built
//!   primitives into the scene) are effects.
//!
//! Two weights are printed: triangles (vertex and CPU cost) and covered
//! pixels at the game's own resolution (fill cost, the larger part of GPU
//! time on the GS path).

use std::collections::BTreeMap;

use sor_gs::draw::{Command, Draw, DrawKind};
use sor_vu1::Kind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bucket {
    /// Characters and objects the native Model path draws today (opaque
    /// parts on model[0], [1], [2], [18]).
    ModelNative,
    /// Character parts still on the GS path (blended, clipped, effect
    /// passes, rigid/unlit programs).
    ModelGs,
    /// Level parts the native Stage path draws today (stage[0] to [7]).
    StageNative,
    /// Level parts still on the GS path (mirror, constant colour, blended).
    StageGs,
    Particles,
    Blood,
    Water,
    Shadows,
    /// EE-built primitives drawn into the scene (effects, trails, flares).
    Effects,
    Post,
    Hud,
    /// Clears and copies of whole buffers.
    Clear,
}

impl Bucket {
    fn name(self) -> &'static str {
        match self {
            Bucket::ModelNative => "characters (native-ready)",
            Bucket::ModelGs => "characters (GS only)",
            Bucket::StageNative => "levels (native-ready)",
            Bucket::StageGs => "levels (GS only)",
            Bucket::Particles => "particles",
            Bucket::Blood => "blood decals",
            Bucket::Water => "water",
            Bucket::Shadows => "shadows",
            Bucket::Effects => "effects (EE primitives)",
            Bucket::Post => "post effects",
            Bucket::Hud => "HUD, menus, text",
            Bucket::Clear => "clears and copies",
        }
    }

    fn native(self) -> bool {
        matches!(self, Bucket::ModelNative | Bucket::StageNative)
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct Weight {
    draws: u64,
    tris: u64,
    /// Covered pixels (triangle area inside the scissor), game resolution.
    area: f64,
}

/// A draw with where it came from.
pub struct Tagged {
    pub draw: Draw,
    /// The VU1 program, for PATH1.
    pub kind: Option<Kind>,
}

#[derive(Default)]
pub struct Census {
    frame: Vec<Tagged>,
    totals: BTreeMap<Bucket, Weight>,
    /// Per VU1 program, GS-only primitives (what to port next).
    by_kind: BTreeMap<String, Weight>,
    frames: u64,
    /// Frames with any PATH1 3D (gameplay or cutscene, not menus).
    scene_frames: u64,
    scene_totals: BTreeMap<Bucket, Weight>,
}

fn weight(d: &Draw) -> Weight {
    let sc = d.state.scissor;
    let (sx0, sy0, sx1, sy1) = (sc.x0() as f32, sc.y0() as f32, sc.x1() as f32 + 1.0, sc.y1() as f32 + 1.0);
    let mut area = 0.0f64;
    for t in d.vertices.chunks_exact(3) {
        // Area of the triangle's bounding box inside the scissor bounds the
        // clipped triangle; scale the triangle's area by the kept share.
        let (x0, x1) = (t.iter().map(|v| v.x).fold(f32::MAX, f32::min), t.iter().map(|v| v.x).fold(f32::MIN, f32::max));
        let (y0, y1) = (t.iter().map(|v| v.y).fold(f32::MAX, f32::min), t.iter().map(|v| v.y).fold(f32::MIN, f32::max));
        let full = ((x1 - x0) * (y1 - y0)) as f64;
        if full <= 0.0 || !full.is_finite() {
            continue;
        }
        let kept = ((x1.min(sx1) - x0.max(sx0)).max(0.0) * (y1.min(sy1) - y0.max(sy0)).max(0.0)) as f64;
        let a = 0.5 * ((t[1].x - t[0].x) * (t[2].y - t[0].y) - (t[2].x - t[0].x) * (t[1].y - t[0].y)).abs() as f64;
        area += a * (kept / full);
    }
    Weight { draws: 1, tris: (d.vertices.len() / 3) as u64, area }
}

fn bbox(d: &Draw) -> [f32; 4] {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for v in &d.vertices {
        b[0] = b[0].min(v.x);
        b[1] = b[1].min(v.y);
        b[2] = b[2].max(v.x);
        b[3] = b[3].max(v.y);
    }
    b
}

/// A sprite draw that spans the picture's width (post passes are drawn in
/// strips, so height is not asked for).
fn full_width(d: &Draw) -> bool {
    let b = bbox(d);
    d.kind == DrawKind::Sprites && b[2] - b[0] >= 500.0
}

fn vu_bucket(k: Kind, d: &Draw) -> Bucket {
    use Kind::*;
    let blended = d.state.abe;
    match k {
        Model0 | Model1 | Model2 | Model18 if !blended => Bucket::ModelNative,
        Model16 | Stage22 => Bucket::Shadows,
        Stage0 | Stage1 | Stage2 | Stage3 | Stage4 | Stage5 | Stage6 | Stage7 if !blended => Bucket::StageNative,
        Stage0 | Stage1 | Stage2 | Stage3 | Stage4 | Stage5 | Stage6 | Stage7 | StageMirror | Stage21 => Bucket::StageGs,
        Blood | BloodClip => Bucket::Blood,
        Particles => Bucket::Particles,
        Water => Bucket::Water,
        _ => Bucket::ModelGs,
    }
}

impl Census {
    pub fn push(&mut self, cmds: Vec<Command>, kind: Option<Kind>) {
        for c in cmds {
            if let Command::Draw(draw) = c {
                self.frame.push(Tagged { draw, kind });
            }
        }
    }

    /// Ends a frame: classifies its draws and adds them to the totals.
    pub fn vsync(&mut self, count: bool) {
        let frame = std::mem::take(&mut self.frame);
        if !count {
            return;
        }
        // The buffer the frame ends on, and its last full-width pass.
        let last_fbp = frame.last().map(|t| t.draw.state.frame.fbp());
        let last_full = frame
            .iter()
            .rposition(|t| Some(t.draw.state.frame.fbp()) == last_fbp && t.kind.is_none() && full_width(&t.draw));
        let has_3d = frame.iter().any(|t| t.kind.is_some());
        let mut per: BTreeMap<Bucket, Weight> = BTreeMap::new();
        for (i, t) in frame.iter().enumerate() {
            let d = &t.draw;
            let w = weight(d);
            let b = match t.kind {
                Some(k) if d.path == 1 => vu_bucket(k, d),
                _ => {
                    let fbp = d.state.frame.fbp();
                    let screen = d.state.fst || !d.state.tme;
                    if Some(fbp) != last_fbp {
                        // Work buffers: post passes, shadow maps' clears.
                        Bucket::Post
                    } else if full_width(d) {
                        if d.state.tme {
                            Bucket::Post
                        } else {
                            Bucket::Clear
                        }
                    } else if last_full.map_or(true, |l| i > l) && screen {
                        Bucket::Hud
                    } else if has_3d {
                        Bucket::Effects
                    } else {
                        Bucket::Hud
                    }
                }
            };
            let e = per.entry(b).or_default();
            e.draws += w.draws;
            e.tris += w.tris;
            e.area += w.area;
            if let (Some(k), false) = (t.kind, b.native()) {
                let e = self.by_kind.entry(format!("{k:?}{}", if d.state.abe { " blended" } else { "" })).or_default();
                e.draws += w.draws;
                e.tris += w.tris;
                e.area += w.area;
            }
        }
        self.frames += 1;
        if has_3d {
            self.scene_frames += 1;
        }
        for (b, w) in per {
            for m in [Some(&mut self.totals), has_3d.then_some(&mut self.scene_totals)].into_iter().flatten() {
                let e = m.entry(b).or_default();
                e.draws += w.draws;
                e.tris += w.tris;
                e.area += w.area;
            }
        }
    }

    fn table(title: &str, frames: u64, m: &BTreeMap<Bucket, Weight>) {
        if frames == 0 {
            return;
        }
        let (tt, ta): (u64, f64) = m.values().fold((0, 0.0), |a, w| (a.0 + w.tris, a.1 + w.area));
        println!("\n{title} ({frames} frames)");
        println!("| system | draws/frame | triangles/frame | triangle share | fill share |");
        println!("| --- | ---: | ---: | ---: | ---: |");
        let n = frames as f64;
        for (b, w) in m {
            println!(
                "| {} | {:.1} | {:.0} | {:.1}% | {:.1}% |",
                b.name(),
                w.draws as f64 / n,
                w.tris as f64 / n,
                100.0 * w.tris as f64 / tt.max(1) as f64,
                100.0 * w.area / ta.max(1.0)
            );
        }
        let (nt, na) = m.iter().filter(|(b, _)| b.native()).fold((0u64, 0.0f64), |a, (_, w)| (a.0 + w.tris, a.1 + w.area));
        println!(
            "native-ready share: {:.1}% of triangles, {:.1}% of fill ({:.0} px of {:.0} px per frame)",
            100.0 * nt as f64 / tt.max(1) as f64,
            100.0 * na / ta.max(1.0),
            na / n,
            ta / n
        );
    }

    pub fn report(&self) {
        Self::table("All frames", self.frames, &self.totals);
        Self::table("Frames with 3D", self.scene_frames, &self.scene_totals);
        println!("\nVU1 programs still on the GS path (frames with 3D):");
        println!("| program | draws/frame | triangles/frame | fill px/frame |");
        println!("| --- | ---: | ---: | ---: |");
        let n = self.scene_frames.max(1) as f64;
        let mut v: Vec<_> = self.by_kind.iter().collect();
        v.sort_by(|a, b| b.1.area.total_cmp(&a.1.area));
        for (k, w) in v {
            println!("| {k} | {:.1} | {:.0} | {:.0} |", w.draws as f64 / n, w.tris as f64 / n, w.area / n);
        }
    }
}

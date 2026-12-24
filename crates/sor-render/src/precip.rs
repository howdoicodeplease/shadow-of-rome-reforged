//! Falling rain and snow over the native 3D, for the arena mix's weather
//! (`sor_machine::arena_mix`): the game's own snow and rain effects only
//! exist in the levels that load them, so a run that brings weather to
//! another place draws it here.
//!
//! Runs inside `world_fx_run` (`ground.rs`) after the ground effects and
//! volumetric light, on its view and scratch images: drops on a few
//! cylinders around the eye, hidden behind anything nearer, outdoors only
//! (the ground pass's outdoor memory). Rain also wets the ground (the
//! world effects' "rain" wet level) while it falls. Weather off (the
//! default, and whenever no run asks for it) draws nothing.
//!
//! Environment: `SOR_PRECIP=rain|snow[:STRENGTH]` forces it (tests),
//! `SOR_PRECIP_INDOORS=1` draws it indoors too.

use sor_native_rhi::fs::FsShader;

use crate::ground::View;
use crate::photo::{self, Hook};
use crate::Renderer;

/// What falls.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Weather {
    /// 0 nothing, 1 rain, 2 snow.
    pub kind: u8,
    /// 0..1.
    pub strength: f32,
}

/// The weather as the host last set it (shared: the host writes it every
/// game frame, the render thread reads it). [`Renderer::set_weather`].
pub type WeatherNow = std::sync::Arc<std::sync::Mutex<Weather>>;

impl Weather {
    pub fn on(&self) -> bool {
        self.kind != 0 && self.strength > 0.0
    }

    /// With the test override.
    pub(crate) fn effective(&self) -> Weather {
        let Ok(v) = sor_fast::env::var("SOR_PRECIP") else { return *self };
        let (k, s) = v.split_once(':').unwrap_or((v, "1"));
        let kind = match k.trim() {
            "rain" => 1,
            "snow" => 2,
            _ => 0,
        };
        Weather { kind, strength: s.trim().parse().unwrap_or(1.0f32).clamp(0.0, 1.0) }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Default)]
struct PrecipU {
    world_from_pixel: [[f32; 4]; 4],
    eye: [f32; 4],
    size: [f32; 4],
    shape: [f32; 4],
    wind: [f32; 4],
}

impl Renderer {
    /// What falls from the sky: the host keeps `w` up to date (from the
    /// arena mix).
    pub fn set_weather(&mut self, w: WeatherNow) {
        self.ground.weather_in = Some(w);
    }

    /// The weather this frame (with the test override).
    pub(crate) fn weather_now(&self) -> Weather {
        let w = self.ground.weather_in.as_ref().map_or_else(Weather::default, |w| *w.lock().unwrap_or_else(|e| e.into_inner()));
        w.effective()
    }

    /// Rain or snow into the frame buffer `v` (its colour scratch must
    /// hold the frame as it is now).
    pub(crate) fn precip_run(&mut self, enc: &mut gpu::CommandEncoder, v: &View, w: Weather) {
        let device = self.device.clone();
        let start = *self.ground.precip_start.get_or_insert_with(std::time::Instant::now);
        let secs = start.elapsed().as_secs_f32() % 600.0;
        let snow = w.kind == 2;
        let u = PrecipU {
            world_from_pixel: v.wfp,
            eye: [v.eye[0], v.eye[1], v.eye[2], v.up],
            size: [v.w as f32, v.h as f32, secs, w.kind as f32],
            // Layers from 60 units out, each 1.6 times farther.
            shape: [w.strength, 60.0, 1.6, if snow { 7.0 } else { 8.0 }],
            // Wind and fall speed (units per second).
            wind: [if snow { 40.0 } else { 90.0 }, if snow { 25.0 } else { 30.0 }, if snow { 260.0 } else { 2600.0 }, sor_fast::env::var("SOR_PRECIP_INDOORS").is_ok_and(|x| x == "1") as u32 as f32],
        };
        let Some(s) = self.ground.scratch.as_ref() else { return };
        let (cv, skv) = (photo::view(&s.colour), photo::view(&s.sky));
        let Some((dv, shader)) = self.wfx_depth(v, &s.depth, FsShader::Precip, FsShader::PrecipZ) else { return };
        let Some(t) = self.targets.get(&v.key) else { return };
        let target_view = t.view.clone();
        let Some(mut f) = crate::native_gs::fs_hook(&mut self.scene, &self.device, &self.queue) else { return };
        let hook: Hook = &mut f;
        let l = &mut self.ground.precip_layouts;
        let ub = bytemuck::bytes_of(&u);
        let vp = Some([0.0, 0.0, v.w as f32, v.h as f32]);
        let ok = photo::pass(&device, l, enc, &mut *hook, shader, "fs_apply", (&target_view, [v.tw, v.th], vp), ub, &[(1, &cv), (3, &dv), (4, &skv)], true);
        if !ok && !self.ground.precip_warned {
            eprintln!("sor-render: rain / snow could not be drawn natively; it stays off this frame");
            self.ground.precip_warned = true;
        }
    }
}

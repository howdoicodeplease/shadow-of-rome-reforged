//! Ray tracing while it moves from wgpu to sor-gpu: switched off.
//!
//! The real module (`native_rt.rs`, feature `rt`) still talks to wgpu's ray
//! tracing API; the ray tracing work ports it onto `sor-gpu`. Until then
//! the setting is kept but nothing is traced, and the picture is the
//! ray-tracing-off one.

use sor_native::items::{ModelSet, StageSet};

use crate::{Batch, Command, Renderer};

pub const RT_STYLES: [&str; 2] = ["faithful", "full"];
pub const RT_LEVELS: [&str; 5] = ["off", "shadows", "medium", "high", "ultra"];

/// Stands in for `sor_native::rt::game::GameRt` (never made).
pub(crate) struct GameRt;

impl GameRt {
    pub(crate) fn add_model_mesh<K, M>(&mut self, _k: K, _m: &M) {}
    pub(crate) fn add_stage_mesh<K, M>(&mut self, _k: K, _m: &M) {}
    pub(crate) fn alias_texture_maps(&mut self, _a: u64, _b: u64) {}
}

#[derive(Default)]
pub(crate) struct RtFrame;

impl Renderer {
    pub fn ray_tracing_supported(&self) -> bool {
        false
    }
    pub fn set_ray_tracing(&mut self, level: u8) {
        self.settings.ray_tracing = level.min(4);
    }
    pub fn set_ray_tracing_style(&mut self, full: bool) {
        self.scene.rt_full = full;
    }
    pub(crate) fn rt_apply(&mut self) {}
    pub(crate) fn rt_points(&self, _cmds: &[Command]) -> Vec<usize> {
        Vec::new()
    }
    pub(crate) fn rt_collect_models(&mut self, _key: u32, _zkey: u32, _set: &ModelSet) {}
    pub(crate) fn rt_collect_stage(&mut self, _key: u32, _zkey: u32, _set: &StageSet) {}
    pub(crate) fn rt_pack_maps(&mut self, _tex0: u64, _ctx: &sor_gs::draw::NativeCtx, _mem: &sor_gs::LocalMemory) {}
    pub(crate) fn rt_texture(_scene: &mut crate::native_scene::NativeScene, _id: u64, _w: u32, _h: u32, _texels: &[u8]) {}
    pub(crate) fn rt_run(&mut self, _enc: &mut gpu::CommandEncoder, _b: &mut Batch) {}
}

//! Shaders: WGSL (shared with the wgpu backend) compiled to SPIR-V by naga.

use crate::{Context, Error, Result, VkCtx};
use ash::vk;
use std::sync::Arc;

/// Which stage an entry point is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Vertex,
    Fragment,
    Compute,
}

impl Stage {
    fn naga(self) -> naga::ShaderStage {
        match self {
            Stage::Vertex => naga::ShaderStage::Vertex,
            Stage::Fragment => naga::ShaderStage::Fragment,
            Stage::Compute => naga::ShaderStage::Compute,
        }
    }

    pub fn vk(self) -> vk::ShaderStageFlags {
        match self {
            Stage::Vertex => vk::ShaderStageFlags::VERTEX,
            Stage::Fragment => vk::ShaderStageFlags::FRAGMENT,
            Stage::Compute => vk::ShaderStageFlags::COMPUTE,
        }
    }
}

/// Compiles one entry point of a WGSL source to SPIR-V words. Bindings keep
/// their WGSL `@group`/`@binding` numbers as descriptor set and binding.
pub fn wgsl_to_spirv(src: &str, stage: Stage, entry: &str) -> Result<Vec<u32>> {
    let module = naga::front::wgsl::parse_str(src).map_err(|e| Error::Shader(e.emit_to_string(src)))?;
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&module)
        .map_err(|e| Error::Shader(e.emit_to_string(src)))?;
    let options = naga::back::spv::Options {
        lang_version: (1, 3),
        // Clip space stays wgpu's (y up): the viewport is flipped instead
        // (`cmd::begin_rendering`), so shared shaders place things the same.
        flags: naga::back::spv::WriterFlags::CLAMP_FRAG_DEPTH,
        ..Default::default()
    };
    let pipeline = naga::back::spv::PipelineOptions {
        shader_stage: stage.naga(),
        entry_point: entry.to_string(),
    };
    naga::back::spv::write_vec(&module, &info, &options, Some(&pipeline)).map_err(|e| Error::Shader(e.to_string()))
}

/// A compiled shader module and its entry point.
pub struct Shader {
    ctx: Arc<Context>,
    pub raw: vk::ShaderModule,
    pub stage: Stage,
    pub entry: std::ffi::CString,
}

impl Shader {
    pub fn from_wgsl(ctx: &Arc<Context>, src: &str, stage: Stage, entry: &str) -> Result<Self> {
        let words = wgsl_to_spirv(src, stage, entry)?;
        Self::from_spirv(ctx, &words, stage, entry)
    }

    pub fn from_spirv(ctx: &Arc<Context>, words: &[u32], stage: Stage, entry: &str) -> Result<Self> {
        let ci = vk::ShaderModuleCreateInfo::default().code(words);
        // SAFETY: `words` is SPIR-V from naga (or the caller) and outlives the call.
        let raw = unsafe { ctx.device.create_shader_module(&ci, None) }.ctx("vkCreateShaderModule")?;
        Ok(Shader {
            ctx: ctx.clone(),
            raw,
            stage,
            entry: std::ffi::CString::new(entry).map_err(|e| Error::Shader(e.to_string()))?,
        })
    }
}

impl Drop for Shader {
    fn drop(&mut self) {
        // SAFETY: modules are only read while pipelines are created.
        unsafe { self.ctx.device.destroy_shader_module(self.raw, None) };
    }
}

// Depth for the world effects (`ground.wgsl`, `volume.wgsl`): the frame's
// depth buffer itself (Depth32Float, same values as the copy), read
// without copying it first (Vulkan).
@group(0) @binding(3) var depth: texture_depth_2d;

fn depth_raw(p: vec2<i32>) -> f32 {
    let dd = vec2<i32>(textureDimensions(depth));
    return textureLoad(depth, clamp(p, vec2<i32>(0), dd - 1), 0);
}

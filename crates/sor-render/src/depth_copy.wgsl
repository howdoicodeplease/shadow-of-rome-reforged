// Depth for the world effects (`ground.wgsl`, `volume.wgsl`): a copy of
// the depth buffer as R32Float (z / 2^bits, larger is nearer, 0 = cleared).
@group(0) @binding(3) var depth: texture_2d<f32>;

fn depth_raw(p: vec2<i32>) -> f32 {
    let dd = vec2<i32>(textureDimensions(depth));
    return textureLoad(depth, clamp(p, vec2<i32>(0), dd - 1), 0).r;
}

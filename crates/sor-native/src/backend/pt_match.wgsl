// Which of the game's pixels the path tracer covers, and its tone curve:
// shared by the composite (`pt_game.wgsl`) and the one-pass Ray
// Reconstruction (`rr_up.wgsl`).

// Linear HDR to the game's display-referred range: identity up to 0.8 (so
// a surface the path tracer lights as the PS2 did keeps its colour), then
// a Reinhard shoulder that reaches 1 only at infinity, per channel.
fn pt_tonemap(x: vec3<f32>) -> vec3<f32> {
    let k = 0.8;
    let t = max(x - vec3<f32>(k), vec3<f32>(0.0)) / (1.0 - k);
    let s = vec3<f32>(k) + (1.0 - k) * t / (vec3<f32>(1.0) + t);
    return select(max(x, vec3<f32>(0.0)), s, x > vec3<f32>(k));
}

// The game's surface (depth `gd`) is the prepass's (`traced`, 0: none) or lies
// behind it, within the tolerance `tol` (relative, absolute).
fn same_surface(gd: f32, traced: f32, tol: vec2<f32>) -> bool {
    return traced > 0.0 && gd - traced <= max(tol.y, traced * tol.x);
}

// The faint rim of a stain or puddle the game lays a hair over the ground: it
// writes its depth, the prepass has the ground there. Seen along the ground
// that hair is a long way down the ray, but only a few pixels down the picture:
// the same ground right beside `p` is as near. Kept as the game's, such rims
// were bright dots in a traced shadow.
fn laid_on(pre: texture_depth_2d, p: vec2<i32>, gd: f32, pdp: f32, tol: vec2<f32>) -> bool {
    if pdp <= 0.0 {
        return false;
    }
    let size = vec2<i32>(textureDimensions(pre));
    let r = max(size.y / 180, 2);
    for (var k = 0; k < 9; k++) {
        let t = clamp(p + vec2<i32>(k % 3 - 1, k / 3 - 1) * r, vec2<i32>(0), size - vec2<i32>(1));
        let d = textureLoad(pre, t, 0);
        if d > pdp && d - pdp <= pdp * 0.1 && same_surface(gd, d, tol * 2.0) {
            return true;
        }
    }
    return false;
}

// `same_surface` for pixel `p` of `game` (depth `gd`) and `pre` (`pdp`).
fn traced_at(game: texture_depth_2d, pre: texture_depth_2d, p: vec2<i32>, gd: f32, pdp: f32, tol: vec2<f32>) -> bool {
    if same_surface(gd, pdp, tol) {
        return true;
    }
    if !same_surface(gd, pdp, tol * 8.0) {
        return laid_on(pre, p, gd, pdp, tol);
    }
    // A lone texel just in front of what was traced: the edge of a hair
    // layer or fringe, where the two passes' alpha tests disagree by a
    // hair's breadth. It takes the traced colour too, or it stands out
    // as a bright dot.
    let last = vec2<i32>(textureDimensions(pre)) - vec2<i32>(1);
    var n = 0;
    for (var k = 0; k < 9; k++) {
        let t = clamp(p + vec2<i32>(k % 3 - 1, k / 3 - 1), vec2<i32>(0), last);
        n += select(0, 1, same_surface(textureLoad(game, t, 0), textureLoad(pre, t, 0), tol));
    }
    return n >= 5 || laid_on(pre, p, gd, pdp, tol);
}

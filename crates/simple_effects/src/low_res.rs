//! The low-resolution particle pass's arithmetic (spec docs/spec.md SFX-178): the scene's depth
//! taken down to the pass's size and the upsample's weights. The adapter's shaders compute the
//! same (`low_res.wesl`).

/// How far (relative to the full-resolution depth) a low-resolution texel's depth may be from a
/// pixel's before the upsample takes the nearest texel instead of blending (SFX-178).
pub const LOW_RES_EDGE: f32 = 0.1;

/// A low-resolution texel's depth from the full-resolution depths it covers (reverse Z): the
/// smallest, the farthest; 0 (the far plane) for none. NaNs are left out.
pub fn low_res_depth(block: &[f32]) -> f32 {
    let d = block
        .iter()
        .copied()
        .filter(|d| !d.is_nan())
        .fold(f32::INFINITY, f32::min);
    if d.is_finite() { d } else { 0.0 }
}

/// The weights of the four low-resolution texels around a full-resolution pixel of depth `full`
/// (`low` their depths in the order (0,0), (1,0), (0,1), (1,1); `frac` the pixel's place between
/// them, each in `[0, 1]`): bilinear while every texel's depth is within
/// `threshold·max(full, 1e-6)` of `full`; else all on the texel nearest `full` (the first on a
/// tie). They sum to 1.
pub fn upsample_weights(full: f32, low: [f32; 4], frac: [f32; 2], threshold: f32) -> [f32; 4] {
    let limit = threshold * full.max(1e-6);
    let far = |d: f32| (d - full).abs();
    if low.iter().all(|&d| far(d) <= limit) {
        let [x, y] = frac.map(|f| f.clamp(0.0, 1.0));
        return [(1.0 - x) * (1.0 - y), x * (1.0 - y), (1.0 - x) * y, x * y];
    }
    let mut best = 0;
    for k in 1..4 {
        if far(low[k]) < far(low[best]) {
            best = k;
        }
    }
    let mut w = [0.0; 4];
    w[best] = 1.0;
    w
}

/// Whether a full-resolution pixel of depth `full` is an edge of the low-resolution pass (spec
/// SFX-212): any of the four low-resolution depths `low` around it farther than
/// `threshold·max(full, 1e-6)` from its own, exactly when [`upsample_weights`] does not blend
/// bilinearly. Edge pixels are drawn again at full resolution (SFX-213).
pub fn is_edge(full: f32, low: [f32; 4], threshold: f32) -> bool {
    let limit = threshold * full.max(1e-6);
    !low.iter().all(|&d| (d - full).abs() <= limit)
}

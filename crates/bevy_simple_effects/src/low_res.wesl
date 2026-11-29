// The low-resolution particle pass (spec docs/spec.md SFX-178, SFX-179, SFX-212, SFX-213): the
// scene's depth taken down to the pass's size, the edge pixels' depth for the full-resolution
// redraw, and the composite that upsamples the pass over the frame.
// `constants::DIVISOR` is the pass's divisor (2 or 4).

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// simple_effects::low_res::LOW_RES_EDGE.
const EDGE: f32 = 0.1;

@group(0) @binding(0) var full_depth: texture_depth_2d;
// The camera's viewport in its target: origin x, y, size w, h (pixels).
@group(0) @binding(3) var<uniform> place: vec4<u32>;

// simple_effects::low_res::low_res_depth: the farthest (smallest, reverse Z) depth of the block
// of full-resolution pixels this texel covers.
@fragment
fn downsample(in: FullscreenVertexOutput) -> @builtin(frag_depth) f32 {
    let d = u32(constants::DIVISOR);
    let size = min(textureDimensions(full_depth), place.xy + place.zw);
    let base = place.xy + vec2<u32>(in.position.xy) * d;
    var out = 1.0e30;
    for (var j = 0u; j < d; j += 1u) {
        for (var i = 0u; i < d; i += 1u) {
            let p = min(base + vec2(i, j), size - vec2(1u));
            let z = textureLoad(full_depth, vec2<i32>(p), 0);
            if z == z {
                out = min(out, z);
            }
        }
    }
    if out > 1.0e29 {
        out = 0.0;
    }
    return out;
}

@group(0) @binding(1) var low_color: texture_2d<f32>;
@group(0) @binding(2) var low_depth: texture_depth_2d;
// SFX-213: the layer's items drawn again at full resolution at the edge pixels.
@group(0) @binding(4) var edge_color: texture_2d<f32>;

// simple_effects::low_res::upsample_weights.
fn weights(full: f32, low: vec4<f32>, frac: vec2<f32>) -> vec4<f32> {
    if !is_edge(full, low) {
        let f = clamp(frac, vec2(0.0), vec2(1.0));
        return vec4((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
    }
    let far = abs(low - vec4(full));
    var best = 0u;
    for (var k = 1u; k < 4u; k += 1u) {
        if far[k] < far[best] {
            best = k;
        }
    }
    var w = vec4(0.0);
    w[best] = 1.0;
    return w;
}

// simple_effects::low_res::is_edge (SFX-212): any low-resolution depth too far from the pixel's.
fn is_edge(full: f32, low: vec4<f32>) -> bool {
    let limit = EDGE * max(full, 1e-6);
    return !all(abs(low - vec4(full)) <= vec4(limit));
}

// The four low-resolution texels around the viewport's pixel `rel` and the pixel's place
// between them: texel k covers the viewport's pixels [d·k, d·k + d).
struct Around {
    t0: vec2<i32>,
    t1: vec2<i32>,
    t2: vec2<i32>,
    t3: vec2<i32>,
    frac: vec2<f32>,
}

fn around(rel: vec2<f32>) -> Around {
    let d = f32(constants::DIVISOR);
    let low_size = vec2<i32>(textureDimensions(low_depth)) - vec2(1);
    let q = (rel + vec2(0.5)) / d - vec2(0.5);
    let base = floor(q);
    let b = vec2<i32>(base);
    var a: Around;
    a.frac = q - base;
    a.t0 = clamp(b, vec2(0), low_size);
    a.t1 = clamp(b + vec2(1, 0), vec2(0), low_size);
    a.t2 = clamp(b + vec2(0, 1), vec2(0), low_size);
    a.t3 = clamp(b + vec2(1, 1), vec2(0), low_size);
    return a;
}

fn low_depths(a: Around) -> vec4<f32> {
    return vec4(
        textureLoad(low_depth, a.t0, 0),
        textureLoad(low_depth, a.t1, 0),
        textureLoad(low_depth, a.t2, 0),
        textureLoad(low_depth, a.t3, 0),
    );
}

// SFX-213: the edge pass's depth, over the viewport's pixels (the target is the viewport's
// size): an edge pixel keeps the scene's depth, any other the nearest (1, reverse Z), so no
// particle is drawn there.
@fragment
fn edge_depth(in: FullscreenVertexOutput) -> @builtin(frag_depth) f32 {
    let rel = floor(in.position.xy);
    let full = textureLoad(full_depth, vec2<i32>(rel) + vec2<i32>(place.xy), 0);
    if is_edge(full, low_depths(around(rel))) {
        return full;
    }
    return 1.0;
}

// The pass's premultiplied colour at this full-resolution pixel, blended over the frame with
// (one, one − alpha): at an edge pixel (SFX-213) the layer drawn at full resolution, elsewhere
// the low-resolution target upsampled.
@fragment
fn composite(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = floor(in.position.xy);
    let full = textureLoad(full_depth, vec2<i32>(pixel), 0);
    let rel = pixel - vec2<f32>(place.xy);
    let a = around(rel);
    let low = low_depths(a);
    if is_edge(full, low) {
        return textureLoad(edge_color, vec2<i32>(rel), 0);
    }
    let w = weights(full, low, a.frac);
    return textureLoad(low_color, a.t0, 0) * w.x + textureLoad(low_color, a.t1, 0) * w.y
        + textureLoad(low_color, a.t2, 0) * w.z + textureLoad(low_color, a.t3, 0) * w.w;
}

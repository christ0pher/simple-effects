// The distortion pass's resolve (spec docs/spec.md SFX-242, SFX-243): each pixel of the camera's
// viewport whose summed offset changes it takes the copied frame read at its place plus the
// offset; every other pixel is discarded and keeps its value.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// simple_effects::distortion::{DISTORTION_MAX, DISTORTION_MIN}.
const DISTORTION_MAX: f32 = 0.25;
const DISTORTION_MIN: f32 = 1.0 / 65536.0;

// The distortion particles' offsets summed, as fractions of the viewport (the target's size).
@group(0) @binding(0) var offsets: texture_2d<f32>;
// The frame drawn so far, copied (the target's size, its viewport filled).
@group(0) @binding(1) var frame: texture_2d<f32>;
@group(0) @binding(2) var frame_sampler: sampler;
// The camera's viewport in its target: origin x, y, size w, h (pixels).
@group(0) @binding(3) var<uniform> place: vec4<u32>;

// simple_effects::distortion::distorts.
fn distorts(o: vec2<f32>) -> bool {
    return abs(o.x) > DISTORTION_MIN || abs(o.y) > DISTORTION_MIN;
}

// simple_effects::distortion::distortion_read.
fn distortion_read(uv: vec2<f32>, offset: vec2<f32>, texel: vec2<f32>) -> vec2<f32> {
    var o = offset;
    // A NaN is no offset.
    if o.x != o.x {
        o.x = 0.0;
    }
    if o.y != o.y {
        o.y = 0.0;
    }
    o = clamp(o, vec2(-DISTORTION_MAX), vec2(DISTORTION_MAX));
    let inset = 0.5 * texel;
    return min(max(uv + o, inset), vec2(1.0) - inset);
}

@fragment
fn resolve(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = floor(in.position.xy);
    let o = textureLoad(offsets, vec2<i32>(pixel), 0).xy;
    if !distorts(o) {
        discard;
    }
    let origin = vec2<f32>(place.xy);
    let size = vec2<f32>(place.zw);
    let uv = (pixel - origin + vec2(0.5)) / size;
    let from_uv = distortion_read(uv, o, vec2(1.0) / size);
    let at = (origin + from_uv * size) / vec2<f32>(textureDimensions(frame));
    return textureSampleLevel(frame, frame_sampler, at, 0.0);
}

// The `distortion` look (spec docs/spec.md SFX-241..SFX-243): no colour, an offset on the screen
// by which the distortion pass reads the frame behind the particle. Its own material
// (`DistortionMaterial`) with its own pipeline: the target is the pass's offset target, added to.
// `distortion_offset` and `distortion_uv` repeat simple_effects::distortion's.
// Module `bevy_simple_effects::looks::distortion`.

import bevy_pbr::render::mesh_view_bindings::view;
import bevy_simple_effects::particle::{ParticleVertexOutput, particle_axes, particle_frag, particle_hash01, particle_size, particle_soft, particle_vec4};
import bevy_simple_effects::looks::wisp::wisp_fbm;

// As `LookParams` of look.wesl: a = (strength, radial, radius, width), b = (noise, scale, speed, -).
struct DistortionParams {
    look: u32,
    channel: u32,
    a: vec4<f32>,
    b: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> distortion_params: DistortionParams;

// simple_effects::distortion::DISTORTION_MIN.
const DISTORTION_MIN: f32 = 1.0 / 65536.0;

// simple_effects::distortion::distortion_offset: the offset at the quad's point q, in the quad's
// frame and in half sizes.
fn distortion_offset(q: vec2<f32>, age: f32, seed: u32, alpha: f32, a: vec4<f32>, b: vec4<f32>) -> vec2<f32> {
    let al = clamp(alpha, 0.0, 1.0);
    let r2 = dot(q, q);
    if !(r2 < 1.0) || !(al > 0.0) || a.x == 0.0 {
        return vec2(0.0);
    }
    let r = sqrt(r2);
    let w = max(a.w, 1e-3);
    let x = (r - a.z) / w;
    let ring = exp(-x * x);
    let e = clamp(4.0 * (1.0 - r2), 0.0, 1.0);
    let edge = e * e * (3.0 - 2.0 * e);
    let push = a.y * ring * edge / max(r, w);
    let blob = clamp(1.0 - r2, 0.0, 1.0);
    let wobble = b.x * blob * blob;
    let o = vec2(particle_hash01(seed ^ 0x165667b1u) * 64.0, particle_hash01(seed ^ 0xd3a2646cu) * 64.0 + age * b.z);
    let p = q * b.y + o;
    let n = 2.0 * (vec2(wisp_fbm(p), wisp_fbm(p + vec2(5.2, 1.3))) - vec2(0.5));
    return a.x * al * (push * q + wobble * n);
}

// simple_effects::distortion::distortion_uv: the offset between two clip-space points, as a
// fraction of the viewport (x right, y down).
fn distortion_uv(here: vec4<f32>, there: vec4<f32>) -> vec2<f32> {
    if !(here.w > 1e-6) || !(there.w > 1e-6) {
        return vec2(0.0);
    }
    let d = (there.xy / there.w - here.xy / here.w) * vec2(0.5, -0.5);
    // Not finite: nothing.
    if !(abs(d.x) < 3.0e38) || !(abs(d.y) < 3.0e38) {
        return vec2(0.0);
    }
    return d;
}

// SFX-243: the fragment's offset in red and green (the target adds), faded where it meets the
// scene (SFX-124); nothing where it would change nothing.
@fragment
fn fragment(in: ParticleVertexOutput) -> @location(0) vec4<f32> {
    let v3 = particle_vec4(in.index, 3u);
    let q = in.uv * 2.0 - 1.0;
    let o = distortion_offset(q, v3.y, bitcast<u32>(v3.w), in.color.a, distortion_params.a, distortion_params.b);
    // simple_effects::distortion::distortion_step: the offset along the quad's right and up in
    // the world, times half the particle's drawn size.
    let axes = particle_axes(in.index, in.world_position);
    let half_size = 0.5 * particle_size(particle_vec4(in.index, 1u).w, particle_vec4(in.index, 0u).xyz);
    let there = in.world_position + (axes[0] * o.x + axes[1] * o.y) * half_size;
    let here_clip = view.clip_from_world * vec4(in.world_position, 1.0);
    let there_clip = view.clip_from_world * vec4(there, 1.0);
    let d = distortion_uv(here_clip, there_clip) * particle_soft(particle_frag(in));
    if !(abs(d.x) > DISTORTION_MIN || abs(d.y) > DISTORTION_MIN) {
        discard;
    }
    return vec4(d, 0.0, 0.0);
}

// The `six_way` look (spec docs/spec.md SFX-132, SFX-133): smoke from two six-way lightmaps,
// lit by the scene's lights from wherever they are. The flipbook is `sprite`'s; the light is
// simple_effects::look::{six_way_axes, six_way_light, six_way_color}.
// Module `bevy_simple_effects::looks::six_way`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_output, particle_vec4, particle_axes, particle_frag, particle_light_along, particle_params};
import bevy_simple_effects::looks::sprite::{sprite_frames, sprite_uv, look_texture, look_sampler};

@group(constants::MATERIAL_BIND_GROUP) @binding(3) var look_texture2: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var look_sampler2: sampler;

// a = (columns, rows, frames, fps), b = (cycles, random_start, blend, emissive).
fn six_way(in: ParticleVertexOutput, a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    let v3 = particle_vec4(in.index, 3u);
    let fr = sprite_frames(v3.y, in.age_norm, bitcast<u32>(v3.w), a, b);
    let uv = vec2(in.uv.x, 1.0 - in.uv.y);
    let ua = sprite_uv(fr.x, a.x, a.y, uv);
    let ub = sprite_uv(fr.y, a.x, a.y, uv);
    let pos = mix(textureSample(look_texture, look_sampler, ua), textureSample(look_texture, look_sampler, ub), fr.z);
    let neg = mix(textureSample(look_texture2, look_sampler2, ua), textureSample(look_texture2, look_sampler2, ub), fr.z);
    // The axes in the world: right, top, back (away from the camera), left, bottom, front.
    let q = particle_axes(in.index, in.world_position);
    // SFX-179: the full-size pixel, so a lower-resolution draw takes the right light clusters.
    let f = particle_frag(in);
    let w = in.world_position;
    let d0 = particle_light_along(f, w, q[0], 0.0);
    let d1 = particle_light_along(f, w, q[1], 0.0);
    let d2 = particle_light_along(f, w, -q[2], 0.0);
    let d3 = particle_light_along(f, w, -q[0], 0.0);
    let d4 = particle_light_along(f, w, -q[1], 0.0);
    let d5 = particle_light_along(f, w, q[2], 0.0);
    // The ambient and environment light: toward the camera with them, less without.
    let indirect = max(particle_light_along(f, w, q[2], 1.0) - d5, vec3(0.0));
    let mean = (pos.r + pos.g + pos.b + neg.r + neg.g + neg.b) / 6.0;
    // SFX-211: a self-shadowed particle's direct light times its transmittance.
    var t = 1.0;
    if particle_params.self_shadow != 0u {
        t = clamp(in.shadow, 0.0, 1.0);
    }
    let direct = pos.r * d0 + pos.g * d1 + pos.b * d2 + neg.r * d3 + neg.g * d4 + neg.b * d5;
    let light = t * direct + mean * indirect;
    let e = b.w * neg.a;
    return particle_output(in.color.rgb * (light + vec3(e)), in.color.a * pos.a);
}

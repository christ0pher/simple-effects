// The `sprite` look (spec docs/spec.md SFX-125, SFX-126): the emitter's texture in the
// particle's colour, or a flipbook atlas played over the particle's life or at a frame rate.
// `sprite_frames` and `sprite_uv` repeat simple_effects::look::{flipbook_frames, flipbook_uv}.
// Module `bevy_simple_effects::looks::sprite`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_output, particle_hash01, particle_vec4};

@group(constants::MATERIAL_BIND_GROUP) @binding(1) var look_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var look_sampler: sampler;

// (frame a, frame b, t): simple_effects::look::flipbook_frames for a = (columns, rows, frames,
// fps), b = (cycles, random_start, blend, -).
fn sprite_frames(age: f32, age_norm: f32, seed: u32, a: vec4<f32>, b: vec4<f32>) -> vec3<f32> {
    let cells = max(round(a.x), 1.0) * max(round(a.y), 1.0);
    var n = cells;
    if round(a.z) >= 1.0 {
        n = min(round(a.z), cells);
    }
    var start = 0.0;
    if b.y >= 0.5 {
        start = floor(particle_hash01(seed ^ 0x2c1b3c6du) * n);
    }
    var pos: f32;
    if a.w > 0.0 {
        pos = age * a.w;
    } else {
        pos = clamp(age_norm, 0.0, 1.0) * n * max(b.x, 0.0);
        if start == 0.0 && max(b.x, 0.0) <= 1.0 {
            pos = min(pos, n - 1.0);
        }
    }
    let f = pos + start;
    let whole = floor(f);
    let fa = whole - floor(whole / n) * n;
    let fb = (whole + 1.0) - floor((whole + 1.0) / n) * n;
    var t = 0.0;
    if b.z >= 0.5 && n > 1.0 {
        t = f - whole;
    }
    return vec3(fa, fb, t);
}

// simple_effects::look::flipbook_uv (uv's v down, as images are stored).
fn sprite_uv(frame: f32, columns: f32, rows: f32, uv: vec2<f32>) -> vec2<f32> {
    let c = max(round(columns), 1.0);
    let r = max(round(rows), 1.0);
    let col = frame - floor(frame / c) * c;
    let row_all = floor(frame / c);
    let row = row_all - floor(row_all / r) * r;
    return vec2((col + uv.x) / c, (row + uv.y) / r);
}

fn sprite(in: ParticleVertexOutput, a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    let v3 = particle_vec4(in.index, 3u);
    let fr = sprite_frames(v3.y, in.age_norm, bitcast<u32>(v3.w), a, b);
    let uv = vec2(in.uv.x, 1.0 - in.uv.y);
    let ta = textureSample(look_texture, look_sampler, sprite_uv(fr.x, a.x, a.y, uv));
    let tb = textureSample(look_texture, look_sampler, sprite_uv(fr.y, a.x, a.y, uv));
    let tex = mix(ta, tb, fr.z);
    return particle_output(in.color.rgb * tex.rgb, in.color.a * tex.a);
}

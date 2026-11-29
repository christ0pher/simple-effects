// The `flame` look (spec docs/spec.md SFX-075; SE0's `thruster_flame`
// particle, SFX-022): a soft radial falloff, sharper and white-hot while a particle is hot (its
// `heat` channel), flickering by the particle's seed and age, with a little moving noise.
// Module `bevy_simple_effects::looks::flame`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_output, particle_peak, particle_hash01, particle_vec4};

// k = (flicker, core, noise, white): simple_effects::look::FLAME's numbers; ch = the `heat`
// channel (x in 0..1).
fn flame(in: ParticleVertexOutput, k: vec4<f32>, ch: vec4<f32>) -> vec4<f32> {
    let color = particle_vec4(in.index, 2u);
    let v3 = particle_vec4(in.index, 3u);
    let age = v3.y;
    let seed = bitcast<u32>(v3.w);
    let q = in.uv * 2.0 - 1.0;
    let d2 = dot(q, q);
    let heat = clamp(ch.x, 0.0, 1.0);
    let sharp = 2.5 + k.y * heat;
    let body = exp(-d2 * sharp) * clamp(1.0 - d2, 0.0, 1.0);
    let h = particle_hash01(seed);
    let wave = 0.5 + 0.5 * sin(age * (45.0 + 35.0 * h) + h * 6.2831853);
    let flicker = 1.0 - k.x * wave;
    let n = 0.5 + 0.5 * sin(q.x * 6.0 + h * 19.0 + age * 23.0) * sin(q.y * 4.0 - age * 31.0);
    let noise = 1.0 - k.z * n;
    let peak = particle_peak(color.rgb);
    let hot = heat * exp(-d2 * 6.0) * k.w;
    let rgb = mix(color.rgb, vec3(peak), clamp(hot, 0.0, 1.0));
    return particle_output(rgb, color.a * body * flicker * noise);
}

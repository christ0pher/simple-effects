// The `beam` look (spec docs/spec.md SFX-075; SE1b's `laser_beam` bolt,
// SFX-060). The quad is stretched along the bolt's velocity: uv.x runs across it, uv.y along
// it from the tail (0) to the head (1). A narrow Gaussian core whitens toward the head; a soft
// glow in the bolt's colour surrounds it; the tail fades behind the head and has grown to
// `beam.y` of the length. Module `bevy_simple_effects::looks::beam`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_output, particle_peak, particle_vec4};

// k = (core_width, white, glow, tail): simple_effects::look::BEAM's numbers; ch = the `beam`
// channel (x the brightness, y the grown share of the tail).
fn beam(in: ParticleVertexOutput, k: vec4<f32>, ch: vec4<f32>) -> vec4<f32> {
    let color = particle_vec4(in.index, 2u);
    let x = in.uv.x * 2.0 - 1.0;
    let t = in.uv.y;
    let grown = clamp(ch.y, 0.0, 1.0);
    // Along: 0 behind the grown tail, rising to the head, a quick fade at the very tip.
    let start = 1.0 - grown;
    let along = clamp((t - start) / max(0.9 - start, 1e-3), 0.0, 1.0);
    let tip = 1.0 - smoothstep(0.9, 1.0, t);
    let body = pow(along, max(k.w, 0.1)) * tip;
    // Across: the core narrow and sharp, the glow wide and soft.
    let w = max(k.x, 1e-3);
    let core = exp(-(x * x) / (w * w) * 2.5);
    let glow = exp(-x * x * 3.0) * clamp(1.0 - x * x, 0.0, 1.0);
    let peak = particle_peak(color.rgb);
    let white = clamp(k.y * along, 0.0, 1.0);
    let core_rgb = mix(color.rgb, vec3(peak), white) * core;
    let rgb = (core_rgb + color.rgb * glow * k.z) * body;
    return particle_output(rgb, color.a * clamp(ch.x, 0.0, 1.0));
}

// The `streak` look (spec docs/spec.md SFX-075, SFX-114): a thin line for
// velocity-stretched quads. uv.x runs across the quad, uv.y along it from the tail (0) to the
// head (1). Its brightness pulses like the twinkle's when `depth` or `peak` asks for it.
// Module `bevy_simple_effects::looks::streak`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_output};
import bevy_simple_effects::looks::twinkle::{twinkle_pulse, twinkle_gain};

// a = (width, head, taper, rate), b = (spread, depth, sharpness, peak):
// simple_effects::look::STREAK's numbers.
fn streak(in: ParticleVertexOutput, a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    let x = in.uv.x * 2.0 - 1.0;
    let t = clamp(in.uv.y, 0.0, 1.0);
    let across = exp(-x * x * max(a.x, 0.0)) * clamp(1.0 - x * x, 0.0, 1.0);
    // Fades toward the tail, and quickly at the very tip so the quad's end never shows.
    let along = pow(max(t, 1e-4), max(a.z, 0.0)) * (1.0 - smoothstep(0.92, 1.0, t));
    let rgb = in.color.rgb * (1.0 + max(a.y, 0.0) * t);
    // The pulse (SFX-114): a gain of exactly 1 with no depth and a peak of 1.
    let shaped = pow(max(twinkle_pulse(in.index, a.w, b.x), 0.0), b.z);
    let gain = twinkle_gain(shaped, b.y, b.w);
    return particle_output(rgb, in.color.a * across * along * gain);
}

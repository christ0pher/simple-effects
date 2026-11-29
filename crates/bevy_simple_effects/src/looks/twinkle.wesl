// The `twinkle` look (spec docs/spec.md SFX-112, SFX-113; SE2g): the soft glow, its brightness
// pulsing per particle at a rate and phase from the particle's seed, white-hot at the top of
// each pulse. `twinkle_pulse` and `twinkle_gain` repeat simple_effects::look's; the streak's
// pulse uses them too (SFX-114). Module `bevy_simple_effects::looks::twinkle`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_output, particle_peak, particle_hash01, particle_soft_glow, particle_vec4};

// Particle `index`'s pulse in [0, 1]: simple_effects::look::twinkle_pulse.
fn twinkle_pulse(index: u32, rate: f32, spread: f32) -> f32 {
    let v3 = particle_vec4(index, 3u);
    let age = v3.y;
    let seed = bitcast<u32>(v3.w);
    let h1 = particle_hash01(seed);
    let h2 = particle_hash01(seed ^ 0x9e3779b9u);
    let r = rate * (1.0 + spread * (2.0 * h2 - 1.0));
    let phase = fract(age * r + h1);
    return 0.5 - 0.5 * cos(6.2831853 * phase);
}

// The brightness factor of a shaped pulse (pulse^sharpness): simple_effects::look::twinkle_gain.
fn twinkle_gain(shaped: f32, depth: f32, peak: f32) -> f32 {
    let low = 1.0 - depth;
    return low + (peak - low) * shaped;
}

// a = (rate, spread, depth, sharpness), b = (peak, white, -, -): simple_effects::look::TWINKLE's
// numbers.
fn twinkle(in: ParticleVertexOutput, a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    let shaped = pow(max(twinkle_pulse(in.index, a.x, a.y), 0.0), a.w);
    let gain = twinkle_gain(shaped, a.z, b.x);
    let q = in.uv * 2.0 - 1.0;
    let d2 = dot(q, q);
    let peak = particle_peak(in.color.rgb);
    let rgb = mix(in.color.rgb, vec3(peak), clamp(b.y * shaped * exp(-8.0 * d2), 0.0, 1.0));
    return particle_output(rgb, in.color.a * particle_soft_glow(in.uv) * gain);
}

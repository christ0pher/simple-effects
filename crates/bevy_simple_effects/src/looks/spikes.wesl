// The `spikes` look (spec docs/spec.md SFX-119): diffraction spikes tapering from a white-hot
// core, red reaching further than blue (colour fringes), and an anamorphic bar. The quad is
// camera-facing and turned by the particle's rotation. `spike_ray` and the terms repeat
// simple_effects::look::spike_terms. Module `bevy_simple_effects::looks::spikes`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_output, particle_peak};

// One channel's ray at distances (along, across) for its length.
fn spike_ray(along: f32, across: f32, len: f32, thinness: f32, mask: f32) -> f32 {
    let left = max(1.0 - along / max(len, 1e-3), 0.0);
    if along > 0.0 && left > 0.0 {
        return exp(-thinness * across / left) * left * left * mask;
    }
    return 0.0;
}

// a = (rays, length, thinness, fringe), b = (core, core_width, bar, -):
// simple_effects::look::SPIKES' numbers.
fn spikes(in: ParticleVertexOutput, a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    let q = in.uv * 2.0 - 1.0;
    let d2 = dot(q, q);
    let edge = clamp(1.0 - d2, 0.0, 1.0);
    let mask = edge * edge;
    let n = max(round(a.x), 1.0);
    let step = 6.2831853 / n;
    let ang = atan2(q.y, q.x);
    let off = ang - round(ang / step) * step;
    let r = sqrt(d2);
    let along = r * cos(off);
    let across = abs(r * sin(off));
    let rays = vec3(
        spike_ray(along, across, a.y * (1.0 + a.w), a.z, mask),
        spike_ray(along, across, a.y, a.z, mask),
        spike_ray(along, across, a.y * (1.0 - a.w), a.z, mask),
    );
    let cw = max(b.y, 1e-3);
    let core = b.x * exp(-d2 / (cw * cw)) * mask;
    let one_minus = max(1.0 - abs(q.x), 0.0);
    let bar = b.z * exp(-2.0 * a.z * abs(q.y)) * one_minus * one_minus * mask;
    let c = in.color.rgb;
    let rgb = c * rays + vec3(particle_peak(c)) * core + c * bar;
    return particle_output(rgb, in.color.a);
}

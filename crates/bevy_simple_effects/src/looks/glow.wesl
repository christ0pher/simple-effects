// The `glow` look (spec docs/spec.md SFX-118): a round glow with a choice of falloff,
// whitening toward its centre, a white-hot core and a rim. `glow_terms` repeats
// simple_effects::look::glow_terms. Module `bevy_simple_effects::looks::glow`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_output, particle_peak};

// (falloff, white, core, rim) at squared distance d2 for a = (profile, width, tail, whiten),
// b = (core, rim, rim_power, -): simple_effects::look::glow_terms.
fn glow_terms(d2: f32, a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    let w = max(a.y, 1e-3);
    let x2 = d2 / (w * w);
    let edge = clamp(1.0 - d2, 0.0, 1.0);
    let mask = edge * edge;
    let profile = u32(clamp(round(a.x), 0.0, 2.0));
    var shape: f32;
    if profile == 0u {
        shape = exp(-x2);
    } else if profile == 1u {
        shape = 1.0 / (1.0 + x2);
    } else {
        shape = pow(1.0 + x2, -max(a.z, 0.1));
    }
    let falloff = shape * mask;
    let nz = sqrt(max(1.0 - d2, 0.0));
    let white = clamp(a.w * falloff, 0.0, 1.0);
    let core = b.x * exp(-16.0 * x2) * mask;
    let rim = b.y * pow(1.0 - nz, max(b.z, 0.1)) * clamp((1.0 - d2) * 8.0, 0.0, 1.0);
    return vec4(falloff, white, core, rim);
}

fn glow(in: ParticleVertexOutput, a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    let q = in.uv * 2.0 - 1.0;
    let t = glow_terms(dot(q, q), a, b);
    let c = in.color.rgb;
    let peak = vec3(particle_peak(c));
    let rgb = mix(c, peak, t.y) * t.x + peak * t.z + c * t.w;
    // The shape is in the colour (additive: rgb · a); the alpha is the particle's fade.
    return particle_output(rgb, in.color.a);
}

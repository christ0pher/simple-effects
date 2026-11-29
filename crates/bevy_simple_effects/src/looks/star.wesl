// The `star` look (spec docs/spec.md SFX-075; SE1b's `muzzle_flash` flare,
// SFX-059): a star of `rays` points from a signed distance, a white-hot round core and a soft
// halo, in the particle's colour. The quad is camera-facing and turned by the particle's
// rotation, so each star points elsewhere. Module `bevy_simple_effects::looks::star`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_output, particle_peak};
import bevy_simple_effects::sdf::{sdf_star, sdf_fill, sdf_glow};

// k = (rays, sharpness, core, halo): simple_effects::look::STAR's numbers.
fn star(in: ParticleVertexOutput, k: vec4<f32>) -> vec4<f32> {
    let rays = k.x;
    let sharpness = k.y;
    let q = in.uv * 2.0 - 1.0;
    let d2 = dot(q, q);
    let star_d = sdf_star(q, 0.9, max(rays, 3.0), clamp(sharpness, 2.0, max(rays, 3.0)));
    // The star: a filled body with a quick glow around its edges.
    // Everything fades to 0 at the quad's inscribed circle, so its edges never show.
    let edge = clamp(1.0 - d2, 0.0, 1.0);
    let mask = edge * edge;
    let body = (sdf_fill(star_d, 0.03) * 0.45 + sdf_glow(star_d, 18.0) * 0.35) * mask;
    let core = exp(-d2 * 40.0);
    let halo = exp(-d2 * 5.0) * mask;
    let peak = particle_peak(in.color.rgb);
    let rgb = in.color.rgb * (body + halo * k.w) + vec3(peak) * core * k.z;
    // The shape is in the colour (additive: rgb · a); the alpha is the particle's fade.
    return particle_output(rgb, in.color.a);
}

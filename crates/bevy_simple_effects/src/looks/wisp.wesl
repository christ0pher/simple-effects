// The `wisp` look (spec docs/spec.md SFX-122): a soft puff torn by value noise into wisps and
// clumps, its own pattern per particle, dissolving over its life with a glowing edge.
// `wisp_noise`, `wisp_fbm` and the terms repeat simple_effects::look::{value_noise, fbm,
// wisp_terms}. Module `bevy_simple_effects::looks::wisp`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_output, particle_peak, particle_hash, particle_hash01, particle_vec4};

// simple_effects::look::value_noise.
fn wisp_noise(p: vec2<f32>) -> f32 {
    let f = floor(p);
    let ix = bitcast<u32>(i32(f.x));
    let iy = bitcast<u32>(i32(f.y));
    let c00 = particle_hash01(particle_hash(ix ^ particle_hash(iy)));
    let c10 = particle_hash01(particle_hash((ix + 1u) ^ particle_hash(iy)));
    let c01 = particle_hash01(particle_hash(ix ^ particle_hash(iy + 1u)));
    let c11 = particle_hash01(particle_hash((ix + 1u) ^ particle_hash(iy + 1u)));
    let t = p - f;
    let e = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let bottom = c00 + (c10 - c00) * e.x;
    let top = c01 + (c11 - c01) * e.x;
    return bottom + (top - bottom) * e.y;
}

// simple_effects::look::fbm.
fn wisp_fbm(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var amp = 1.0;
    var f = 1.0;
    for (var o = 0; o < 3; o++) {
        let s = f32(o);
        sum += amp * wisp_noise(p * f + vec2(17.3, 9.1) * s);
        amp *= 0.5;
        f *= 2.0;
    }
    return sum / 1.75;
}

// a = (scale, warp, speed, texture), b = (dissolve, edge, edge_glow, -):
// simple_effects::look::WISP's numbers.
fn wisp(in: ParticleVertexOutput, a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    let v3 = particle_vec4(in.index, 3u);
    let age = v3.y;
    let seed = bitcast<u32>(v3.w);
    let q = in.uv * 2.0 - 1.0;
    let o = vec2(particle_hash01(seed ^ 0x165667b1u) * 64.0, particle_hash01(seed ^ 0xd3a2646cu) * 64.0 + age * a.z);
    let p = q * a.x + o;
    let n1 = wisp_fbm(p);
    let n2 = wisp_fbm(p + vec2(5.2, 1.3));
    let w = q + a.y * (vec2(n1, n2) - 0.5) * 2.0;
    let edge_q = clamp(1.0 - dot(q, q), 0.0, 1.0);
    let base = pow(clamp(1.0 - dot(w, w), 0.0, 1.0), 2.0) * edge_q;
    let density = base * max(1.0 - a.w + a.w * 2.0 * n2, 0.0);
    let e = max(b.y, 1e-3);
    let th = b.x * in.age_norm * (1.0 + e) - e;
    let keep = smoothstep(th, th + e, n1);
    let rim = keep * (1.0 - smoothstep(th + e, th + 2.0 * e, n1)) * b.z * clamp(th / e + 1.0, 0.0, 1.0);
    let c = in.color.rgb;
    let rgb = c * density * keep + vec3(particle_peak(c)) * rim * density;
    return particle_output(rgb, in.color.a);
}

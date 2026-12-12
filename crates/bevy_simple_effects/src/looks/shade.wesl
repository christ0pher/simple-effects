// The shade stack (spec docs/spec.md SFX-342, SFX-319..SFX-323): a surface shader described as data.
// Binding 0 holds the stack as simple_effects::shade::pack lays it out (82 vec4s); every
// function repeats simple_effects::shade's of the same name, so the CPU predicts what is drawn.
// Module `bevy_simple_effects::looks::shade`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_adds, particle_custom, particle_faded, particle_frag, particle_gap, particle_hash, particle_hash01, particle_lit, particle_output, particle_soft, particle_vec4};

const TAU: f32 = 6.283185307179586;
const MAX_LAYERS: u32 = 4u;
const HEAD: u32 = 6u;
const LAYER: u32 = 3u;
const RAMP_AT: u32 = 18u;
const GRADIENT_INDEX: f32 = 5.0;
const RAMP_SAMPLES: u32 = 16u;
const SEED_RANGE: f32 = 64.0;

struct ShadeParams {
    v: array<vec4<f32>, 82>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> shade: ShadeParams;

// simple_effects::shade::equalize, through simple_effects::shade::FBM_QUANTILES.
fn shade_equalize(v: f32) -> f32 {
    var q = array<f32, 33>(
        0.0, 0.2316, 0.2719, 0.3002, 0.3232, 0.3431, 0.3611, 0.3776, 0.3931,
        0.4078, 0.4220, 0.4357, 0.4491, 0.4623, 0.4753, 0.4881, 0.5008, 0.5136,
        0.5265, 0.5394, 0.5525, 0.5659, 0.5797, 0.5938, 0.6086, 0.6241, 0.6406,
        0.6584, 0.6782, 0.7011, 0.7293, 0.7692, 1.0,
    );
    if v <= q[0] {
        return 0.0;
    }
    for (var i = 0u; i < 32u; i++) {
        if v < q[i + 1u] {
            return (f32(i) + (v - q[i]) / (q[i + 1u] - q[i])) / 32.0;
        }
    }
    return 1.0;
}

fn shade_smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn shade_rotate(v: vec2<f32>, turns: f32) -> vec2<f32> {
    let s = sin(turns * TAU);
    let c = cos(turns * TAU);
    return vec2(v.x * c - v.y * s, v.x * s + v.y * c);
}

// simple_effects::shade::wrap.
fn shade_wrap(i: i32, period: f32) -> u32 {
    if period > 0.0 {
        let p = i32(period);
        return bitcast<u32>(((i % p) + p) % p);
    }
    return bitcast<u32>(i);
}

// simple_effects::shade::value_noise.
fn shade_value_noise(p: vec2<f32>, period: f32) -> f32 {
    let f = floor(p);
    let ix = i32(f.x);
    let iy = bitcast<u32>(i32(f.y));
    let x0 = shade_wrap(ix, period);
    let x1 = shade_wrap(ix + 1, period);
    let c00 = particle_hash01(particle_hash(x0 ^ particle_hash(iy)));
    let c10 = particle_hash01(particle_hash(x1 ^ particle_hash(iy)));
    let c01 = particle_hash01(particle_hash(x0 ^ particle_hash(iy + 1u)));
    let c11 = particle_hash01(particle_hash(x1 ^ particle_hash(iy + 1u)));
    let t = p - f;
    let e = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let bottom = c00 + (c10 - c00) * e.x;
    let top = c01 + (c11 - c01) * e.x;
    return bottom + (top - bottom) * e.y;
}

// simple_effects::shade::fbm.
fn shade_fbm(p: vec2<f32>, period: f32) -> f32 {
    var sum = 0.0;
    var amp = 1.0;
    var f = 1.0;
    for (var o = 0; o < 3; o++) {
        let s = f32(o);
        sum += amp * shade_value_noise(p * f + vec2(17.3, 9.1) * s, period * f);
        amp *= 0.5;
        f *= 2.0;
    }
    return sum / 1.75;
}

// simple_effects::shade::gradient_noise.
fn shade_gradient_noise(p: vec2<f32>, period: f32) -> f32 {
    let f = floor(p);
    let ix = i32(f.x);
    let iy = bitcast<u32>(i32(f.y));
    let x0 = shade_wrap(ix, period);
    let x1 = shade_wrap(ix + 1, period);
    let t = p - f;
    let a00 = particle_hash01(particle_hash(x0 ^ particle_hash(iy))) * TAU;
    let a10 = particle_hash01(particle_hash(x1 ^ particle_hash(iy))) * TAU;
    let a01 = particle_hash01(particle_hash(x0 ^ particle_hash(iy + 1u))) * TAU;
    let a11 = particle_hash01(particle_hash(x1 ^ particle_hash(iy + 1u))) * TAU;
    let c00 = cos(a00) * t.x + sin(a00) * t.y;
    let c10 = cos(a10) * (t.x - 1.0) + sin(a10) * t.y;
    let c01 = cos(a01) * t.x + sin(a01) * (t.y - 1.0);
    let c11 = cos(a11) * (t.x - 1.0) + sin(a11) * (t.y - 1.0);
    let e = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let bottom = c00 + (c10 - c00) * e.x;
    let top = c01 + (c11 - c01) * e.x;
    return (bottom + (top - bottom) * e.y) * 1.4142135;
}

// simple_effects::shade::ridged.
fn shade_ridged(p: vec2<f32>, period: f32) -> f32 {
    var sum = 0.0;
    var amp = 1.0;
    var f = 1.0;
    for (var o = 0; o < 3; o++) {
        let s = f32(o);
        let n = shade_gradient_noise(p * f + vec2(17.3, 9.1) * s, period * f);
        let r = clamp(1.0 - abs(n), 0.0, 1.0);
        let r2 = r * r;
        let r4 = r2 * r2;
        sum += amp * r4 * r4;
        amp *= 0.5;
        f *= 2.0;
    }
    return sum / 1.75;
}

// simple_effects::shade::cells.
fn shade_cells(p: vec2<f32>, period: f32) -> f32 {
    let f = floor(p);
    var best = 1.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let c = f + vec2(f32(i), f32(j));
            let k = particle_hash(shade_wrap(i32(c.x), period) ^ particle_hash(bitcast<u32>(i32(c.y))));
            let q = c + vec2(particle_hash01(k), particle_hash01(k ^ 0x68e31da4u));
            let d = p - q;
            best = min(best, sqrt(d.x * d.x + d.y * d.y));
        }
    }
    return best;
}

// simple_effects::shade::fmod.
fn shade_fmod(x: f32, m: f32) -> f32 {
    return x - m * floor(x / m);
}

// simple_effects::shade::hexagons.
fn shade_hexagons(p: vec2<f32>) -> f32 {
    let sx = 1.0;
    let sy = 1.7320508;
    let a = vec2(shade_fmod(p.x, sx) - 0.5 * sx, shade_fmod(p.y, sy) - 0.5 * sy);
    let b = vec2(shade_fmod(p.x - 0.5 * sx, sx) - 0.5 * sx, shade_fmod(p.y - 0.5 * sy, sy) - 0.5 * sy);
    var g = b;
    if dot(a, a) < dot(b, b) {
        g = a;
    }
    let d = max(abs(g.x), 0.5 * abs(g.x) + 0.8660254 * abs(g.y));
    return clamp(1.0 - 2.0 * d, 0.0, 1.0);
}

// simple_effects::shade::source.
fn shade_source(src: f32, c: vec2<f32>, period: f32) -> f32 {
    switch u32(src) {
        case 0u: { return shade_equalize(shade_fbm(c, period)); }
        case 1u: { return shade_cells(c, period); }
        case 2u: { return shade_ridged(c, period); }
        case 3u: { return 0.5 - 0.5 * cos(TAU * c.x); }
        case 4u: { return shade_hexagons(c); }
        case 5u: { return clamp(c.x, 0.0, 1.0); }
        case 6u: { return clamp(c.y, 0.0, 1.0); }
        default: { return 1.0; }
    }
}

// simple_effects::shade::combine.
fn shade_combine(op: f32, a: f32, b: f32) -> f32 {
    var v = 0.0;
    switch u32(op) {
        case 0u: { v = a * b; }
        case 1u: { v = a + b; }
        case 2u: { v = max(a, b); }
        case 3u: { v = min(a, b); }
        case 4u: { v = a - b; }
        default: { v = 1.0 - (1.0 - a) * (1.0 - b); }
    }
    return clamp(v, 0.0, 1.0);
}

// simple_effects::shade::ease.
fn shade_ease(e: f32, t: f32) -> f32 {
    switch u32(e) {
        case 0u: { return t; }
        case 1u: { return t * t; }
        case 2u: { return 1.0 - (1.0 - t) * (1.0 - t); }
        default: { return t * t * (3.0 - 2.0 * t); }
    }
}

// simple_effects::shade::layer_coords.
fn shade_layer_coords(l: u32, d: vec2<f32>, age: f32, seed: u32) -> vec2<f32> {
    let at = HEAD + l * LAYER;
    let s1 = shade.v[at + 1u];
    let s2 = shade.v[at + 2u];
    let dt = shade_rotate(d, s1.w * length(d));
    var c = dt * 0.5 + vec2(0.5);
    if shade.v[0].x == 1.0 {
        c = vec2(atan2(dt.y, dt.x) / TAU + 0.5, length(dt));
    }
    // Polar: the turn adds to the angle, so the seam stays whole.
    if shade.v[0].x == 1.0 {
        c = c + vec2(s1.z, 0.0);
    } else {
        c = shade_rotate(c, s1.z);
    }
    c += s2.xy * age;
    c *= s1.xy;
    // The seed moves the patterns, not the gradients (nor the solid).
    if shade.v[0].z != 0.0 && shade.v[at].x < GRADIENT_INDEX {
        let k = l * 0x9e3779b9u;
        c += vec2(particle_hash01(seed ^ 0x165667b1u ^ k), particle_hash01(seed ^ 0xd3a2646cu ^ k)) * SEED_RANGE;
    }
    if s2.z != 0.0 {
        let fx = shade_fbm(c + vec2(3.1, 7.7), s2.w) - 0.5;
        let fy = shade_fbm(c + vec2(11.3, 1.9), s2.w) - 0.5;
        c += vec2(fx, fy) * (2.0 * s2.z);
    }
    return c;
}

// simple_effects::shade::stack_value.
fn shade_stack_value(uv: vec2<f32>, age: f32, seed: u32) -> f32 {
    let d = uv * 2.0 - vec2(1.0);
    let n = min(u32(shade.v[0].y), MAX_LAYERS);
    var acc = 0.0;
    for (var l = 0u; l < n; l++) {
        let head = shade.v[HEAD + l * LAYER];
        let c = shade_layer_coords(l, d, age, seed);
        var s = shade_source(head.x, c, shade.v[HEAD + l * LAYER + 2u].w);
        if abs(head.w - head.z) < 1e-6 {
            s = select(0.0, 1.0, s >= head.z);
        } else {
            s = clamp((s - head.z) / (head.w - head.z), 0.0, 1.0);
        }
        if l == 0u {
            acc = s;
        } else {
            acc = shade_combine(head.y, acc, s);
        }
    }
    return acc;
}

// simple_effects::shade::erosion_terms: (keep, band).
fn shade_erosion(v: f32, age_norm: f32, erode: f32) -> vec2<f32> {
    let e1 = shade.v[1];
    if e1.x == 0.0 {
        return vec2(1.0, 0.0);
    }
    let e2 = shade.v[2];
    var th = e1.y + (e1.z - e1.y) * shade_ease(e1.w, clamp(age_norm, 0.0, 1.0));
    if e2.z >= 0.0 {
        th = erode;
    }
    let s = max(e2.x, 1e-3);
    let t = th * (1.0 + s) - s;
    let keep = shade_smoothstep(t, t + s, v);
    var band = 0.0;
    if e2.y > 0.0 {
        band = keep * (1.0 - shade_smoothstep(t + s, t + s + e2.y, v)) * clamp(t / s + 1.0, 0.0, 1.0);
    }
    return vec2(keep, band);
}

// simple_effects::shade::mask.
fn shade_mask(d: vec2<f32>, facing: f32) -> f32 {
    let m4 = shade.v[4];
    var m = 1.0;
    if m4.x > 0.0 {
        m *= 1.0 - shade_smoothstep(1.0 - m4.x, 1.0, length(d));
    }
    if m4.y > 0.0 {
        m *= 1.0 - shade_smoothstep(1.0 - m4.y, 1.0, abs(d.x));
    }
    // SFX-326: the fresnel rim.
    let m5 = shade.v[5];
    if m5.x > 0.0 {
        let rim = pow(1.0 - clamp(facing, 0.0, 1.0), m5.x);
        m *= m5.y + (1.0 - m5.y) * rim;
    }
    return m;
}

fn shade_ramp_at(r: u32, s: u32) -> vec4<f32> {
    return shade.v[RAMP_AT + r * RAMP_SAMPLES + s];
}

// simple_effects::shade::ramp.
fn shade_ramp(v: f32, age_norm: f32) -> vec4<f32> {
    let rows = clamp(u32(shade.v[2].w), 1u, 4u);
    let row_at = clamp(age_norm, 0.0, 1.0) * f32(rows - 1u);
    let r0 = min(u32(floor(row_at)), rows - 1u);
    let r1 = min(r0 + 1u, rows - 1u);
    let fr = row_at - f32(r0);
    let s_at = clamp(v, 0.0, 1.0) * f32(RAMP_SAMPLES - 1u);
    let s0 = min(u32(floor(s_at)), RAMP_SAMPLES - 1u);
    let s1 = min(s0 + 1u, RAMP_SAMPLES - 1u);
    let fs = s_at - f32(s0);
    let a = mix(shade_ramp_at(r0, s0), shade_ramp_at(r0, s1), fs);
    let b = mix(shade_ramp_at(r1, s0), shade_ramp_at(r1, s1), fs);
    return mix(a, b, fr);
}

// simple_effects::shade::evaluate_packed: the premultiplied colour and the alpha.
fn shade_evaluate(uv: vec2<f32>, age: f32, age_norm: f32, seed: u32, erode: f32, gap: f32, facing: f32, color: vec4<f32>) -> vec4<f32> {
    let d = uv * 2.0 - vec2(1.0);
    let v = shade_stack_value(uv, age, seed);
    let ke = shade_erosion(v, age_norm, erode);
    var value = v * ke.x;
    if shade.v[4].w != 0.0 {
        value = ke.x;
    }
    let m = shade_mask(d, facing);
    value *= m;
    let intersect = shade.v[4].z;
    if intersect > 0.0 && gap < 1e30 {
        value = max(value, 1.0 - clamp(gap / intersect, 0.0, 1.0));
    }
    let steps = shade.v[0].w;
    if steps >= 2.0 {
        value = min(floor(value * steps), steps - 1.0) / (steps - 1.0);
    }
    let col = shade_ramp(value, age_norm);
    let a = color.a * col.a * value;
    var rgb = color.rgb * col.rgb * a;
    let eb = ke.y * m * shade.v[3].w * color.a;
    rgb += shade.v[3].rgb * eb;
    return vec4(rgb, a + eb * (1.0 - a));
}

// SFX-323: the stack lit by the scene (SFX-130), faded where it meets it (SFX-124); a fragment
// that adds nothing is discarded (SFX-153).
@fragment
fn fragment(in: ParticleVertexOutput) -> @location(0) vec4<f32> {
    let v3 = particle_vec4(in.index, 3u);
    let channel = shade.v[2].z;
    var erode = 0.0;
    if channel >= 0.0 {
        erode = particle_custom(in.index, u32(channel)).x;
    }
    let frag = particle_frag(in);
    let pa = shade_evaluate(in.uv, v3.y, in.age_norm, bitcast<u32>(v3.w), erode, particle_gap(frag), 1.0, in.color);
    let out = particle_output(pa.rgb / max(pa.a, 1e-6), pa.a);
    let lit = particle_lit(out, in);
    let faded = particle_faded(lit, particle_soft(frag));
    if !particle_adds(faded) {
        discard;
    }
    return faded;
}

// The `shape` look (spec docs/spec.md SFX-267..SFX-269; SE23): a mark drawn from a signed
// distance on the quad, no texture: a ring (solid, dashed or dotted), a heart, a plus, a cross,
// an arrow, a chevron, an exclamation mark or a warning triangle, its edge antialiased by the
// screen-space derivative. `shape_distance` and `shape_coverage` repeat
// simple_effects::look::shape_distance and shape_coverage (textbook distances, written here).
// Module `bevy_simple_effects::looks::shape`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_output};

// The distance from `p` to the segment from `a` to `b`.
fn shape_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let t = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-12), 0.0, 1.0);
    return length(pa - ba * t);
}

// The signed distance to the axis-aligned box of half extents `b` round the origin.
fn shape_box(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let d = abs(p) - b;
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0);
}

// The signed distance to the triangle a, b, c: the nearest edge's, negative inside.
fn shape_tri(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> f32 {
    let d = min(min(shape_seg(p, a, b), shape_seg(p, b, c)), shape_seg(p, c, a));
    let s1 = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let s2 = (c.x - b.x) * (p.y - b.y) - (c.y - b.y) * (p.x - b.x);
    let s3 = (a.x - c.x) * (p.y - c.y) - (a.y - c.y) * (p.x - c.x);
    // A triangle of no area has no inside (a mark of size 0).
    let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let inside = area != 0.0 && ((s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0));
    return select(d, -d, inside);
}

// `p` turned by -45 degrees.
fn shape_r45(p: vec2<f32>) -> vec2<f32> {
    return vec2(p.x + p.y, p.y - p.x) * 0.70710678;
}

fn shape_plus(p: vec2<f32>, s: f32, h: f32) -> f32 {
    return min(shape_box(p, vec2(s, h)), shape_box(p, vec2(h, s)));
}

// simple_effects::look::shape_distance: a = (kind, size, width, dashes),
// b = (duty, soft, glow, outline).
fn shape_distance(p: vec2<f32>, a: vec4<f32>, b: vec4<f32>) -> f32 {
    let s = max(a.y, 0.0);
    let w = max(a.z, 0.0);
    let h = w * 0.5;
    let kind = u32(clamp(round(a.x), 0.0, 7.0));
    var d: f32;
    switch kind {
        case 0u: {
            let rho = length(p);
            d = abs(rho - s) - h;
            let n = round(a.w);
            let duty = b.x;
            if n >= 1.0 && duty < 1.0 {
                let period = 6.28318531 / n;
                let theta = atan2(p.y, p.x);
                let phi = theta - period * round(theta / period);
                let alpha = max(duty, 0.0) * period * 0.5;
                if abs(phi) > alpha {
                    let ap = abs(phi);
                    d = length(vec2(rho * cos(ap) - s * cos(alpha), rho * sin(ap) - s * sin(alpha))) - h;
                }
            }
        }
        case 1u: {
            let k = 0.70710678;
            let side = s / (0.5 + 0.5 * k);
            let y0 = -side * (0.5 + 0.5 * k - k) * 0.5;
            let square = shape_box(shape_r45(vec2(p.x, p.y - y0)), vec2(side * 0.5));
            let cx = side * 0.5 * k;
            let cy = y0 + side * 0.5 * k;
            let left = length(vec2(p.x + cx, p.y - cy)) - side * 0.5;
            let right = length(vec2(p.x - cx, p.y - cy)) - side * 0.5;
            d = min(min(square, left), right);
        }
        case 2u: {
            d = shape_plus(p, s, h);
        }
        case 3u: {
            d = shape_plus(shape_r45(p), s, h);
        }
        case 4u: {
            let shaft = shape_box(vec2(p.x, p.y + 0.4 * s), vec2(h, 0.6 * s));
            let head = shape_tri(p, vec2(0.0, s), vec2(-0.6 * s, 0.1 * s), vec2(0.6 * s, 0.1 * s));
            d = min(shaft, head);
        }
        case 5u: {
            let tip = vec2(0.0, 0.5 * s);
            d = min(shape_seg(p, vec2(-s, -0.5 * s), tip), shape_seg(p, tip, vec2(s, -0.5 * s))) - h;
        }
        case 6u: {
            let bar = shape_seg(p, vec2(0.0, -0.3 * s), vec2(0.0, s - h)) - h;
            let spot = length(vec2(p.x, p.y + s - 0.6 * w)) - 0.6 * w;
            d = min(bar, spot);
        }
        default: {
            let tri = shape_tri(p, vec2(0.0, s), vec2(-s, -0.75 * s), vec2(s, -0.75 * s));
            let bar = shape_seg(p, vec2(0.0, -0.1 * s), vec2(0.0, 0.4 * s)) - 0.4 * w;
            let spot = length(vec2(p.x, p.y + 0.4 * s)) - 0.5 * w;
            d = max(tri, -min(bar, spot));
        }
    }
    if b.w > 0.0 {
        d = abs(d) - b.w * 0.5;
    }
    return d;
}

// simple_effects::look::shape_coverage at the quad's point `q` for the channel's `turn` and one
// screen pixel `px` (both in the quad's half sides).
fn shape_coverage(q: vec2<f32>, turn: f32, px: f32, a: vec4<f32>, b: vec4<f32>) -> f32 {
    let ang = 6.28318531 * turn;
    let s = sin(ang);
    let c = cos(ang);
    let p = vec2(c * q.x + s * q.y, c * q.y - s * q.x);
    let d = shape_distance(p, a, b);
    let e = max(max(b.y, px), 1e-4);
    let fill = 1.0 - smoothstep(-e, e, d);
    let halo = clamp(b.z, 0.0, 1.0) * exp(-max(d, 0.0) / 0.1) * clamp((1.0 - length(q)) / 0.3, 0.0, 1.0);
    return fill + (1.0 - fill) * halo;
}

// a = (kind, size, width, dashes), b = (duty, soft, glow, outline): simple_effects::look::SHAPE's
// numbers; `ch` the `shape` channel (x: the turn).
fn shape(in: ParticleVertexOutput, a: vec4<f32>, b: vec4<f32>, ch: vec4<f32>) -> vec4<f32> {
    let q = in.uv * 2.0 - 1.0;
    // One screen pixel in the quad's half sides (SFX-269), taken in uniform control flow.
    let px = length(fwidth(q)) * 0.70710678;
    let cover = shape_coverage(q, ch.x, px, a, b);
    return particle_output(in.color.rgb, in.color.a * cover);
}

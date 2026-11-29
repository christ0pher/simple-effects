// bevy_simple_effects' 2D signed distance helpers (module `bevy_simple_effects::sdf`), for
// particle fragment shaders that draw a shape on their quad (`muzzle_flash`, `laser_beam`).
// Distances are in the quad's own units: `q = uv * 2 - 1` spans -1..1 on both axes.
// Negative inside, positive outside.
//
// `sdf_star` is ported from Inigo Quilez's "Star - distance 2D" (sdStar), under the MIT
// licence (see THIRD_PARTY.md at the crate root):
//
//   The MIT License
//   Copyright (c) 2019 Inigo Quilez
//   Permission is hereby granted, free of charge, to any person obtaining a copy of this
//   software and associated documentation files (the "Software"), to deal in the Software
//   without restriction, including without limitation the rights to use, copy, modify, merge,
//   publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons
//   to whom the Software is furnished to do so, subject to the following conditions: The above
//   copyright notice and this permission notice shall be included in all copies or substantial
//   portions of the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
//   EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
//   FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
//   HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF
//   CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE
//   USE OR OTHER DEALINGS IN THE SOFTWARE.
//
// The circle and the segment are the textbook distances, written here.

// A circle of radius `r` around the origin.
fn sdf_circle(p: vec2<f32>, r: f32) -> f32 {
    return length(p) - r;
}

// A capsule: the segment from `a` to `b` grown by `r`.
fn sdf_capsule(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-12), 0.0, 1.0);
    return length(pa - ba * h) - r;
}

// An `n`-pointed star of outer radius `r` around the origin, one point up; `m` in `[2, n]` sets
// how deep its notches cut (2: a regular polygon, toward n: thinner spikes). After Inigo Quilez's sdStar
// (MIT, above).
fn sdf_star(p_in: vec2<f32>, r: f32, n: f32, m: f32) -> f32 {
    let an = 3.141593 / n;
    let en = 3.141593 / m;
    let acs = vec2(cos(an), sin(an));
    let ecs = vec2(cos(en), sin(en));
    var p = vec2(abs(p_in.x), p_in.y);
    // atan2(x, y) with x >= 0 lies in [0, pi], so `%` is GLSL's mod here.
    let bn = (atan2(p.x, p.y) % (2.0 * an)) - an;
    p = length(p) * vec2(cos(bn), abs(sin(bn)));
    p = p - r * acs;
    p = p + ecs * clamp(-dot(p, ecs), 0.0, r * acs.y / ecs.y);
    return length(p) * sign(p.x);
}

// A soft edge: 1 well inside (`d <= -w`), 0 well outside (`d >= w`).
fn sdf_fill(d: f32, w: f32) -> f32 {
    return 1.0 - smoothstep(-w, w, d);
}

// A glow falling off outside the shape with distance: exp(-max(d, 0) * k).
fn sdf_glow(d: f32, k: f32) -> f32 {
    return exp(-max(d, 0.0) * k);
}

//! Distortion's arithmetic (spec docs/spec.md SFX-241, SFX-242): the offset a fragment of the
//! `distortion` look writes, that offset on the screen, and where the pass reads the frame for a
//! pixel. The adapter's shaders compute the same (`looks/distortion.wesl`, `distortion.wesl`).

use crate::look::{fbm, hash01};

/// The largest offset a pixel reads the frame at, per axis, as a fraction of the viewport
/// (SFX-242): a quarter of it.
pub const DISTORTION_MAX: f32 = 0.25;

/// Offsets not larger than this, per axis and as a fraction of the viewport, change nothing
/// (SFX-242): the pixel keeps its value.
pub const DISTORTION_MIN: f32 = 1.0 / 65536.0;

fn smoothstep01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The offset a fragment of the `distortion` look writes (SFX-241), in its quad's frame (x along
/// the quad's right, y along its up) and in half sizes: at `q` (the quad's point in `[-1, 1]²`)
/// for a particle `age` seconds old with `seed` and `alpha`, for the look's numbers `v`
/// (strength, radial, radius, width, noise, scale, speed).
pub fn distortion_offset(q: [f32; 2], age: f32, seed: u32, alpha: f32, v: [f32; 7]) -> [f32; 2] {
    let [strength, radial, radius, width, noise, scale, speed] = v;
    let a = alpha.clamp(0.0, 1.0);
    let r2 = q[0] * q[0] + q[1] * q[1];
    // On and outside the inscribed circle, and for nothing to scale: exactly nothing.
    if r2 >= 1.0 || r2.is_nan() || a <= 0.0 || a.is_nan() || strength == 0.0 {
        return [0.0, 0.0];
    }
    let r = r2.sqrt();
    let w = width.max(1e-3);
    let x = (r - radius) / w;
    let ring = (-x * x).exp();
    let edge = smoothstep01(4.0 * (1.0 - r2));
    let push = radial * ring * edge / r.max(w);
    let blob = (1.0 - r2).clamp(0.0, 1.0);
    let wobble = noise * blob * blob;
    let ox = hash01(seed ^ 0x1656_67b1) * 64.0;
    let oy = hash01(seed ^ 0xd3a2_646c) * 64.0 + age * speed;
    let (px, py) = (q[0] * scale + ox, q[1] * scale + oy);
    let n = [
        2.0 * (fbm(px, py) - 0.5),
        2.0 * (fbm(px + 5.2, py + 1.3) - 0.5),
    ];
    let k = strength * a;
    [
        k * (push * q[0] + wobble * n[0]),
        k * (push * q[1] + wobble * n[1]),
    ]
}

/// A fragment's step in the world for its offset `o` (SFX-242; [`distortion_offset`], in the
/// quad's frame and in half sizes): along the quad's `right` and `up`, times `half` the
/// particle's drawn size. The fragment's `there` is its own point plus this.
pub fn distortion_step(right: [f32; 3], up: [f32; 3], half: f32, o: [f32; 2]) -> [f32; 3] {
    std::array::from_fn(|k| (right[k] * o[0] + up[k] * o[1]) * half)
}

/// The offset on the screen between two clip-space points (SFX-242), as a fraction of the
/// viewport (x to the right, y down): `(½·(there.x/there.w − here.x/here.w), −½·(there.y/there.w
/// − here.y/here.w))`; nothing when either is not in front of the camera (`w ≤ 1e-6`) or the
/// result is not finite.
pub fn distortion_uv(here: [f32; 4], there: [f32; 4]) -> [f32; 2] {
    let in_front = |c: [f32; 4]| c[3] > 1e-6;
    if !in_front(here) || !in_front(there) {
        return [0.0, 0.0];
    }
    let d = [
        0.5 * (there[0] / there[3] - here[0] / here[3]),
        -0.5 * (there[1] / there[3] - here[1] / here[3]),
    ];
    if d[0].is_finite() && d[1].is_finite() {
        d
    } else {
        [0.0, 0.0]
    }
}

/// The offset of a pixel several fragments wrote to (SFX-242): their sum (the adapter's offset
/// target adds).
pub fn distortion_sum(offsets: &[[f32; 2]]) -> [f32; 2] {
    offsets
        .iter()
        .fold([0.0, 0.0], |s, o| [s[0] + o[0], s[1] + o[1]])
}

/// Whether a pixel with the summed `offset` is changed at all (SFX-242): a component larger in
/// size than [`DISTORTION_MIN`]; a NaN is not.
pub fn distorts(offset: [f32; 2]) -> bool {
    offset[0].abs() > DISTORTION_MIN || offset[1].abs() > DISTORTION_MIN
}

/// Where the pixel at `uv` (its centre, as a fraction of the viewport) reads the frame for the
/// summed `offset` (SFX-242): each of the offset's components clamped to ±[`DISTORTION_MAX`] (a
/// NaN is 0), added, and the sum kept half a `texel` (one pixel as a fraction of the viewport)
/// inside the viewport.
pub fn distortion_read(uv: [f32; 2], offset: [f32; 2], texel: [f32; 2]) -> [f32; 2] {
    let one = |u: f32, o: f32, t: f32| {
        let o = if o.is_nan() {
            0.0
        } else {
            o.clamp(-DISTORTION_MAX, DISTORTION_MAX)
        };
        let half = 0.5 * t;
        // `max` then `min`: a texel wider than the viewport (never, a viewport has a pixel)
        // still gives a number.
        (u + o).max(half).min(1.0 - half)
    };
    [
        one(uv[0], offset[0], texel[0]),
        one(uv[1], offset[1], texel[1]),
    ]
}

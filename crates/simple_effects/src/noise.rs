//! Deterministic 3D noise for the turbulence field (spec `simple_effects.md` SFX-093): gradient
//! noise (Perlin's improved noise, its gradients picked by a hash of the lattice point and a
//! seed instead of a permutation table) with its analytic gradient, and the curl of three such
//! noises, a divergence-free velocity field (Bridson, Hourihan and Nordenstam, "Curl-noise for
//! procedural fluid flow", 2007). Plain arithmetic, no tables: the same seed and point give the
//! same value on every run.

use crate::rng::hash_u32;
use glam::Vec3;

/// The twelve edge directions of a cube, Perlin's gradients.
const GRADIENTS: [Vec3; 12] = [
    Vec3::new(1.0, 1.0, 0.0),
    Vec3::new(-1.0, 1.0, 0.0),
    Vec3::new(1.0, -1.0, 0.0),
    Vec3::new(-1.0, -1.0, 0.0),
    Vec3::new(1.0, 0.0, 1.0),
    Vec3::new(-1.0, 0.0, 1.0),
    Vec3::new(1.0, 0.0, -1.0),
    Vec3::new(-1.0, 0.0, -1.0),
    Vec3::new(0.0, 1.0, 1.0),
    Vec3::new(0.0, -1.0, 1.0),
    Vec3::new(0.0, 1.0, -1.0),
    Vec3::new(0.0, -1.0, -1.0),
];

fn gradient(ix: i32, iy: i32, iz: i32, seed: u32) -> Vec3 {
    let h = hash_u32(
        (ix as u32).wrapping_mul(0x8da6_b343)
            ^ (iy as u32).wrapping_mul(0xd816_3841)
            ^ (iz as u32).wrapping_mul(0xcb1a_b31f)
            ^ seed,
    );
    GRADIENTS[(h % 12) as usize]
}

/// Perlin's quintic fade and its derivative.
fn fade(t: f32) -> (f32, f32) {
    (
        t * t * t * (t * (t * 6.0 - 15.0) + 10.0),
        30.0 * t * t * (t * (t - 2.0) + 1.0),
    )
}

/// Gradient noise at `p` with its gradient: about `-1..1`, `0` on every lattice point.
pub fn gradient_noise(p: Vec3, seed: u32) -> (f32, Vec3) {
    let cell = p.floor();
    let (ix, iy, iz) = (cell.x as i32, cell.y as i32, cell.z as i32);
    let f = p - cell;
    let (u, du) = fade(f.x);
    let (v, dv) = fade(f.y);
    let (w, dw) = fade(f.z);
    let corner = |dx: i32, dy: i32, dz: i32| {
        let g = gradient(
            ix.wrapping_add(dx),
            iy.wrapping_add(dy),
            iz.wrapping_add(dz),
            seed,
        );
        let d = f - Vec3::new(dx as f32, dy as f32, dz as f32);
        (g.dot(d), g)
    };
    let (n000, g000) = corner(0, 0, 0);
    let (n100, g100) = corner(1, 0, 0);
    let (n010, g010) = corner(0, 1, 0);
    let (n110, g110) = corner(1, 1, 0);
    let (n001, g001) = corner(0, 0, 1);
    let (n101, g101) = corner(1, 0, 1);
    let (n011, g011) = corner(0, 1, 1);
    let (n111, g111) = corner(1, 1, 1);
    // The trilinear blend of the corners' values as a polynomial in (u, v, w).
    let k0 = n000;
    let k1 = n100 - n000;
    let k2 = n010 - n000;
    let k3 = n001 - n000;
    let k4 = n000 - n100 - n010 + n110;
    let k5 = n000 - n010 - n001 + n011;
    let k6 = n000 - n100 - n001 + n101;
    let k7 = -n000 + n100 + n010 - n110 + n001 - n101 - n011 + n111;
    let value =
        k0 + k1 * u + k2 * v + k3 * w + k4 * u * v + k5 * v * w + k6 * w * u + k7 * u * v * w;
    // Its gradient: the blended corner gradients plus the fade's derivative terms.
    let g0 = g000;
    let g1 = g100 - g000;
    let g2 = g010 - g000;
    let g3 = g001 - g000;
    let g4 = g000 - g100 - g010 + g110;
    let g5 = g000 - g010 - g001 + g011;
    let g6 = g000 - g100 - g001 + g101;
    let g7 = -g000 + g100 + g010 - g110 + g001 - g101 - g011 + g111;
    let blended = g0
        + g1 * u
        + g2 * v
        + g3 * w
        + g4 * (u * v)
        + g5 * (v * w)
        + g6 * (w * u)
        + g7 * (u * v * w);
    let fade_terms = Vec3::new(
        du * (k1 + k4 * v + k6 * w + k7 * v * w),
        dv * (k2 + k5 * w + k4 * u + k7 * w * u),
        dw * (k3 + k6 * u + k5 * v + k7 * u * v),
    );
    (value, blended + fade_terms)
}

/// The curl of three gradient noises at `p` (their seeds derived from `seed`): a
/// divergence-free vector field, its components about `-2..2`.
pub fn curl_noise(p: Vec3, seed: u32) -> Vec3 {
    let (_, a) = gradient_noise(p, hash_u32(seed ^ 0x1b87_3593));
    let (_, b) = gradient_noise(p, hash_u32(seed ^ 0x6b43_a9b5));
    let (_, c) = gradient_noise(p, hash_u32(seed ^ 0x9e37_79b9));
    // ψ = (a, b, c): curl ψ = (∂c/∂y − ∂b/∂z, ∂a/∂z − ∂c/∂x, ∂b/∂x − ∂a/∂y).
    Vec3::new(c.y - b.z, a.z - c.x, b.x - a.y)
}

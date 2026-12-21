//! A raymarched volume (spec docs/spec.md SFX-336, SFX-337): a mesh particle with a shade stack
//! drawn as a ball of scrolling noise density, marched front to back and coloured by the
//! stack's ramp. Pure arithmetic; the shaded mesh particles' fragment (`shade_mesh.wesl`)
//! repeats it.

use crate::rng::hash_u32;
use crate::shade::{Packed, ramp};
use glam::{Vec3, Vec4};

/// A volume's numbers (SFX-336). Every field may be left out of a file.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Volume {
    /// The steps through the ball, `1..=64`: more is smoother and dearer.
    pub steps: u32,
    /// How much light the densest part takes per radius of the ball: more is more solid.
    pub density: f32,
    /// The noise's features per radius of the ball: larger, finer.
    pub scale: f32,
    /// The octaves of noise, `1..=4`, each twice as fine and half as strong as the last.
    pub octaves: u32,
    /// How fast the pattern scrolls through the ball, in noise units a second: `+Y` rises.
    pub pan: Vec3,
    /// How much of the ball the noise fills, `0..1`: `1` all of it (thin where the noise is
    /// low), less leaves gaps.
    pub coverage: f32,
    /// The coverage at the end of the life as a share of `coverage`, linear over the life: `1`
    /// steady, `0` thinning away to nothing.
    pub end: f32,
    /// How far in from the ball's sphere the density fades in, as a share of its radius: `0` a
    /// hard edge.
    pub edge: f32,
    /// The distance from the camera beyond which the steps fall as `lod / distance` (to at least
    /// 4); `0` never.
    pub lod: f32,
    /// Each particle its own pattern (from its seed); off, all alike.
    pub seeded: bool,
}

impl Default for Volume {
    fn default() -> Self {
        Volume {
            steps: 24,
            density: 6.0,
            scale: 2.0,
            octaves: 3,
            pan: Vec3::new(0.0, 0.4, 0.0),
            coverage: 0.6,
            end: 1.0,
            edge: 0.4,
            lod: 0.0,
            seeded: true,
        }
    }
}

/// The most steps a volume takes (SFX-337).
pub const MAX_STEPS: u32 = 64;

/// The volume's noise seed (SFX-336).
pub const VOLUME_SEED: u32 = 0x564f_4c55;

/// The transmittance below which the march stops (SFX-337).
pub const OPAQUE_T: f32 = 1.0 / 512.0;

fn unit(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where a particle's volume pattern starts (SFX-336): three hashes of its seed in `[0, 64)`,
/// other than the displacement's and the rock's.
pub fn volume_offset(seed: u32) -> Vec3 {
    let h0 = hash_u32(seed ^ 0x2c1b_3c6d);
    let h1 = hash_u32(h0);
    let h2 = hash_u32(h1);
    Vec3::new(unit(h0), unit(h1), unit(h2)) * 64.0
}

/// The coverage at the life share `age_norm` (SFX-336), in `[0, 1]`.
pub fn coverage_at(v: &Volume, age_norm: f32) -> f32 {
    let c = v.coverage * (1.0 + (v.end - 1.0) * age_norm);
    if c.is_finite() {
        c.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The density at `q`, a point in the ball's own units (`|q| = 1` on its sphere), at the
/// particle's `age` (seconds), `age_norm` and `seed` (SFX-336, pure): in `[0, 1]`.
pub fn density(v: &Volume, q: Vec3, age: f32, age_norm: f32, seed: u32) -> f32 {
    let r = q.length();
    let w = if v.edge > 0.0 {
        smoothstep(0.0, v.edge, 1.0 - r)
    } else if r <= 1.0 {
        1.0
    } else {
        0.0
    };
    let c = coverage_at(v, age_norm);
    if w <= 0.0 || c <= 0.0 {
        return 0.0;
    }
    let offset = if v.seeded {
        volume_offset(seed)
    } else {
        Vec3::ZERO
    };
    let p = q * v.scale - v.pan * age + offset;
    let (mut f, mut weights) = (0.0, 0.0);
    let (mut freq, mut weight) = (1.0_f32, 1.0_f32);
    for _ in 0..v.octaves.clamp(1, 4) {
        f += weight * crate::noise::gradient_noise(p * freq, VOLUME_SEED).0;
        weights += weight;
        freq *= 2.0;
        weight *= 0.5;
    }
    let n = 0.5 + 0.5 * (f / weights).clamp(-1.0, 1.0);
    ((n - (1.0 - c)) / c).clamp(0.0, 1.0) * w
}

/// Where the ray from `origin` along the unit `dir` meets the sphere about `centre` of radius
/// `r` (SFX-337, pure): `(t0, t1)`, `t0 ≤ t1`; `None` when it misses or the sphere is behind.
pub fn chord(origin: Vec3, dir: Vec3, centre: Vec3, r: f32) -> Option<(f32, f32)> {
    let o = origin - centre;
    let b = o.dot(dir);
    let c = o.length_squared() - r * r;
    let disc = b * b - c;
    if disc.is_nan() || disc <= 0.0 || r.is_nan() || r <= 0.0 {
        return None;
    }
    let s = disc.sqrt();
    let (t0, t1) = (-b - s, -b + s);
    (t1 > 0.0).then_some((t0, t1))
}

/// The steps a march takes with `steps` asked for, the volume's `lod` and the camera's
/// `distance` from the particle (SFX-337, pure).
pub fn steps(steps: u32, lod: f32, distance: f32) -> u32 {
    let n = steps.clamp(1, MAX_STEPS);
    if lod > 0.0 && distance > lod {
        // Halves rounded up, as the shader does (`floor(x + ½)`).
        let far = (n as f32 * lod / distance + 0.5).floor() as u32;
        far.max(n.min(4)).min(n)
    } else {
        n
    }
}

/// Whether a face of the mesh with the outward `normal` draws the volume seen along the ray
/// `dir` (SFX-337, pure): a face turned away from the camera. A closed convex mesh (a globe, a
/// cube) has one such face on every ray through it, the camera inside it or out, so the
/// volume is drawn once a pixel; the shader asks its rasterizer (the meshes wind their
/// triangles counter-clockwise seen from outside).
pub fn draws(normal: Vec3, dir: Vec3) -> bool {
    normal.dot(dir) > 0.0
}

/// The share of half the particle's narrowest axis the volume's ball may fill so that `mesh`
/// covers it (SFX-336, pure): a `Globe` the distance from its centre to its nearest face over
/// ½ (its faces lie inside its round sphere), less what its displacement can pull in; a
/// `Cube` 1; any other shape 0 (it draws nothing; `kit lint` warns).
pub fn hold(mesh: &crate::ParticleMesh) -> f32 {
    use crate::MeshShape;
    let inner = match mesh.shape {
        MeshShape::Cube => 0.5,
        MeshShape::Globe => {
            let Some(m) = crate::surface::build(MeshShape::Globe, &mesh.surface) else {
                return 0.0;
            };
            let mut nearest = f32::INFINITY;
            for t in m.indices.as_chunks::<3>().0 {
                let [a, b, c] = [0, 1, 2].map(|k| m.positions[t[k] as usize]);
                let n = (b - a).cross(c - a);
                if n.length_squared() > 0.0 {
                    nearest = nearest.min(n.normalize().dot(a).abs());
                }
            }
            if nearest.is_finite() { nearest } else { 0.0 }
        }
        _ => return 0.0,
    };
    let pulled = mesh.displace.map_or(0.0, |d| d.reach());
    ((inner - pulled) / 0.5).clamp(0.0, 1.0)
}

/// What a march needs (SFX-337).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumeInput {
    /// The ray's start and unit direction.
    pub origin: Vec3,
    pub dir: Vec3,
    /// The ball's centre and radius.
    pub centre: Vec3,
    pub radius: f32,
    /// The particle's age in seconds, its share of its lifetime and its seed.
    pub age: f32,
    pub age_norm: f32,
    pub seed: u32,
    /// The particle's colour.
    pub color: Vec4,
    /// The camera's distance from the particle (for `lod`).
    pub distance: f32,
}

/// The volume `v` along the ray of `inp`, coloured by the ramp of the packed stack `p`
/// (SFX-337, pure): its premultiplied colour and its alpha `[r, g, b, a]`.
pub fn march(v: &Volume, p: &Packed, inp: &VolumeInput) -> [f32; 4] {
    let Some((t0, t1)) = chord(inp.origin, inp.dir, inp.centre, inp.radius) else {
        return [0.0; 4];
    };
    let a = t0.max(0.0);
    let n = steps(v.steps, v.lod, inp.distance);
    let dt = (t1 - a) / n as f32;
    let du = dt / inp.radius;
    let (mut t_left, mut rgb) = (1.0_f32, Vec3::ZERO);
    for k in 0..n {
        let t = a + (k as f32 + 0.5) * dt;
        let q = (inp.origin + inp.dir * t - inp.centre) / inp.radius;
        let d = density(v, q, inp.age, inp.age_norm, inp.seed);
        if d <= 0.0 {
            continue;
        }
        let c = ramp(p, d, inp.age_norm);
        let alpha = (1.0 - (-v.density * d * du).exp()) * c.w;
        rgb += c.truncate() * (t_left * alpha);
        t_left *= 1.0 - alpha;
        if t_left < OPAQUE_T {
            break;
        }
    }
    let ca = inp.color.w;
    let out = inp.color.truncate() * rgb * ca;
    [out.x, out.y, out.z, (1.0 - t_left) * ca]
}

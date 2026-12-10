//! Surfaces made for shaders (spec `docs/spec.md` SFX-324): discs, rings, tubes, domes, globes
//! and tori with their UVs laid out for the shade stack (SH2), built here as plain data so the
//! adapter only hands them to the GPU and a test can say where every vertex lies.
//!
//! Every shape is a grid of `segments + 1` columns around `+Y` (the column `u = i / segments`
//! at the angle `θ = 2π · sweep · (u − ½)`, so a part sweep is centred on `+X`) and `rings + 1`
//! rows (`v = j / rings`); [`build`] places each grid point, gives its normal and its UV, and
//! joins the grid into triangles, each wound counter-clockwise seen from the side its normals
//! point to (a triangle of no area is left out).

use crate::mesh_particle::MeshShape;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};
use std::ops::RangeInclusive;

/// The numbers of a surface shape (SFX-324). Every field may be left out of a file.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Surface {
    /// The columns around `+Y`, `3..=256`.
    pub segments: u32,
    /// The rows across (out from the centre, up, or around the tube), `1..=64`.
    pub rings: u32,
    /// A ring's inner radius and a torus's hole, as a share of the outer radius, `0..=0.95`.
    pub inner: f32,
    /// The share of a whole turn the shape sweeps around `+Y`, `0.01..=1` (an arc, a curtain,
    /// a slice).
    pub sweep: f32,
    /// How much a tube narrows toward its top, `-1..=1`: `0` a cylinder, `1` a cone, below `0`
    /// a funnel widening upward.
    pub taper: f32,
}

impl Default for Surface {
    fn default() -> Self {
        Surface {
            segments: 48,
            rings: 16,
            inner: 0.6,
            sweep: 1.0,
            taper: 0.0,
        }
    }
}

/// `segments`' range.
pub const SEGMENTS: RangeInclusive<u32> = 3..=256;
/// `rings`' range.
pub const RINGS: RangeInclusive<u32> = 1..=64;
/// `inner`'s range.
pub const INNER: RangeInclusive<f32> = 0.0..=0.95;
/// `sweep`'s range.
pub const SWEEP: RangeInclusive<f32> = 0.01..=1.0;
/// `taper`'s range.
pub const TAPER: RangeInclusive<f32> = -1.0..=1.0;

impl Surface {
    /// Its numbers clamped into their ranges (a non-finite one is its default's).
    pub fn clamped(&self) -> Surface {
        let d = Surface::default();
        let f = |v: f32, r: &RangeInclusive<f32>, dv: f32| {
            if v.is_finite() {
                v.clamp(*r.start(), *r.end())
            } else {
                dv
            }
        };
        Surface {
            segments: self.segments.clamp(*SEGMENTS.start(), *SEGMENTS.end()),
            rings: self.rings.clamp(*RINGS.start(), *RINGS.end()),
            inner: f(self.inner, &INNER, d.inner),
            sweep: f(self.sweep, &SWEEP, d.sweep),
            taper: f(self.taper, &TAPER, d.taper),
        }
    }

    /// The problems of its numbers (each outside its range), with `path` before each field.
    pub fn problems(&self, path: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if !SEGMENTS.contains(&self.segments) {
            out.push((format!("{path}.segments"), "is not in 3..=256".into()));
        }
        if !RINGS.contains(&self.rings) {
            out.push((format!("{path}.rings"), "is not in 1..=64".into()));
        }
        for (name, v, r) in [
            ("inner", self.inner, &INNER),
            ("sweep", self.sweep, &SWEEP),
            ("taper", self.taper, &TAPER),
        ] {
            if !r.contains(&v) {
                out.push((
                    format!("{path}.{name}"),
                    format!("is not in {}..={}", r.start(), r.end()),
                ));
            }
        }
        out
    }
}

/// A surface's vertices and triangles (SFX-324).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurfaceMesh {
    pub positions: Vec<Vec3>,
    /// Unit normals, one per position.
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    /// Three per triangle.
    pub indices: Vec<u32>,
}

/// Whether a surface's `u` goes once around and meets itself, so a pattern can join across that
/// seam (SFX-319): a ring, tube, dome, globe or torus of a whole sweep (a disc's uv is the point
/// seen from above, and a part sweep has two free edges).
pub fn wraps(shape: MeshShape, surface: &Surface) -> bool {
    matches!(
        shape,
        MeshShape::Ring | MeshShape::Tube | MeshShape::Dome | MeshShape::Globe | MeshShape::Torus
    ) && surface.clamped().sweep >= 1.0
}

/// Whether `shape` is one of the surfaces [`build`] makes.
pub fn is_surface(shape: MeshShape) -> bool {
    matches!(
        shape,
        MeshShape::Disc
            | MeshShape::Ring
            | MeshShape::Tube
            | MeshShape::Dome
            | MeshShape::Globe
            | MeshShape::Torus
    )
}

/// How far a surface's vertices lie from its origin at most (SFX-324): ½ for every shape but
/// the tube, `√(r² + ¼)` for it with `r` its wider end's radius; `None` for the other shapes.
pub fn extent(shape: MeshShape, surface: &Surface) -> Option<f32> {
    let s = surface.clamped();
    match shape {
        MeshShape::Tube => {
            let r = 0.5 * (1.0 - s.taper).max(1.0);
            Some((r * r + 0.25).sqrt())
        }
        _ if is_surface(shape) => Some(0.5),
        _ => None,
    }
}

/// The direction around `+Y` at the angle `θ`: `(cos θ, 0, sin θ)`.
fn around(theta: f32) -> Vec3 {
    Vec3::new(theta.cos(), 0.0, theta.sin())
}

/// The grid point `(u, v)` of `shape`: its position, normal and UV.
fn point(shape: MeshShape, s: &Surface, u: f32, v: f32) -> (Vec3, Vec3, Vec2) {
    let d = around(TAU * s.sweep * (u - 0.5));
    match shape {
        // Flat, facing +Y: radius ½·v; the UV the point seen from above (so the polar
        // coordinates of the stack are its angle and radius).
        MeshShape::Disc => {
            let p = d * 0.5 * v;
            (p, Vec3::Y, Vec2::new(0.5 + p.x, 0.5 + p.z))
        }
        // Flat, facing +Y, from the inner radius out; u around, v across.
        MeshShape::Ring => {
            let r = 0.5 * (s.inner + (1.0 - s.inner) * v);
            (d * r, Vec3::Y, Vec2::new(u, v))
        }
        // Open, from y = −½ (radius ½) to y = ½ (radius ½·(1 − taper)); u around, v up.
        MeshShape::Tube => {
            let r = 0.5 * (1.0 - s.taper * v);
            let p = d * r + Vec3::Y * (v - 0.5);
            let n = (d + Vec3::Y * (0.5 * s.taper)).normalize();
            (p, n, Vec2::new(u, v))
        }
        // The upper half of a sphere of radius ½, its rim at y = 0; v from the rim to the top.
        MeshShape::Dome => {
            let phi = 0.5 * PI * v;
            // The top is one point exactly (so its triangles are left out, not slivers).
            let n = if v >= 1.0 {
                Vec3::Y
            } else {
                d * phi.cos() + Vec3::Y * phi.sin()
            };
            (n * 0.5, n, Vec2::new(u, v))
        }
        // A sphere of radius ½; v from the bottom to the top.
        MeshShape::Globe => {
            let phi = PI * (v - 0.5);
            // Each pole is one point exactly.
            let n = if v <= 0.0 {
                Vec3::NEG_Y
            } else if v >= 1.0 {
                Vec3::Y
            } else {
                d * phi.cos() + Vec3::Y * phi.sin()
            };
            (n * 0.5, n, Vec2::new(u, v))
        }
        // Its outer edge at radius ½, its hole ½·inner; v around the tube from its outside.
        MeshShape::Torus => {
            let big = 0.25 * (1.0 + s.inner);
            let small = 0.25 * (1.0 - s.inner);
            let psi = TAU * v;
            let n = d * psi.cos() + Vec3::Y * psi.sin();
            (d * big + n * small, n, Vec2::new(u, v))
        }
        _ => (Vec3::ZERO, Vec3::Y, Vec2::ZERO),
    }
}

/// The mesh of a surface `shape` with the numbers `surface` (clamped into their ranges), pure;
/// `None` for the other shapes (SFX-324).
pub fn build(shape: MeshShape, surface: &Surface) -> Option<SurfaceMesh> {
    if !is_surface(shape) {
        return None;
    }
    let s = surface.clamped();
    let (cols, rows) = (s.segments, s.rings);
    let mut m = SurfaceMesh::default();
    for j in 0..=rows {
        for i in 0..=cols {
            let (p, n, uv) = point(shape, &s, i as f32 / cols as f32, j as f32 / rows as f32);
            m.positions.push(p);
            m.normals.push(n);
            m.uvs.push(uv);
        }
    }
    let at = |i: u32, j: u32| j * (cols + 1) + i;
    for j in 0..rows {
        for i in 0..cols {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            for t in [[a, b, c], [a, c, d]] {
                push_triangle(&mut m, t);
            }
        }
    }
    Some(m)
}

/// Adds the triangle `t`, wound counter-clockwise seen from the side its vertices' normals
/// point to; one of no area (two of its corners the same point, where a row closes to a
/// centre, a pole or a cone's tip) is left out, however small the others are.
fn push_triangle(m: &mut SurfaceMesh, t: [u32; 3]) {
    let [p0, p1, p2] = t.map(|k| m.positions[k as usize]);
    let face = (p1 - p0).cross(p2 - p0);
    if p0 == p1 || p1 == p2 || p0 == p2 || face == Vec3::ZERO {
        return;
    }
    let n: Vec3 = t.iter().map(|&k| m.normals[k as usize]).sum();
    if face.dot(n) >= 0.0 {
        m.indices.extend_from_slice(&t);
    } else {
        m.indices.extend_from_slice(&[t[0], t[2], t[1]]);
    }
}

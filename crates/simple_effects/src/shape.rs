//! Emitter shapes (spec `simple_effects.md` SFX-016, SFX-086..SFX-090): where an emitter's
//! particles start, in the emitter's local space, and which way they head.
//!
//! The local `-Z` (Bevy's forward) is an emitter's axis: a cone opens around it, a disc lies
//! across it. Every shape draws from the emitter's generator in a fixed order (SFX-012), so the
//! same seed gives the same particles; the old shapes (point, sphere, cone with their SE0
//! fields) draw exactly as before.

use crate::rng::Rng;
use glam::Vec3;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// How a shape draws its radii and angles (SFX-087).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Sampling {
    /// Uniform in what the shape covers: a ball's or shell's volume, a cone's solid angle, a
    /// sphere's directions.
    #[default]
    Uniform,
    /// Radii, distances and angles drawn linearly between their bounds (denser toward the
    /// centre and the axis), and a sphere's directions from a point uniform in a cube,
    /// normalised (denser toward the cube's corners). Older particle engines draw this way
    /// (alchemy's sphere, cone and cube emitters).
    Linear,
}

impl Sampling {
    pub fn is_uniform(&self) -> bool {
        *self == Sampling::Uniform
    }
}

/// Which way the particles of a box, disc, line or mesh head (SFX-088).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub enum Aim {
    /// In a cone around the local `-Z`: a polar angle between `min_angle` and `max_angle`
    /// radians (`0, 0` straight along `-Z`, `0, π` any direction), uniform over the solid
    /// angle or (`Linear`) in the angle, the azimuth uniform.
    Cone {
        min_angle: f32,
        max_angle: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Sampling::is_uniform")
        )]
        sampling: Sampling,
    },
    /// Away from the shape: along the surface's normal (a box's surface, a mesh), from the
    /// centre (inside a box) or from the axis (a disc, a line); a random direction where that is
    /// undefined (the centre itself).
    Outward,
}

impl Default for Aim {
    /// Straight along `-Z`.
    fn default() -> Self {
        Aim::Cone {
            min_angle: 0.0,
            max_angle: 0.0,
            sampling: Sampling::Uniform,
        }
    }
}

impl Aim {
    /// Any direction (a cone of `0..π`).
    pub const ANY: Aim = Aim::Cone {
        min_angle: 0.0,
        max_angle: PI,
        sampling: Sampling::Uniform,
    };

    #[cfg(feature = "serde")]
    fn is_default(&self) -> bool {
        *self == Aim::default()
    }
}

/// A triangle list to emit from, sampled by area (SFX-089): the triangles as data, and the
/// running sum of their areas. Clones share it.
#[derive(Debug, Clone, Default)]
pub struct MeshSurface {
    triangles: Arc<Vec<[Vec3; 3]>>,
    /// `cdf[i]`: the areas of triangles `0..=i` summed.
    cdf: Arc<Vec<f32>>,
}

impl PartialEq for MeshSurface {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.triangles, &other.triangles) || self.triangles == other.triangles
    }
}

impl MeshSurface {
    /// The surface of `triangles` (corner order gives the normal, `(b - a) × (c - a)`).
    pub fn new(triangles: Vec<[Vec3; 3]>) -> Self {
        let mut sum = 0.0f32;
        let cdf = triangles
            .iter()
            .map(|t| {
                let a = area(t);
                sum += if a.is_finite() { a } else { 0.0 };
                sum
            })
            .collect();
        MeshSurface {
            triangles: Arc::new(triangles),
            cdf: Arc::new(cdf),
        }
    }

    /// A unit octahedron (eight triangles): the surface a new mesh shape starts with.
    pub fn octahedron() -> Self {
        let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
        let mut tris = Vec::new();
        for sx in [1.0f32, -1.0] {
            for sy in [1.0f32, -1.0] {
                for sz in [1.0f32, -1.0] {
                    let (a, b, c) = (x * sx, y * sy, z * sz);
                    // Outward normals: flip the winding on an odd number of negative axes.
                    if sx * sy * sz > 0.0 {
                        tris.push([a, b, c]);
                    } else {
                        tris.push([a, c, b]);
                    }
                }
            }
        }
        MeshSurface::new(tris)
    }

    pub fn triangles(&self) -> &[[Vec3; 3]] {
        &self.triangles
    }

    /// Whether it has no triangle of any area.
    pub fn is_empty(&self) -> bool {
        self.area() <= 0.0
    }

    /// The triangles' summed area.
    pub fn area(&self) -> f32 {
        self.cdf.last().copied().unwrap_or(0.0)
    }

    /// A point uniform by area and its triangle's unit normal (one draw for the triangle, two
    /// for the point); the origin and `-Z` without area.
    pub fn sample(&self, rng: &mut Rng) -> (Vec3, Vec3) {
        let total = self.area();
        let pick = rng.next_f32() * total;
        let (u1, u2) = (rng.next_f32(), rng.next_f32());
        if total <= 0.0 {
            return (Vec3::ZERO, Vec3::NEG_Z);
        }
        let i = self
            .cdf
            .partition_point(|c| *c <= pick)
            .min(self.triangles.len() - 1);
        let [a, b, c] = self.triangles[i];
        let r = u1.sqrt();
        let p = a * (1.0 - r) + b * (r * (1.0 - u2)) + c * (r * u2);
        (p, (b - a).cross(c - a).normalize_or(Vec3::NEG_Z))
    }
}

fn area(t: &[Vec3; 3]) -> f32 {
    0.5 * (t[1] - t[0]).cross(t[2] - t[0]).length()
}

#[cfg(feature = "serde")]
impl serde::Serialize for MeshSurface {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.triangles.serialize(s)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for MeshSurface {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(MeshSurface::new(Vec::<[Vec3; 3]>::deserialize(d)?))
    }
}

/// Where an emitter's particles start (in the emitter's local space) and their direction
/// (SFX-016, SFX-086..SFX-089).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub enum Shape {
    /// At the origin, in a direction uniform on the sphere.
    Point,
    /// In the shell between `inner_radius` and `radius` (on its outer surface when `surface`),
    /// moving radially outward (a particle at the centre: a random direction).
    Sphere {
        radius: f32,
        surface: bool,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "crate::prop::is_zero")
        )]
        inner_radius: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Sampling::is_uniform")
        )]
        sampling: Sampling,
    },
    /// From a disc of `radius` around the origin in the local XY plane, in a direction within
    /// `inner_angle..half_angle` radians of the local `-Z`, then `min_distance..max_distance`
    /// along that direction (a shell sector of a sphere when the disc is a point).
    Cone {
        half_angle: f32,
        radius: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "crate::prop::is_zero")
        )]
        inner_angle: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "crate::prop::is_zero")
        )]
        min_distance: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "crate::prop::is_zero")
        )]
        max_distance: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Sampling::is_uniform")
        )]
        sampling: Sampling,
    },
    /// In a box of `half_extents` around the origin (on its six faces, by area, when
    /// `surface`), heading by `aim`.
    Box {
        half_extents: Vec3,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "crate::prop::is_default")
        )]
        surface: bool,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Aim::is_default")
        )]
        aim: Aim,
    },
    /// On a disc (or ring) in the local XY plane between `inner_radius` and `radius`, uniform
    /// by area (a circle when they are equal), heading by `aim`.
    Disc {
        radius: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "crate::prop::is_zero")
        )]
        inner_radius: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Aim::is_default")
        )]
        aim: Aim,
    },
    /// On the segment from `start` to `end`, uniform along it, heading by `aim`.
    Line {
        start: Vec3,
        end: Vec3,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Aim::is_default")
        )]
        aim: Aim,
    },
    /// On a triangle list, uniform by area (SFX-089), heading by `aim`. `mesh` names a mesh
    /// asset the adapter fills `surface` from (empty: `surface` as given).
    Mesh {
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "String::is_empty")
        )]
        mesh: String,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "skip_surface")
        )]
        surface: MeshSurface,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Aim::is_default")
        )]
        aim: Aim,
    },
}

/// A mesh shape's triangles are left out of a file when they are empty.
#[cfg(feature = "serde")]
fn skip_surface(s: &MeshSurface) -> bool {
    s.triangles().is_empty()
}

impl Shape {
    /// A sphere of `radius`, filled or on its surface (uniform sampling).
    pub fn sphere(radius: f32, surface: bool) -> Self {
        Shape::Sphere {
            radius,
            surface,
            inner_radius: 0.0,
            sampling: Sampling::Uniform,
        }
    }

    /// A cone of `half_angle` from a disc of `radius` (uniform sampling).
    pub fn cone(half_angle: f32, radius: f32) -> Self {
        Shape::Cone {
            half_angle,
            radius,
            inner_angle: 0.0,
            min_distance: 0.0,
            max_distance: 0.0,
            sampling: Sampling::Uniform,
        }
    }

    /// The radius of the area particles start from, for lights shaped like the emitter: a
    /// sphere's, a cone's or a disc's radius; `0` otherwise.
    pub fn radius(&self) -> f32 {
        match self {
            Shape::Sphere { radius, .. }
            | Shape::Cone { radius, .. }
            | Shape::Disc { radius, .. } => radius.max(0.0),
            _ => 0.0,
        }
    }

    /// A start point and unit direction, drawing from `rng` in a fixed order (SFX-012).
    pub fn sample(&self, rng: &mut Rng) -> (Vec3, Vec3) {
        match self {
            Shape::Point => (Vec3::ZERO, rng.unit_vector()),
            Shape::Sphere {
                radius,
                surface,
                inner_radius,
                sampling,
            } => {
                let dir = match sampling {
                    Sampling::Uniform => rng.unit_vector(),
                    Sampling::Linear => {
                        let c = Vec3::new(rng.signed(), rng.signed(), rng.signed());
                        c.try_normalize().unwrap_or(Vec3::NEG_Z)
                    }
                };
                let r = if *surface {
                    *radius
                } else {
                    let u = rng.next_f32();
                    match sampling {
                        Sampling::Uniform => {
                            let k = if *radius > 0.0 {
                                (inner_radius / radius).clamp(0.0, 1.0).powi(3)
                            } else {
                                0.0
                            };
                            radius * (k + (1.0 - k) * u).cbrt()
                        }
                        Sampling::Linear => inner_radius + (radius - inner_radius) * u,
                    }
                };
                (dir * r, dir)
            }
            Shape::Cone {
                half_angle,
                radius,
                inner_angle,
                min_distance,
                max_distance,
                sampling,
            } => {
                let p = rng.unit_disc() * *radius;
                let dir = cone_direction(rng, *inner_angle, *half_angle, *sampling);
                // Without start distances the disc point as is (SE0's cone bit for bit: adding
                // `dir · 0` would turn a `-0.0` into `+0.0`).
                if *max_distance > 0.0 || *min_distance > 0.0 {
                    let u = rng.next_f32();
                    let d = shell_radius(*min_distance, *max_distance, u, *sampling);
                    (p + dir * d, dir)
                } else {
                    (p, dir)
                }
            }
            Shape::Box {
                half_extents,
                surface,
                aim,
            } => {
                let h = half_extents.abs();
                let (p, normal) = if *surface {
                    box_surface(rng, h)
                } else {
                    let p = Vec3::new(rng.signed(), rng.signed(), rng.signed()) * h;
                    (p, p.try_normalize().unwrap_or(Vec3::ZERO))
                };
                (p, aim_direction(rng, aim, normal))
            }
            Shape::Disc {
                radius,
                inner_radius,
                aim,
            } => {
                let k = if *radius > 0.0 {
                    (inner_radius / radius).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let r = (k * k + (1.0 - k * k) * rng.next_f32()).sqrt();
                let a = TAU * rng.next_f32();
                let radial = Vec3::new(a.cos(), a.sin(), 0.0);
                (radial * (r * radius), aim_direction(rng, aim, radial))
            }
            Shape::Line { start, end, aim } => {
                let t = rng.next_f32();
                let p = start.lerp(*end, t);
                let a = TAU * rng.next_f32();
                let axis = (*end - *start).try_normalize().unwrap_or(Vec3::NEG_Z);
                let (u, v) = axis.any_orthonormal_pair();
                (p, aim_direction(rng, aim, u * a.cos() + v * a.sin()))
            }
            Shape::Mesh { surface, aim, .. } => {
                let (p, normal) = surface.sample(rng);
                (p, aim_direction(rng, aim, normal))
            }
        }
    }
}

/// A unit direction within `min..max` radians of `-Z` (SFX-086): uniform over the solid angle
/// (`cos θ` linear) or in the angle (`Linear`), the azimuth uniform. One draw for the angle,
/// one for the azimuth.
pub fn cone_direction(rng: &mut Rng, min: f32, max: f32, sampling: Sampling) -> Vec3 {
    let (lo, hi) = (min.clamp(0.0, PI), max.clamp(0.0, PI));
    let u = rng.next_f32();
    let cos_t = match sampling {
        Sampling::Uniform => {
            let (c0, c1) = (lo.cos(), hi.cos());
            c0 - u * (c0 - c1)
        }
        Sampling::Linear => (lo + (hi - lo) * u).cos(),
    };
    let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
    let phi = TAU * rng.next_f32();
    Vec3::new(sin_t * phi.cos(), sin_t * phi.sin(), -cos_t)
}

/// A radius between `a` and `b` for the draw `u`: uniform in the shell's volume or linear.
fn shell_radius(a: f32, b: f32, u: f32, sampling: Sampling) -> f32 {
    match sampling {
        Sampling::Uniform => {
            let (a3, b3) = (a.max(0.0).powi(3), b.max(0.0).powi(3));
            (a3 + (b3 - a3) * u).cbrt()
        }
        Sampling::Linear => a + (b - a) * u,
    }
}

/// A point on a box's faces, by area, and the face's normal: one draw for the face, two for
/// the point.
fn box_surface(rng: &mut Rng, h: Vec3) -> (Vec3, Vec3) {
    let areas = [h.y * h.z, h.x * h.z, h.x * h.y];
    let total = areas[0] + areas[1] + areas[2];
    let pick = rng.next_f32() * 2.0 * total;
    let (s, t) = (rng.signed(), rng.signed());
    if total <= 0.0 {
        return (Vec3::ZERO, Vec3::ZERO);
    }
    // Faces in the order +X, -X, +Y, -Y, +Z, -Z, each pair's area twice.
    let mut acc = 0.0;
    for (axis, a) in areas.iter().enumerate() {
        for sign in [1.0f32, -1.0] {
            acc += a;
            if pick < acc || (axis == 2 && sign < 0.0) {
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let mut p = Vec3::ZERO;
                p[axis] = sign * h[axis];
                p[u] = s * h[u];
                p[v] = t * h[v];
                let mut n = Vec3::ZERO;
                n[axis] = sign;
                return (p, n);
            }
        }
    }
    unreachable!()
}

/// The direction by `aim`, `outward` the shape's own outward vector (zero where it has none).
fn aim_direction(rng: &mut Rng, aim: &Aim, outward: Vec3) -> Vec3 {
    match *aim {
        Aim::Cone {
            min_angle,
            max_angle,
            sampling,
        } => cone_direction(rng, min_angle, max_angle, sampling),
        Aim::Outward => outward.try_normalize().unwrap_or_else(|| rng.unit_vector()),
    }
}

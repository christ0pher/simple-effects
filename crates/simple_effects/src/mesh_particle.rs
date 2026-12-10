//! Mesh particles (spec `docs/spec.md` SFX-193, SFX-194): an emitter whose appearance has a
//! [`ParticleMesh`] draws each particle as a copy of a small 3D mesh, placed at the particle,
//! scaled by its size and turned by its rotation ([`mesh_rotation`], [`mesh_vertex`]). The
//! adapter's vertex shader mirrors these functions.

use crate::batch::ParticleRow;
use crate::emitter::{Facing, unit_or_up};
use crate::rng::hash_u32;
use glam::{Quat, Vec3};
use std::f32::consts::TAU;

/// The mesh each particle of an emitter draws (SFX-193). Every field may be left out of a file.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct ParticleMesh {
    /// The shape: a built-in one, or the mesh asset at `path`.
    pub shape: MeshShape,
    /// The asset path of an `Asset` shape's mesh (e.g. `models/rock.glb#Mesh0/Primitive0`);
    /// empty (the default, left out of files) for none.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "String::is_empty"))]
    pub path: String,
    /// The mesh's scale on its own axes, times the particle's size.
    pub scale: Vec3,
    /// How each particle's mesh is turned.
    pub orient: MeshOrient,
    /// The surface's perceptual roughness, `0` mirror-like to `1` fully rough.
    pub roughness: f32,
    /// How metallic the surface is, `0` to `1`.
    pub metallic: f32,
    /// The light the surface gives off: the particle's colour times this.
    pub emissive: f32,
    /// Opaque (the default): the mesh writes depth and the colour's alpha is ignored; off, it
    /// blends as the emitter's `blend`.
    pub opaque: bool,
    /// How much each particle's mesh is stretched or squashed on each of its axes, `0..1`
    /// ([`mesh_variation`], SFX-197); `0` (the default, left out of files) none.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub scale_jitter: f32,
    /// How much each particle's colour is darkened or lightened, `0..1` (SFX-197); `0` (the
    /// default, left out of files) none.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub shade_jitter: f32,
    /// A procedural rock surface (SFX-198); `None` (the default, left out of files) plain.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub rock: Option<RockSurface>,
    /// Vertices moved along their normals by a scrolling noise (SFX-332); `None` (the
    /// default, left out of files) none.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub displace: Option<Displace>,
    /// Drawn as a raymarched ball of noise density instead of its surface (SFX-336); `None`
    /// (the default, left out of files) a surface. Only a mesh with a shade stack draws it.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub volume: Option<crate::volume::Volume>,
    /// The numbers of a surface shape (`Disc` … `Torus`, SFX-324); left out of files when they
    /// are the defaults.
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "crate::mesh_particle::is_default_surface")
    )]
    pub surface: crate::surface::Surface,
}

/// Whether `s` is the default surface (it is then left out of files).
pub fn is_default_surface(s: &crate::surface::Surface) -> bool {
    *s == crate::surface::Surface::default()
}

/// A procedural rock surface (SFX-198): noise in the mesh's own frame mottles its colour and
/// bumps its normals. Every field may be left out of a file.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct RockSurface {
    /// The noise's features per unit of the mesh (a unit cube is 1 across): larger, finer grain.
    pub scale: f32,
    /// How much the noise darkens and lightens the colour, `0..1`.
    pub contrast: f32,
    /// How much the noise bumps the surface's normals, `0..1`.
    pub bumps: f32,
}

impl Default for RockSurface {
    fn default() -> Self {
        RockSurface {
            scale: 3.0,
            contrast: 0.6,
            bumps: 0.5,
        }
    }
}

/// The rock surface's noise seed (SFX-198).
pub const ROCK_SEED: u32 = 0x524f_434b;

/// A mesh's vertices moved along their normals by noise at their place in the mesh's own frame,
/// scrolling over the particle's age (SFX-332): a boiling fireball from a globe, a wobbling orb,
/// a tornado's waist. Every field may be left out of a file.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Displace {
    /// How far a vertex moves at most at birth, in the mesh's own units (after its scale, times
    /// the particle's size): outward where the noise is positive, inward where it is negative.
    pub amount: f32,
    /// The amount at the end of the life as a share of `amount`, linear over the life: `1`
    /// (the default) steady, `0` settling to none, `2` boiling up to twice.
    pub end: f32,
    /// The noise's features per unit of the mesh (a globe is 1 across): larger, finer.
    pub scale: f32,
    /// The octaves of noise, `1..=4`, each twice as fine and half as strong as the last.
    pub octaves: u32,
    /// How fast the pattern scrolls through the mesh, in noise units a second: `+Y` rises.
    pub pan: Vec3,
    /// Each particle its own pattern (from its seed); off, all alike.
    pub seeded: bool,
}

impl Default for Displace {
    fn default() -> Self {
        Displace {
            amount: 0.15,
            end: 1.0,
            scale: 3.0,
            octaves: 2,
            pan: Vec3::new(0.0, 0.6, 0.0),
            seeded: true,
        }
    }
}

impl Displace {
    /// How far a vertex can move, per unit of a particle's size (SFX-332).
    pub fn reach(&self) -> f32 {
        let (a, e) = (self.amount, self.end);
        if a.is_finite() && e.is_finite() {
            a.abs() * e.abs().max(1.0)
        } else {
            0.0
        }
    }
}

/// The displacement's noise seed (SFX-332).
pub const DISPLACE_SEED: u32 = 0x4449_5350;

/// Where a particle's displacement pattern starts (SFX-332): three hashes of its seed in
/// `[0, 64)`, other than the rock's.
pub fn displace_offset(seed: u32) -> Vec3 {
    let h0 = hash_u32(seed ^ 0x7f4a_7c15);
    let h1 = hash_u32(h0);
    let h2 = hash_u32(h1);
    Vec3::new(unit(h0), unit(h1), unit(h2)) * 64.0
}

/// A point `local` of a particle's mesh (after its scale and variation, before its rotation and
/// size) with the unit `normal` there, moved along the normal by the displacement's noise at
/// the particle's `age` (seconds), `age_norm` and `seed`, and the moved surface's normal
/// (SFX-332, pure).
pub fn displace(
    d: &Displace,
    local: Vec3,
    normal: Vec3,
    age: f32,
    age_norm: f32,
    seed: u32,
) -> (Vec3, Vec3) {
    let a = d.amount * (1.0 + (d.end - 1.0) * age_norm);
    if a == 0.0 || !a.is_finite() {
        return (local, normal);
    }
    let offset = if d.seeded {
        displace_offset(seed)
    } else {
        Vec3::ZERO
    };
    // The pattern moves along `pan`: what was at `local` at birth is at `local + pan·age/scale`.
    let q = local * d.scale - d.pan * age + offset;
    let (mut f, mut g, mut weights) = (0.0, Vec3::ZERO, 0.0);
    let (mut freq, mut weight) = (1.0_f32, 1.0_f32);
    for _ in 0..d.octaves.clamp(1, 4) {
        let (n, gn) = crate::noise::gradient_noise(q * freq, DISPLACE_SEED);
        f += weight * n;
        g += gn * (weight * freq);
        weights += weight;
        freq *= 2.0;
        weight *= 0.5;
    }
    let mut f = f / weights;
    let mut g = g * (d.scale / weights);
    if f.abs() >= 1.0 {
        f = f.clamp(-1.0, 1.0);
        g = Vec3::ZERO;
    }
    let moved = local + normal * (a * f);
    let tangential = g - normal * g.dot(normal);
    (moved, (normal - a * tangential).normalize_or_zero())
}

impl Default for ParticleMesh {
    fn default() -> Self {
        ParticleMesh {
            shape: MeshShape::Cube,
            path: String::new(),
            scale: Vec3::ONE,
            orient: MeshOrient::Tumble,
            roughness: 0.6,
            metallic: 0.0,
            emissive: 0.0,
            opaque: true,
            scale_jitter: 0.0,
            shade_jitter: 0.0,
            rock: None,
            displace: None,
            volume: None,
            surface: crate::surface::Surface::default(),
        }
    }
}

impl ParticleMesh {
    /// How far its vertices reach per unit of a particle's size (SFX-194, SFX-197, SFX-332):
    /// the shape's extent times its largest scale times `1 + scale_jitter`, plus how far the
    /// displacement moves a vertex; `None` for an asset.
    pub fn reach(&self) -> Option<f32> {
        let moved = self.displace.map_or(0.0, |d| d.reach());
        crate::surface::extent(self.shape, &self.surface)
            .or(self.shape.extent())
            .map(|e| {
                e * self.scale.abs().max_element() * (1.0 + self.scale_jitter.clamp(0.0, 1.0))
                    + moved
            })
    }
}

/// A mesh particle's shape (SFX-193).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MeshShape {
    /// A cube of side 1.
    #[default]
    Cube,
    /// A sphere of diameter 1.
    Sphere,
    /// A tetrahedron whose corners are alternate corners of the unit cube.
    Tetrahedron,
    /// A double pyramid, 1 long on its `+Y` axis and 0.3 across.
    Shard,
    /// The mesh asset at the [`ParticleMesh::path`].
    Asset,
    /// A flat disc of diameter 1 facing `+Y`, its UV the point seen from above (SFX-324).
    Disc,
    /// A flat ring facing `+Y`, 1 across, its hole `surface.inner` of that; UV around, across.
    Ring,
    /// An open tube 1 high and 1 across, narrowing by `surface.taper` (a cone at 1); UV around,
    /// up.
    Tube,
    /// The upper half of a sphere of diameter 1, its rim at its origin; UV around, up.
    Dome,
    /// A sphere of diameter 1 with UVs around and up (latitude and longitude).
    Globe,
    /// A torus 1 across, its hole `surface.inner` of that; UV around, around the tube.
    Torus,
}

/// The shapes' names in the parameter tree, in [`MeshShape`]'s order.
pub const MESH_SHAPES: &[&str] = &[
    "cube",
    "sphere",
    "tetrahedron",
    "shard",
    "asset",
    "disc",
    "ring",
    "tube",
    "dome",
    "globe",
    "torus",
];

/// The shapes in [`MESH_SHAPES`]' order.
pub const MESH_SHAPE_LIST: [MeshShape; 11] = [
    MeshShape::Cube,
    MeshShape::Sphere,
    MeshShape::Tetrahedron,
    MeshShape::Shard,
    MeshShape::Asset,
    MeshShape::Disc,
    MeshShape::Ring,
    MeshShape::Tube,
    MeshShape::Dome,
    MeshShape::Globe,
    MeshShape::Torus,
];

/// The shard's half width across its long axis.
pub const SHARD_HALF_WIDTH: f32 = 0.15;

impl MeshShape {
    /// How far a built-in shape's vertices lie from its origin at most (SFX-194); `None` for
    /// an asset (not known to the core).
    pub fn extent(self) -> Option<f32> {
        match self {
            MeshShape::Cube | MeshShape::Tetrahedron => Some(0.75f32.sqrt()),
            MeshShape::Sphere | MeshShape::Shard => Some(0.5),
            // SFX-324: the tube's widest (a funnel of taper −1).
            MeshShape::Tube => Some(1.25f32.sqrt()),
            MeshShape::Disc
            | MeshShape::Ring
            | MeshShape::Dome
            | MeshShape::Globe
            | MeshShape::Torus => Some(0.5),
            MeshShape::Asset => None,
        }
    }

    /// Its index in [`MESH_SHAPES`].
    pub fn index(self) -> usize {
        MESH_SHAPE_LIST.iter().position(|s| *s == self).unwrap_or(0)
    }
}

/// How a mesh particle is turned (SFX-194).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MeshOrient {
    /// About its own random axis (from its seed) by its rotation: tumbling debris.
    #[default]
    Tumble,
    /// Its `+Y` along its velocity with its `+X` kept level ([`velocity_frame`]), turned by its
    /// rotation about it.
    Velocity,
    /// Turned by its rotation about the world's `+Y`.
    Upright,
    /// Its `+Y` toward the camera, turned by its rotation about it (SFX-325): a disc or a ring
    /// that always faces the viewer.
    Camera,
}

/// The orientations' names in the parameter tree, in [`MeshOrient`]'s order.
pub const MESH_ORIENTS: &[&str] = &["tumble", "velocity", "upright", "camera"];

/// The orientations in [`MESH_ORIENTS`]' order.
pub const MESH_ORIENT_LIST: [MeshOrient; 4] = [
    MeshOrient::Tumble,
    MeshOrient::Velocity,
    MeshOrient::Upright,
    MeshOrient::Camera,
];

/// `(h >> 8) / 2²⁴`: a hash in `[0, 1)`.
fn unit(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

/// A particle's own tumbling axis from its seed (SFX-194), uniform on the sphere.
pub fn tumble_axis(seed: u32) -> Vec3 {
    let h1 = hash_u32(seed);
    let h2 = hash_u32(h1);
    let z = 1.0 - 2.0 * unit(h1);
    let phi = TAU * unit(h2);
    let r = (1.0 - z * z).max(0.0).sqrt();
    Vec3::new(r * phi.cos(), r * phi.sin(), z)
}

/// The turn of `+Y` onto the unit direction `d` that keeps `+X` level (SFX-194):
/// `turn(+Y, ψ) · turn(+X, acos d.y)` with `ψ = atan2(d.x, d.z)`, `0` for a vertical `d`. It
/// turns with `d` about the vertical: a mesh aimed along an effect's axis keeps its place about
/// that axis whichever way the effect faces.
pub fn velocity_frame(d: Vec3) -> Quat {
    let yaw = if d.x * d.x + d.z * d.z > 1e-12 {
        d.x.atan2(d.z)
    } else {
        0.0
    };
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(d.y.clamp(-1.0, 1.0).acos())
}

/// A mesh particle's rotation (SFX-194, pure); a `Camera` one as if the camera were straight
/// above it ([`mesh_rotation_seen`] knows where it is).
pub fn mesh_rotation(orient: MeshOrient, rotation: f32, velocity: Vec3, seed: u32) -> Quat {
    mesh_rotation_seen(orient, rotation, velocity, seed, Vec3::Y)
}

/// A mesh particle's rotation seen from a camera in the direction `to_eye` (SFX-194, SFX-325,
/// pure): `Camera` turns `+Y` onto `to_eye`'s direction (`+Y` for a tiny one) after turning by
/// `rotation` about `+Y`; the others as [`mesh_rotation`].
pub fn mesh_rotation_seen(
    orient: MeshOrient,
    rotation: f32,
    velocity: Vec3,
    seed: u32,
    to_eye: Vec3,
) -> Quat {
    match orient {
        MeshOrient::Camera => {
            Quat::from_rotation_arc(Vec3::Y, unit_or_up(to_eye))
                * Quat::from_axis_angle(Vec3::Y, rotation)
        }
        MeshOrient::Upright => Quat::from_axis_angle(Vec3::Y, rotation),
        MeshOrient::Velocity => {
            velocity_frame(unit_or_up(velocity)) * Quat::from_axis_angle(Vec3::Y, rotation)
        }
        MeshOrient::Tumble => Quat::from_axis_angle(tumble_axis(seed), rotation),
    }
}

/// Where a vertex of `mesh` at `local` with `normal` lies for the particle `row`, and its
/// normal there (SFX-194, pure).
pub fn mesh_vertex(
    mesh: &ParticleMesh,
    row: &ParticleRow,
    local: Vec3,
    normal: Vec3,
) -> (Vec3, Vec3) {
    mesh_vertex_seen(mesh, row, local, normal, row.position + Vec3::Y)
}

/// [`mesh_vertex`] seen from a camera at `eye` (SFX-325, pure): a `Camera` mesh turns toward
/// it.
pub fn mesh_vertex_seen(
    mesh: &ParticleMesh,
    row: &ParticleRow,
    local: Vec3,
    normal: Vec3,
    eye: Vec3,
) -> (Vec3, Vec3) {
    let r = mesh_rotation_seen(
        mesh.orient,
        row.rotation,
        row.velocity,
        row.seed,
        eye - row.position,
    );
    // SFX-197: the particle's own proportions on top of the mesh's scale.
    let scale = mesh.scale * mesh_variation(mesh, row.seed).0;
    let (local, normal) = (local * scale, (normal / scale).normalize_or_zero());
    // SFX-332: moved along the normal by the displacement's noise.
    let (local, normal) = match &mesh.displace {
        Some(d) => displace(d, local, normal, row.age, row.age_norm, row.seed),
        None => (local, normal),
    };
    let p = row.position + r * local * row.size;
    let n = (r * normal).normalize_or_zero();
    (p, n)
}

/// A particle's own axis factors and shade (SFX-197, pure).
pub fn mesh_variation(mesh: &ParticleMesh, seed: u32) -> (Vec3, f32) {
    let h0 = hash_u32(seed ^ 0x6d2b_79f5);
    let h1 = hash_u32(h0);
    let h2 = hash_u32(h1);
    let h3 = hash_u32(h2);
    let (j, s) = (
        mesh.scale_jitter.clamp(0.0, 1.0),
        mesh.shade_jitter.clamp(0.0, 1.0),
    );
    let f = |h: u32| 1.0 + j * (2.0 * unit(h) - 1.0);
    (
        Vec3::new(f(h0), f(h1), f(h2)),
        1.0 + s * (2.0 * unit(h3) - 1.0),
    )
}

/// Where a particle's rock pattern starts (SFX-198): three hashes of its seed in `[0, 64)`.
pub fn rock_offset(seed: u32) -> Vec3 {
    let h0 = hash_u32(seed ^ 0x2545_f491);
    let h1 = hash_u32(h0);
    let h2 = hash_u32(h1);
    Vec3::new(unit(h0), unit(h1), unit(h2)) * 64.0
}

/// The rock surface's shade and bumped normal at a point `local` of a particle's mesh (after
/// its scale and variation, before its rotation and size) with the unit `normal` there
/// (SFX-198, pure).
pub fn rock_surface(rock: &RockSurface, local: Vec3, normal: Vec3, seed: u32) -> (f32, Vec3) {
    let q = local * rock.scale + rock_offset(seed);
    let (n1, g1) = crate::noise::gradient_noise(q, ROCK_SEED);
    let (n2, g2) = crate::noise::gradient_noise(q * 2.0, ROCK_SEED);
    let n = n1 + 0.5 * n2;
    // The gradient in q of n₁(q) + ½·n₂(2q).
    let g = g1 + g2;
    let shade = (1.0 + rock.contrast * n).clamp(0.1, 2.0);
    let tangential = g - normal * g.dot(normal);
    let bumped = (normal - rock.bumps * 0.5 * tangential).normalize_or_zero();
    (shade, bumped)
}

/// How far a particle's drawing reaches from its centre (SFX-173, SFX-194): a mesh's extent
/// times its largest scale times the size, or the quad's reach ([`crate::quad_reach`]); `None`
/// for an asset mesh (unbounded).
pub fn particle_reach(
    facing: Facing,
    mesh: Option<&ParticleMesh>,
    size: f32,
    speed: f32,
) -> Option<f32> {
    match mesh {
        None => Some(crate::emitter::quad_reach(facing, size, speed)),
        Some(m) => m.reach().map(|k| k * size.abs()),
    }
}

//! Fields that act on an emitter's live particles each update (spec `simple_effects.md`
//! SFX-010, SFX-091..SFX-094). Particles are not physics bodies: a field changes their
//! velocity; a plane bounces or removes them, a kill region removes them.
//!
//! World-space fields: `Gravity`, `LinearDrag`, `Air`, `Jitter` and `Noise` (whose pattern
//! stays in the world, so a moving emitter's smoke swirls through it). The others place their
//! centre, axis, plane or bounds in the effect's local space: they move and turn with the
//! effect; radii and extents are world units.
//!
//! The extension hook is [`Field::Custom`]: a plain `fn` pointer plus four parameters, so a
//! field stays `Clone`, `Send`, `Sync` and comparable, costs one indirect call per particle and
//! needs no allocation or `dyn` trait object. A function that only reads its arguments keeps the
//! instance deterministic.

use crate::curve::Curve;
use crate::prop::{Ctx, Prop};
use crate::rng::hash_u32;
use glam::{Affine3A, Vec3, Vec4};

/// What a custom field sees of one particle.
#[derive(Debug)]
pub struct FieldParticle<'a> {
    pub position: Vec3,
    pub velocity: &'a mut Vec3,
    /// Seconds since the particle was emitted (before this update's step).
    pub age: f32,
    pub lifetime: f32,
    pub seed: u32,
}

/// A user field: `apply(params, particle, dt)` changes the particle's velocity.
#[derive(Debug, Clone, Copy)]
pub struct CustomField {
    pub name: &'static str,
    pub params: Vec4,
    pub apply: fn(Vec4, &mut FieldParticle<'_>, f32),
}

/// Two custom fields are equal by name and parameters (function addresses are not comparable).
impl PartialEq for CustomField {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.params == other.params
    }
}

/// Where a field acts, in the effect's local space (SFX-094).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub enum Bounds {
    /// Everywhere.
    #[default]
    Everywhere,
    /// Within `radius` of `center`.
    Sphere { center: Vec3, radius: f32 },
    /// Within the box of `half_extents` around `center` (its axes the effect's).
    Box { center: Vec3, half_extents: Vec3 },
}

impl Bounds {
    /// Whether the local-space point `p` is inside.
    pub fn contains(&self, p: Vec3) -> bool {
        match *self {
            Bounds::Everywhere => true,
            Bounds::Sphere { center, radius } => p.distance_squared(center) <= radius * radius,
            Bounds::Box {
                center,
                half_extents,
            } => (p - center).abs().cmple(half_extents.abs()).all(),
        }
    }

    pub fn is_everywhere(&self) -> bool {
        *self == Bounds::Everywhere
    }
}

/// The default falloff of a radial or vortex field: full at the centre, none at its radius.
pub fn default_falloff() -> Curve<f32> {
    Curve::linear(&[(0.0, 1.0), (1.0, 0.0)])
}

/// A field on an emitter's particles, applied in the emitter's order (SFX-010).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub enum Field {
    /// A constant acceleration in world space (units/s²): `v += g·dt`.
    Gravity(Vec3),
    /// Linear drag with rate `k` (1/s): `v *= exp(-k·dt)`, exact for any `dt`.
    LinearDrag(f32),
    /// Air (SFX-091): the velocity approaches the world-space `wind` velocity,
    /// `v += (wind − v)·min(rate·dt, 1)` (with no wind: drag that stops a particle in about
    /// `1/rate` seconds).
    Air { wind: Vec3, rate: Prop<f32> },
    /// A radial attractor or repulsor (SFX-092) around `center`: positive `strength` pushes
    /// out, negative pulls in, scaled by `falloff` at the distance over `radius` (clamped to
    /// `1`, so beyond `radius` it acts at the falloff's end value). With `approach == 0` a
    /// force, `v += strength·falloff·dir·dt` (`dir` the unit vector from the centre); with
    /// `approach > 0` the velocity approaches `strength·falloff·(p − center)` at that rate,
    /// `v += (target − v)·min(approach·dt, 1)`.
    Radial {
        center: Vec3,
        strength: Prop<f32>,
        radius: f32,
        falloff: Curve<f32>,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "crate::prop::is_zero")
        )]
        approach: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Bounds::is_everywhere")
        )]
        bounds: Bounds,
    },
    /// A vortex (SFX-092) around the line through `center` along `axis`: a force of
    /// `strength` around the axis (positive: counter-clockwise seen from the axis's tip) and
    /// `pull` toward it, both scaled by `falloff` at the distance from the axis over `radius`
    /// (clamped to `1`).
    Vortex {
        center: Vec3,
        axis: Vec3,
        strength: Prop<f32>,
        #[cfg_attr(
            feature = "serde",
            serde(
                default = "crate::prop::zero_prop",
                skip_serializing_if = "crate::prop::is_zero_prop"
            )
        )]
        pull: Prop<f32>,
        radius: f32,
        falloff: Curve<f32>,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Bounds::is_everywhere")
        )]
        bounds: Bounds,
    },
    /// Turbulence from noise (SFX-093): a force of `strength` along the curl of a 3D
    /// gradient noise at the particle's world position times `frequency` (swirls about
    /// `1/frequency` units across), the pattern moving by `scroll` (noise units per second).
    /// Deterministic: the instance's seed and `seed` pick the pattern.
    Noise {
        strength: Prop<f32>,
        frequency: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "crate::prop::is_default")
        )]
        scroll: Vec3,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "crate::prop::is_default")
        )]
        seed: u32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Bounds::is_everywhere")
        )]
        bounds: Bounds,
    },
    /// Random jitter (SFX-093): each update the velocity approaches a random velocity, the
    /// direction of a point uniform in a cube times `strength` times a uniform `0..1`, at
    /// `rate`: `v += (target − v)·min(rate·dt, 1)`. Its numbers come from the particle's seed
    /// and age, so it is deterministic.
    Jitter {
        strength: Prop<f32>,
        rate: Prop<f32>,
    },
    /// A collision plane (SFX-094) through `point` facing `normal` (its front): a particle whose
    /// move ends behind it is removed (`kill`) or bounces at the crossing, its velocity's normal
    /// part reversed and times `restitution`, its tangential part times `1 − friction`; one
    /// already behind it is put on it. No particle stays behind it.
    Plane {
        point: Vec3,
        normal: Vec3,
        restitution: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "crate::prop::is_default")
        )]
        friction: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "crate::prop::is_default")
        )]
        kill: bool,
    },
    /// Removes the particles outside `bounds` (inside them, with `inside`) after the move
    /// (SFX-094).
    Kill {
        bounds: Bounds,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "crate::prop::is_default")
        )]
        inside: bool,
    },
    /// Alchemy's dust field (SFX-171): particles outside the sphere die, those inside get the age
    /// of their height through it, faded near its rim below its middle. Centre in the instance's
    /// local space.
    Dust { center: Vec3, radius: f32 },
    /// A user field (not serialized).
    #[cfg_attr(feature = "serde", serde(skip))]
    Custom(CustomField),
    /// An orbit (SFX-264): holds particles circling the line through `center` along `axis`
    /// (both local) at `radius` (world units), turning at `speed` radians a second
    /// (counter-clockwise seen from the axis's tip), drawn onto the circle with the time
    /// constant `1/pull`; with a `band` (heights along the axis from the centre) also into it,
    /// else their motion along the axis is their own. It sets the velocity: see
    /// [`orbit_velocity`].
    Orbit {
        center: Vec3,
        axis: Vec3,
        radius: Prop<f32>,
        speed: Prop<f32>,
        pull: f32,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        band: Option<(f32, f32)>,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Bounds::is_everywhere")
        )]
        bounds: Bounds,
    },
}

impl Field {
    /// A radial force of `strength` within `radius` of `center`, falling off linearly.
    pub fn radial(center: Vec3, strength: f32, radius: f32) -> Self {
        Field::Radial {
            center,
            strength: Prop::Const(strength),
            radius,
            falloff: default_falloff(),
            approach: 0.0,
            bounds: Bounds::Everywhere,
        }
    }

    /// A vortex of `strength` around `axis` through `center`, within `radius`.
    pub fn vortex(center: Vec3, axis: Vec3, strength: f32, radius: f32) -> Self {
        Field::Vortex {
            center,
            axis,
            strength: Prop::Const(strength),
            pull: Prop::Const(0.0),
            radius,
            falloff: default_falloff(),
            bounds: Bounds::Everywhere,
        }
    }

    /// Curl-noise turbulence of `strength` with swirls about `1/frequency` across.
    pub fn noise(strength: f32, frequency: f32) -> Self {
        Field::Noise {
            strength: Prop::Const(strength),
            frequency,
            scroll: Vec3::ZERO,
            seed: 0,
            bounds: Bounds::Everywhere,
        }
    }

    /// An orbit round `axis` through `center` at `radius`, turning at `speed` rad/s, drawn
    /// onto its circle at `pull` (1/s); no band, everywhere (SFX-264).
    pub fn orbit(center: Vec3, axis: Vec3, radius: f32, speed: f32, pull: f32) -> Self {
        Field::Orbit {
            center,
            axis,
            radius: Prop::Const(radius),
            speed: Prop::Const(speed),
            pull,
            band: None,
            bounds: Bounds::Everywhere,
        }
    }

    /// A bouncing plane through `point` facing `normal`.
    pub fn plane(point: Vec3, normal: Vec3, restitution: f32) -> Self {
        Field::Plane {
            point,
            normal,
            restitution,
            friction: 0.0,
            kill: false,
        }
    }

    /// Whether the field acts on the move (a plane) or the position (a kill region) after the
    /// velocity fields, rather than on the velocity (SFX-094).
    pub fn moves(&self) -> bool {
        matches!(
            self,
            Field::Plane { .. } | Field::Kill { .. } | Field::Dust { .. }
        )
    }
}

/// What a field needs of the instance for one update (SFX-094): its transform (local-space
/// centres, axes, planes and bounds), the noise's seed and the time it scrolls by.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    pub transform: Affine3A,
    pub inverse: Affine3A,
    /// The instance's seed folded to 32 bits.
    pub seed: u32,
    /// The instance's age after the update.
    pub time: f32,
}

/// The blend of an approach toward a target: `min(rate·dt, 1)`, never negative (SFX-091).
pub fn approach_blend(rate: f32, dt: f32) -> f32 {
    let b = rate * dt;
    if b.is_nan() { 0.0 } else { b.clamp(0.0, 1.0) }
}

/// `v` moved toward `target` by `blend`: `v + (target − v)·blend`.
pub fn approach(v: Vec3, target: Vec3, blend: f32) -> Vec3 {
    v + (target - v) * blend
}

/// Four uniform `0..1` numbers from a particle's seed and age (SFX-093): the jitter's draws.
pub fn particle_draws(seed: u32, age: f32) -> [f32; 4] {
    let mut h = hash_u32(seed ^ hash_u32(age.to_bits()));
    let mut out = [0.0; 4];
    for x in &mut out {
        h = hash_u32(h);
        *x = (h >> 8) as f32 * (1.0 / 16_777_216.0);
    }
    out
}

/// The jitter's target velocity from four draws (SFX-093): the direction of the point
/// `2·(d0, d1, d2) − 1` (none at the centre) times `strength·d3`.
pub fn jitter_target(d: [f32; 4], strength: f32) -> Vec3 {
    let c = Vec3::new(d[0], d[1], d[2]) * 2.0 - Vec3::ONE;
    c.normalize_or_zero() * (strength * d[3])
}

/// A distance over a radius for a falloff curve, `0..=1` (a radius below `0.001` is
/// `0.001`).
pub fn distance_fraction(distance: f32, radius: f32) -> f32 {
    let r = if radius.is_nan() || radius < 0.001 {
        0.001
    } else {
        radius
    };
    let f = distance / r;
    if f.is_nan() { 0.0 } else { f.min(1.0) }
}

/// A radial field's velocity change at `d = p − center` (SFX-092): the force or the approach.
pub fn radial_velocity(
    v: Vec3,
    d: Vec3,
    strength: f32,
    radius: f32,
    falloff: &Curve<f32>,
    rate: f32,
    dt: f32,
) -> Vec3 {
    let f = falloff.eval(distance_fraction(d.length(), radius));
    if rate > 0.0 {
        approach(v, d * (strength * f), approach_blend(rate, dt))
    } else {
        v + d.normalize_or_zero() * (strength * f * dt)
    }
}

/// A vortex's acceleration at `p` (SFX-092): `falloff(d / radius)·(strength·t̂ − pull·r̂)`,
/// `d` the distance from the axis, `r̂` the unit vector from it, `t̂ = â × r̂`; none on the
/// axis.
pub fn vortex_accel(
    p: Vec3,
    center: Vec3,
    axis: Vec3,
    (strength, pull): (f32, f32),
    radius: f32,
    falloff: &Curve<f32>,
) -> Vec3 {
    let a = axis.normalize_or_zero();
    let rel = p - center;
    let perp = rel - a * rel.dot(a);
    let Some(r_hat) = perp.try_normalize() else {
        return Vec3::ZERO;
    };
    let f = falloff.eval(distance_fraction(perp.length(), radius));
    (a.cross(r_hat) * strength - r_hat * pull) * f
}

/// The salt of an orbit's own direction for a particle on its axis (SFX-264).
pub const ORBIT_SALT: u32 = 0x2f6b_1a37;

/// Two unit vectors at right angles to each other and to the unit vector `a` (SFX-264): `u` is
/// `a × X` normalized, or `a × Z` when `a` is within about 0.1 radians of `±X`; `w = a × u`.
pub fn orbit_basis(a: Vec3) -> (Vec3, Vec3) {
    let across = if a.x.abs() < 0.995 {
        a.cross(Vec3::X)
    } else {
        a.cross(Vec3::Z)
    };
    let u = across.normalize_or_zero();
    (u, a.cross(u))
}

/// An orbit's velocity for a particle at `p` moving at `v` over `dt` (SFX-264, pure): the
/// velocity that takes it to its place on (or toward) the circle of `radius` round the line
/// through `center` along `axis` after the step, turned by `speed·dt`, its distance from the
/// circle (and from the `band`) times `exp(−pull·dt)`; without a band its velocity along the
/// axis is kept. On the axis the particle's direction comes from its `seed`.
#[allow(clippy::too_many_arguments)]
pub fn orbit_velocity(
    p: Vec3,
    v: Vec3,
    dt: f32,
    (center, axis): (Vec3, Vec3),
    (radius, speed, pull): (f32, f32, f32),
    band: Option<(f32, f32)>,
    seed: u32,
) -> Vec3 {
    if dt.is_nan() || dt <= 0.0 {
        return v;
    }
    let a = axis.normalize_or_zero();
    if a == Vec3::ZERO {
        return v;
    }
    let rel = p - center;
    let h = rel.dot(a);
    let perp = rel - a * h;
    let rho = perp.length();
    let r_hat = if rho > 0.0 && rho.is_finite() && (1.0 / rho).is_finite() {
        perp / rho
    } else {
        let (u, w) = orbit_basis(a);
        let phi = std::f32::consts::TAU * crate::beam::unit(hash_u32(seed ^ ORBIT_SALT));
        u * phi.cos() + w * phi.sin()
    };
    let r = if radius > 0.0 { radius } else { 0.0 };
    let k = if pull > 0.0 { pull } else { 0.0 };
    let e = (-k * dt).exp();
    let rho2 = r + (rho - r) * e;
    let (s, c) = (speed * dt).sin_cos();
    let turned = r_hat * c + a.cross(r_hat) * s;
    let across = (turned * rho2 - perp) / dt;
    // Exactly across the axis: no rounding left along it to build up in a kept velocity.
    let across = across - a * across.dot(a);
    let along = match band {
        Some((low, high)) => {
            let (lo, hi) = if low <= high {
                (low, high)
            } else {
                (high, low)
            };
            // `max` then `min`: no panic on a NaN end.
            let hb = h.max(lo).min(hi);
            ((hb + (h - hb) * e) - h) / dt
        }
        None => v.dot(a),
    };
    across + a * along
}

/// The velocity after one velocity field acting on one particle at world position `p` with
/// velocity `v` over `dt` (SFX-010, SFX-091..SFX-093); planes and kill regions leave it
/// ([`Field::moves`]). `ctx` holds the particle's age and speed for the fields' curves.
pub(crate) fn act(
    field: &Field,
    frame: &Frame,
    p: Vec3,
    v: Vec3,
    dt: f32,
    ctx: &Ctx,
    (age, lifetime, seed): (f32, f32, u32),
) -> Vec3 {
    let inside = |b: &Bounds| b.contains(frame.inverse.transform_point3(p));
    match field {
        Field::Gravity(g) => v + *g * dt,
        Field::LinearDrag(k) => v * (-k * dt).exp(),
        Field::Air { wind, rate } => approach(v, *wind, approach_blend(rate.eval(ctx), dt)),
        Field::Radial {
            center,
            strength,
            radius,
            falloff,
            approach: rate,
            bounds,
        } if inside(bounds) => radial_velocity(
            v,
            p - frame.transform.transform_point3(*center),
            strength.eval(ctx),
            *radius,
            falloff,
            *rate,
            dt,
        ),
        Field::Vortex {
            center,
            axis,
            strength,
            pull,
            radius,
            falloff,
            bounds,
        } if inside(bounds) => {
            v + vortex_accel(
                p,
                frame.transform.transform_point3(*center),
                frame.transform.transform_vector3(*axis),
                (strength.eval(ctx), pull.eval(ctx)),
                *radius,
                falloff,
            ) * dt
        }
        Field::Noise {
            strength,
            frequency,
            scroll,
            seed: field_seed,
            bounds,
        } if inside(bounds) => {
            let q = p * *frequency + *scroll * frame.time;
            let n = crate::noise::curl_noise(q, hash_u32(frame.seed ^ *field_seed));
            v + n * (strength.eval(ctx) * dt)
        }
        Field::Jitter { strength, rate } => approach(
            v,
            jitter_target(particle_draws(seed, age), strength.eval(ctx)),
            approach_blend(rate.eval(ctx), dt),
        ),
        Field::Orbit {
            center,
            axis,
            radius,
            speed,
            pull,
            band,
            bounds,
        } if inside(bounds) => orbit_velocity(
            p,
            v,
            dt,
            (
                frame.transform.transform_point3(*center),
                frame.transform.transform_vector3(*axis),
            ),
            (radius.eval(ctx), speed.eval(ctx), *pull),
            *band,
            seed,
        ),
        Field::Custom(c) => {
            let mut out = v;
            let mut particle = FieldParticle {
                position: p,
                velocity: &mut out,
                age,
                lifetime,
                seed,
            };
            (c.apply)(c.params, &mut particle, dt);
            out
        }
        _ => v,
    }
}

/// A particle's response to the force fields (SFX-116): `1 + jitter·(2·hash01(seed ^
/// 0x85eb_ca6b) − 1)`, in `[1 − jitter, 1 + jitter)`, `jitter` clamped to `0..=1`; exactly 1
/// when `jitter` is 0. Drawn from the seed alone, so no generator moves.
pub fn response(seed: u32, jitter: f32) -> f32 {
    let j = jitter.clamp(0.0, 1.0);
    if j == 0.0 {
        return 1.0;
    }
    let h = (hash_u32(seed ^ 0x85eb_ca6b) >> 8) as f32 * (1.0 / 16_777_216.0);
    1.0 + j * (2.0 * h - 1.0)
}

/// The fields a particle's response scales (SFX-116): the pushes (gravity, radial, vortex,
/// noise). The medium (drag, air), the jitter, custom fields, planes and kill regions act on
/// every particle alike.
pub fn responds(field: &Field) -> bool {
    matches!(
        field,
        Field::Gravity(_) | Field::Radial { .. } | Field::Vortex { .. } | Field::Noise { .. }
    )
}

/// A plane's point and unit normal in world space for an effect at `transform` (SFX-094): the
/// normal through the inverse transpose, so it stays at right angles to the plane under a
/// non-uniform scale; `+Y` when there is none (a zero normal, a flat transform).
pub fn plane_world(transform: Affine3A, point: Vec3, normal: Vec3) -> (Vec3, Vec3) {
    let m = transform.matrix3;
    let n = if m.determinant().is_normal() {
        m.inverse().transpose().mul_vec3(normal)
    } else {
        normal
    };
    (transform.transform_point3(point), n.normalize_or(Vec3::Y))
}

/// A plane's effect on one particle's move from `p0` to `p1` with velocity `v` over `dt`
/// (SFX-094): `None` to remove it, else its position and velocity. `q` is a point on the
/// plane, `n` its world-space unit normal.
#[allow(clippy::too_many_arguments)]
pub fn plane_move(
    (q, n): (Vec3, Vec3),
    restitution: f32,
    friction: f32,
    kill: bool,
    p0: Vec3,
    p1: Vec3,
    v: Vec3,
    dt: f32,
) -> Option<(Vec3, Vec3)> {
    let d1 = (p1 - q).dot(n);
    if d1 >= 0.0 || d1.is_nan() {
        return Some((p1, v));
    }
    if kill {
        return None;
    }
    let bounce = |v: Vec3| {
        let vn = v.dot(n);
        let vt = (v - n * vn) * (1.0 - friction);
        if vn < 0.0 {
            vt - n * (vn * restitution)
        } else {
            vt + n * vn
        }
    };
    let d0 = (p0 - q).dot(n);
    let (mut p, v2) = if d0 >= 0.0 {
        // Crossed during the move: at the crossing, then on along the bounced velocity for the
        // rest of the step.
        let s = d0 / (d0 - d1);
        let v2 = bounce(v);
        (p0 + (p1 - p0) * s + v2 * (dt * (1.0 - s)), v2)
    } else {
        // Behind before the move: onto the plane.
        (p1 - n * d1, bounce(v))
    };
    let d = (p - q).dot(n);
    if d < 0.0 {
        p -= n * d;
    }
    Some((p, v2))
}

/// The age the dust field gives a particle at `local` (its place minus the field's centre, in the
/// instance's local space) for a sphere of `radius` (SFX-171, pure): none outside (it dies), else
/// `10·h·f`, `h` its height through the sphere along `z`, `f` the fade near the rim below its
/// middle.
pub fn dust_age(local: Vec3, radius: f32) -> Option<f32> {
    let r2 = radius * radius;
    let d2 = local.length_squared();
    // Outside (or NaN): the kill.
    if d2.is_nan() || d2 > r2 {
        return None;
    }
    let height = 1.0 - (radius as f64 - local.z as f64) / (2.0 * radius as f64);
    let band = r2 * 0.8;
    let fade = if local.z < 0.0 && d2 > band {
        1.0 - (d2 as f64 - band as f64) / (r2 as f64 - band as f64)
    } else {
        1.0
    };
    Some((height * fade * 10.0) as f32)
}

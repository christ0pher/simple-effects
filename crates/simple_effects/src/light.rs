//! An effect's lights (spec `simple_effects.md` SFX-027, SFX-031, SFX-040..SFX-046): light
//! layers ([`LightDef`]), each `count` lights placed by its [`LightSpread`], and their samples
//! after an update ([`LightSample`]), which an engine adapter draws as point or spot lights.
//!
//! A layer's spread is one of:
//!
//! * `Point`, `Axis`, `Particles` (SE0c): lights at the offset, along the effect's `-Z`, or on
//!   evenly picked live particles of an emitter.
//! * `Emitter`: shaped like an emitter: a cone emitter gets one **spot light** along its
//!   emission direction whose outer angle is the cone's half angle plus a softness margin and
//!   whose inner angle is softer by a falloff; a sphere or point emitter one point light with a
//!   radius (a spherical area light); a disc a ring of lights, a tube lights along the
//!   particles' path. Its range can come from the particles' reach (speed × lifetime).
//! * `Bins`: lights that follow the particles along the emitter's axis: the live particles
//!   binned along it into `count` groups (equal counts or equal lengths), one light at each
//!   group's centroid, coloured and lit by the group's particles (sum or mean of colour × alpha
//!   × size), its radius the group's spread, so it stays diffuse.
//! * `PerParticle`: a light on about one particle in `every` (Niagara's light renderer), at most
//!   `count`, its radius from the particle's size.
//!
//! Every layer may smooth its lights over time (`smoothing`, a time constant) so they do not
//! flicker, and an effect casts at most its `light_budget` lights. The number of lights and
//! their kinds depend on the definition only, never on the particles, so an adapter keeps a
//! stable set of light entities.

use crate::batch::RenderBatch;
use crate::emitter::{EmitterDef, Shape};
use crate::pool::ParticlePool;
use crate::prop::{Ctx, Prop};
use glam::{Affine3A, Vec3};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

/// The most lights one [`LightDef`] makes (SFX-031).
pub const MAX_LIGHTS: u32 = 16;
/// The most light layers an effect has (SFX-040).
pub const MAX_LIGHT_LAYERS: usize = 8;
/// The largest light budget (SFX-044).
pub const MAX_LIGHT_BUDGET: u32 = 64;
/// The light budget of a definition that does not set one (SFX-044).
pub const DEFAULT_LIGHT_BUDGET: u32 = 32;
/// The widest spot angle (Bevy's and most engines' spot lights need `outer < π/2`).
pub const MAX_SPOT_ANGLE: f32 = FRAC_PI_2 * 0.99;
/// `LightShape::Auto` makes a cone emitter up to this half angle a spot; wider a sphere.
pub const AUTO_CONE_MAX: f32 = 1.2;

/// The shape of an `Emitter` spread's light (SFX-041).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum LightShape {
    /// From the emitter's shape: a cone up to [`AUTO_CONE_MAX`] a `Cone`, anything else a
    /// `Sphere`.
    #[default]
    Auto,
    /// One spot light along the emission direction.
    Cone,
    /// One point light with a radius at the emitter.
    Sphere,
    /// `count` point lights on a ring in the emitter's XY plane (one: at the centre).
    Disc,
    /// `count` point lights along the particles' path, sharing the intensity.
    Tube,
}

/// How a `Bins` spread groups the particles along the axis (SFX-042).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Binning {
    /// Each group the same number of particles (the particles sorted along the axis).
    #[default]
    EqualCount,
    /// Each group an equal length of the axis between the nearest and farthest particle.
    EqualLength,
}

/// How a `Bins` light's intensity follows its group's particles (SFX-042).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum BinWeight {
    /// The group's summed brightness: more particles, more light.
    Sum,
    /// The group's mean brightness: the particles' look, not their number.
    #[default]
    Mean,
}

/// Where a [`LightDef`]'s `count` lights stand (SFX-031, SFX-041..SFX-043).
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub enum LightSpread {
    /// Every light at the light's `offset` (one light: the SE0b light).
    #[default]
    Point,
    /// Along the instance's local `-Z` (the way a cone emitter streams) from `offset` over
    /// `length` (a property of the inputs): light `k` of `n` at the fraction `u = k / (n - 1)`
    /// (`0` for one light), its colour, intensity and range evaluated with
    /// `ParticleAgeNorm = u`, so the light's curves can change along the plume.
    Axis { length: Prop<f32> },
    /// At `count` live particles of emitter `emitter` spread evenly over its pool (particle
    /// `floor((k + 0.5)·live / n)`), each light's colour the light's colour times the
    /// particle's hue (its RGB over its largest component) and its intensity times the
    /// particle's alpha, the light's properties evaluated at the particle's age.
    Particles { emitter: usize },
    /// Shaped like emitter `emitter` (SFX-041): a spot along a cone, a sphere, a disc or a
    /// tube. `softness` (rad) widens a spot's outer angle beyond the cone's half angle,
    /// `falloff` (rad) makes its inner angle that much narrower; with `reach` the range adds
    /// the particles' reach (speed × lifetime).
    Emitter {
        emitter: usize,
        shape: LightShape,
        softness: Prop<f32>,
        falloff: Prop<f32>,
        reach: bool,
    },
    /// `count` lights following emitter `emitter`'s live particles along its axis (SFX-042):
    /// grouped by `binning`, lit by `weight`; each light's radius is the light's `radius` plus
    /// `radius_scale` times its group's spread.
    Bins {
        emitter: usize,
        binning: Binning,
        weight: BinWeight,
        radius_scale: f32,
    },
    /// A light on about one particle in `every` of emitter `emitter` (SFX-043), at most `count`,
    /// each light's radius the light's `radius` plus `radius_scale` times the particle's size.
    PerParticle {
        emitter: usize,
        every: u32,
        radius_scale: f32,
    },
}

impl LightSpread {
    /// The emitter the spread follows, if any, to change it (SFX-103).
    pub fn emitter_mut(&mut self) -> Option<&mut usize> {
        match self {
            LightSpread::Point | LightSpread::Axis { .. } => None,
            LightSpread::Particles { emitter }
            | LightSpread::Emitter { emitter, .. }
            | LightSpread::Bins { emitter, .. }
            | LightSpread::PerParticle { emitter, .. } => Some(emitter),
        }
    }

    /// The emitter the spread follows, if any.
    pub fn emitter(&self) -> Option<usize> {
        match self {
            LightSpread::Point | LightSpread::Axis { .. } => None,
            LightSpread::Particles { emitter }
            | LightSpread::Emitter { emitter, .. }
            | LightSpread::Bins { emitter, .. }
            | LightSpread::PerParticle { emitter, .. } => Some(*emitter),
        }
    }
}

#[cfg(feature = "serde")]
fn one() -> u32 {
    1
}

/// One light layer of an effect (SFX-027, SFX-031, SFX-040): `count` lights spread by `spread`
/// around `offset` in the instance's local space, whose colour, intensity, range and radius are
/// properties of the instance's inputs and age (evaluated with `ParticleAgeNorm = 0`, or the
/// light's place along its spread, or its particles' age). The `intensity` is the layer's
/// total: each of its `n` lights gets `1/n` of it. The engine adapter draws each as a point or
/// spot light.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct LightDef {
    pub offset: Vec3,
    /// Linear RGB.
    pub color: Prop<Vec3>,
    /// Luminous power in lumens, of all the layer's lights together.
    pub intensity: Prop<f32>,
    /// Distance at which the light stops, in world units.
    pub range: Prop<f32>,
    /// How many lights, `1..=MAX_LIGHTS` (1 when a data file leaves it out).
    #[cfg_attr(feature = "serde", serde(default = "one"))]
    pub count: u32,
    /// Where they stand (`Point` when left out).
    #[cfg_attr(feature = "serde", serde(default))]
    pub spread: LightSpread,
    /// Each light's radius in world units (a spherical area light: soft highlights); `0` when
    /// left out (SFX-040).
    #[cfg_attr(feature = "serde", serde(default = "crate::prop::zero_prop"))]
    pub radius: Prop<f32>,
    /// Seconds over which the lights follow their targets (an exponential time constant);
    /// `0`, the default, for none (SFX-045).
    #[cfg_attr(feature = "serde", serde(default))]
    pub smoothing: f32,
}

impl Default for LightDef {
    /// A warm white light of 50 000 lm reaching 10 units, at the origin.
    fn default() -> Self {
        LightDef {
            offset: Vec3::ZERO,
            color: Prop::Const(Vec3::new(1.0, 0.8, 0.6)),
            intensity: Prop::Const(50_000.0),
            range: Prop::Const(10.0),
            count: 1,
            spread: LightSpread::Point,
            radius: Prop::Const(0.0),
            smoothing: 0.0,
        }
    }
}

/// Which engine light a sample is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightKind {
    Point,
    Spot,
}

/// A spot light's cone (SFX-041).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// World space, unit length.
    pub direction: Vec3,
    /// Radians from the direction where the light starts to fade.
    pub inner: f32,
    /// Radians from the direction where it is gone, `< π/2`.
    pub outer: f32,
}

/// One light after an update (SFX-027).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightSample {
    /// World space.
    pub position: Vec3,
    pub color: Vec3,
    /// Lumens; `0` once the instance is finished.
    pub intensity: f32,
    pub range: f32,
    /// World units (a spherical area light), `>= 0`.
    pub radius: f32,
    /// The cone of a spot light; `None` for a point light.
    pub spot: Option<Spot>,
}

impl LightSample {
    pub fn kind(&self) -> LightKind {
        if self.spot.is_some() {
            LightKind::Spot
        } else {
            LightKind::Point
        }
    }
}

/// An `Emitter` spread's shape with `Auto` resolved against the emitter (SFX-041).
pub fn resolve_shape(shape: LightShape, emitter: Option<&EmitterDef>) -> LightShape {
    match shape {
        LightShape::Auto => match emitter.map(|e| &e.shape) {
            Some(Shape::Cone { half_angle, .. }) if *half_angle <= AUTO_CONE_MAX => {
                LightShape::Cone
            }
            _ => LightShape::Sphere,
        },
        s => s,
    }
}

impl LightDef {
    /// How many lights the layer casts before the budget: `count` clamped to
    /// `1..=MAX_LIGHTS`, but one for an `Emitter` spread of a cone or a sphere (SFX-041).
    pub fn light_count(&self, emitters: &[EmitterDef]) -> usize {
        let n = self.count.clamp(1, MAX_LIGHTS) as usize;
        match &self.spread {
            LightSpread::Emitter { emitter, shape, .. } => {
                match resolve_shape(*shape, emitters.get(*emitter)) {
                    LightShape::Disc | LightShape::Tube => n,
                    _ => 1,
                }
            }
            _ => n,
        }
    }

    /// The kind of the layer's lights: a spot for an `Emitter` spread of a cone, else a point.
    pub fn kind(&self, emitters: &[EmitterDef]) -> LightKind {
        match &self.spread {
            LightSpread::Emitter { emitter, shape, .. }
                if resolve_shape(*shape, emitters.get(*emitter)) == LightShape::Cone =>
            {
                LightKind::Spot
            }
            _ => LightKind::Point,
        }
    }
}

/// Every light's kind in sample order, the layers' lights in layer order cut at `budget`
/// (SFX-044).
pub fn light_kinds(layers: &[LightDef], emitters: &[EmitterDef], budget: u32) -> Vec<LightKind> {
    let budget = budget.min(MAX_LIGHT_BUDGET);
    let mut out = Vec::new();
    for l in layers {
        let kind = l.kind(emitters);
        for _ in 0..l.light_count(emitters) {
            if out.len() >= budget as usize {
                return out;
            }
            out.push(kind);
        }
    }
    out
}

/// What [`sample`] reads of an emitter: its definition, pool and last batch.
pub(crate) struct EmitterView<'a> {
    pub def: &'a EmitterDef,
    pub pool: &'a ParticlePool,
    pub batch: &'a RenderBatch,
}

/// A live particle as packed in its batch (SFX-014): position, age over life, size, colour.
struct Packed {
    position: Vec3,
    age_norm: f32,
    size: f32,
    rgb: Vec3,
    alpha: f32,
}

fn packed(batch: &RenderBatch, i: usize) -> Packed {
    let stride = batch.layout().stride_floats();
    let d = &batch.data[i * stride..i * stride + 12];
    Packed {
        position: Vec3::new(d[0], d[1], d[2]),
        age_norm: d[3],
        size: d[7],
        rgb: Vec3::new(d[8], d[9], d[10]),
        alpha: d[11],
    }
}

/// A colour's hue: its RGB over its largest component (zero for black or less).
fn hue(rgb: Vec3) -> Vec3 {
    let peak = rgb.max_element();
    if peak > 0.0 && peak.is_finite() {
        rgb / peak
    } else {
        Vec3::ZERO
    }
}

/// The state of one update the samples need.
pub(crate) struct Frame<'a> {
    pub transform: Affine3A,
    pub ctx: &'a Ctx,
    pub finished: bool,
    pub dt: f32,
    pub budget: u32,
}

/// The lights of `layers` after an update (SFX-031, SFX-041..SFX-045) into `out`, which holds
/// the last update's (for smoothing and to keep empty groups in place).
pub(crate) fn sample(
    layers: &[LightDef],
    emitters: &[EmitterView<'_>],
    defs: &[EmitterDef],
    f: &Frame<'_>,
    out: &mut Vec<LightSample>,
) {
    let prev = std::mem::take(out);
    let total = light_kinds(layers, defs, f.budget).len();
    let have_prev = prev.len() == total;
    let budget = f.budget.min(MAX_LIGHT_BUDGET) as usize;
    for l in layers {
        if out.len() >= budget {
            break;
        }
        let start = out.len();
        let n = l.light_count(defs);
        let mut layer = Vec::with_capacity(n);
        let prev_layer = if have_prev {
            &prev[start..(start + n).min(prev.len())]
        } else {
            &[][..]
        };
        layer_samples(l, n, emitters, f, prev_layer, &mut layer);
        // SFX-102: a layer that follows an emitter switched off is dark (its lights stay, in
        // place, so the light entities are kept).
        if l.spread
            .emitter()
            .and_then(|e| defs.get(e))
            .is_some_and(|e| !e.enabled)
        {
            for s in &mut layer {
                s.intensity = 0.0;
            }
        }
        // SFX-045: each light follows its target with the time constant.
        if l.smoothing > 0.0 && f.dt > 0.0 && prev_layer.len() == layer.len() {
            let a = 1.0 - (-f.dt / l.smoothing).exp();
            for (s, p) in layer.iter_mut().zip(prev_layer) {
                s.position = p.position.lerp(s.position, a);
                s.color = p.color.lerp(s.color, a);
                s.intensity = p.intensity + (s.intensity - p.intensity) * a;
                s.range = p.range + (s.range - p.range) * a;
                s.radius = p.radius + (s.radius - p.radius) * a;
            }
        }
        for mut s in layer {
            if out.len() >= budget {
                break;
            }
            if f.finished {
                s.intensity = 0.0;
            }
            out.push(s);
        }
    }
}

/// The emitter's origin and unit emission axis (`-Z`) in world space.
fn emitter_frame(l: &LightDef, e: Option<&EmitterDef>, t: Affine3A) -> (Vec3, Vec3) {
    let local = l.offset + e.map_or(Vec3::ZERO, |e| e.offset);
    let axis = t.transform_vector3(Vec3::NEG_Z).normalize_or(Vec3::NEG_Z);
    (t.transform_point3(local), axis)
}

/// Speed × lifetime of the emitter's particles at the inputs, a straight-line estimate of how
/// far they reach (SFX-041).
pub fn reach(e: &EmitterDef, ctx: &Ctx) -> f32 {
    let r = e.speed.eval(ctx) * e.lifetime.eval(ctx);
    if r.is_finite() { r.max(0.0) } else { 0.0 }
}

fn layer_samples(
    l: &LightDef,
    n: usize,
    emitters: &[EmitterView<'_>],
    f: &Frame<'_>,
    prev: &[LightSample],
    out: &mut Vec<LightSample>,
) {
    let ctx = f.ctx;
    let t = f.transform;
    let share = 1.0 / n as f32;
    let point = |position: Vec3, c: &Ctx, hue: Vec3, scale: f32, radius: f32| LightSample {
        position,
        color: l.color.eval(c) * hue,
        intensity: (l.intensity.eval(c).max(0.0) * share * scale).max(0.0),
        range: l.range.eval(c).max(0.0),
        radius: radius.max(0.0),
        spot: None,
    };
    let base_radius = |c: &Ctx| l.radius.eval(c).max(0.0);
    match &l.spread {
        LightSpread::Point => {
            for _ in 0..n {
                out.push(point(
                    t.transform_point3(l.offset),
                    ctx,
                    Vec3::ONE,
                    1.0,
                    base_radius(ctx),
                ));
            }
        }
        LightSpread::Axis { length } => {
            let len = length.eval(ctx).max(0.0);
            for k in 0..n {
                let u = if n == 1 {
                    0.0
                } else {
                    k as f32 / (n - 1) as f32
                };
                let mut c = *ctx;
                c.particle_age_norm = u;
                let local = l.offset + Vec3::new(0.0, 0.0, -len * u);
                out.push(point(
                    t.transform_point3(local),
                    &c,
                    Vec3::ONE,
                    1.0,
                    base_radius(&c),
                ));
            }
        }
        LightSpread::Particles { emitter } => {
            let found = emitters.get(*emitter).filter(|v| !v.pool.is_empty());
            for k in 0..n {
                match found {
                    // No particle: dark at the offset, so the count stays.
                    None => out.push(point(
                        t.transform_point3(l.offset),
                        ctx,
                        Vec3::ONE,
                        0.0,
                        base_radius(ctx),
                    )),
                    Some(v) => {
                        let st = v.pool;
                        let live = st.len();
                        let i =
                            (((k as f32 + 0.5) * live as f32 / n as f32) as usize).min(live - 1);
                        // Its colour as packed (SFX-014), so the tints and the wave follow
                        // (SFX-117, SFX-120, SFX-121).
                        let p = packed(v.batch, i);
                        let mut c = *ctx;
                        c.particle_age_norm = p.age_norm.clamp(0.0, 1.0);
                        // SFX-144: its packed (world) position.
                        out.push(point(
                            p.position,
                            &c,
                            hue(p.rgb),
                            p.alpha.clamp(0.0, 1.0),
                            base_radius(&c),
                        ));
                    }
                }
            }
        }
        LightSpread::Emitter {
            emitter,
            shape,
            softness,
            falloff,
            reach: use_reach,
        } => {
            let e = emitters.get(*emitter).map(|v| v.def);
            let (origin, axis) = emitter_frame(l, e, t);
            let reach = e.map_or(0.0, |e| reach(e, ctx));
            let shape_radius = match e.map(|e| &e.shape) {
                Some(s @ (Shape::Sphere { .. } | Shape::Cone { .. })) => s.radius(),
                _ => 0.0,
            };
            let range = |c: &Ctx| l.range.eval(c).max(0.0) + if *use_reach { reach } else { 0.0 };
            let radius = base_radius(ctx) + shape_radius;
            match resolve_shape(*shape, e) {
                LightShape::Cone | LightShape::Auto => {
                    let half = match e.map(|e| &e.shape) {
                        Some(Shape::Cone { half_angle, .. }) => *half_angle,
                        _ => FRAC_PI_4,
                    };
                    let outer =
                        finite_or(half + softness.eval(ctx), half).clamp(0.0, MAX_SPOT_ANGLE);
                    let inner =
                        finite_or(outer - falloff.eval(ctx).max(0.0), outer).clamp(0.0, outer);
                    let mut s = point(origin, ctx, Vec3::ONE, 1.0, radius);
                    s.range = range(ctx);
                    s.spot = Some(Spot {
                        direction: axis,
                        inner,
                        outer,
                    });
                    out.push(s);
                }
                LightShape::Sphere => {
                    let mut s = point(origin, ctx, Vec3::ONE, 1.0, radius);
                    s.range = range(ctx);
                    out.push(s);
                }
                LightShape::Disc => {
                    let local = l.offset + e.map_or(Vec3::ZERO, |e| e.offset);
                    for k in 0..n {
                        let p = if n == 1 {
                            local
                        } else {
                            let a = TAU * k as f32 / n as f32;
                            local + Vec3::new(a.cos(), a.sin(), 0.0) * (0.5 * radius)
                        };
                        let mut s = point(
                            t.transform_point3(p),
                            ctx,
                            Vec3::ONE,
                            1.0,
                            radius / (n as f32).sqrt(),
                        );
                        s.range = range(ctx);
                        out.push(s);
                    }
                }
                LightShape::Tube => {
                    for k in 0..n {
                        let u = (k as f32 + 0.5) / n as f32;
                        let mut c = *ctx;
                        c.particle_age_norm = u;
                        let mut s = point(origin + axis * (reach * u), &c, Vec3::ONE, 1.0, {
                            base_radius(&c) + shape_radius
                        });
                        s.range = range(&c);
                        out.push(s);
                    }
                }
            }
        }
        LightSpread::Bins {
            emitter,
            binning,
            weight,
            radius_scale,
        } => {
            let view = emitters.get(*emitter);
            let (origin, axis) = emitter_frame(l, view.map(|v| v.def), t);
            let reach = view.map_or(0.0, |v| reach(v.def, ctx));
            let groups = match view {
                Some(v) => bin(v.batch, origin, axis, n, *binning),
                None => vec![Vec::new(); n],
            };
            for (k, group) in groups.iter().enumerate() {
                let u = (k as f32 + 0.5) / n as f32;
                let Some(v) = view.filter(|_| !group.is_empty()) else {
                    // An empty group: dark where its light last was (or on the axis).
                    let mut c = *ctx;
                    c.particle_age_norm = u;
                    let at = prev
                        .get(k)
                        .map_or(origin + axis * (reach * u), |p| p.position);
                    out.push(point(at, &c, Vec3::ONE, 0.0, base_radius(&c)));
                    continue;
                };
                let parts: Vec<Packed> = group.iter().map(|&i| packed(v.batch, i)).collect();
                let count = parts.len() as f32;
                let centroid = parts.iter().map(|p| p.position).sum::<Vec3>() / count;
                let spread = (parts
                    .iter()
                    .map(|p| p.position.distance_squared(centroid))
                    .sum::<f32>()
                    / count)
                    .sqrt();
                let mut light = Vec3::ZERO;
                let mut bright = 0.0;
                let mut age = 0.0;
                for p in &parts {
                    let w = p.alpha.clamp(0.0, 1.0) * p.size.abs();
                    light += p.rgb.max(Vec3::ZERO) * w;
                    bright += p.rgb.max_element().max(0.0) * w;
                    age += p.age_norm;
                }
                let scale = match weight {
                    BinWeight::Sum => bright,
                    BinWeight::Mean => bright / count,
                };
                let mut c = *ctx;
                c.particle_age_norm = (age / count).clamp(0.0, 1.0);
                let radius = base_radius(&c) + radius_scale.max(0.0) * spread;
                out.push(point(
                    centroid,
                    &c,
                    hue(light),
                    if scale.is_finite() { scale } else { 0.0 },
                    radius,
                ));
            }
        }
        LightSpread::PerParticle {
            emitter,
            every,
            radius_scale,
        } => {
            let view = emitters.get(*emitter);
            let (origin, _) = emitter_frame(l, view.map(|v| v.def), t);
            let every = (*every).max(1);
            let picked: Vec<usize> = view.map_or(Vec::new(), |v| {
                (0..v.pool.len())
                    .filter(|&i| v.pool.seed[i].is_multiple_of(every))
                    .take(n)
                    .collect()
            });
            for k in 0..n {
                match (view, picked.get(k)) {
                    (Some(v), Some(&i)) => {
                        let p = packed(v.batch, i);
                        let mut c = *ctx;
                        c.particle_age_norm = p.age_norm.clamp(0.0, 1.0);
                        let radius = base_radius(&c) + radius_scale.max(0.0) * p.size.abs();
                        out.push(point(
                            p.position,
                            &c,
                            hue(p.rgb),
                            p.alpha.clamp(0.0, 1.0),
                            radius,
                        ));
                    }
                    _ => {
                        let at = prev.get(k).map_or(origin, |p| p.position);
                        out.push(point(at, ctx, Vec3::ONE, 0.0, base_radius(ctx)));
                    }
                }
            }
        }
    }
}

fn finite_or(x: f32, or: f32) -> f32 {
    if x.is_finite() { x } else { or }
}

/// The live particles of `batch` in `k` groups along `axis` from `origin` (SFX-042): their
/// indices, each group in ascending order. Equal counts: the particles sorted by their place
/// along the axis (ties by index), group `g` the ranks `floor(g·live/k)..floor((g+1)·live/k)`.
/// Equal lengths: the axis between the nearest and farthest particle cut into `k` equal parts
/// (all in group 0 when they are at one place).
pub fn bin(
    batch: &RenderBatch,
    origin: Vec3,
    axis: Vec3,
    k: usize,
    binning: Binning,
) -> Vec<Vec<usize>> {
    let live = batch.count as usize;
    let k = k.max(1);
    let mut groups = vec![Vec::new(); k];
    if live == 0 {
        return groups;
    }
    let along: Vec<f32> = (0..live)
        .map(|i| {
            let d = (packed(batch, i).position - origin).dot(axis);
            if d.is_finite() { d } else { 0.0 }
        })
        .collect();
    match binning {
        Binning::EqualCount => {
            let mut order: Vec<usize> = (0..live).collect();
            order.sort_by(|&a, &b| along[a].total_cmp(&along[b]).then(a.cmp(&b)));
            for (g, group) in groups.iter_mut().enumerate() {
                group.extend_from_slice(&order[g * live / k..(g + 1) * live / k]);
            }
        }
        Binning::EqualLength => {
            let lo = along.iter().copied().fold(f32::INFINITY, f32::min);
            let hi = along.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let width = hi - lo;
            for (i, d) in along.iter().enumerate() {
                let g = if width > 0.0 {
                    (((d - lo) / width) * k as f32).floor() as usize
                } else {
                    0
                };
                groups[g.min(k - 1)].push(i);
            }
        }
    }
    for g in &mut groups {
        g.sort_unstable();
    }
    groups
}

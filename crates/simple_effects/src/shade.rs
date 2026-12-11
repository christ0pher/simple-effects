//! The shade stack (spec `docs/spec.md` SFX-342, SFX-319..SFX-323): a surface shader described as data.
//! An emitter's [`Appearance::shade`](crate::emitter::Appearance::shade) replaces its look with
//! a fixed-shape stack one shader interprets: [`Coords`] for the quad (its UV or polar
//! coordinates), up to [`MAX_LAYERS`] [`Layer`]s (a [`Source`] pattern each, tiled, turned,
//! twisted, panned, flow-distorted, levelled and combined by an [`Op`]), an [`Erosion`] against a
//! threshold over the particle's life, a [`Mask`], [`steps`](Shade::steps) and a gradient
//! [`ramp`](Shade::ramp).
//!
//! [`pack`] lays a stack out as the numbers the GPU reads ([`PACKED_VEC4S`] `vec4`s) and
//! [`evaluate_packed`] is the arithmetic the shader (`bevy_simple_effects`'s `shade.wesl`) repeats
//! function for function; [`evaluate`] is both at once. Shading is display only: particles are
//! the same with or without it.

use crate::param::ValidationError;
use crate::prop::{Input, Prop};
use glam::{Vec2, Vec3, Vec4};
use std::f32::consts::TAU;

/// The most layers a stack holds.
pub const MAX_LAYERS: usize = 4;
/// The most bands [`Shade::steps`] makes.
pub const MAX_STEPS: u32 = 16;
/// The ramp's samples over the stack's value.
pub const RAMP_SAMPLES: usize = 16;
/// The ramp's rows over the particle's life (a curve of curves; one row otherwise).
pub const RAMP_ROWS: usize = 4;
/// The packed stack's head: `vec4`s before the layers.
pub const HEAD_VEC4S: usize = 6;
/// The first source index that is not a pattern ([`Source::Gradient`]): the sources from it on
/// are not moved by the seed (SFX-319).
pub const GRADIENT_INDEX: f32 = 5.0;
/// `vec4`s a layer takes.
pub const LAYER_VEC4S: usize = 3;
/// Where the ramp's table starts.
pub const RAMP_AT: usize = HEAD_VEC4S + MAX_LAYERS * LAYER_VEC4S;
/// The packed stack's length in `vec4`s (the shader's `array<vec4<f32>, 81>`).
pub const PACKED_VEC4S: usize = RAMP_AT + RAMP_ROWS * RAMP_SAMPLES;
/// The custom channel whose `x` is the erosion's threshold when the emitter has one.
pub const ERODE_CHANNEL: &str = "erode";
/// How far (in a layer's own units) a particle's seed moves its pattern, per axis.
pub const SEED_RANGE: f32 = 64.0;

/// The names of [`Coords`], [`Source`], [`Op`] and [`Ease`] in their order (the parameter
/// tree's choices and the packed numbers).
pub const COORDS: &[&str] = &["uv", "polar"];
pub const SOURCES: &[&str] = &[
    "noise",
    "cells",
    "ridged",
    "stripes",
    "hexagons",
    "gradient",
    "gradient_y",
    "solid",
];
pub const OPS: &[&str] = &["multiply", "add", "max", "min", "subtract", "screen"];
pub const EASES: &[&str] = &["linear", "ease_in", "ease_out", "smooth"];

/// The values of [`look::fbm`](crate::look::fbm) at its quantiles 0, 1/32, …, 1 (measured over
/// eight million points; `shade_noise_is_equalised` holds them): [`equalize`] maps the noise
/// through them so its values are spread evenly over `0..1`.
pub const FBM_QUANTILES: [f32; 33] = [
    0.0, 0.2316, 0.2719, 0.3002, 0.3232, 0.3431, 0.3611, 0.3776, 0.3931, 0.4078, 0.4220, 0.4357,
    0.4491, 0.4623, 0.4753, 0.4881, 0.5008, 0.5136, 0.5265, 0.5394, 0.5525, 0.5659, 0.5797, 0.5938,
    0.6086, 0.6241, 0.6406, 0.6584, 0.6782, 0.7011, 0.7293, 0.7692, 1.0,
];

/// The coordinates a stack's layers start from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Coords {
    /// The quad's UV (`0..1` across both axes; a ribbon's across and along its band).
    #[default]
    Uv,
    /// The angle about the quad's centre in turns (`0..1`) and the distance from it (`1` at
    /// the middle of an edge).
    Polar,
}

/// The pattern a layer makes, in `0..1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Source {
    /// Three octaves of value noise, equalised so its values spread evenly.
    #[default]
    Noise,
    /// The distance to the nearest of one random point per cell (Voronoi), at most 1.
    Cells,
    /// Ridged noise: thin bright ridges (lightning, energy, veins).
    Ridged,
    /// `½ − ½·cos(2π·x)`: bands across x.
    Stripes,
    /// A hexagon grid: 1 at the cells' centres, 0 on their edges.
    Hexagons,
    /// x clamped to `0..1`.
    Gradient,
    /// y clamped to `0..1`.
    GradientY,
    /// 1 everywhere.
    Solid,
}

/// How a layer joins the value of the layers before it (the first layer's is ignored).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Op {
    #[default]
    Multiply,
    Add,
    Max,
    Min,
    Subtract,
    /// `1 − (1 − a)(1 − b)`.
    Screen,
}

/// How the erosion's threshold moves from `from` to `to` over the particle's life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Ease {
    #[default]
    Linear,
    /// `t²`: slow, then fast.
    EaseIn,
    /// `1 − (1 − t)²`: fast, then slow.
    EaseOut,
    /// `t²(3 − 2t)`.
    Smooth,
}

/// One layer of a stack (SFX-319, SFX-320).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Layer {
    pub source: Source,
    /// How it joins the layers before it.
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "crate::prop::is_default")
    )]
    pub op: Op,
    /// Repeats across each axis (in polar coordinates x is rounded to a whole number, at least
    /// 1, so the pattern meets itself all the way round).
    pub scale: Vec2,
    /// Turns the coordinates about their origin, in turns.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub rotate: f32,
    /// Turns the quad about its centre by this many turns per unit of distance from it (before
    /// the coordinates are taken): swirls.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub twist: f32,
    /// Moves the pattern this far a second (in the coordinates' units, before `scale`) with the
    /// particle's age.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_zero2"))]
    pub pan: Vec2,
    /// Distorts the coordinates by a noise this strong (in the layer's units): the flowing
    /// look of fire and water.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub flow: f32,
    /// Levels: the value `low` maps to 0 and `high` to 1 (clamped; `high` below `low` inverts).
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub low: f32,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_one"))]
    pub high: f32,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            source: Source::Noise,
            op: Op::Multiply,
            scale: Vec2::splat(3.0),
            rotate: 0.0,
            twist: 0.0,
            pan: Vec2::ZERO,
            flow: 0.0,
            low: 0.0,
            high: 1.0,
        }
    }
}

impl Layer {
    /// A layer of `source` at the default numbers.
    pub fn new(source: Source) -> Self {
        Layer {
            source,
            ..Default::default()
        }
    }

    pub fn op(mut self, op: Op) -> Self {
        self.op = op;
        self
    }

    pub fn scale(mut self, x: f32, y: f32) -> Self {
        self.scale = Vec2::new(x, y);
        self
    }

    pub fn pan(mut self, x: f32, y: f32) -> Self {
        self.pan = Vec2::new(x, y);
        self
    }

    pub fn levels(mut self, low: f32, high: f32) -> Self {
        self.low = low;
        self.high = high;
        self
    }
}

/// Eats the stack away where its value is below a threshold (SFX-321).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Erosion {
    /// The threshold at the particle's birth and death (`0` keeps all, `1` none), eased
    /// between; an emitter's custom channel `erode` (its x) sets it instead.
    pub from: f32,
    pub to: f32,
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "crate::prop::is_default")
    )]
    pub ease: Ease,
    /// How soft the cut is, in the stack's value.
    pub softness: f32,
    /// The glowing band along the cut, in the stack's value (0: none).
    pub edge: f32,
    /// The band's colour (linear, may be brighter than 1) and strength.
    pub edge_color: Vec4,
    /// Draws what is kept at full strength instead of at the stack's value: a solid surface
    /// that dissolves.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "std::ops::Not::not"))]
    pub solid: bool,
}

impl Default for Erosion {
    fn default() -> Self {
        Erosion {
            from: 0.0,
            to: 1.0,
            ease: Ease::Linear,
            softness: 0.1,
            edge: 0.05,
            edge_color: Vec4::new(4.0, 1.6, 0.4, 1.0),
            solid: false,
        }
    }
}

/// Where the stack shows (SFX-322).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Mask {
    /// Fades the quad out toward the circle through its edges' middles over this much of its
    /// radius (0: off, 1: from the centre).
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_one"))]
    pub radial: f32,
    /// Fades it out toward its left and right edges (a ribbon's sides) over this much of its
    /// half width (0: off).
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub edge: f32,
    /// Glows where the surface comes within this distance (world units) of the scene behind
    /// it: where it cuts the ground or a wall (0: off; needs the camera's depth prepass).
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub intersect: f32,
    /// Shows a mesh's rim: the stack times `floor + (1 − floor) · (1 − facing)^fresnel`, where
    /// `facing` is how squarely the surface faces the camera (0: off; SFX-326). A quad faces
    /// the camera squarely, so on one it leaves `floor`.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub fresnel: f32,
    /// How much of the stack shows where the surface faces the camera squarely, with a fresnel
    /// rim, `0..1`.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub fresnel_floor: f32,
}

impl Default for Mask {
    fn default() -> Self {
        Mask {
            radial: 1.0,
            edge: 0.0,
            intersect: 0.0,
            fresnel: 0.0,
            fresnel_floor: 0.0,
        }
    }
}

/// The shade stack (SFX-342).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Shade {
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "crate::prop::is_default")
    )]
    pub coords: Coords,
    /// 1..=[`MAX_LAYERS`] layers, joined in order.
    pub layers: Vec<Layer>,
    /// Each particle moves its layers by its own seed, so no two share a pattern.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Clone::clone"))]
    pub seeded: bool,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub erosion: Option<Erosion>,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_default_mask"))]
    pub mask: Mask,
    /// Posterizes the value into this many bands (0: off; else 2..=[`MAX_STEPS`]).
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "crate::prop::is_default")
    )]
    pub steps: u32,
    /// The colour of each value (a gradient map), times the particle's colour: a constant, a
    /// curve over the value (`0..1`), or a curve of curves whose outer key is the particle's
    /// age through its life; its inputs read `particle_age`.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_white"))]
    pub ramp: Prop<Vec4>,
}

impl Default for Shade {
    fn default() -> Self {
        Shade {
            coords: Coords::Uv,
            layers: vec![Layer::default()],
            seeded: true,
            erosion: None,
            mask: Mask::default(),
            steps: 0,
            ramp: Prop::Const(Vec4::ONE),
        }
    }
}

impl Shade {
    /// A stack of these layers (at least one) with the default rest.
    pub fn layers(layers: impl IntoIterator<Item = Layer>) -> Self {
        Shade {
            layers: layers.into_iter().collect(),
            ..Default::default()
        }
    }

    pub fn coords(mut self, coords: Coords) -> Self {
        self.coords = coords;
        self
    }

    pub fn erosion(mut self, erosion: Erosion) -> Self {
        self.erosion = Some(erosion);
        self
    }

    pub fn mask(mut self, mask: Mask) -> Self {
        self.mask = mask;
        self
    }

    pub fn ramp(mut self, ramp: Prop<Vec4>) -> Self {
        self.ramp = ramp;
        self
    }

    pub fn steps(mut self, steps: u32) -> Self {
        self.steps = steps;
        self
    }

    pub fn seeded(mut self, seeded: bool) -> Self {
        self.seeded = seeded;
        self
    }
}

#[cfg(feature = "serde")]
fn is_zero2(v: &Vec2) -> bool {
    *v == Vec2::ZERO
}

#[cfg(feature = "serde")]
fn is_one(v: &f32) -> bool {
    *v == 1.0
}

#[cfg(feature = "serde")]
fn is_default_mask(m: &Mask) -> bool {
    *m == Mask::default()
}

#[cfg(feature = "serde")]
fn is_white(p: &Prop<Vec4>) -> bool {
    *p == Prop::Const(Vec4::ONE)
}

/// The highest fresnel power (SFX-326).
pub const MAX_FRESNEL: f32 = 64.0;

/// What is wrong with `shade` (at `path`, e.g. `core.shade`), SFX-342: no layers or more than
/// [`MAX_LAYERS`], one step or more than [`MAX_STEPS`], a ramp reading another input than the
/// particle's age; SFX-326: a fresnel power outside `0..=MAX_FRESNEL` or a floor outside
/// `0..=1`.
pub fn problems(shade: &Shade, path: &str) -> Vec<ValidationError> {
    let mut out = Vec::new();
    let mut err = |p: String, message: String| out.push(ValidationError { path: p, message });
    if shade.layers.is_empty() || shade.layers.len() > MAX_LAYERS {
        err(
            format!("{path}.layers"),
            format!("{} layers, 1..={MAX_LAYERS}", shade.layers.len()),
        );
    }
    // SFX-326: the fresnel rim's power and floor (a file may hold anything; a NaN is
    // reported with every number that is not finite).
    let out_of = |v: f32, hi: f32| v.is_finite() && !(0.0..=hi).contains(&v);
    if out_of(shade.mask.fresnel, MAX_FRESNEL) {
        err(
            format!("{path}.mask.fresnel"),
            format!("{} is not in 0..={MAX_FRESNEL}", shade.mask.fresnel),
        );
    }
    if out_of(shade.mask.fresnel_floor, 1.0) {
        err(
            format!("{path}.mask.fresnel_floor"),
            format!("{} is not in 0..=1", shade.mask.fresnel_floor),
        );
    }
    if shade.steps == 1 || shade.steps > MAX_STEPS {
        err(
            format!("{path}.steps"),
            format!("{} steps: 0 (off) or 2..={MAX_STEPS}", shade.steps),
        );
    }
    let reads_other = match &shade.ramp {
        Prop::Const(_) => false,
        Prop::Curve { input, .. } => *input != Input::ParticleAgeNorm,
        Prop::Curve2 { outer, inner, .. } => {
            *outer != Input::ParticleAgeNorm || *inner != Input::ParticleAgeNorm
        }
    };
    if reads_other {
        err(
            format!("{path}.ramp"),
            "a ramp's curves read particle_age (the value, and the life for a curve of curves)"
                .into(),
        );
    }
    out
}

/// What one fragment of a shaded particle knows (SFX-322).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadeInput {
    /// The fragment's place on the quad, `0..1` on both axes.
    pub uv: Vec2,
    /// The particle's age in seconds and through its life.
    pub age: f32,
    pub age_norm: f32,
    pub seed: u32,
    /// The particle's `erode` channel's x (read when the stack was packed with one).
    pub erode: f32,
    /// How far the scene lies behind the fragment (world units; infinite without a depth
    /// prepass).
    pub gap: f32,
    /// How squarely the surface faces the camera, `|n · v|` (1 on a quad; SFX-326).
    pub facing: f32,
    /// The particle's colour.
    pub color: Vec4,
}

impl Default for ShadeInput {
    fn default() -> Self {
        ShadeInput {
            uv: Vec2::splat(0.5),
            age: 0.0,
            age_norm: 0.0,
            seed: 0,
            erode: 0.0,
            gap: f32::INFINITY,
            facing: 1.0,
            color: Vec4::ONE,
        }
    }
}

/// A stack laid out for the GPU: [`PACKED_VEC4S`] `vec4`s (SFX-323).
pub type Packed = [[f32; 4]; PACKED_VEC4S];

fn coords_index(c: Coords) -> f32 {
    match c {
        Coords::Uv => 0.0,
        Coords::Polar => 1.0,
    }
}

fn source_index(s: Source) -> f32 {
    match s {
        Source::Noise => 0.0,
        Source::Cells => 1.0,
        Source::Ridged => 2.0,
        Source::Stripes => 3.0,
        Source::Hexagons => 4.0,
        Source::Gradient => 5.0,
        Source::GradientY => 6.0,
        Source::Solid => 7.0,
    }
}

fn op_index(o: Op) -> f32 {
    match o {
        Op::Multiply => 0.0,
        Op::Add => 1.0,
        Op::Max => 2.0,
        Op::Min => 3.0,
        Op::Subtract => 4.0,
        Op::Screen => 5.0,
    }
}

fn ease_index(e: Ease) -> f32 {
    match e {
        Ease::Linear => 0.0,
        Ease::EaseIn => 1.0,
        Ease::EaseOut => 2.0,
        Ease::Smooth => 3.0,
    }
}

/// The source of index `i` (the packed number, the parameter tree's choice).
pub fn source_of(i: usize) -> Source {
    [
        Source::Noise,
        Source::Cells,
        Source::Ridged,
        Source::Stripes,
        Source::Hexagons,
        Source::Gradient,
        Source::GradientY,
        Source::Solid,
    ][i.min(SOURCES.len() - 1)]
}

pub fn op_of(i: usize) -> Op {
    [
        Op::Multiply,
        Op::Add,
        Op::Max,
        Op::Min,
        Op::Subtract,
        Op::Screen,
    ][i.min(OPS.len() - 1)]
}

pub fn ease_of(i: usize) -> Ease {
    [Ease::Linear, Ease::EaseIn, Ease::EaseOut, Ease::Smooth][i.min(EASES.len() - 1)]
}

pub fn coords_of(i: usize) -> Coords {
    if i == 1 { Coords::Polar } else { Coords::Uv }
}

/// The indices of the choices (the parameter tree's current values).
pub fn indices(l: &Layer) -> (usize, usize) {
    (source_index(l.source) as usize, op_index(l.op) as usize)
}

pub fn ease_index_of(e: Ease) -> usize {
    ease_index(e) as usize
}

pub fn coords_index_of(c: Coords) -> usize {
    coords_index(c) as usize
}

/// The whole-number repeat of a polar layer's x (at least 1).
fn period(scale_x: f32) -> f32 {
    scale_x.round().max(1.0)
}

/// `shade` laid out for the GPU (SFX-323), its erosion reading the custom channel at
/// `erode_channel` when there is one:
///
/// - `0`: (coords, layers, seeded, steps)
/// - `1`: (erosion on, from, to, ease)
/// - `2`: (softness, edge, the erode channel or −1, the ramp's rows)
/// - `3`: the edge colour
/// - `4`: (radial, edge, intersect, erosion solid)
/// - `5`: (fresnel, fresnel floor, 0, 0)
/// - `6 + 3l`: layer `l`'s (source, op, low, high), (scale x, scale y, rotate, twist), (pan x,
///   pan y, flow, the period of x: 0 or the polar repeat)
/// - [`RAMP_AT`]` + 16r + s`: the ramp's sample `s` of row `r`.
///
/// A stack with more than [`MAX_LAYERS`] layers packs the first ones; steps past
/// [`MAX_STEPS`] pack as [`MAX_STEPS`].
pub fn pack(shade: &Shade, erode_channel: Option<usize>) -> Packed {
    pack_on(shade, erode_channel, false)
}

/// [`pack`] for a surface whose `u` goes once around and meets itself (`wraps`:
/// [`surface::wraps`](crate::surface::wraps)): there a pattern layer neither turned nor twisted
/// has its x scale rounded to a whole number, which is also its period along x, so it joins
/// across the `u` seam as a polar layer does (SFX-319). Turned or twisted layers and the
/// gradients and the solid, which could not join, are packed as [`pack`] packs them.
pub fn pack_on(shade: &Shade, erode_channel: Option<usize>, wraps: bool) -> Packed {
    let mut p = [[0.0; 4]; PACKED_VEC4S];
    let n = shade.layers.len().min(MAX_LAYERS);
    let steps = if shade.steps >= 2 {
        shade.steps.min(MAX_STEPS) as f32
    } else {
        0.0
    };
    p[0] = [
        coords_index(shade.coords),
        n as f32,
        f32::from(u8::from(shade.seeded)),
        steps,
    ];
    let polar = shade.coords == Coords::Polar;
    let e = shade.erosion.unwrap_or_default();
    let rows = match &shade.ramp {
        Prop::Curve2 { .. } => RAMP_ROWS,
        _ => 1,
    };
    p[1] = [
        f32::from(u8::from(shade.erosion.is_some())),
        e.from,
        e.to,
        ease_index(e.ease),
    ];
    p[2] = [
        e.softness,
        e.edge,
        erode_channel.map_or(-1.0, |c| c as f32),
        rows as f32,
    ];
    p[3] = e.edge_color.to_array();
    p[4] = [
        shade.mask.radial,
        shade.mask.edge,
        shade.mask.intersect,
        f32::from(u8::from(e.solid)),
    ];
    p[5] = [shade.mask.fresnel, shade.mask.fresnel_floor, 0.0, 0.0];
    for (l, layer) in shade.layers.iter().take(n).enumerate() {
        let at = HEAD_VEC4S + l * LAYER_VEC4S;
        let joins = wraps
            && layer.rotate == 0.0
            && layer.twist == 0.0
            && !matches!(
                layer.source,
                Source::Gradient | Source::GradientY | Source::Solid
            );
        let (sx, per) = if polar || joins {
            let k = period(layer.scale.x);
            (k, k)
        } else {
            (layer.scale.x, 0.0)
        };
        p[at] = [
            source_index(layer.source),
            op_index(layer.op),
            layer.low,
            layer.high,
        ];
        p[at + 1] = [sx, layer.scale.y, layer.rotate, layer.twist];
        p[at + 2] = [layer.pan.x, layer.pan.y, layer.flow, per];
    }
    for r in 0..rows {
        let life = if rows > 1 {
            r as f32 / (rows - 1) as f32
        } else {
            0.0
        };
        for s in 0..RAMP_SAMPLES {
            let v = s as f32 / (RAMP_SAMPLES - 1) as f32;
            let c = match &shade.ramp {
                Prop::Const(c) => *c,
                Prop::Curve { curve, .. } => curve.eval(v),
                Prop::Curve2 { curves, .. } => curves.eval(life, v),
            };
            p[RAMP_AT + r * RAMP_SAMPLES + s] = c.to_array();
        }
    }
    p
}

/// [`look::hash01`](crate::look): a hash of `x` in `[0, 1)`.
fn hash01(x: u32) -> f32 {
    (crate::rng::hash_u32(x) >> 8) as f32 * (1.0 / 16_777_216.0)
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rotate(v: Vec2, turns: f32) -> Vec2 {
    let (s, c) = (turns * TAU).sin_cos();
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// A lattice index along x, wrapped to `0..period` when there is one (SFX-320).
fn wrap(i: i32, period: f32) -> u32 {
    if period > 0.0 {
        let p = period as i32;
        (((i % p) + p) % p) as u32
    } else {
        i as u32
    }
}

/// [`look::value_noise`](crate::look::value_noise) whose lattice repeats every `period` along
/// x (0: never); without a period the same numbers (SFX-320).
pub fn value_noise(x: f32, y: f32, period: f32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (ix, iy) = (fx as i32, fy as i32 as u32);
    let (x0, x1) = (wrap(ix, period), wrap(ix.wrapping_add(1), period));
    let corner = |cx: u32, j: u32| {
        hash01(crate::rng::hash_u32(
            cx ^ crate::rng::hash_u32(iy.wrapping_add(j)),
        ))
    };
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (ease(x - fx), ease(y - fy));
    let bottom = corner(x0, 0) + (corner(x1, 0) - corner(x0, 0)) * u;
    let top = corner(x0, 1) + (corner(x1, 1) - corner(x0, 1)) * u;
    bottom + (top - bottom) * v
}

/// [`look::fbm`](crate::look::fbm) over [`value_noise`] with a period along x (each octave's
/// lattice repeating at its frequency times the period).
pub fn fbm(x: f32, y: f32, period: f32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut f = 1.0;
    for o in 0..3 {
        let s = o as f32;
        sum += amp * value_noise(x * f + 17.3 * s, y * f + 9.1 * s, period * f);
        amp *= 0.5;
        f *= 2.0;
    }
    sum / 1.75
}

/// Gradient noise in about `-1..1` at `(x, y)`, its lattice repeating every `period` along x
/// (0: never): each corner's gradient points at the angle `hash01(hash_u32(cx ^ hash_u32(cy)))
/// · 2π` (the corner's value noise number), the corners' dot products blended as
/// [`value_noise`] blends, times √2.
pub fn gradient_noise(x: f32, y: f32, period: f32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (ix, iy) = (fx as i32, fy as i32 as u32);
    let (x0, x1) = (wrap(ix, period), wrap(ix.wrapping_add(1), period));
    let (tx, ty) = (x - fx, y - fy);
    let corner = |cx: u32, j: u32, dx: f32, dy: f32| {
        let a = hash01(crate::rng::hash_u32(
            cx ^ crate::rng::hash_u32(iy.wrapping_add(j)),
        )) * TAU;
        a.cos() * dx + a.sin() * dy
    };
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (ease(tx), ease(ty));
    let c00 = corner(x0, 0, tx, ty);
    let c10 = corner(x1, 0, tx - 1.0, ty);
    let c01 = corner(x0, 1, tx, ty - 1.0);
    let c11 = corner(x1, 1, tx - 1.0, ty - 1.0);
    let bottom = c00 + (c10 - c00) * u;
    let top = c01 + (c11 - c01) * u;
    (bottom + (top - bottom) * v) * std::f32::consts::SQRT_2
}

/// Ridged noise in `0..1`: three octaves of [`gradient_noise`] (as [`fbm`]'s: frequency ×2,
/// amplitude ×½, shifted by o·(17.3, 9.1)), each folded to `clamp(1 − |n|, 0, 1)⁸` (bright
/// thin ridges where the noise crosses 0), over 1.75.
pub fn ridged(x: f32, y: f32, period: f32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut f = 1.0;
    for o in 0..3 {
        let s = o as f32;
        let n = gradient_noise(x * f + 17.3 * s, y * f + 9.1 * s, period * f);
        let r = (1.0 - n.abs()).clamp(0.0, 1.0);
        let r2 = r * r;
        let r4 = r2 * r2;
        sum += amp * r4 * r4;
        amp *= 0.5;
        f *= 2.0;
    }
    sum / 1.75
}

/// `v` (an [`fbm`] value) through [`FBM_QUANTILES`]: the share of the noise below it, so the
/// result spreads evenly over `0..1` (SFX-320).
pub fn equalize(v: f32) -> f32 {
    let q = FBM_QUANTILES;
    if v <= q[0] {
        return 0.0;
    }
    for i in 0..32 {
        if v < q[i + 1] {
            return (i as f32 + (v - q[i]) / (q[i + 1] - q[i])) / 32.0;
        }
    }
    1.0
}

/// The distance to the nearest of one random point in each unit cell (cells along x repeating
/// every `period`), at most 1.
pub fn cells(x: f32, y: f32, period: f32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let mut best = 1.0f32;
    for j in -1..=1 {
        for i in -1..=1 {
            let cx = fx + i as f32;
            let cy = fy + j as f32;
            let k = crate::rng::hash_u32(
                wrap(cx as i32, period) ^ crate::rng::hash_u32(cy as i32 as u32),
            );
            let px = cx + hash01(k);
            let py = cy + hash01(k ^ 0x68e3_1da4);
            let (dx, dy) = (x - px, y - py);
            best = best.min((dx * dx + dy * dy).sqrt());
        }
    }
    best
}

/// `x` modulo `m`, floored (as GLSL's `mod`).
fn fmod(x: f32, m: f32) -> f32 {
    x - m * (x / m).floor()
}

/// A hexagon grid of unit spacing (vertical edges): 1 at a cell's centre, 0 on its edges.
pub fn hexagons(x: f32, y: f32) -> f32 {
    let (sx, sy) = (1.0, 1.732_050_8);
    let a = Vec2::new(fmod(x, sx) - 0.5 * sx, fmod(y, sy) - 0.5 * sy);
    let b = Vec2::new(
        fmod(x - 0.5 * sx, sx) - 0.5 * sx,
        fmod(y - 0.5 * sy, sy) - 0.5 * sy,
    );
    let g = if a.dot(a) < b.dot(b) { a } else { b };
    let d = g.x.abs().max(0.5 * g.x.abs() + 0.866_025_4 * g.y.abs());
    (1.0 - 2.0 * d).clamp(0.0, 1.0)
}

/// Source `src` (its packed index) at `c` in a layer's coordinates.
fn source(src: f32, c: Vec2, period: f32) -> f32 {
    match src as u32 {
        0 => equalize(fbm(c.x, c.y, period)),
        1 => cells(c.x, c.y, period),
        2 => ridged(c.x, c.y, period),
        3 => 0.5 - 0.5 * (TAU * c.x).cos(),
        4 => hexagons(c.x, c.y),
        5 => c.x.clamp(0.0, 1.0),
        6 => c.y.clamp(0.0, 1.0),
        _ => 1.0,
    }
}

fn combine(op: f32, a: f32, b: f32) -> f32 {
    let v = match op as u32 {
        0 => a * b,
        1 => a + b,
        2 => a.max(b),
        3 => a.min(b),
        4 => a - b,
        _ => 1.0 - (1.0 - a) * (1.0 - b),
    };
    v.clamp(0.0, 1.0)
}

fn ease(e: f32, t: f32) -> f32 {
    match e as u32 {
        0 => t,
        1 => t * t,
        2 => 1.0 - (1.0 - t) * (1.0 - t),
        _ => t * t * (3.0 - 2.0 * t),
    }
}

/// The layers' coordinates at `d` (the quad's point in `[-1, 1]²`) for layer `l` (SFX-319).
fn layer_coords(p: &Packed, l: usize, d: Vec2, inp: &ShadeInput) -> Vec2 {
    let at = HEAD_VEC4S + l * LAYER_VEC4S;
    let [sx, sy, turn, twist] = p[at + 1];
    let [px, py, flow, per] = p[at + 2];
    let dt = rotate(d, twist * d.length());
    let mut c = if p[0][0] == 1.0 {
        Vec2::new(dt.y.atan2(dt.x) / TAU + 0.5, dt.length())
    } else {
        dt * 0.5 + Vec2::splat(0.5)
    };
    // Polar: the turn adds to the angle (a whole turn is 1), so the seam stays whole.
    c = if p[0][0] == 1.0 {
        c + Vec2::new(turn, 0.0)
    } else {
        rotate(c, turn)
    };
    c += Vec2::new(px, py) * inp.age;
    c *= Vec2::new(sx, sy);
    // The seed moves the patterns, not the gradients (nor the solid), which would clamp to 1.
    let pattern = p[at][0] < GRADIENT_INDEX;
    if p[0][2] != 0.0 && pattern {
        let k = (l as u32).wrapping_mul(0x9e37_79b9);
        c += Vec2::new(
            hash01(inp.seed ^ 0x1656_67b1 ^ k),
            hash01(inp.seed ^ 0xd3a2_646c ^ k),
        ) * SEED_RANGE;
    }
    if flow != 0.0 {
        let fx = fbm(c.x + 3.1, c.y + 7.7, per) - 0.5;
        let fy = fbm(c.x + 11.3, c.y + 1.9, per) - 0.5;
        c += Vec2::new(fx, fy) * (2.0 * flow);
    }
    c
}

/// The stack's value at a fragment before erosion: its layers joined (SFX-319, SFX-320).
pub fn stack_value(p: &Packed, inp: &ShadeInput) -> f32 {
    let d = inp.uv * 2.0 - Vec2::ONE;
    let n = (p[0][1] as usize).min(MAX_LAYERS);
    let mut acc = 0.0;
    for l in 0..n {
        let at = HEAD_VEC4S + l * LAYER_VEC4S;
        let [src, op, low, high] = p[at];
        let c = layer_coords(p, l, d, inp);
        let s = source(src, c, p[at + 2][3]);
        let s = if (high - low).abs() < 1e-6 {
            if s >= low { 1.0 } else { 0.0 }
        } else {
            ((s - low) / (high - low)).clamp(0.0, 1.0)
        };
        acc = if l == 0 { s } else { combine(op, acc, s) };
    }
    acc
}

/// The erosion's (keep, band) at stack value `v` (SFX-321): with the threshold `th` (the
/// channel's, else `from → to` eased over the life), `s = max(softness, 0.001)` and
/// `t = th·(1 + s) − s`: `keep = smoothstep(t, t + s, v)`, and with an edge `band = keep ·
/// (1 − smoothstep(t + s, t + s + edge, v)) · clamp(t/s + 1, 0, 1)`.
pub fn erosion_terms(p: &Packed, v: f32, inp: &ShadeInput) -> (f32, f32) {
    if p[1][0] == 0.0 {
        return (1.0, 0.0);
    }
    let [_, from, to, e] = p[1];
    let [softness, edge, channel, _] = p[2];
    let th = if channel >= 0.0 {
        inp.erode
    } else {
        from + (to - from) * ease(e, inp.age_norm.clamp(0.0, 1.0))
    };
    let s = softness.max(1e-3);
    let t = th * (1.0 + s) - s;
    let keep = smoothstep(t, t + s, v);
    let band = if edge > 0.0 {
        keep * (1.0 - smoothstep(t + s, t + s + edge, v)) * (t / s + 1.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (keep, band)
}

/// The masks' product at the quad's point `d` (`[-1, 1]²`) facing the camera by `facing`
/// (SFX-322, SFX-326).
fn mask(p: &Packed, d: Vec2, facing: f32) -> f32 {
    let [radial, edge, _, _] = p[4];
    let mut m = 1.0;
    if radial > 0.0 {
        m *= 1.0 - smoothstep(1.0 - radial, 1.0, d.length());
    }
    if edge > 0.0 {
        m *= 1.0 - smoothstep(1.0 - edge, 1.0, d.x.abs());
    }
    let [fresnel, floor, _, _] = p[5];
    if fresnel > 0.0 {
        let rim = (1.0 - facing.clamp(0.0, 1.0)).powf(fresnel);
        m *= floor + (1.0 - floor) * rim;
    }
    m
}

/// The ramp's colour at value `v` and life `age_norm` (bilinear in the packed table; a
/// volume's steps are coloured by it, SFX-337).
pub fn ramp(p: &Packed, v: f32, age_norm: f32) -> Vec4 {
    let rows = (p[2][3] as usize).clamp(1, RAMP_ROWS);
    let row_at = age_norm.clamp(0.0, 1.0) * (rows - 1) as f32;
    let r0 = (row_at.floor() as usize).min(rows - 1);
    let r1 = (r0 + 1).min(rows - 1);
    let fr = row_at - r0 as f32;
    let s_at = v.clamp(0.0, 1.0) * (RAMP_SAMPLES - 1) as f32;
    let s0 = (s_at.floor() as usize).min(RAMP_SAMPLES - 1);
    let s1 = (s0 + 1).min(RAMP_SAMPLES - 1);
    let fs = s_at - s0 as f32;
    let at = |r: usize, s: usize| Vec4::from_array(p[RAMP_AT + r * RAMP_SAMPLES + s]);
    let a = at(r0, s0).lerp(at(r0, s1), fs);
    let b = at(r1, s0).lerp(at(r1, s1), fs);
    a.lerp(b, fr)
}

/// A fragment of a packed stack (SFX-322): its premultiplied colour and its alpha `[r, g, b,
/// a]`. The value `v` is the stack's, eroded (`keep`, or `v · keep`), masked, raised to the
/// intersection's glow, posterized; then `A = colour.a · ramp.a · v` and `P = colour.rgb ·
/// ramp.rgb · A`, and the erosion's band adds `edge.rgb · band · mask · edge.a · colour.a` to
/// `P` and as much coverage to `A` (`A + b(1 − A)`). The shader draws `particle_output(P / A,
/// A)` (premultiplied `P`, or additive `P` with no alpha).
pub fn evaluate_packed(p: &Packed, inp: &ShadeInput) -> [f32; 4] {
    let d = inp.uv * 2.0 - Vec2::ONE;
    let v = stack_value(p, inp);
    let (keep, band) = erosion_terms(p, v, inp);
    let mut value = if p[4][3] != 0.0 { keep } else { v * keep };
    let m = mask(p, d, inp.facing);
    value *= m;
    let intersect = p[4][2];
    if intersect > 0.0 && inp.gap.is_finite() {
        value = value.max(1.0 - (inp.gap / intersect).clamp(0.0, 1.0));
    }
    let steps = p[0][3];
    if steps >= 2.0 {
        value = (value * steps).floor().min(steps - 1.0) / (steps - 1.0);
    }
    let col = ramp(p, value, inp.age_norm);
    let a = inp.color.w * col.w * value;
    let mut rgb = inp.color.truncate() * col.truncate() * a;
    let eb = band * m * p[3][3] * inp.color.w;
    rgb += Vec3::new(p[3][0], p[3][1], p[3][2]) * eb;
    let alpha = a + eb * (1.0 - a);
    [rgb.x, rgb.y, rgb.z, alpha]
}

/// [`evaluate_packed`] of `shade` packed with `erode` read from a channel when `inp.erode` is
/// to be used (`erode_channel`).
pub fn evaluate(shade: &Shade, erode_channel: bool, inp: &ShadeInput) -> [f32; 4] {
    evaluate_packed(&pack(shade, erode_channel.then_some(0)), inp)
}

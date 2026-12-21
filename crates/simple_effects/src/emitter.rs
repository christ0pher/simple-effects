//! Emitter definitions (spec `simple_effects.md` SFX-006..SFX-009, SFX-011, SFX-090,
//! SFX-095): where particles start ([`Shape`]), which way they go, how many (by time, by bursts
//! and by the distance the emitter travels), how long they live and how they look.

use crate::batch::MAX_CUSTOM;
use crate::curve::Curve;
use crate::field::Field;
use crate::prop::{Input, Prop};
use crate::quick::Quick;
pub use crate::shape::{Aim, MeshSurface, Sampling, Shape};
use glam::{Vec3, Vec4};
use std::collections::BTreeMap;

/// A burst: `count` particles when the instance's age passes `time`, again every `repeat`
/// seconds after that when set (SFX-008), each repeat later and larger or smaller at random by
/// `repeat_jitter` and `count_jitter` (SFX-115).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Burst {
    pub time: f32,
    pub count: u32,
    pub repeat: Option<f32>,
    /// How late in its repeat interval a firing may come, `0..=1` of `repeat` (SFX-115).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_zero")
    )]
    pub repeat_jitter: f32,
    /// How much a firing's count varies, `count · (1 ± count_jitter)` (SFX-115).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_zero")
    )]
    pub count_jitter: f32,
}

/// How a particle's quad faces the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub enum Facing {
    /// A square facing the camera, turned by the particle's rotation.
    Camera,
    /// Long along the particle's velocity as seen from the camera, `1 + stretch·|v|` times its
    /// size, `size` wide.
    Velocity { stretch: f32 },
    /// A band through the particles in the order they were born, `size` wide, facing the
    /// camera (SFX-123): each particle's quad runs to the next one, unless they are further
    /// apart than `max_link` (when positive), which breaks the band there.
    Ribbon { max_link: f32 },
    /// A square lying in a fixed plane whose normal is `normal` (SFX-142): in the effect's own
    /// space (turning with it) when `local`, else in the world. Shockwave rings, ground
    /// decals, splashes; turned in the plane by the particle's rotation.
    Axis { normal: Vec3, local: bool },
    /// A square lying across the particle's velocity (SFX-145): its normal is the velocity's
    /// direction and its right the particle's own axis, kept from step to step so it never
    /// flips. A sphere of outward particles tiles its shell. With `viewing_angle_fade` above 0
    /// a quad fades out as it turns edge-on to the camera: its alpha times `t²`, `t` the
    /// `|cos|` of the angle between its normal and the view over `viewing_angle_fade`.
    Perp {
        #[cfg_attr(feature = "serde", serde(default))]
        viewing_angle_fade: f32,
    },
}

/// How far a particle's quad reaches from its centre (SFX-173, pure): a bound on the distance to
/// any corner the vertex stage places for a particle of `size` moving at `speed`, sizes in
/// world units.
pub fn quad_reach(facing: Facing, size: f32, speed: f32) -> f32 {
    let s = size.abs();
    match facing {
        Facing::Camera | Facing::Axis { .. } | Facing::Perp { .. } => {
            s * std::f32::consts::FRAC_1_SQRT_2
        }
        Facing::Velocity { stretch } => (s * (1.0 + stretch * speed)).abs() + 0.5 * s,
        Facing::Ribbon { .. } => 0.5 * s,
    }
}

/// [`quad_reach`] with the velocity facing's own length (SFX-356): `length` its
/// [`QuadLength::ratio`], a bound while the channel stays within `0..=1`.
pub fn quad_reach_long(facing: Facing, length: Option<f32>, size: f32, speed: f32) -> f32 {
    match (facing, length) {
        (Facing::Velocity { stretch }, Some(ratio)) => {
            let s = size.abs();
            (s * ratio).abs() + (stretch * speed).abs() + 0.5 * s
        }
        _ => quad_reach(facing, size, speed),
    }
}

impl Facing {
    /// Whether the facing carries each particle's axis in the batch (SFX-145): the perp facing.
    pub fn is_perp(&self) -> bool {
        matches!(self, Facing::Perp { .. })
    }

    /// Whether the batch carries a `vec4` after the custom channels (SFX-145, SFX-183): the
    /// perp facing's axis, or a ribbon's place along its band.
    pub fn has_extra(&self) -> bool {
        matches!(self, Facing::Perp { .. } | Facing::Ribbon { .. })
    }
}

/// What a ribbon emitter's band runs through (SFX-184).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Strip {
    /// Its live particles, oldest first (SFX-123).
    #[default]
    Particles,
    /// Its own origin recorded every `spacing` units for `length` seconds, then its current one.
    Trail { length: f32, spacing: f32 },
    /// `segments + 1` joints from its origin to `to` (in the instance's local space).
    Beam { to: Vec3, segments: u32 },
}

/// How an emitter's particles move (SFX-180): stepped by their fields each update, or by the
/// exact solution of their gravity, drag and air (the same at any frame rate).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Motion {
    #[default]
    Stepped,
    Closed,
}

/// How an emitter counts and places its particles (SFX-169, SFX-170).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Emission {
    /// The rate carries its fraction; bursts fire at their times (SFX-007, SFX-008).
    #[default]
    Carry,
    /// Alchemy's: counted from the last emit, keys in the count, spread back to it.
    Alchemy,
}

impl Emission {
    /// The default, left out of files.
    pub fn is_carry(&self) -> bool {
        *self == Emission::Carry
    }
}

/// The frame an emitter's gravity and air wind point in (SFX-168).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FieldSpace {
    /// World-space vectors.
    #[default]
    World,
    /// The instance's frame: turned by its rotation each update.
    Effect,
}

impl FieldSpace {
    /// The default, left out of files.
    pub fn is_world(&self) -> bool {
        *self == FieldSpace::World
    }
}

/// Whether a vector is zero (an orientation left out of files, SFX-167).
pub fn is_zero_vec3(v: &Vec3) -> bool {
    *v == Vec3::ZERO
}

/// Where an emitter's particles live (SFX-144).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Space {
    /// In the world: once emitted, a particle no longer follows the instance.
    #[default]
    World,
    /// In the instance's own frame: simulated there, drawn through the instance's current
    /// transform, so the particles turn and move with it.
    Local,
}

impl Space {
    /// The default, left out of files.
    pub fn is_world(&self) -> bool {
        *self == Space::World
    }
}

/// Where an emitter's particles are simulated (SFX-146).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Simulation {
    /// On the CPU, by the core: every feature, a step per particle each update.
    #[default]
    Cpu,
    /// On the GPU where an adapter can (a compute pass) and the emitter needs nothing the CPU
    /// must see of its particles ([`crate::gpu::unsupported`]); else on the CPU as `Cpu`.
    Gpu,
}

impl Simulation {
    /// The default, left out of files.
    pub fn is_cpu(&self) -> bool {
        *self == Simulation::Cpu
    }
}

/// How an emitter takes the level of detail (SFX-347).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum LodMode {
    /// Its counts scaled by the factor (SFX-007, SFX-163).
    #[default]
    Scale,
    /// All or nothing: any factor above 0 counts as 1, and at 0 the emitter pauses (on the
    /// CPU: its particles neither move, age nor are drawn, and go on once the factor rises).
    Pause,
}

impl LodMode {
    /// The default, left out of files.
    pub fn is_scale(&self) -> bool {
        *self == LodMode::Scale
    }
}

/// How an emitter's particles blend into the image (SFX-020).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Blend {
    /// Added to the image, `(rgb·a, 0)`: glows, never darkens.
    #[default]
    Add,
    /// Premultiplied alpha, `(rgb·a, a)`.
    Premultiplied,
    /// Plain alpha blending, `(rgb, a)`.
    Alpha,
}

/// Which of an emitter's events the effect reports (SFX-189).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct EmitterEvents {
    /// Each particle emitted.
    pub birth: bool,
    /// Each particle that dies (its lifetime ends, or a field kills it).
    pub death: bool,
    /// Each firing of one of its bursts.
    pub burst: bool,
}

impl EmitterEvents {
    /// None reported.
    pub fn is_off(&self) -> bool {
        !(self.birth || self.death || self.burst)
    }
}

/// The event an effect spawn rule follows (SFX-191).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SpawnOn {
    /// Each particle emitted.
    Birth,
    /// Each particle that dies.
    #[default]
    Death,
    /// Each burst firing.
    Burst,
}

/// An effect spawned at an emitter's events (SFX-191).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct EffectSpawn {
    #[cfg_attr(feature = "serde", serde(default))]
    pub on: SpawnOn,
    /// The effect's name (empty, the default: nothing is spawned).
    #[cfg_attr(feature = "serde", serde(default))]
    pub effect: String,
    /// Each `every`th event (1: each), counted since the instance started.
    #[cfg_attr(feature = "serde", serde(default = "one_u32"))]
    pub every: u32,
    /// At most so many spawns in one update (0: none).
    #[cfg_attr(feature = "serde", serde(default = "four_u32"))]
    pub limit: u32,
}

#[cfg(feature = "serde")]
fn four_u32() -> u32 {
    4
}

impl Default for EffectSpawn {
    fn default() -> Self {
        EffectSpawn {
            on: SpawnOn::Death,
            effect: String::new(),
            every: 1,
            limit: 4,
        }
    }
}

impl EffectSpawn {
    /// Whether it follows events of `kind`.
    pub fn follows(&self, kind: &crate::effect::ParticleEventKind) -> bool {
        use crate::effect::ParticleEventKind as K;
        matches!(
            (self.on, kind),
            (SpawnOn::Birth, K::Birth)
                | (SpawnOn::Death, K::Death)
                | (SpawnOn::Burst, K::Burst { .. })
        )
    }
}

impl EmitterDef {
    /// Whether its births, deaths or bursts are gathered this update: reported (SFX-189) or
    /// followed by a spawn rule (SFX-191).
    pub fn gathers(&self, on: SpawnOn) -> bool {
        let reported = match on {
            SpawnOn::Birth => self.events.birth,
            SpawnOn::Death => self.events.death,
            SpawnOn::Burst => self.events.burst,
        };
        reported || self.spawn_effects.iter().any(|r| r.on == on)
    }

    /// Whether it reports events of `kind` (SFX-189).
    pub fn reports(&self, kind: &crate::effect::ParticleEventKind) -> bool {
        use crate::effect::ParticleEventKind as K;
        match kind {
            K::Birth => self.events.birth,
            K::Death => self.events.death,
            K::Burst { .. } => self.events.burst,
        }
    }
}

/// The size an emitter's draw is rendered at (SFX-177): the camera's, half or a quarter of it
/// (large soft smoke and dust bound by the fill rate), composited over the frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Resolution {
    #[default]
    Full,
    Half,
    Quarter,
}

impl Resolution {
    /// The camera's size divided by this: 1, 2 or 4.
    pub fn divisor(self) -> u32 {
        match self {
            Resolution::Full => 1,
            Resolution::Half => 2,
            Resolution::Quarter => 4,
        }
    }
}

/// How an emitter's particles are drawn: the look by name with its numbers, the facing and the
/// blending (SFX-075).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Appearance {
    /// The look the adapter draws this emitter with: a built-in one ([`crate::look::NAMES`]:
    /// `soft_glow`, `streak`, `star`, `beam`, `flame`; older names are aliases) or one the app
    /// registered. Files of SE0..SE1c call it `material`.
    #[cfg_attr(feature = "serde", serde(alias = "material"))]
    pub look: String,
    /// The look's numbers by name (`Appearance::params["core"]`, path `<emitter>.look.core`); a
    /// number left out is the look's default ([`crate::look::LookParam::default`]). Left out of
    /// files when empty.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub params: BTreeMap<String, f32>,
    pub facing: Facing,
    /// `Add` when a data file leaves it out.
    #[cfg_attr(feature = "serde", serde(default))]
    pub blend: Blend,
    /// A ribbon's texture coordinate along its band (SFX-185); `Profile` (the default) is left
    /// out of files.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_default")
    )]
    pub ribbon_uv: crate::ribbon::RibbonUv,
    /// Whether a ribbon through particles goes on from its newest one to where that one was born
    /// (SFX-358, [`crate::ribbon::lead`]), so it stays attached to a moving source between
    /// births; `false` (the default) is left out of files.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_default")
    )]
    pub ribbon_lead: bool,
    /// The size the draw is rendered at (SFX-177); `Full` (the default) is left out of files.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_default")
    )]
    pub resolution: Resolution,
    /// Draw the particles back to front (SFX-186); `Off` (the default) is left out of files.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_default")
    )]
    pub sort: crate::sort::ParticleSort,
    /// Soft particles (SFX-124): fragments fade out over this distance in front of the scene
    /// behind them, so quads do not cut hard lines where they meet geometry; 0 (the default,
    /// left out of files) is off. Needs a camera with a depth prepass.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_zero")
    )]
    pub soft: f32,
    /// The image a texture-reading look draws (the `sprite` look's texture or flipbook atlas,
    /// SFX-125): an asset path the adapter loads; empty (the default, left out of files) for
    /// none.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "String::is_empty")
    )]
    pub texture: String,
    /// A look's second image (the `six_way` look's lightmap from the left, the bottom and the
    /// front, SFX-132): an asset path; empty (the default, left out of files) for none.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "String::is_empty")
    )]
    pub texture2: String,
    /// Lit particles (SFX-130): how much the scene's lights (and its environment light) light
    /// the particles, `0` (the default, left out of files) unlit, `1` fully lit.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_zero")
    )]
    pub lit: f32,
    /// Rounded lighting (SFX-131): how far a lit particle is lit as a ball instead of a flat
    /// sheet, `0` (the default, left out of files) flat, `1` a ball, so a light from the side
    /// brightens that side of each particle. Only matters with `lit` above 0.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_zero")
    )]
    pub rounded: f32,
    /// Screen-space size (SFX-143): the particle's size is in pixels on the screen, the same at
    /// any distance; off (the default, left out of files) it is in world units.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub screen_size: bool,
    /// Near-camera fade (SFX-152): particles fade out as their view depth comes within a few of
    /// their own sizes of the camera, so big puffs flown through cost no fill rate; off (the
    /// default, left out of files while both numbers are 0) they are drawn at any depth.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "NearFade::is_default")
    )]
    pub near_fade: NearFade,
    /// How the velocity facing lays its quad (SFX-156..SFX-158): along the velocity seen from
    /// the camera at full length and centred on the particle (the default, left out of files),
    /// or along the velocity in the world (foreshortened), from the particle forward, faded as
    /// it turns end-on. Only with `Facing::Velocity`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "VelocityAxis::is_default")
    )]
    pub velocity_axis: VelocityAxis,
    /// Mesh particles (SFX-193): each particle draws this mesh instead of a quad; `None` (the
    /// default, left out of files) draws quads.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub mesh: Option<crate::mesh_particle::ParticleMesh>,
    /// Self-shadowing (SFX-209): the particles shadow each other toward one light, so a puff
    /// deep in the cloud or on its far side receives less of it; `None` (the default, left out
    /// of files) is off. Shades only lit quads (`lit` above 0).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub self_shadow: Option<crate::self_shadow::SelfShadow>,
    /// The shade stack (SFX-342): a surface shader described as data that replaces the look
    /// (`None`, the default, left out of files: the look draws). A mesh emitter keeps its
    /// mesh material.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub shade: Option<crate::shade::Shade>,
}

/// How [`Facing::Velocity`] lays a particle's quad (SFX-156..SFX-158). The default is the
/// velocity facing as it always was.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct VelocityAxis {
    /// The long axis along the particle's velocity in the world (SFX-156): seen at an angle `θ`
    /// to it, its drawn length is `length · sin θ`, end-on a sliver, and a particle whose side
    /// is degenerate (the camera on its velocity's line) draws nothing. Off: along the velocity
    /// projected on the view plane, at full length.
    pub world: bool,
    /// Where the quad sits on its particle (SFX-157).
    pub anchor: VelocityAnchor,
    /// The fade as the velocity turns toward or away from the camera (SFX-158); `None`: off.
    pub end_on_fade: Option<EndOnFade>,
    /// The quad's length given by itself, whatever the speed (SFX-356); `None`: by the facing's
    /// stretch alone.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub length: Option<QuadLength>,
}

/// A velocity-facing quad's length (SFX-356): `size · ratio · x + stretch · |v|` (with the
/// projected axis `|v|` is the speed across the view), `x` the first
/// number of the particle's custom channel `channel` (1 without one), so the length can have a
/// curve of its own over the particle's life. Keep `x` within `0..=1`: `ratio` then bounds the
/// length for culling.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct QuadLength {
    /// How many times its size the quad is long.
    pub ratio: f32,
    /// The index of the custom channel that scales it (SFX-014); past the emitter's channels:
    /// as `None`.
    #[cfg_attr(feature = "serde", serde(default))]
    pub channel: Option<u32>,
}

impl QuadLength {
    /// `ratio` times the size, for every particle alike.
    pub fn of(ratio: f32) -> Self {
        QuadLength {
            ratio,
            channel: None,
        }
    }
}

impl VelocityAxis {
    /// The velocity facing as it always was (left out of files and Rust snippets).
    pub fn is_default(&self) -> bool {
        *self == VelocityAxis::default()
    }
}

/// Where a velocity-facing quad sits on its particle (SFX-157).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum VelocityAnchor {
    /// Centred on the particle.
    #[default]
    Centre,
    /// From the particle forward along its velocity: the particle at the quad's tail.
    Tail,
    /// From half the quad's width before the particle back along its velocity: a round sprite
    /// stretched backward only (SFX-357).
    Head,
}

/// A velocity-facing quad's fade as its velocity turns end-on to the camera (SFX-158), over
/// `c = |cos|` of the angle between the velocity and the direction from the camera to the
/// particle: `c > cull` draws nothing, `c > fade` multiplies the alpha by `((cull − c) ·
/// scale)²`. `scale = 1 / (cull − fade)` makes the fade continuous.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct EndOnFade {
    pub cull: f32,
    pub fade: f32,
    pub scale: f32,
}

impl EndOnFade {
    /// Culled within `cull_deg` of end-on, fading from `fade_deg` (degrees, `fade_deg >
    /// cull_deg`): `cull = cos cull_deg`, `fade = cos fade_deg`, `scale = 1 / (cull − fade)`.
    pub fn from_degrees(cull_deg: f32, fade_deg: f32) -> Self {
        let cull = cull_deg.to_radians().cos();
        let fade = fade_deg.to_radians().cos();
        EndOnFade {
            cull,
            fade,
            scale: 1.0 / (cull - fade),
        }
    }
}

impl Default for EndOnFade {
    /// Culled within 10° of end-on, fading from 30°.
    fn default() -> Self {
        EndOnFade::from_degrees(10.0, 30.0)
    }
}

/// Lengths at or below this are degenerate for the world velocity axis (SFX-156, SFX-158).
pub const VELOCITY_TINY: f32 = 1e-6;

/// What the velocity facing draws for one particle (SFX-156..SFX-158), as the vertex shader
/// computes it: corner `(x, y)` in `[−0.5, 0.5]²` at `centre + side · x + along · y`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VelocityQuad {
    /// The camera-facing square (the projected axis of a particle too slow across the view),
    /// its alpha times `alpha`.
    Square { alpha: f32 },
    /// A quad `side` wide and `along` long (full vectors), its alpha times `alpha`.
    Quad {
        centre: Vec3,
        side: Vec3,
        along: Vec3,
        alpha: f32,
    },
    /// Nothing drawn.
    Nothing,
}

/// `v / |v|`, or `+Y` when `|v|` is at most [`VELOCITY_TINY`] (or not finite).
pub(crate) fn unit_or_up(v: Vec3) -> Vec3 {
    let l = v.length();
    if l > VELOCITY_TINY && l.is_finite() {
        v / l
    } else {
        Vec3::Y
    }
}

/// The velocity facing's quad (SFX-156..SFX-158) for a particle at `pos` moving at `vel`, of
/// world size `size`, its facing's `stretch`, seen from `camera`:
/// 1. with an end-on fade, `c = |v̂ · d̂|` (`v̂`, `d̂ = (pos − camera)` normalized, `+Y` when not
///    longer than [`VELOCITY_TINY`]): `c > cull` draws nothing, `c > fade` gives `alpha =
///    ((cull − c) · scale)²`, else 1;
/// 2. the length `size · (1 + stretch · |vel|)`, or with a [`QuadLength`] `size · ratio +
///    stretch · |v|` (SFX-356; `v` below with the projected axis, else `vel`; a channel's `x` is
///    the caller's: `ratio · x`), the width `size`;
/// 3. world axis: `along = v̂ · length`, `side = normalize(v̂ × (camera − pos)) · size`, nothing
///    when that cross product is not longer than [`VELOCITY_TINY`]; projected (as always): the
///    velocity across the view `v = vel − t (vel · t)`, `t = normalize(camera − pos)`; above
///    `1e−5` long `along = v̂ · length`, `side = normalize(v̂ × t) · size`, else the square;
/// 4. the centre `pos`, or `pos + along / 2` anchored at the tail, or `pos + (size · v̂ − along) / 2`
///    at the head (SFX-357).
pub fn velocity_quad(
    pos: Vec3,
    vel: Vec3,
    size: f32,
    stretch: f32,
    camera: Vec3,
    axis: VelocityAxis,
) -> VelocityQuad {
    let mut alpha = 1.0;
    if let Some(f) = axis.end_on_fade {
        let c = unit_or_up(vel).dot(unit_or_up(pos - camera)).abs();
        if c > f.cull {
            return VelocityQuad::Nothing;
        }
        if c > f.fade {
            let k = (f.cull - c) * f.scale;
            alpha = k * k;
        }
    }
    let length = |across: f32| match axis.length {
        Some(l) => size * l.ratio + stretch * across,
        None => size * (1.0 + stretch * vel.length()),
    };
    let (dir, side, length) = if axis.world {
        let dir = unit_or_up(vel);
        let cross = dir.cross(camera - pos);
        let l = cross.length();
        if l.is_nan() || l <= VELOCITY_TINY {
            return VelocityQuad::Nothing;
        }
        (dir, cross / l, length(vel.length()))
    } else {
        let t = (camera - pos).normalize();
        let v = vel - t * vel.dot(t);
        let speed = v.length();
        if speed.is_nan() || speed <= 1e-5 {
            return VelocityQuad::Square { alpha };
        }
        let dir = v / speed;
        (dir, dir.cross(t).normalize(), length(speed))
    };
    let along = dir * length;
    let centre = match axis.anchor {
        VelocityAnchor::Centre => pos,
        VelocityAnchor::Tail => pos + along * 0.5,
        VelocityAnchor::Head => pos + (dir * size - along) * 0.5,
    };
    VelocityQuad::Quad {
        centre,
        side: side * size,
        along,
        alpha,
    }
}

/// The near-camera fade of an emitter's particles (SFX-152), both numbers in particle sizes: a
/// particle is invisible at a view depth of `start` sizes or less and fully drawn from `start +
/// length` sizes on, linear between. `length` 0 (the default) is off.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct NearFade {
    /// Where the fade reaches 0, in sizes from the camera.
    pub start: f32,
    /// Over how many sizes it fades in after `start`; 0 or less: off.
    pub length: f32,
}

impl NearFade {
    /// Fade out within `start` sizes, fully drawn from `start + length` sizes.
    pub const fn new(start: f32, length: f32) -> Self {
        NearFade { start, length }
    }

    /// Both numbers 0 (left out of files and Rust snippets).
    pub fn is_default(&self) -> bool {
        *self == NearFade::default()
    }

    /// Whether it changes nothing (`length` not positive).
    pub fn is_off(&self) -> bool {
        self.length.is_nan() || self.length <= 0.0
    }
}

/// A particle's near-camera fade (SFX-152) at view depth `depth` with world size `size`:
/// `clamp((depth − start·s) / (length·s), 0, 1)`, `s = |size|`; 1 when the fade is off, `length·s`
/// is not positive or any number is NaN.
pub fn near_fade(depth: f32, size: f32, fade: NearFade) -> f32 {
    let s = size.abs();
    let len = fade.length * s;
    if len.is_nan() || len <= 0.0 || depth.is_nan() || fade.start.is_nan() {
        return 1.0;
    }
    ((depth - fade.start * s) / len).clamp(0.0, 1.0)
}

/// Fragments whose contribution is at most this are discarded (SFX-153).
pub const DISCARD_BELOW: f32 = 1.0 / 65536.0;

/// Whether a fragment's output `out` (as `particle_output` wrote it for `blend`) adds anything to
/// the target (SFX-153): the largest of what the blend takes from it above [`DISCARD_BELOW`]:
/// the colour when added, the colour and the alpha when premultiplied, the alpha when alpha
/// blended. NaN adds (it is not discarded).
pub fn fragment_adds(out: [f32; 4], blend: Blend) -> bool {
    let rgb = out[0].max(out[1]).max(out[2]);
    let m = match blend {
        Blend::Add => rgb,
        Blend::Premultiplied => rgb.max(out[3]),
        Blend::Alpha => out[3],
    };
    m.is_nan() || m > DISCARD_BELOW
}

#[cfg(feature = "serde")]
fn is_false(b: &bool) -> bool {
    !*b
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            look: crate::look::SOFT_GLOW.name.into(),
            params: BTreeMap::new(),
            facing: Facing::Camera,
            blend: Blend::Add,
            resolution: Resolution::Full,
            sort: crate::sort::ParticleSort::Off,
            ribbon_uv: crate::ribbon::RibbonUv::Profile,
            ribbon_lead: false,
            soft: 0.0,
            texture: String::new(),
            texture2: String::new(),
            lit: 0.0,
            rounded: 0.0,
            screen_size: false,
            near_fade: NearFade::default(),
            velocity_axis: VelocityAxis::default(),
            mesh: None,
            self_shadow: None,
            shade: None,
        }
    }
}

/// A soft particle's fade (SFX-124) at a fragment `behind` units in front of the scene behind
/// it: `clamp(behind / soft, 0, 1)`; 1 when `soft` is not positive (off) or `behind` is NaN.
pub fn soft_fade(behind: f32, soft: f32) -> f32 {
    if soft <= 0.0 || soft.is_nan() || behind.is_nan() {
        return 1.0;
    }
    (behind / soft).clamp(0.0, 1.0)
}

/// A lit particle's colour factor (SFX-130) for the `light` its fragment receives: `1 + (light −
/// 1) · lit` per channel (`lit` clamped to `0..1`): exactly 1 unlit.
pub fn lit_factor(light: [f32; 3], lit: f32) -> [f32; 3] {
    let k = lit.clamp(0.0, 1.0);
    light.map(|l| 1.0 + (l - 1.0) * k)
}

/// An axis-facing quad's right and up (SFX-142) for its plane's `normal` (made unit; a zero or
/// non-finite normal is `+Y`): with `r` = `−Y` (`+Z` when `|n.y| > 0.999`), right =
/// `normalize(n × r)` and up = `n × right`, so a wall facing `+Z` reads upright and a floor
/// (`+Y`) has its right along `+X`.
pub fn axis_basis(normal: Vec3) -> (Vec3, Vec3) {
    let n = normal.try_normalize().unwrap_or(Vec3::Y);
    let r = if n.y.abs() > 0.999 {
        Vec3::Z
    } else {
        Vec3::NEG_Y
    };
    let right = n.cross(r).normalize();
    (right, n.cross(right))
}

/// The plane normal an axis-facing emitter's quads lie in, in the world (SFX-142): `normal` turned
/// by the effect's `rotation` when `local`; none for another facing.
pub fn facing_normal(facing: Facing, rotation: glam::Quat) -> Option<Vec3> {
    match facing {
        Facing::Axis { normal, local } => Some(if local { rotation * normal } else { normal }),
        _ => None,
    }
}

/// A perp quad's normal for a particle's velocity (SFX-145): `v / |v|`, `+Y` for a length at or
/// below `1e-6` or not finite.
pub fn perp_normal(v: Vec3) -> Vec3 {
    let l = v.length();
    if l > 1e-6 && l.is_finite() {
        v / l
    } else {
        Vec3::Y
    }
}

/// A perp particle's axis kept across `n` (SFX-145): `prev` without its part along `n`, made
/// unit; when that is too short (squared length at or below `1e-6`, or not finite), the
/// reference `+Y` (`+Z` when `|n.y| > 0.999`) so projected. A particle is born with
/// `perp_axis(n, 0)`.
pub fn perp_axis(n: Vec3, prev: Vec3) -> Vec3 {
    let a = prev - n * prev.dot(n);
    if a.length_squared() > 1e-6 {
        return a.normalize();
    }
    let r = if n.y.abs() > 0.999 { Vec3::Z } else { Vec3::Y };
    (r - n * r.dot(n)).normalize()
}

/// A perp quad's right and up (SFX-145) for a particle's velocity `v` and kept `axis`: right
/// `perp_axis(n, axis)`, up `n × right`, `n = perp_normal(v)`.
pub fn perp_basis(v: Vec3, axis: Vec3) -> (Vec3, Vec3) {
    let n = perp_normal(v);
    let right = perp_axis(n, axis);
    (right, n.cross(right))
}

/// A perp quad's fade as it turns edge-on (SFX-145): 1 when `w ≤ 0` (off), else `t²` with `t =
/// clamp(|n · normalize(to_camera)| / w, 0, 1)` (a zero `to_camera` counts as face on).
pub fn viewing_fade(n: Vec3, to_camera: Vec3, w: f32) -> f32 {
    if w.is_nan() || w <= 0.0 {
        return 1.0;
    }
    let Some(d) = to_camera.try_normalize() else {
        return 1.0;
    };
    let t = (n.dot(d).abs() / w).clamp(0.0, 1.0);
    t * t
}

/// A screen-space size's world size (SFX-143): `px` pixels at view depth `depth`, for a
/// projection whose `[1][1]` is `proj_y` and a viewport `height` pixels high: `px · 2 · depth /
/// (proj_y · height)` in perspective, `px · 2 / (proj_y · height)` orthographic.
pub fn pixel_world_size(px: f32, depth: f32, proj_y: f32, height: f32, ortho: bool) -> f32 {
    let per_unit_depth = 2.0 / (proj_y * height);
    if ortho {
        px * per_unit_depth
    } else {
        px * per_unit_depth * depth
    }
}

/// A lit particle's two normals at `uv` (SFX-131), in the quad's frame (x its right, y its up,
/// z toward the camera): the front one `normalize(mix((0, 0, 1), s, k))` and the back one
/// `normalize(mix((0, 0, −1), (sx, sy, −sz), k))`, `s` the unit ball's normal at `(2u − 1, 2v −
/// 1)` (`sz = sqrt(1 − sx² − sy²)`; outside the inscribed circle `(x, y)` normalized, `sz = 0`)
/// and `k = clamp(rounded, 0, 1)`. Flat (`k` 0): `(0, 0, ±1)`.
pub fn lit_normals(uv: [f32; 2], rounded: f32) -> ([f32; 3], [f32; 3]) {
    let k = rounded.clamp(0.0, 1.0);
    let (mut x, mut y) = (uv[0] * 2.0 - 1.0, uv[1] * 2.0 - 1.0);
    let r2 = x * x + y * y;
    if r2 > 1.0 {
        let r = r2.sqrt();
        (x, y) = (x / r, y / r);
    }
    let z = (1.0 - x * x - y * y).max(0.0).sqrt();
    let n = |zs: f32, sz: f32| {
        let v = [x * k, y * k, zs + (sz - zs) * k];
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|c| c / l)
    };
    (n(1.0, z), n(-1.0, -z))
}

impl Appearance {
    /// The value of the look's number `name`: the definition's, else the built-in look's default
    /// (none for a number a look of the app's own does not set).
    pub fn param(&self, name: &str) -> Option<f32> {
        self.params.get(name).copied().or_else(|| {
            crate::look::find(&self.look)?
                .params
                .iter()
                .find(|p| p.name == name)
                .map(|p| p.default)
        })
    }
}

/// A custom per-particle channel: a `vec4` the emitter's shader reads by name (SFX-014).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct CustomChannel {
    pub name: String,
    pub value: Prop<Vec4>,
    /// What the channel drives in the emitter's shader (SFX-033); empty for none.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "String::is_empty")
    )]
    pub description: String,
}

/// A number of an emitter's shape or fields driven by a property each update (SFX-165): `path`
/// as the number's parameter path without the emitter's name (`shape.radius`,
/// `fields[1].frequency`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Animate {
    pub path: String,
    pub value: Prop<f32>,
}

/// One emitter of an effect.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct EmitterDef {
    pub name: String,
    /// Whether it emits and draws (SFX-102): off, it spawns nothing, its live particles are
    /// gone at its next update, and the light layers that follow it are dark. On by default and
    /// then left out of its files.
    #[cfg_attr(
        feature = "serde",
        serde(
            default = "crate::emitter::on",
            skip_serializing_if = "crate::emitter::is_on"
        )
    )]
    pub enabled: bool,
    /// What it is for, for editors and readers (SFX-033); empty for none.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "String::is_empty")
    )]
    pub description: String,
    /// The emitter's origin in the instance's local space.
    pub offset: Vec3,
    /// The rotation of its shape about its origin, Euler XYZ in degrees (SFX-167); zero (the
    /// default, left out of files) none.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "is_zero_vec3")
    )]
    pub orientation: Vec3,
    /// The frame its gravity and air wind point in (SFX-168): world (the default, left out of
    /// files) or the instance's, turning with it.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "FieldSpace::is_world")
    )]
    pub field_space: FieldSpace,
    /// Where its particles live (SFX-144): `World` (the default, left out of files) or the
    /// instance's own frame.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Space::is_world")
    )]
    pub space: Space,
    /// Where its particles are simulated (SFX-146): on the CPU (the default, left out of
    /// files) or, where it can be, on the GPU.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Simulation::is_cpu")
    )]
    pub simulation: Simulation,
    pub shape: Shape,
    /// Particles per second, before the LOD factor (SFX-007).
    pub rate: Prop<f32>,
    /// Particles per unit of distance the emitter travels, before the LOD factor (SFX-090):
    /// trails and smoke that stay as dense however fast their emitter moves. `0` by default
    /// and then left out of its files.
    #[cfg_attr(
        feature = "serde",
        serde(
            default = "crate::prop::zero_prop",
            skip_serializing_if = "crate::prop::is_zero_prop"
        )
    )]
    pub per_distance: Prop<f32>,
    pub bursts: Vec<Burst>,
    /// The most live particles; emission stops at it (SFX-009).
    pub capacity: u32,
    /// The factor on the emitter's counts in place of the clamped LOD (SFX-163): a property,
    /// usually a curve over `Lod` (alchemy's LOD curve). None (the default): the clamped LOD.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub lod_scale: Option<Prop<f32>>,
    /// How it takes the level of detail (SFX-347): its counts scaled (the default, left out
    /// of files) or all or nothing, paused at 0.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "LodMode::is_scale")
    )]
    pub lod_mode: LodMode,
    /// A cap on the live particles as a property (SFX-164), e.g. a curve over `NodeAge`
    /// (alchemy's max particles ramp); an update emits at most `trunc(cap − live)`. None (the
    /// default): the capacity alone.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub max_live: Option<Prop<f32>>,
    /// Seconds a particle lives, times `1 ± lifetime_jitter`.
    pub lifetime: Prop<f32>,
    pub lifetime_jitter: f32,
    /// Start speed along the shape's direction, times `1 ± speed_jitter`.
    pub speed: Prop<f32>,
    pub speed_jitter: f32,
    /// How much a particle's response to the force fields (gravity, radial, vortex, noise)
    /// differs from its neighbours': each particle's push is times `1 ± response_jitter`, from
    /// its seed (SFX-116). 0 by default and then left out of its files.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_zero")
    )]
    pub response_jitter: f32,
    /// The share of the emitter's own velocity a new particle inherits (SFX-011).
    pub inherit_velocity: f32,
    /// How it counts and places its particles (SFX-169): `Carry` (the default, left out of
    /// files) or alchemy's.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Emission::is_carry")
    )]
    pub emission: Emission,
    /// How its particles move (SFX-180): `Stepped` (the default, left out of files) or by the
    /// exact solution of their forces.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_default")
    )]
    pub motion: Motion,
    /// What a ribbon's band runs through (SFX-184): `Particles` (the default, left out of
    /// files), a trail of the emitter's own path, or a beam to a point.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_default")
    )]
    pub strip: Strip,
    /// A beam's joints thrown off its line, with branches (SFX-223, SFX-224): lightning, arcs.
    /// `None` (the default, left out of files): a straight beam.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub beam_jitter: Option<crate::beam::BeamJitter>,
    /// The speeds (units/s) `Input::Speed` maps to `0..1` (SFX-095): a curve over speed reads
    /// a particle's speed as `(|v| - min) / (max - min)`, clamped. `(0, 10)` by default and then
    /// left out of its files.
    #[cfg_attr(
        feature = "serde",
        serde(
            default = "default_speed_range",
            skip_serializing_if = "is_default_speed_range"
        )
    )]
    pub speed_range: (f32, f32),
    /// World-space size of the quad over the particle's life.
    pub size: Prop<f32>,
    /// Linear RGBA over the particle's life (values above 1 are HDR, for bloom).
    pub color: Prop<Vec4>,
    /// Start rotation in radians, uniform in `[min, max)`.
    pub rotation: (f32, f32),
    /// Spin in radians per second, uniform in `[min, max)`.
    pub spin: (f32, f32),
    pub fields: Vec<Field>,
    /// Up to [`MAX_CUSTOM`] channels.
    pub custom: Vec<CustomChannel>,
    pub appearance: Appearance,
    /// Bands of brightness sweeping through the particles by where they are (SFX-117); off by
    /// default, and left out of its files while it is the default.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::wave::is_default")
    )]
    pub wave: crate::wave::GlowWave,
    /// Each particle's hue from a cosine palette by its seed and age (SFX-120); off by
    /// default, and left out of its files while it is the default.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::tint::is_default_palette")
    )]
    pub palette: crate::tint::Palette,
    /// Each particle's hue from a blackbody's temperature (SFX-121); off by default, and left
    /// out of its files while it is the default.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::tint::is_default_blackbody")
    )]
    pub blackbody: crate::tint::Blackbody,
    /// This emitter's simple modifiers (`<emitter>.quick.*`, SFX-062), times the effect's;
    /// neutral by default and then left out of its files.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Quick::is_neutral")
    )]
    pub quick: Quick,
    /// A child emitter (SFX-141): besides its own rate and bursts, it spawns particles where
    /// another emitter's particles are born, die, or pass each interval of their life. None (the
    /// default, left out of files) for an ordinary emitter.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub trigger: Option<Trigger>,
    /// Which of its particles' events the effect reports (SFX-189): none by default (left out
    /// of files).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "EmitterEvents::is_off")
    )]
    pub events: EmitterEvents,
    /// Effects spawned at its particles' events (SFX-191): none by default (left out of files).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub spawn_effects: Vec<EffectSpawn>,
    /// Numbers of its shape and fields driven by properties each update (SFX-165), e.g. a
    /// cone's radius over the effect's age. Empty (the default, left out of files): none.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub animate: Vec<Animate>,
    /// Vectors of the emitter that follow one of the instance's target points (SFX-235): its
    /// offset, its beam's far end, a field's centre. Empty (the default, left out of files):
    /// the vectors as authored.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub follow: Vec<crate::target::Follow>,
    /// How its particles react to moving obstacles (SFX-215): pushed out of them and dragged in
    /// their wake. `None` (the default, left out of files): they pass through.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub obstacles: Option<crate::obstacle::ObstacleResponse>,
    /// Each particle a physics body of its own (SFX-218): with the instance's bodies on
    /// (SFX-219) the caller moves them. `None` (the default, left out of files): off.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub bodies: Option<crate::bodies::ParticleBodies>,
}

/// What makes a child emitter spawn (SFX-141): an event of its parent's particles.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Trigger {
    /// The parent emitter's name (another emitter of the same effect).
    pub parent: String,
    pub event: TriggerEvent,
    /// Particles spawned per event (times the effect's density and LOD, as a burst's count).
    #[cfg_attr(feature = "serde", serde(default = "one_u32"))]
    pub count: u32,
    /// Spawns at every `every`th event only (SFX-270): the 1st, the `1 + every`th, … counted
    /// since the instance started (1, the default, left out of files: each; 0 counts as 1).
    #[cfg_attr(
        feature = "serde",
        serde(default = "one_u32", skip_serializing_if = "is_one_u32")
    )]
    pub every: u32,
}

#[cfg(feature = "serde")]
fn one_u32() -> u32 {
    1
}

#[cfg(feature = "serde")]
fn is_one_u32(n: &u32) -> bool {
    *n == 1
}

/// A parent particle's event a child emitter spawns at (SFX-141).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TriggerEvent {
    /// Where a parent particle is born.
    Birth,
    /// Where a parent particle dies (its life ends, or a kill region or plane removes it).
    Death,
    /// Where a parent particle is each time its age passes a whole number of `interval`s (a
    /// trail of puffs behind each spark).
    Every { interval: f32 },
}

impl Default for EmitterDef {
    /// An unnamed emitter with [`EmitterDef::new`]'s defaults (what a snippet's
    /// `..Default::default()` fills in).
    fn default() -> Self {
        EmitterDef::new("")
    }
}

impl EmitterDef {
    /// An emitter with defaults: a point, 10 particles/s, 64 live, 1 s, speed 1, size 1,
    /// white, no fields, the `soft_glow` look.
    pub fn new(name: impl Into<String>) -> Self {
        EmitterDef {
            name: name.into(),
            enabled: true,
            description: String::new(),
            offset: Vec3::ZERO,
            orientation: Vec3::ZERO,
            field_space: FieldSpace::World,
            space: Space::World,
            simulation: Simulation::Cpu,
            shape: Shape::Point,
            rate: Prop::Const(10.0),
            per_distance: Prop::Const(0.0),
            bursts: Vec::new(),
            capacity: 64,
            lod_scale: None,
            lod_mode: LodMode::Scale,
            max_live: None,
            animate: Vec::new(),
            follow: Vec::new(),
            lifetime: Prop::Const(1.0),
            lifetime_jitter: 0.0,
            speed: Prop::Const(1.0),
            speed_jitter: 0.0,
            response_jitter: 0.0,
            inherit_velocity: 0.0,
            emission: Emission::Carry,
            motion: Motion::Stepped,
            strip: Strip::Particles,
            beam_jitter: None,
            speed_range: DEFAULT_SPEED_RANGE,
            size: Prop::Const(1.0),
            color: Prop::Const(Vec4::ONE),
            rotation: (0.0, 0.0),
            spin: (0.0, 0.0),
            fields: Vec::new(),
            custom: Vec::new(),
            appearance: Appearance::default(),
            wave: crate::wave::GlowWave::default(),
            palette: crate::tint::Palette::default(),
            blackbody: crate::tint::Blackbody::default(),
            quick: Quick::NEUTRAL,
            trigger: None,
            events: EmitterEvents::default(),
            spawn_effects: Vec::new(),
            obstacles: None,
            bodies: None,
        }
    }

    /// Each particle a physics body (SFX-218).
    pub fn bodies(mut self, bodies: crate::bodies::ParticleBodies) -> Self {
        self.bodies = Some(bodies);
        self
    }

    /// How its particles react to moving obstacles (SFX-215).
    pub fn obstacles(mut self, response: crate::obstacle::ObstacleResponse) -> Self {
        self.obstacles = Some(response);
        self
    }

    /// On or off (SFX-102).
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// Where its particles are simulated (SFX-146).
    pub fn simulation(mut self, simulation: Simulation) -> Self {
        self.simulation = simulation;
        self
    }
    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }
    pub fn offset(mut self, offset: Vec3) -> Self {
        self.offset = offset;
        self
    }
    pub fn rate(mut self, rate: impl Into<Prop<f32>>) -> Self {
        self.rate = rate.into();
        self
    }
    /// Particles per unit of distance travelled (SFX-090).
    pub fn per_distance(mut self, per_distance: impl Into<Prop<f32>>) -> Self {
        self.per_distance = per_distance.into();
        self
    }
    /// The rotation of its shape, Euler XYZ in degrees (SFX-167).
    pub fn orientation(mut self, degrees: Vec3) -> Self {
        self.orientation = degrees;
        self
    }
    /// How it counts and places its particles (SFX-169).
    pub fn emission(mut self, emission: Emission) -> Self {
        self.emission = emission;
        self
    }
    /// What a ribbon's band runs through (SFX-184).
    pub fn strip(mut self, strip: Strip) -> Self {
        self.strip = strip;
        self
    }
    /// A beam's jitter and branches (SFX-223).
    pub fn beam_jitter(mut self, jitter: crate::beam::BeamJitter) -> Self {
        self.beam_jitter = Some(jitter);
        self
    }
    /// How its particles move (SFX-180).
    pub fn motion(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }
    /// The frame its gravity and air wind point in (SFX-168).
    pub fn field_space(mut self, space: FieldSpace) -> Self {
        self.field_space = space;
        self
    }
    /// Its shape's rotation (SFX-167): `orientation` in degrees as an XYZ Euler rotation.
    pub fn orientation_quat(&self) -> glam::Quat {
        let r = self.orientation * (std::f32::consts::PI / 180.0);
        glam::Quat::from_euler(glam::EulerRot::XYZ, r.x, r.y, r.z)
    }
    /// One of its shape's or fields' numbers driven by `value` (SFX-165).
    pub fn animate(mut self, path: impl Into<String>, value: impl Into<Prop<f32>>) -> Self {
        self.animate.push(Animate {
            path: path.into(),
            value: value.into(),
        });
        self
    }
    /// One of its vectors following the instance's target `target` (SFX-235).
    pub fn follow(mut self, point: crate::target::FollowPoint, target: u32) -> Self {
        crate::target::set_target(&mut self.follow, point, Some(target));
        self
    }
    /// The factor on its counts in place of the clamped LOD (SFX-163).
    pub fn lod_scale(mut self, scale: impl Into<Prop<f32>>) -> Self {
        self.lod_scale = Some(scale.into());
        self
    }

    /// How it takes the level of detail (SFX-347).
    pub fn lod_mode(mut self, mode: LodMode) -> Self {
        self.lod_mode = mode;
        self
    }
    /// A cap on its live particles (SFX-164).
    pub fn max_live(mut self, cap: impl Into<Prop<f32>>) -> Self {
        self.max_live = Some(cap.into());
        self
    }
    /// The factor on its counts this update (SFX-007, SFX-163): `lod_scale` evaluated (negative
    /// as `0`, a non-finite value as `0`), else `lod`, the clamped LOD input.
    pub fn count_factor(&self, lod: f32, ctx: &crate::prop::Ctx) -> f32 {
        let factor = match &self.lod_scale {
            Some(p) => {
                let v = p.eval(ctx);
                if v.is_finite() { v.max(0.0) } else { 0.0 }
            }
            None => lod,
        };
        // SFX-347: all or nothing.
        match self.lod_mode {
            LodMode::Pause if factor > 0.0 => 1.0,
            LodMode::Pause => 0.0,
            LodMode::Scale => factor,
        }
    }
    /// How many more particles it may hold under its live cap (SFX-164) with `live` held:
    /// `usize::MAX` without a cap or for a cap of `+inf`, else `trunc(cap − live)`, `0` when not
    /// positive, NaN or `-inf`.
    pub fn live_room(&self, live: usize, ctx: &crate::prop::Ctx) -> usize {
        match &self.max_live {
            Some(p) => {
                let room = p.eval(ctx) as f64 - live as f64;
                if room == f64::INFINITY {
                    usize::MAX
                } else if room.is_finite() && room > 0.0 {
                    room as usize
                } else {
                    0
                }
            }
            None => usize::MAX,
        }
    }
    /// The speeds `Input::Speed` maps to `0..1` (SFX-095).
    pub fn speed_range(mut self, min: f32, max: f32) -> Self {
        self.speed_range = (min, max);
        self
    }
    pub fn burst(mut self, burst: Burst) -> Self {
        self.bursts.push(burst);
        self
    }
    pub fn capacity(mut self, capacity: u32) -> Self {
        self.capacity = capacity;
        self
    }
    pub fn lifetime(mut self, lifetime: impl Into<Prop<f32>>, jitter: f32) -> Self {
        self.lifetime = lifetime.into();
        self.lifetime_jitter = jitter;
        self
    }
    pub fn speed(mut self, speed: impl Into<Prop<f32>>, jitter: f32) -> Self {
        self.speed = speed.into();
        self.speed_jitter = jitter;
        self
    }
    /// A child emitter of `parent` (SFX-141): `count` particles at each of its particles'
    /// `event`s.
    pub fn trigger(mut self, parent: impl Into<String>, event: TriggerEvent, count: u32) -> Self {
        self.trigger = Some(Trigger {
            parent: parent.into(),
            event,
            count,
            every: 1,
        });
        self
    }

    /// Its trigger spawns at every `every`th event only (SFX-270); nothing without a trigger.
    pub fn trigger_every(mut self, every: u32) -> Self {
        if let Some(t) = self.trigger.as_mut() {
            t.every = every;
        }
        self
    }

    /// Each particle's push from the force fields times `1 ± jitter` (SFX-116).
    pub fn response_jitter(mut self, jitter: f32) -> Self {
        self.response_jitter = jitter;
        self
    }

    pub fn inherit_velocity(mut self, share: f32) -> Self {
        self.inherit_velocity = share;
        self
    }
    pub fn size(mut self, size: impl Into<Prop<f32>>) -> Self {
        self.size = size.into();
        self
    }
    pub fn color(mut self, color: impl Into<Prop<Vec4>>) -> Self {
        self.color = color.into();
        self
    }
    pub fn rotation(mut self, min: f32, max: f32) -> Self {
        self.rotation = (min, max);
        self
    }
    pub fn spin(mut self, min: f32, max: f32) -> Self {
        self.spin = (min, max);
        self
    }
    pub fn field(mut self, field: Field) -> Self {
        self.fields.push(field);
        self
    }
    /// Adds a custom channel. Panics past [`MAX_CUSTOM`].
    pub fn custom(mut self, name: impl Into<String>, value: impl Into<Prop<Vec4>>) -> Self {
        assert!(
            self.custom.len() < MAX_CUSTOM,
            "an emitter has at most {MAX_CUSTOM} custom channels"
        );
        self.custom.push(CustomChannel {
            name: name.into(),
            value: value.into(),
            description: String::new(),
        });
        self
    }
    /// The emitter's description (SFX-033).
    pub fn describe(mut self, text: impl Into<String>) -> Self {
        self.description = text.into();
        self
    }
    /// The description of the custom channel `name` (SFX-033); nothing without that channel.
    pub fn describe_channel(mut self, name: &str, text: impl Into<String>) -> Self {
        if let Some(c) = self.custom.iter_mut().find(|c| c.name == name) {
            c.description = text.into();
        }
        self
    }
    /// The look and facing (the blending and the look's numbers stay).
    pub fn appearance(mut self, look: impl Into<String>, facing: Facing) -> Self {
        self.appearance.look = look.into();
        self.appearance.facing = facing;
        self
    }
    /// Draws with the shade stack instead of the look (SFX-342).
    pub fn shade(mut self, shade: crate::shade::Shade) -> Self {
        self.appearance.shade = Some(shade);
        self
    }
    /// One of the look's numbers (SFX-075).
    pub fn look_param(mut self, name: impl Into<String>, value: f32) -> Self {
        self.appearance.params.insert(name.into(), value);
        self
    }
    /// This emitter's modifiers (SFX-062).
    pub fn quick(mut self, quick: Quick) -> Self {
        self.quick = quick;
        self
    }
    /// The image a texture-reading look draws (SFX-125).
    pub fn texture(mut self, path: impl Into<String>) -> Self {
        self.appearance.texture = path.into();
        self
    }

    /// A look's second image (the `six_way` look's second lightmap, SFX-132).
    pub fn texture2(mut self, path: impl Into<String>) -> Self {
        self.appearance.texture2 = path.into();
        self
    }

    pub fn blend(mut self, blend: Blend) -> Self {
        self.appearance.blend = blend;
        self
    }
}

#[cfg(feature = "serde")]
fn on() -> bool {
    true
}

#[cfg(feature = "serde")]
fn is_on(b: &bool) -> bool {
    *b
}

/// The speeds `Input::Speed` maps to `0..1` by default (SFX-095).
pub const DEFAULT_SPEED_RANGE: (f32, f32) = (0.0, 10.0);

#[cfg(feature = "serde")]
fn default_speed_range() -> (f32, f32) {
    DEFAULT_SPEED_RANGE
}

#[cfg(feature = "serde")]
fn is_default_speed_range(r: &(f32, f32)) -> bool {
    *r == DEFAULT_SPEED_RANGE
}

/// A colour curve over the particle's age from `(age_norm, rgba)` points.
pub fn color_over_life(points: &[(f32, Vec4)]) -> Prop<Vec4> {
    Prop::curve(Input::ParticleAgeNorm, Curve::linear(points))
}

//! `simple_effects`: a small, deterministic particle/VFX core with no engine dependency
//! (ADR `docs/decisions/0011-simple-effects.md`, spec `docs/spec.md`).
//!
//! * [`Curve`] and [`Prop`]: keyed curves (seven blending modes, Hermite and Bézier keys with
//!   tangents, loop modes on both ends, an optional sampling table), and properties that are
//!   constants, curves over a named [`Input`] or curves of curves over two inputs.
//! * [`EmitterDef`] and [`EffectDef`]: emitters ([`Shape`]: point, sphere, cone, box, disc or
//!   ring, line, mesh surface; rate, emission by distance travelled, bursts, capacity, velocity
//!   inheritance, [`Field`]s: gravity, drag, air, radial, vortex, noise turbulence, jitter,
//!   collision planes, kill regions; custom channels, appearance) composed into an effect.
//! * [`look`]: the named looks an emitter draws with (`soft_glow`, `streak`, `star`, `beam`,
//!   `flame`), their parameters as data in the definition.
//! * [`LightDef`]: light layers an effect casts (points, spots shaped like an emitter, lights
//!   following the particles along the axis or on every Nth particle), within a light budget.
//! * [`Quick`] and [`Control`]: simple, non-destructive modifiers on the effect and on each
//!   emitter (colour, brightness, size, length, density, lifetime, light), and the named
//!   controls an effect declares (one slider or colour each, mapped onto modifiers and values).
//! * [`ControlValues`] and target points: an instance's own values for its effect's controls
//!   (`EffectInstance::with_controls`, `set_controls`) and up to [`MAX_TARGETS`] points in the
//!   world (`set_targets`) that an emitter's offset, a beam's far end or a field's centre
//!   follow ([`Follow`]). A control's spread ([`Vary`]) gives each instance its own variant
//!   of the effect, rolled from its seed; `ControlValues::exact` turns it off.
//! * [`EffectInstance`]: a running effect. `update(dt, &inputs, transform)` steps it and packs one
//!   [`RenderBatch`] per emitter in a documented layout ([`batch`]); [`batch::wesl_module`]
//!   writes the matching shader struct.
//!
//! The same definition, seed and sequence of `update` arguments give bit-identical batches.
//!
//! ```
//! use simple_effects::*;
//! use std::sync::Arc;
//!
//! let def = EffectDef::new("sparks").emitter(
//!     EmitterDef::new("sparks")
//!         .shape(Shape::cone(0.3, 0.0))
//!         .rate(100.0)
//!         .lifetime(0.5, 0.1)
//!         .speed(5.0, 0.2)
//!         .field(Field::Gravity(glam::Vec3::new(0.0, -9.81, 0.0))),
//! );
//! let mut fx = EffectInstance::new(Arc::new(def), 1);
//! for _ in 0..30 {
//!     fx.update(1.0 / 60.0, &Inputs::default(), glam::Affine3A::IDENTITY);
//! }
//! assert!(fx.batches()[0].count > 0);
//! ```

pub mod animate;
pub mod batch;
pub mod beam;
pub use beam::{BeamBranches, BeamJitter};
pub mod closed;
pub mod codegen;
pub mod curve;
pub mod diff;
pub mod distortion;
pub mod doc;
pub mod effect;
pub mod emitter;
pub mod explore;
pub mod family;
pub mod field;
pub mod gpu;
pub mod intent;
#[cfg(feature = "ron")]
pub mod io;
pub mod kit;
pub mod light;
pub mod lint;
pub mod look;
pub mod low_res;
pub mod mesh_particle;
pub use mesh_particle::{Displace, MeshOrient, MeshShape, ParticleMesh, RockSurface};
pub mod bodies;
pub mod noise;
pub use bodies::{BodyParticle, ParticleBodies};
pub mod obstacle;
pub use obstacle::{Obstacle, ObstacleResponse};
pub mod param;
pub mod pool;
pub mod prop;
pub mod quick;
pub mod ramp;
pub mod recipe;
pub mod record;
pub mod ribbon;
pub use ribbon::RibbonUv;
pub mod rng;
pub mod self_shadow;
pub mod shade;
pub use shade::{Coords, Erosion, Layer, Mask, Shade, Source};
pub mod shape;
pub mod stats;
pub use self_shadow::{SelfShadow, ShadowLight};
pub mod shared;
pub use shared::{
    MERGED_STEPS, MIN_SHARED_VEC4S, MergedBlock, MergedPart, PartWrite, SharedBatches, SharedSlots,
    merged_step, merged_step_depth, shared_vec4s, table_vec4s,
};
pub mod sort;
pub use sort::{ParticleSort, SortView};
pub mod structure;
pub mod surface;
pub use surface::Surface;
pub mod target;
pub use target::{Follow, FollowPoint, MAX_TARGETS, Targets};
pub mod timeline;
pub mod tint;
pub mod volume;
pub use volume::Volume;
pub mod wave;

pub use batch::{
    BatchLayout, MAX_CUSTOM, MIN_QUADS, PARTICLE_COLUMNS, ParticleRow, RenderBatch, drawn_quads,
};
pub use curve::{
    Curve, CurveError, Interp, Key, Lerp, Loop, LoopSide, MAX_BAKE, THIRD, TangentPreset,
    TangentSide, Tangents,
};
pub use effect::{
    EffectDef, EffectInstance, EffectSpawnRequest, Inputs, MAX_PREVIEW_HEIGHT, MAX_PREWARM_STEPS,
    PREWARM_STEP, ParticleEvent, ParticleEventKind, Style, prewarm_steps,
};
pub use emitter::{
    Animate, Appearance, Blend, Burst, CustomChannel, DEFAULT_SPEED_RANGE, DISCARD_BELOW,
    EffectSpawn, Emission, EmitterDef, EmitterEvents, EndOnFade, Facing, FieldSpace, LodMode,
    Motion, NearFade, QuadLength, Resolution, Simulation, Space, SpawnOn, Strip, Trigger,
    TriggerEvent, VELOCITY_TINY, VelocityAnchor, VelocityAxis, VelocityQuad, axis_basis,
    color_over_life, facing_normal, fragment_adds, lit_factor, lit_normals, near_fade, perp_axis,
    perp_basis, perp_normal, pixel_world_size, quad_reach, quad_reach_long, soft_fade,
    velocity_quad, viewing_fade,
};
pub use field::{Bounds, CustomField, Field, FieldParticle};
pub use glam;
pub use light::{
    BinWeight, Binning, DEFAULT_LIGHT_BUDGET, LightDef, LightKind, LightSample, LightShape,
    LightSpread, MAX_LIGHT_BUDGET, MAX_LIGHT_LAYERS, MAX_LIGHTS, Spot,
};
pub use look::{LookParam, LookSpec};
pub use param::{Param, ParamError, ParamKind, ValidationError};
pub use pool::{Particle, ParticlePool};
pub use prop::{Ctx, Curve2, Input, MAX_PARAMS, Prop};
pub use quick::{
    BakeCache, Control, ControlIssue, ControlIssueKind, ControlKind, ControlTarget, ControlValue,
    ControlValues, DEFAULT_VARIANTS, MAX_IDLE_BAKES, MAX_VARIANTS, MapMode, Quick, Turn, Vary,
};
pub use rng::Rng;
pub use shape::{Aim, MeshSurface, Sampling, Shape};
pub use timeline::Timeline;
pub use tint::{Blackbody, Palette};
pub use wave::GlowWave;

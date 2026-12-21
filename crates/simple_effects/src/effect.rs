//! Effects and their running instances (spec `simple_effects.md` SFX-006..SFX-014).

use crate::batch::RenderBatch;
use crate::emitter::{EmitterDef, Space, Strip};
use crate::field::Field;
use crate::gpu::GpuState;
use crate::pool::{Particle, ParticlePool};
use crate::prop::{Ctx, MAX_PARAMS};
use crate::quick::{BakeCache, Control, ControlValues, Quick};
use crate::record::Records;
use crate::rng::Rng;
use crate::target::{MAX_TARGETS, Targets};
use glam::{Affine3A, Quat, Vec3};
use std::sync::Arc;

pub use crate::light::{
    BinWeight, Binning, DEFAULT_LIGHT_BUDGET, LightDef, LightKind, LightSample, LightShape,
    LightSpread, MAX_LIGHT_BUDGET, MAX_LIGHT_LAYERS, MAX_LIGHTS, Spot,
};

#[cfg(feature = "serde")]
fn default_budget() -> u32 {
    DEFAULT_LIGHT_BUDGET
}

/// The highest [`EffectDef::preview_height`] (SFX-279): a kilometre over the floor is past
/// any preview.
pub const MAX_PREVIEW_HEIGHT: f32 = 1000.0;

/// A named composition of emitters.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(from = "EffectDefFile"))]
pub struct EffectDef {
    pub name: String,
    /// What the effect is and how to use it, for editors and readers (SFX-033); empty for none.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "String::is_empty")
    )]
    pub description: String,
    /// Where the effect comes from, for readers and publishers (SFX-077): `original`, what
    /// inspired it, the notices of anything ported into its looks; empty for none.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "String::is_empty")
    )]
    pub provenance: String,
    pub emitters: Vec<EmitterDef>,
    /// Seconds the emitters emit; `None` forever. The instance is finished once this has passed
    /// and every particle is dead.
    #[cfg_attr(feature = "serde", serde(default))]
    pub duration: Option<f32>,
    /// Seconds the effect has already played when it starts (SFX-227): a fresh instance's
    /// first update first plays [`EffectDef::prewarm_steps`] steps of [`PREWARM_STEP`], so a
    /// loop starts full. `0` (the default, left out of its files): it starts empty. Nothing
    /// with a `duration`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_zero")
    )]
    pub prewarm: f32,
    /// How high above the floor a preview (the editor, the gallery) shows the effect's origin
    /// (SFX-279): the height its origin is meant to have, a hit at a body's middle or a
    /// nozzle; `0` (the default, left out of its files) for an effect on the ground. A viewing
    /// hint only: no instance and no adapter reads it (the entity's transform places an
    /// effect), so it never changes a particle.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_zero")
    )]
    pub preview_height: f32,
    /// The light layers the effect casts, in order (SFX-027, SFX-040); none for no light.
    pub lights: Vec<LightDef>,
    /// The most lights the effect casts, `1..=MAX_LIGHT_BUDGET` (SFX-044): the layers' lights
    /// past it are not cast.
    pub light_budget: u32,
    /// The effect-wide simple modifiers (`effect.quick.*`, SFX-062); neutral by default and then
    /// left out of its files.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Quick::is_neutral")
    )]
    pub quick: Quick,
    /// The effect's named controls (`control.<name>`, SFX-066); none by default and then left
    /// out of its files.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub controls: Vec<Control>,
    /// How many different rolls of its controls' spreads its instances take,
    /// `1..=quick::MAX_VARIANTS` (SFX-273, SFX-274); 4 by default and then left out of files.
    #[cfg_attr(
        feature = "serde",
        serde(
            default = "default_variants",
            skip_serializing_if = "is_default_variants"
        )
    )]
    pub variants: u32,
    /// Which version of its family this is (SFX-327): its particles (the default, left out of
    /// files) or a shader-first one.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Style::is_particles")
    )]
    pub style: Style,
    /// The family's name (SFX-327): the name of the effect's particles version, which a game
    /// asks for; empty (the default, left out of files) is the effect's own name.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "String::is_empty")
    )]
    pub family: String,
}

/// The two styles an effect can come in (SFX-327): particles, or a shader-first version that
/// draws the same thing mostly with shaded surfaces (`Appearance::shade`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Style {
    #[default]
    Particles,
    Shader,
}

impl Style {
    /// Its index in [`crate::family::STYLES`].
    pub fn index(self) -> usize {
        match self {
            Style::Particles => 0,
            Style::Shader => 1,
        }
    }

    /// Its name in the parameter tree and over `ctl` (`particles`, `shader`).
    pub fn name(self) -> &'static str {
        crate::family::STYLES[self.index()]
    }

    /// The style of that name.
    pub fn named(name: &str) -> Option<Style> {
        crate::family::STYLE_LIST
            .iter()
            .copied()
            .find(|s| s.name() == name)
    }

    /// The default, left out of files.
    pub fn is_particles(&self) -> bool {
        *self == Style::Particles
    }
}

#[cfg(feature = "serde")]
fn default_variants() -> u32 {
    crate::quick::DEFAULT_VARIANTS
}

#[cfg(feature = "serde")]
fn is_default_variants(n: &u32) -> bool {
    *n == crate::quick::DEFAULT_VARIANTS
}

impl Default for EffectDef {
    /// An unnamed effect without emitters (what a snippet's `..Default::default()` fills in).
    fn default() -> Self {
        EffectDef::new("")
    }
}

/// An [`EffectDef`] as a data file holds it: SE0b..SE0d files have one `light: Some(…)`,
/// read as the first layer (SFX-040).
#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
#[serde(rename = "EffectDef", deny_unknown_fields)]
struct EffectDefFile {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    provenance: String,
    emitters: Vec<EmitterDef>,
    #[serde(default)]
    duration: Option<f32>,
    #[serde(default)]
    prewarm: f32,
    #[serde(default)]
    preview_height: f32,
    #[serde(default)]
    light: Option<LightDef>,
    #[serde(default)]
    lights: Vec<LightDef>,
    #[serde(default = "default_budget")]
    light_budget: u32,
    #[serde(default)]
    quick: Quick,
    #[serde(default)]
    controls: Vec<Control>,
    #[serde(default = "default_variants")]
    variants: u32,
    #[serde(default)]
    style: Style,
    #[serde(default)]
    family: String,
}

#[cfg(feature = "serde")]
impl From<EffectDefFile> for EffectDef {
    fn from(f: EffectDefFile) -> Self {
        let mut lights: Vec<LightDef> = f.light.into_iter().collect();
        lights.extend(f.lights);
        EffectDef {
            name: f.name,
            description: f.description,
            provenance: f.provenance,
            emitters: f.emitters,
            duration: f.duration,
            prewarm: f.prewarm,
            preview_height: f.preview_height,
            lights,
            light_budget: f.light_budget,
            quick: f.quick,
            controls: f.controls,
            variants: f.variants,
            style: f.style,
            family: f.family,
        }
    }
}

impl EffectDef {
    pub fn new(name: impl Into<String>) -> Self {
        EffectDef {
            name: name.into(),
            description: String::new(),
            provenance: String::new(),
            emitters: Vec::new(),
            duration: None,
            prewarm: 0.0,
            preview_height: 0.0,
            lights: Vec::new(),
            light_budget: DEFAULT_LIGHT_BUDGET,
            quick: Quick::NEUTRAL,
            controls: Vec::new(),
            variants: crate::quick::DEFAULT_VARIANTS,
            style: Style::Particles,
            family: String::new(),
        }
    }

    /// Which version of its family this is (SFX-327).
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    /// The family it belongs to: the name of its particles version (SFX-327).
    pub fn family(mut self, family: impl Into<String>) -> Self {
        self.family = family.into();
        self
    }

    /// Its family's name: `family`, or its own name when that is empty (SFX-327).
    pub fn family_name(&self) -> &str {
        if self.family.is_empty() {
            &self.name
        } else {
            &self.family
        }
    }

    /// Adds a named control (SFX-066).
    pub fn control(mut self, control: Control) -> Self {
        self.controls.push(control);
        self
    }

    /// The effect-wide modifiers (SFX-062).
    pub fn quick(mut self, quick: Quick) -> Self {
        self.quick = quick;
        self
    }

    /// Adds a light layer (SFX-040).
    pub fn light(mut self, light: LightDef) -> Self {
        self.lights.push(light);
        self
    }

    /// The light budget (SFX-044).
    pub fn light_budget(mut self, budget: u32) -> Self {
        self.light_budget = budget;
        self
    }

    /// The effect's description (SFX-033).
    pub fn describe(mut self, text: impl Into<String>) -> Self {
        self.description = text.into();
        self
    }

    /// Where the effect comes from (SFX-077).
    pub fn provenance(mut self, text: impl Into<String>) -> Self {
        self.provenance = text.into();
        self
    }

    /// The number of lights an instance casts: each layer's
    /// [`LightDef::light_count`] in layer order, at most the budget; `0` without a layer
    /// (SFX-031, SFX-044).
    pub fn light_count(&self) -> usize {
        self.light_kinds().len()
    }

    /// Every light's kind in sample order (SFX-041, SFX-044): what an adapter spawns.
    pub fn light_kinds(&self) -> Vec<LightKind> {
        crate::light::light_kinds(&self.lights, &self.emitters, self.light_budget)
    }

    /// The lights the layers ask for, before the budget (SFX-044).
    pub fn lights_requested(&self) -> usize {
        self.lights
            .iter()
            .map(|l| l.light_count(&self.emitters))
            .sum()
    }

    /// Whether an instance of `self` can take `other` without losing its particles
    /// (SFX-026): the same emitters by name in the same order, each with the same capacity and
    /// number of custom channels. An emitter added, removed, renamed or moved builds the
    /// instance anew (SFX-103), so no pool is drawn with another emitter's definition.
    pub fn same_layout(&self, other: &EffectDef) -> bool {
        self.emitters.len() == other.emitters.len()
            && self.emitters.iter().zip(&other.emitters).all(|(a, b)| {
                a.name == b.name
                    && a.capacity == b.capacity
                    && a.custom.len() == b.custom.len()
                    // SFX-144, SFX-145: the pool's space and the batch's stride.
                    && a.space == b.space
                    && a.appearance.facing.has_extra() == b.appearance.facing.has_extra()
            })
            // SFX-146: where each emitter's particles are simulated.
            && (0..self.emitters.len())
                .all(|e| crate::gpu::effective(self, e) == crate::gpu::effective(other, e))
    }

    pub fn emitter(mut self, emitter: EmitterDef) -> Self {
        self.emitters.push(emitter);
        self
    }

    pub fn duration(mut self, seconds: f32) -> Self {
        self.duration = Some(seconds);
        self
    }

    /// How many variants its instances roll from their seeds (SFX-273).
    pub fn variants(mut self, n: u32) -> Self {
        self.variants = n;
        self
    }

    /// The seconds the effect has already played when it starts (SFX-227).
    pub fn prewarm(mut self, seconds: f32) -> Self {
        self.prewarm = seconds;
        self
    }

    /// How high above the floor a preview shows the effect's origin (SFX-279).
    pub fn preview_height(mut self, height: f32) -> Self {
        self.preview_height = height;
        self
    }

    /// The steps of [`PREWARM_STEP`] a fresh instance plays before its first update
    /// (SFX-227): [`prewarm_steps`] of its `prewarm`; none with a `duration`.
    pub fn prewarm_steps(&self) -> u32 {
        if self.duration.is_some() {
            0
        } else {
            prewarm_steps(self.prewarm)
        }
    }
}

/// The step a prewarm plays at (SFX-227), in seconds: a frame at 60 a second, the step of a
/// [`crate::Timeline`] in the editor.
pub const PREWARM_STEP: f32 = 1.0 / 60.0;

/// The most steps a prewarm plays (SFX-227): 10 s; a longer prewarm plays these.
pub const MAX_PREWARM_STEPS: u32 = 600;

/// The steps of [`PREWARM_STEP`] a prewarm of `seconds` plays (SFX-227):
/// `round(seconds / PREWARM_STEP)`, at most [`MAX_PREWARM_STEPS`]; none for a time that is not
/// positive (a NaN too).
pub fn prewarm_steps(seconds: f32) -> u32 {
    if seconds > 0.0 {
        ((seconds / PREWARM_STEP).round() as u32).min(MAX_PREWARM_STEPS)
    } else {
        0
    }
}

/// What the game feeds an instance each update.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Inputs {
    /// Read by `Input::Intensity` (e.g. throttle, `0..=1`). Default 1.
    pub intensity: f32,
    /// Read by `Input::Lod`, and scales every emission count (clamped to `0..=1`). Default 1.
    pub lod: f32,
    /// Read by `Input::Param(k)`.
    pub params: [f32; MAX_PARAMS],
}

impl Default for Inputs {
    fn default() -> Self {
        Inputs {
            intensity: 1.0,
            lod: 1.0,
            params: [0.0; MAX_PARAMS],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct EmitterState {
    pool: ParticlePool,
    rng: Rng,
    /// The fraction of a particle the continuous rate owes (SFX-007).
    owed: f32,
    /// The fraction of a particle the distance travelled owes (SFX-090).
    owed_distance: f32,
    /// An `Alchemy` emitter's age when it last emitted (SFX-169).
    last_emit: f64,
    /// An `Alchemy` emitter's world origin when it last emitted (SFX-170); none before.
    last_pos: Option<Vec3>,
    /// The slots of an emitter simulated on the GPU (SFX-147); none: the pool holds its
    /// particles.
    gpu: Option<GpuState>,
    /// The births of an emitter kept as records (SFX-354); none: the pool holds its particles.
    records: Option<Records>,
    /// A trail's records (SFX-184): its origin (in its particles' space) and the instance's age
    /// then, oldest first.
    trail: std::collections::VecDeque<(Vec3, f32, u32)>,
    /// The seed the trail's next record takes (each keeps its own as older ones drop).
    trail_seed: u32,
    /// Per spawn rule, the events it has followed since the instance started or its rules
    /// last changed (SFX-191), and the rules they were counted for.
    spawn_seen: Vec<u64>,
    spawn_rules: Vec<crate::emitter::EffectSpawn>,
    /// A child's parent events counted since the instance started or its trigger last changed
    /// (SFX-270), and the trigger they were counted for.
    trigger_seen: u64,
    trigger_rule: Option<crate::emitter::Trigger>,
    /// Paused in the last update (SFX-347): its particles were left as they are, not drawn.
    paused: bool,
}

impl EmitterState {
    /// Room for new particles.
    fn room(&self) -> usize {
        if let Some(r) = &self.records {
            return r.room();
        }
        match &self.gpu {
            Some(g) => g.slots.room(),
            None => self.pool.room(),
        }
    }

    /// Live particles.
    fn held(&self) -> usize {
        if let Some(r) = &self.records {
            return r.live();
        }
        match &self.gpu {
            Some(g) => g.slots.live() as usize,
            None => self.pool.len(),
        }
    }

    /// A particle is born: into the pool, or into the lowest free slot as a spawn (SFX-147).
    fn push(&mut self, particle: Particle) {
        match &mut self.gpu {
            Some(g) => {
                if let Some(slot) = g.slots.take(particle.age, particle.lifetime) {
                    g.slots
                        .place(slot, particle.position, particle.velocity, particle.seed);
                    g.spawns.push(crate::gpu::Spawn {
                        slot,
                        particle,
                        replay: 0,
                    });
                }
            }
            None => {
                self.pool.push(particle);
            }
        }
    }
}

/// What an instance runs: the definition and its burst factors (SFX-067).
type Running = (Arc<EffectDef>, Vec<f32>);

/// A running effect: its emitters' particles, generators and clock. Plain data; deterministic
/// for a given definition, seed and sequence of `update` arguments (SFX-012).
#[derive(Debug, Clone, PartialEq)]
pub struct EffectInstance {
    def: Arc<EffectDef>,
    /// The definition it runs: `def` itself, or with its controls and modifiers baked in
    /// (SFX-067).
    run: Arc<EffectDef>,
    /// Per emitter, the composed density on its bursts (SFX-064).
    burst_scale: Vec<f32>,
    seed: u64,
    age: f32,
    /// The seconds of the caller's updates (SFX-227): the age without the prewarm.
    elapsed: f32,
    started: bool,
    prev: Option<Affine3A>,
    emitters: Vec<EmitterState>,
    batches: Vec<RenderBatch>,
    lights: Vec<LightSample>,
    /// A definition taken by [`EffectInstance::set_def`] since the last update (SFX-101).
    redefined: bool,
    /// Whether the last update flashed (SFX-101): [`EffectInstance::flashed`].
    flashed: bool,
    /// Whether an adapter simulates the GPU emitters (SFX-146).
    gpu: bool,
    /// Per emitter of `run`, [`crate::gpu::effective`].
    effective: Vec<bool>,
    /// Whether an adapter draws emitters from birth records (SFX-354).
    recording: bool,
    /// The last update's events (SFX-189).
    events: Vec<ParticleEvent>,
    /// The last update's effect spawns (SFX-191).
    spawns: Vec<EffectSpawnRequest>,
    /// The moving obstacles the game gave it, in the world (SFX-214).
    obstacles: Vec<crate::obstacle::Obstacle>,
    /// Whether the caller moves the particles of emitters with bodies (SFX-219).
    bodies: bool,
    /// How many times its pools were made anew (SFX-219): particle ids start again then.
    epoch: u64,
    /// Its own values for the definition's controls (SFX-232).
    controls: ControlValues,
    /// The values it runs: `controls` rolled for its variant (SFX-274, SFX-275).
    varied: ControlValues,
    /// Its variant of the definition's spreads (SFX-274).
    variant: Option<u32>,
    /// Its target points in the world (SFX-235).
    targets: Targets,
}

/// Which step of an instance's life an [`EffectInstance::advance`] is (SFX-227).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// An update of its own.
    Plain,
    /// Step `k` (from 1) of a prewarm.
    Prewarm(u32),
    /// The first update's own step, after a prewarm of so many steps.
    After(u32),
}

/// What happened to an emitter's particle (SFX-189).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParticleEventKind {
    /// A particle was emitted.
    Birth,
    /// A particle died (its lifetime ended, or a field killed it).
    Death,
    /// Burst `burst` (its index in the emitter's list) fired, emitting `count` particles.
    Burst { burst: usize, count: u32 },
}

/// One of an update's events (SFX-189): where in the world it happened.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleEvent {
    /// The emitter's index in the effect.
    pub emitter: usize,
    pub kind: ParticleEventKind,
    /// World place: the particle's, or a burst's emitter origin.
    pub position: Vec3,
    /// World velocity: the particle's, zero for a burst.
    pub velocity: Vec3,
    /// The particle's seed, 0 for a burst.
    pub seed: u32,
}

/// An effect to spawn this update (SFX-191).
#[derive(Debug, Clone, PartialEq)]
pub struct EffectSpawnRequest {
    /// The emitter's index and its rule's.
    pub emitter: usize,
    pub rule: usize,
    /// The effect's name.
    pub effect: String,
    /// The event's world place and velocity.
    pub position: Vec3,
    pub velocity: Vec3,
    /// A seed for the spawned effect: a hash of the event's seed and the rule's count.
    pub seed: u32,
}

/// A burst firing's random number in `[0, 1)` (SFX-115): a hash of the instance's seed, the
/// emitter's and burst's indices, the firing `n` and `k`, drawn from no generator.
fn burst_hash(seed: u32, emitter: u32, burst: u32, n: u32, k: u32) -> f32 {
    use crate::rng::hash_u32;
    let x = hash_u32(seed ^ hash_u32(emitter ^ hash_u32(burst ^ hash_u32(n ^ hash_u32(k)))));
    (x >> 8) as f32 * (1.0 / 16_777_216.0)
}

/// The emitter frame at one moment of an update: `prev → current` by `frac`.
#[derive(Debug, Clone, Copy)]
struct Motion {
    s0: Vec3,
    r0: Quat,
    t0: Vec3,
    s1: Vec3,
    r1: Quat,
    t1: Vec3,
    velocity: Vec3,
}

impl EffectInstance {
    /// A fresh instance of `def`; emitter `e` draws from `Rng::new(seed, e)`.
    pub fn new(def: Arc<EffectDef>, seed: u64) -> Self {
        EffectInstance::with_controls(def, seed, ControlValues::default())
    }

    /// A fresh instance of `def` with its own values for the definition's controls
    /// (SFX-232): it runs the bake of the definition with them.
    /// With spreads in the definition it runs its variant (SFX-275): the values rolled from its
    /// seed around them ([`crate::quick::varied`]), unless they are exact.
    pub fn with_controls(def: Arc<EffectDef>, seed: u64, values: ControlValues) -> Self {
        let varied = crate::quick::varied(&def, seed, &values);
        let (run, burst_scale) = crate::quick::running(&def, &varied);
        EffectInstance::fresh(def, run, burst_scale, seed, values, varied)
    }

    /// [`Self::with_controls`], its bake shared through `cache` (SFX-234).
    pub fn with_controls_in(
        def: Arc<EffectDef>,
        seed: u64,
        values: ControlValues,
        cache: &mut BakeCache,
    ) -> Self {
        let varied = crate::quick::varied(&def, seed, &values);
        let (run, burst_scale) = cache.get(&def, &varied);
        EffectInstance::fresh(def, run, burst_scale, seed, values, varied)
    }

    /// A fresh instance of `def` that runs `run` with the burst factors `burst_scale`: the bake of
    /// `varied`, the values `controls` rolled.
    fn fresh(
        def: Arc<EffectDef>,
        run: Arc<EffectDef>,
        burst_scale: Vec<f32>,
        seed: u64,
        controls: ControlValues,
        varied: ControlValues,
    ) -> Self {
        EffectInstance::fresh_in(
            def,
            run,
            burst_scale,
            seed,
            controls,
            varied,
            Vec::new(),
            Vec::new(),
        )
    }

    /// [`Self::fresh`], emitter `e`'s pool and batch data in `pools[e]` and `data[e]`'s memory
    /// where they are given (SFX-289).
    #[allow(clippy::too_many_arguments)]
    fn fresh_in(
        def: Arc<EffectDef>,
        run: Arc<EffectDef>,
        burst_scale: Vec<f32>,
        seed: u64,
        controls: ControlValues,
        varied: ControlValues,
        pools: Vec<ParticlePool>,
        data: Vec<Vec<f32>>,
    ) -> Self {
        let mut pools = pools.into_iter();
        let mut data = data.into_iter();
        let variant = crate::quick::variant(&def, seed, &controls);
        let emitters = def
            .emitters
            .iter()
            .enumerate()
            .map(|(e, d)| EmitterState {
                pool: match pools.next() {
                    Some(mut pool) => {
                        pool.reset(d.capacity as usize);
                        pool
                    }
                    None => ParticlePool::new(d.capacity as usize),
                },
                rng: Rng::new(seed, e as u64),
                owed: 0.0,
                owed_distance: 0.0,
                last_emit: 0.0,
                last_pos: None,
                trail: std::collections::VecDeque::new(),
                trail_seed: 0,
                spawn_seen: Vec::new(),
                spawn_rules: Vec::new(),
                trigger_seen: 0,
                trigger_rule: None,
                paused: false,
                gpu: None,
                records: None,
            })
            .collect();
        let effective = (0..run.emitters.len())
            .map(|e| crate::gpu::effective(&run, e))
            .collect();
        let batches = def
            .emitters
            .iter()
            .enumerate()
            .map(|(e, d)| RenderBatch {
                emitter: e,
                custom: d.custom.len(),
                axis: d.appearance.facing.has_extra(),
                capacity: d.capacity,
                count: 0,
                data: {
                    let floats = d.capacity as usize
                        * crate::batch::BatchLayout {
                            custom: d.custom.len(),
                            axis: d.appearance.facing.has_extra(),
                        }
                        .stride_floats();
                    match data.next() {
                        Some(mut kept) => {
                            kept.clear();
                            kept.reserve_exact(floats);
                            kept
                        }
                        None => Vec::with_capacity(floats),
                    }
                },
                bounds: None,
                unbounded: false,
            })
            .collect();
        EffectInstance {
            def,
            run,
            burst_scale,
            seed,
            age: 0.0,
            elapsed: 0.0,
            started: false,
            prev: None,
            emitters,
            batches,
            lights: Vec::new(),
            redefined: false,
            flashed: false,
            events: Vec::new(),
            spawns: Vec::new(),
            gpu: false,
            effective,
            recording: false,
            obstacles: Vec::new(),
            bodies: false,
            epoch: 0,
            controls,
            varied,
            variant,
            targets: [None; MAX_TARGETS],
        }
    }

    /// The instance as [`Self::fresh`] makes it of `def` running `run`, with what stays
    /// through a new start: its seed, backend, obstacles, bodies, control values and targets;
    /// the next epoch.
    fn start_afresh(&mut self, def: Arc<EffectDef>, run: Arc<EffectDef>, burst_scale: Vec<f32>) {
        let (gpu, bodies, epoch, targets) = (self.gpu, self.bodies, self.epoch, self.targets);
        let recording = self.recording;
        // SFX-214: the obstacles stay until set again.
        let obstacles = std::mem::take(&mut self.obstacles);
        let controls = std::mem::take(&mut self.controls);
        let varied = std::mem::take(&mut self.varied);
        *self = EffectInstance::fresh(def, run, burst_scale, self.seed, controls, varied);
        self.gpu = gpu;
        self.set_recording(recording);
        self.obstacles = obstacles;
        // SFX-219: the caller still moves the bodies; their ids start again.
        self.bodies = bodies;
        self.epoch = epoch + 1;
        self.targets = targets;
    }

    /// Back to the state `new` made (same seed, the same backend, obstacles, bodies, control
    /// values and targets; the next epoch).
    pub fn restart(&mut self) {
        let (def, run) = (self.def.clone(), self.run.clone());
        let burst_scale = std::mem::take(&mut self.burst_scale);
        self.start_afresh(def, run, burst_scale);
    }

    /// Starts again as [`Self::with_controls_in`] makes an instance of its definition with
    /// `seed` and `values` (SFX-289): its variant rolled from the new seed, the bake of the
    /// values through `cache`; keeping what [`Self::restart`] keeps (its backend, obstacles,
    /// bodies and targets; the next epoch) and its particle pools' and batches' memory.
    pub fn restart_with(&mut self, seed: u64, values: ControlValues, cache: &mut BakeCache) {
        let def = self.def.clone();
        let varied = crate::quick::varied(&def, seed, &values);
        let (run, burst_scale) = cache.get(&def, &varied);
        let (gpu, bodies, epoch, targets) = (self.gpu, self.bodies, self.epoch, self.targets);
        let recording = self.recording;
        let obstacles = std::mem::take(&mut self.obstacles);
        let pools = self.emitters.drain(..).map(|e| e.pool).collect();
        let data = self.batches.drain(..).map(|b| b.data).collect();
        *self = EffectInstance::fresh_in(def, run, burst_scale, seed, values, varied, pools, data);
        self.gpu = gpu;
        self.set_recording(recording);
        self.obstacles = obstacles;
        self.bodies = bodies;
        self.epoch = epoch + 1;
        self.targets = targets;
    }

    /// Its own values for the definition's controls (SFX-232).
    pub fn controls(&self) -> &ControlValues {
        &self.controls
    }

    /// Gives the instance other values for its definition's controls (SFX-233). The values it
    /// has: nothing happens. Otherwise it runs the definition with them from the next update,
    /// keeping its particles as [`Self::set_def`] does, and returns `true`; when they move an
    /// emitter between the CPU and the GPU it starts afresh and returns `false`.
    ///
    /// Values that roll what it runs already (SFX-275: `exact` turned on or off where nothing
    /// varies) are kept without a bake.
    pub fn set_controls(&mut self, values: ControlValues) -> bool {
        self.set_controls_by(values, &mut |def, v| crate::quick::running(def, v))
    }

    /// [`Self::set_controls`], the bake shared through `cache` (SFX-234).
    pub fn set_controls_in(&mut self, values: ControlValues, cache: &mut BakeCache) -> bool {
        self.set_controls_by(values, &mut |def, v| cache.get(def, v))
    }

    /// [`Self::set_controls`] with `bake` making what the values run.
    fn set_controls_by(
        &mut self,
        values: ControlValues,
        bake: &mut dyn FnMut(&Arc<EffectDef>, &ControlValues) -> Running,
    ) -> bool {
        if values == self.controls {
            return true;
        }
        let varied = crate::quick::varied(&self.def, self.seed, &values);
        self.variant = crate::quick::variant(&self.def, self.seed, &values);
        self.controls = values;
        if varied == self.varied {
            return true;
        }
        let (run, burst_scale) = bake(&self.def, &varied);
        self.varied = varied;
        self.take(self.def.clone(), run, burst_scale)
    }

    /// Its variant of the definition's spreads (SFX-274): none when its values are exact or
    /// no control varies.
    pub fn variant(&self) -> Option<u32> {
        self.variant
    }

    /// Its target points in the world (SFX-235).
    pub fn targets(&self) -> &Targets {
        &self.targets
    }

    /// The target points of the following updates, in the world (SFX-235): they stay until set
    /// again; one that is not finite is not given.
    pub fn set_targets(&mut self, targets: Targets) {
        self.targets = crate::target::finite(targets);
    }

    /// Hands the motion of the particles of emitters with `bodies` to the caller (SFX-219): their
    /// steps change only their velocity (the fields) and age; [`Self::bodies`] and
    /// [`Self::move_bodies`] read and set them. Off (the default) they move as without bodies.
    pub fn set_bodies(&mut self, on: bool) {
        self.bodies = on;
    }

    /// Whether the caller moves the body particles (SFX-219).
    pub fn bodies_on(&self) -> bool {
        self.bodies
    }

    /// How many times its pools were made anew (by [`Self::restart`] or a [`Self::set_def`]
    /// that starts afresh): particle ids count from 0 again in each epoch (SFX-219).
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Whether emitter `e`'s particles are the caller's to move (SFX-219).
    fn held(&self, e: usize) -> bool {
        self.bodies && self.run.emitters.get(e).is_some_and(|d| d.bodies.is_some())
    }

    /// Emitter `e`'s live particles as bodies (SFX-219): id, place and velocity in the world
    /// (a `Local` emitter's through the transform of the last update), oldest first; empty
    /// unless its particles are the caller's to move.
    pub fn bodies(&self, e: usize) -> Vec<crate::BodyParticle> {
        // SFX-347: a paused emitter hands none (its particles are left as they are).
        if !self.held(e) || self.paused(e) {
            return Vec::new();
        }
        let pool = &self.emitters[e].pool;
        let to = self.to_world(e);
        (0..pool.len())
            .map(|i| crate::BodyParticle {
                id: pool.id[i],
                position: to.transform_point3(pool.position[i]),
                velocity: to.transform_vector3(pool.velocity[i]),
            })
            .collect()
    }

    /// Sets the particles of emitter `e` with the given ids to the given world places and
    /// velocities (SFX-219); ids not live are left out. Returns how many it set; none unless
    /// the emitter's particles are the caller's to move.
    pub fn move_bodies(&mut self, e: usize, moved: &[crate::BodyParticle]) -> usize {
        if !self.held(e) || self.paused(e) {
            return 0;
        }
        let from = guarded_inverse(self.to_world(e));
        let pool = &mut self.emitters[e].pool;
        let mut n = 0;
        for b in moved {
            if let Some(i) = pool.index_of(b.id) {
                pool.position[i] = from.transform_point3(b.position);
                pool.velocity[i] = from.transform_vector3(b.velocity);
                n += 1;
            }
        }
        n
    }

    /// From emitter `e`'s space to the world: the last update's transform for a `Local` one.
    fn to_world(&self, e: usize) -> Affine3A {
        match self.run.emitters.get(e) {
            Some(d) if d.space == Space::Local => self.prev.unwrap_or(Affine3A::IDENTITY),
            _ => Affine3A::IDENTITY,
        }
    }

    /// The moving obstacles of the following updates (SFX-214), in the world, acting in this
    /// order; at most [`crate::obstacle::MAX_OBSTACLES`] (more are left out), only those of
    /// finite numbers ([`crate::obstacle::Obstacle::is_finite`]).
    pub fn set_obstacles(&mut self, list: &[crate::obstacle::Obstacle]) {
        self.obstacles.clear();
        // Only obstacles of finite numbers (a NaN would spread to every particle it meets).
        self.obstacles.extend(
            list.iter()
                .filter(|o| o.is_finite())
                .take(crate::obstacle::MAX_OBSTACLES)
                .copied(),
        );
    }

    /// The obstacles it was given (SFX-214).
    pub fn obstacles(&self) -> &[crate::obstacle::Obstacle] {
        &self.obstacles
    }

    /// The obstacles emitter `def`'s particles meet this update (SFX-214, SFX-215): none without
    /// its response; a `Local` emitter's in its space (through the inverse of `transform`).
    fn obstacles_for(
        &self,
        def: &EmitterDef,
        transform: Affine3A,
    ) -> Option<(
        Vec<crate::obstacle::Obstacle>,
        crate::obstacle::ObstacleResponse,
    )> {
        let response = def.obstacles?.finite();
        if self.obstacles.is_empty() {
            return None;
        }
        let list = if def.space == Space::Local {
            let inverse = guarded_inverse(transform);
            self.obstacles.iter().map(|o| o.through(&inverse)).collect()
        } else {
            self.obstacles.clone()
        };
        Some((list, response))
    }

    /// Whether an adapter simulates the GPU emitters (SFX-146).
    pub fn gpu(&self) -> bool {
        self.gpu
    }

    /// Says whether an adapter simulates the emitters that can run on the GPU (SFX-146). On:
    /// from the next update each such emitter keeps slots instead of particles and
    /// [`EffectInstance::gpu_frame`] holds what the adapter runs (an emitter that holds
    /// particles steps them once more in that update and hands them over, SFX-148). Off: the
    /// slots are dropped (those particles are gone) and every emitter runs on the CPU.
    pub fn set_gpu(&mut self, on: bool) {
        self.gpu = on;
        if !on {
            for state in &mut self.emitters {
                state.gpu = None;
            }
        }
    }

    /// Says whether an adapter draws the emitters that can be kept as birth records from them
    /// (SFX-354, [`crate::record::recordable`]), whose pools and batches' particles then stay
    /// empty. Their particles go when it changes; set it before the first update.
    pub fn set_recording(&mut self, on: bool) {
        self.recording = on;
        for (e, state) in self.emitters.iter_mut().enumerate() {
            let record = on && crate::record::recordable(&self.run, e);
            if record != state.records.is_some() {
                state.pool.clear();
                state.records =
                    record.then(|| Records::new(self.run.emitters[e].capacity as usize));
            }
        }
    }

    /// Whether an adapter draws emitters from birth records (SFX-354).
    pub fn recording(&self) -> bool {
        self.recording
    }

    /// Emitter `e`'s birth records after the last update; none when it is simulated.
    pub fn records(&self, e: usize) -> Option<&Records> {
        self.emitters.get(e)?.records.as_ref()
    }

    /// Whether emitter `e` is simulated on the GPU: the instance has a backend and the emitter
    /// asks for the GPU with nothing keeping it on the CPU (SFX-146).
    pub fn on_gpu(&self, e: usize) -> bool {
        self.gpu && self.effective.get(e).copied().unwrap_or(false) && self.records(e).is_none()
    }

    /// What the adapter runs for emitter `e` after the last update (SFX-148); none for an
    /// emitter on the CPU, and before the first update with a backend.
    pub fn gpu_frame(&self, e: usize) -> Option<crate::gpu::GpuFrame<'_>> {
        self.emitters.get(e)?.gpu.as_ref().map(GpuState::frame)
    }

    /// Takes a new definition (SFX-026). With [`EffectDef::same_layout`] the particles,
    /// generators, owed fractions, age and last frame stay and the next update uses `def`;
    /// returns `true`. Otherwise the instance starts afresh with `def` and the same seed;
    /// returns `false`. Its control values stay (SFX-233): it runs `def` with them.
    /// It rolls its variant with `def`'s spreads (SFX-275).
    pub fn set_def(&mut self, def: Arc<EffectDef>) -> bool {
        self.reroll(&def);
        let (run, burst_scale) = crate::quick::running(&def, &self.varied);
        self.take(def, run, burst_scale)
    }

    /// [`Self::set_def`], the bake shared through `cache` (SFX-234).
    pub fn set_def_in(&mut self, def: Arc<EffectDef>, cache: &mut BakeCache) -> bool {
        self.reroll(&def);
        let (run, burst_scale) = cache.get(&def, &self.varied);
        self.take(def, run, burst_scale)
    }

    /// Its variant and the values it runs with `def` (SFX-275).
    fn reroll(&mut self, def: &EffectDef) {
        self.varied = crate::quick::varied(def, self.seed, &self.controls);
        self.variant = crate::quick::variant(def, self.seed, &self.controls);
    }

    /// Takes `def` running `run` (SFX-026, SFX-233): kept, `true`, or afresh, `false`.
    fn take(&mut self, def: Arc<EffectDef>, run: Arc<EffectDef>, burst_scale: Vec<f32>) -> bool {
        let effective: Vec<bool> = (0..run.emitters.len())
            .map(|e| crate::gpu::effective(&run, e))
            .collect();
        // SFX-354: so does one that makes an emitter's records possible or impossible.
        let records_stay = !self.recording
            || self
                .emitters
                .iter()
                .enumerate()
                .all(|(e, s)| s.records.is_some() == crate::record::recordable(&run, e));
        // SFX-146: a control that moves an emitter between the CPU and the GPU starts afresh too.
        if self.def.same_layout(&def) && effective == self.effective && records_stay {
            // SFX-169: an emitter whose emission mode changes counts from now.
            let age = self.age as f64;
            for (state, (old, new)) in self
                .emitters
                .iter_mut()
                .zip(self.run.emitters.iter().zip(&run.emitters))
            {
                if old.emission != new.emission {
                    state.last_emit = age;
                    state.last_pos = None;
                }
            }
            let old_run = std::mem::replace(&mut self.run, run);
            self.burst_scale = burst_scale;
            self.def = def;
            self.redefined = true;
            // SFX-149: the tables of the new definition.
            for (state, (old, new)) in self
                .emitters
                .iter_mut()
                .zip(old_run.emitters.iter().zip(&self.run.emitters))
            {
                if let Some(r) = &mut state.records {
                    r.redefined();
                }
                if let Some(g) = &mut state.gpu {
                    g.invalidate();
                    // SFX-175: particles moved by other fields: no box until they are gone.
                    // SFX-236: nor after a field's centre starts or stops following a target.
                    if old.fields != new.fields
                        || old.response_jitter != new.response_jitter
                        || old.animate != new.animate
                        || old.follow != new.follow
                        || old.motion != new.motion
                        || old.field_space != new.field_space
                    {
                        g.slots.stale();
                    }
                }
            }
            true
        } else {
            self.start_afresh(def, run, burst_scale);
            false
        }
    }

    /// The effect's first light after the last update; `None` without a light layer or before
    /// the first update (SFX-027).
    pub fn light(&self) -> Option<LightSample> {
        self.lights.first().copied()
    }

    /// Every light after the last update, [`EffectDef::light_count`] of them in the order of
    /// [`EffectDef::light_kinds`]; none without a light layer or before the first update
    /// (SFX-031, SFX-040).
    pub fn lights(&self) -> &[LightSample] {
        &self.lights
    }

    /// The definition as given (authored, with its controls and modifiers).
    pub fn def(&self) -> &Arc<EffectDef> {
        &self.def
    }

    /// The definition it runs: [`crate::quick::bake`]'s of [`EffectInstance::def`], or that
    /// definition itself when nothing is to bake (SFX-067).
    pub fn running(&self) -> &Arc<EffectDef> {
        &self.run
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Seconds the effect has played so far: its updates' and, before them, its prewarm's
    /// (SFX-227). What `Input::NodeAge`, the bursts' times and the duration read.
    pub fn age(&self) -> f32 {
        self.age
    }

    /// Seconds of the caller's updates so far (SFX-227): [`Self::age`] without the prewarm
    /// (the same number, bit for bit, without one).
    pub fn elapsed(&self) -> f32 {
        self.elapsed
    }

    /// The last update's events (SFX-189): deaths, bursts and births of the emitters that
    /// report them, in the world.
    pub fn events(&self) -> &[ParticleEvent] {
        &self.events
    }

    /// The last update's effect spawns (SFX-191).
    pub fn effect_spawns(&self) -> &[EffectSpawnRequest] {
        &self.spawns
    }

    /// The batches of the last update, one per emitter in definition order.
    pub fn batches(&self) -> &[RenderBatch] {
        &self.batches
    }

    /// Emitter `e`'s live particles.
    pub fn pool(&self, e: usize) -> &ParticlePool {
        &self.emitters[e].pool
    }

    /// Live particles over all emitters (a GPU emitter's held slots, SFX-147).
    pub fn live(&self) -> usize {
        self.emitters.iter().map(EmitterState::held).sum()
    }

    /// Whether emitter `e` was paused in the last update (SFX-347): its particles held as they
    /// are and not drawn.
    pub fn paused(&self, e: usize) -> bool {
        self.emitters.get(e).is_some_and(|s| s.paused)
    }

    /// Emitter `e`'s live particles: its pool's, or its held slots (SFX-147).
    pub fn live_of(&self, e: usize) -> usize {
        self.emitters.get(e).map_or(0, EmitterState::held)
    }

    /// Whether the last update changed the effect's picture at once (SFX-101): it was the
    /// instance's first (a spawn or a restart), the first after [`EffectInstance::set_def`], a
    /// burst emitted particles, or an emitter with no live particle before it had some after
    /// it (a burst-like start: a muzzle flash's flare, a rate switched on). A reflection probe
    /// refreshes its whole cube on such a frame.
    pub fn flashed(&self) -> bool {
        self.flashed
    }

    /// Past its duration (as its controls set it: the running definition's) with no particle
    /// left (never, without a duration).
    pub fn is_finished(&self) -> bool {
        self.run.duration.is_some_and(|d| self.age > d) && self.live() == 0
    }

    /// Advances the instance by `dt` seconds with the emitter frame now at `transform`
    /// (SFX-006..SFX-011), then packs the batches (SFX-014). A non-finite or negative `dt` is
    /// `0`: nothing moves or is emitted continuously; the batches are re-packed with `inputs`.
    ///
    /// SFX-227: the first update of a fresh instance whose definition has a prewarm first
    /// plays its steps, each [`PREWARM_STEP`] long with `inputs` at `transform`, without the
    /// game's obstacles and with the bodies moved by the core (SFX-228); what those steps
    /// report (events, effect spawns) is dropped. With a backend, the GPU plays the steps of
    /// the emitters whose step stays the same through them (SFX-229).
    ///
    /// SFX-287: an asleep instance (nothing held, nothing to emit) takes a short path with the
    /// same result.
    pub fn update(&mut self, dt: f32, inputs: &Inputs, transform: Affine3A) {
        self.update_by(dt, inputs, transform, true);
    }

    /// [`Self::update`] always by the full step, never the asleep instance's short path
    /// (SFX-287): for the tests that prove the two equal.
    #[doc(hidden)]
    pub fn update_full(&mut self, dt: f32, inputs: &Inputs, transform: Affine3A) {
        self.update_by(dt, inputs, transform, false);
    }

    /// [`Self::update`], saying whether it took the asleep instance's short path (SFX-287): for
    /// the tests that prove it is taken.
    #[doc(hidden)]
    pub fn update_slept(&mut self, dt: f32, inputs: &Inputs, transform: Affine3A) -> bool {
        self.update_by(dt, inputs, transform, true)
    }

    /// The update; whether it took the short path.
    fn update_by(&mut self, dt: f32, inputs: &Inputs, transform: Affine3A, short: bool) -> bool {
        let dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.0 };
        let mut slept = false;
        let steps = if self.started {
            0
        } else {
            self.run.prewarm_steps()
        };
        if steps > 0 {
            // SFX-228: the steps are the core's own, whatever the game set for the present: no
            // obstacles, and the bodies moved by the core.
            let bodies = std::mem::replace(&mut self.bodies, false);
            let obstacles = std::mem::take(&mut self.obstacles);
            for k in 1..=steps {
                self.advance(PREWARM_STEP, inputs, transform, Phase::Prewarm(k));
            }
            self.bodies = bodies;
            self.obstacles = obstacles;
            self.advance(dt, inputs, transform, Phase::After(steps));
        } else if short && self.asleep_step(dt, inputs, transform) {
            slept = true;
        } else {
            self.advance(dt, inputs, transform, Phase::Plain);
        }
        self.elapsed += dt;
        // SFX-101: the caller's first update shows the effect at once.
        if steps > 0 {
            self.flashed = true;
        }
        slept
    }

    /// One step of [`Self::update`], `dt` already not negative and finite. A prewarm's step
    /// is seen by nobody: its batches are packed only where the next step needs them (the
    /// lights read every batch; a trail's records are kept as it is packed), and with a
    /// backend only the emitters whose prewarm the GPU can play keep slots in it (SFX-229).
    fn advance(&mut self, dt: f32, inputs: &Inputs, transform: Affine3A, phase: Phase) {
        let unseen = matches!(phase, Phase::Prewarm(_));
        // SFX-146, SFX-229: per emitter, whether it keeps slots in this step.
        let slotted: Vec<bool> = self
            .run
            .emitters
            .iter()
            .zip(&self.effective)
            .zip(&self.emitters)
            .map(|((d, effective), state)| {
                self.gpu
                    && *effective
                    && state.records.is_none()
                    && (!unseen || crate::gpu::steady(d))
            })
            .collect();
        let prev = self.prev.unwrap_or(transform);
        let (s0, r0, t0) = frame_parts(prev);
        let (s1, r1, t1) = frame_parts(transform);
        let motion = Motion {
            s0,
            r0,
            t0,
            s1,
            r1,
            t1,
            velocity: if dt > 0.0 { (t1 - t0) / dt } else { Vec3::ZERO },
        };
        let age0 = self.age;
        let age1 = age0 + dt;
        let first = !self.started;
        let lod = if inputs.lod.is_nan() {
            0.0
        } else {
            inputs.lod.clamp(0.0, 1.0)
        };
        let ctx = Ctx {
            intensity: inputs.intensity,
            lod: inputs.lod,
            node_age: age1,
            particle_age_norm: 0.0,
            particle_speed: 0.0,
            params: inputs.params,
            strip: 0.0,
        };
        let frame = crate::field::Frame {
            transform,
            inverse: guarded_inverse(transform),
            seed: (self.seed ^ (self.seed >> 32)) as u32,
            time: age1,
        };
        // SFX-144: a `Local` emitter emits and steps at the identity frame, not moving.
        let local_frame = crate::field::Frame {
            transform: Affine3A::IDENTITY,
            inverse: Affine3A::IDENTITY,
            ..frame
        };
        let local_motion = Motion {
            s0: Vec3::ONE,
            r0: Quat::IDENTITY,
            t0: Vec3::ZERO,
            s1: Vec3::ONE,
            r1: Quat::IDENTITY,
            t1: Vec3::ZERO,
            velocity: Vec3::ZERO,
        };
        let duration = self.run.duration;
        // SFX-189: this update's events, in the world.
        let mut events = std::mem::take(&mut self.events);
        events.clear();
        let world = |def: &EmitterDef, p: Vec3, v: Vec3| {
            if def.space == Space::Local {
                (
                    transform.transform_point3(p),
                    transform.transform_vector3(v),
                )
            } else {
                (p, v)
            }
        };
        let particle_event = |e: usize, def: &EmitterDef, pool: &ParticlePool, i: usize, kind| {
            let (position, velocity) = world(def, pool.position[i], pool.velocity[i]);
            ParticleEvent {
                emitter: e,
                kind,
                position,
                velocity,
                seed: pool.seed[i],
            }
        };
        // SFX-101: what makes this update a flash.
        let mut flashed = first || std::mem::take(&mut self.redefined);
        // SFX-141: each child emitter's parent, and the events gathered for it this update.
        let parents = child_parents(&self.run.emitters);
        let mut pending: Vec<Vec<Spawn>> = vec![Vec::new(); self.run.emitters.len()];
        // SFX-165: each animated emitter's shape and fields as its animations drive them now,
        // once for the whole update (emission, fields, children, the GPU step).
        // SFX-168: and the fields of those in the effect's frame turned by its rotation now.
        // SFX-235: and the vectors that follow a target, at the target in the instance's space.
        let targets = crate::target::to_local(&self.targets, &frame.inverse);
        let animated: Vec<Option<EmitterDef>> = self
            .run
            .emitters
            .iter()
            .map(|d| crate::animate::for_update_with(d, &ctx, r1, &targets))
            .collect();
        // SFX-219: per emitter, whether the caller moves its particles.
        let held: Vec<bool> = (0..self.run.emitters.len()).map(|e| self.held(e)).collect();
        // SFX-214, SFX-215: per emitter, the obstacles its particles meet (in their space);
        // none for particles the caller moves (SFX-219).
        let obstacles: Vec<_> = self
            .run
            .emitters
            .iter()
            .zip(&held)
            .map(|(d, held)| {
                if *held {
                    None
                } else {
                    self.obstacles_for(d, transform)
                }
            })
            .collect();
        for (e, def) in self.run.emitters.iter().enumerate() {
            let def: &EmitterDef = animated[e].as_ref().unwrap_or(def);
            let state = &mut self.emitters[e];
            // SFX-102: an emitter switched off spawns nothing and its particles are gone at
            // once (what is left on screen is what the other emitters draw); switched on again
            // it starts as from nothing (its generator goes on where it was).
            // SFX-148: the last update's spawns and reset are gone.
            if let Some(g) = &mut state.gpu {
                g.begin();
            }
            // SFX-347: paused or not, this update's (set below for an emitter that steps).
            state.paused = false;
            if !def.enabled {
                state.pool.clear();
                if let Some(r) = &mut state.records {
                    r.clear();
                }
                // SFX-147: every slot free, and the GPU's emptied.
                if let Some(g) = &mut state.gpu {
                    g.empty();
                }
                state.owed = 0.0;
                state.owed_distance = 0.0;
                // SFX-169: switched on again it counts from then, not from before it was off.
                state.last_emit = age1 as f64;
                state.last_pos = None;
                state.trail.clear();
                continue;
            }
            // SFX-184: a trail or beam draws its own joints and emits no particles; records of a
            // trail are kept only while it is one.
            if !matches!(def.strip, Strip::Trail { .. }) || !joints_only(def) {
                state.trail.clear();
            }
            if joints_only(def) {
                state.pool.clear();
                state.owed = 0.0;
                continue;
            }
            // SFX-347: paused at a factor of 0, its particles are left as they are.
            let paused = def.lod_mode == crate::emitter::LodMode::Pause
                && state.gpu.is_none()
                && !slotted[e]
                && def.count_factor(lod, &ctx) == 0.0;
            state.paused = paused;
            let had = state.held() > 0;
            let (fr, mo) = if def.space == Space::Local {
                (&local_frame, &local_motion)
            } else {
                (&frame, &motion)
            };
            // SFX-219: the caller's particles stay where it put them in the world while a
            // `Local` emitter's frame moves: into the new frame from the last one.
            if held[e] && def.space == Space::Local && prev != transform && !paused {
                let m = guarded_inverse(transform) * prev;
                let pool = &mut state.pool;
                for i in 0..pool.len() {
                    pool.position[i] = m.transform_point3(pool.position[i]);
                    pool.velocity[i] = m.transform_vector3(pool.velocity[i]);
                }
            }
            // SFX-147: a GPU emitter's slots age; the GPU steps its particles.
            // SFX-354: recorded particles only end.
            if let Some(r) = &mut state.records {
                r.advance(age1);
            }
            match &mut state.gpu {
                Some(g) => g.slots.advance(dt),
                None if paused => {}
                None => step_particles(
                    &mut state.pool,
                    def,
                    fr,
                    dt,
                    &ctx,
                    obstacles[e].as_ref(),
                    held[e],
                ),
            }
            // SFX-189: an emitter simulated on the GPU (from its first update, which still runs
            // on the CPU before the handover) reports its bursts only.
            let on_gpu = slotted[e];
            // SFX-189, SFX-191: the deaths.
            if def.gathers(crate::emitter::SpawnOn::Death) && !on_gpu && !paused {
                let pool = &state.pool;
                for i in 0..pool.len() {
                    if pool.age[i] >= pool.lifetime[i] {
                        events.push(particle_event(e, def, pool, i, ParticleEventKind::Death));
                    }
                }
            }
            // SFX-141: the deaths and the intervals passed, for the children of this emitter.
            for (c, parent) in parents.iter().enumerate() {
                if *parent != Some(e) || paused {
                    continue;
                }
                let pool = &state.pool;
                match self.run.emitters[c].trigger.as_ref().map(|t| t.event) {
                    Some(crate::emitter::TriggerEvent::Death) => {
                        for i in 0..pool.len() {
                            if pool.age[i] >= pool.lifetime[i] {
                                pending[c].push(Spawn::of(pool, i, 1));
                            }
                        }
                    }
                    Some(crate::emitter::TriggerEvent::Every { interval }) => {
                        for i in 0..pool.len() {
                            let n = passes(pool.age[i] - dt, pool.age[i], interval);
                            if n > 0 && pool.age[i] < pool.lifetime[i] {
                                pending[c].push(Spawn::of(pool, i, n));
                            }
                        }
                    }
                    _ => {}
                }
            }
            state.pool.remove_dead();
            let born_from = state.pool.len();
            // SFX-007, SFX-163: the factor on this emitter's counts.
            let factor = def.count_factor(lod, &ctx);
            // SFX-169, SFX-170: alchemy's count from the last emit, its keys and spacing.
            let alchemy = def.emission == crate::emitter::Emission::Alchemy;
            if alchemy && duration.is_none_or(|d| age0 < d) {
                let local = def.space == Space::Local;
                flashed |= alchemy_emit(
                    state,
                    def,
                    mo,
                    age1,
                    factor,
                    self.burst_scale[e],
                    local,
                    duration,
                    &ctx,
                );
            }
            // What every particle born in this update starts with, before its jitter.
            let born = (def.lifetime.eval(&ctx), def.speed.eval(&ctx));
            // SFX-008: bursts at their times in (age0, age1] ([age0, age1] on the first update).
            for (b, burst) in def.bursts.iter().enumerate().filter(|_| !alchemy) {
                // SFX-115: a firing's random numbers, from the seed and its place alone.
                let h = |n: u32, k: u32| burst_hash(frame.seed, e as u32, b as u32, n, k);
                let repeat_jitter = burst.repeat_jitter.clamp(0.0, 1.0);
                let count_jitter = burst.count_jitter.clamp(0.0, 1.0);
                // The first repeat that can fire: one below `(age0 - time) / r` so rounding never
                // skips one (an earlier `t` fails the `fires` test). Starting at 0 every update
                // would make the walk grow with the age and, with the guard below, stop the
                // bursts for good after 100 000 repeats.
                let first_n = match burst.repeat {
                    Some(r) if r > 0.0 && age0 > burst.time => {
                        (((age0 - burst.time) / r).floor() as u32).saturating_sub(1)
                    }
                    _ => 0,
                };
                let mut n = first_n;
                loop {
                    let t = match burst.repeat {
                        Some(r) if r > 0.0 && repeat_jitter > 0.0 => {
                            burst.time + r * (n as f32 + repeat_jitter * h(n, 0))
                        }
                        Some(r) if r > 0.0 => burst.time + r * n as f32,
                        _ if n > 0 => break,
                        _ => burst.time,
                    };
                    // The guard bounds one update's walk (a huge `dt` over a tiny `repeat`).
                    if t > age1 || duration.is_some_and(|d| t > d) || n - first_n > 100_000 {
                        break;
                    }
                    let fires = if first { t >= age0 } else { t > age0 };
                    if fires {
                        // SFX-064: the density on the count (1 when neutral, exact).
                        let base = if count_jitter > 0.0 {
                            burst.count as f32 * (1.0 + count_jitter * (2.0 * h(n, 1) - 1.0))
                        } else {
                            burst.count as f32
                        };
                        let count = (base * self.burst_scale[e] * factor).floor() as u32;
                        flashed |= count > 0;
                        let held_before = state.held();
                        for _ in 0..count {
                            // SFX-164: a burst stops at the live cap.
                            if def.live_room(state.held(), &ctx) == 0 {
                                break;
                            }
                            emit(state, def, mo, 1.0, age1 - t, born);
                        }
                        // SFX-189, SFX-191: the firing, with what it emitted.
                        if def.gathers(crate::emitter::SpawnOn::Burst) {
                            events.push(ParticleEvent {
                                emitter: e,
                                kind: ParticleEventKind::Burst {
                                    burst: b,
                                    count: state.held().saturating_sub(held_before) as u32,
                                },
                                position: transform.transform_point3(def.offset),
                                velocity: Vec3::ZERO,
                                seed: 0,
                            });
                        }
                    }
                    n += 1;
                }
            }
            // SFX-007: the continuous rate, and SFX-090: the distance travelled, spread over the
            // update (SFX-006).
            let emitting = duration.is_none_or(|d| age0 < d);
            if emitting && dt > 0.0 {
                let owe = |rate: f32, amount: f32, owed: &mut f32| owe(rate, factor, amount, owed);
                // SFX-169: an alchemy emitter's rate is counted from its last emit, above.
                let by_time = if alchemy {
                    0
                } else {
                    owe(def.rate.eval(&ctx), dt, &mut state.owed)
                };
                // SFX-009, SFX-164: the capacity's room and the live cap's.
                let room = state.room().min(def.live_room(state.held(), &ctx));
                if def.per_distance == crate::prop::Prop::Const(0.0) {
                    let n = by_time.min(room);
                    for k in 0..n {
                        let frac = (k + 1) as f32 / n as f32;
                        emit(state, def, mo, frac, dt * (1.0 - frac), born);
                    }
                } else {
                    // SFX-090: a particle wherever the distance owed reaches a whole one, so a
                    // trail's particles lie evenly along the path; merged with the rate's.
                    let (rate, travelled) =
                        (def.per_distance.eval(&ctx), motion.t1.distance(motion.t0));
                    let owed0 = state.owed_distance;
                    let by_distance = owe(rate, travelled, &mut state.owed_distance);
                    let per = rate.max(0.0) * factor * travelled;
                    // Both lists rise, so the `room` earliest of each hold the earliest of
                    // both (a teleport owes far more than fit, and is not listed whole).
                    let mut fracs: Vec<f32> = (0..by_time.min(room))
                        .map(|k| (k + 1) as f32 / by_time as f32)
                        .chain(
                            (0..by_distance.min(room))
                                .map(|j| ((j as f32 + 1.0 - owed0) / per).clamp(0.0, 1.0)),
                        )
                        .collect();
                    fracs.sort_by(f32::total_cmp);
                    fracs.truncate(room);
                    for frac in fracs {
                        emit(state, def, mo, frac, dt * (1.0 - frac), born);
                    }
                }
            }
            flashed |= !had && state.held() > 0;
            // SFX-189, SFX-191: the births.
            if def.gathers(crate::emitter::SpawnOn::Birth) && !on_gpu {
                for i in born_from..state.pool.len() {
                    events.push(particle_event(
                        e,
                        def,
                        &state.pool,
                        i,
                        ParticleEventKind::Birth,
                    ));
                }
            }
            // SFX-141: the births, for the children of this emitter.
            for (c, parent) in parents.iter().enumerate() {
                if *parent == Some(e)
                    && matches!(
                        self.run.emitters[c].trigger.as_ref().map(|t| t.event),
                        Some(crate::emitter::TriggerEvent::Birth)
                    )
                {
                    for i in born_from..state.pool.len() {
                        pending[c].push(Spawn::of(&state.pool, i, 1));
                    }
                }
            }
        }
        // SFX-141: the children spawn at their parents' events, in the emitters' order, each
        // event's particles at once; what a child spawns is a birth for its own children later
        // in the list.
        let (scale, rotation) = (s1, r1);
        for c in 0..self.run.emitters.len() {
            // SFX-165: a child emits from its shape as its animations drive it now.
            let def: &EmitterDef = animated[c].as_ref().unwrap_or(&self.run.emitters[c]);
            let spawns = std::mem::take(&mut pending[c]);
            let Some(trigger) = def.trigger.as_ref() else {
                continue;
            };
            // SFX-270: a live edit of the trigger counts afresh, seen every update (with or
            // without events, the child on or off).
            {
                let state = &mut self.emitters[c];
                if state.trigger_rule.as_ref() != Some(trigger) {
                    state.trigger_rule = Some(trigger.clone());
                    state.trigger_seen = 0;
                }
            }
            // SFX-184: a trail or beam draws its own joints and takes no particles.
            if !def.enabled || spawns.is_empty() || joints_only(def) {
                continue;
            }
            let per = (trigger.count as f32 * self.burst_scale[c] * def.count_factor(lod, &ctx))
                .floor() as u32;
            // SFX-144: the events from the parent's space into the child's.
            let from = parents[c].map_or(Space::World, |p| self.run.emitters[p].space);
            let local = def.space == Space::Local;
            let state = &mut self.emitters[c];
            // SFX-270: every event counted; each takes the passes that fall on a multiple of
            // `every`.
            let every = u64::from(trigger.every.max(1));
            let spawns: Vec<Spawn> = spawns
                .into_iter()
                .filter_map(|ev| {
                    let first = state.trigger_seen;
                    state.trigger_seen += u64::from(ev.times);
                    let times = u32::try_from(multiples(first, state.trigger_seen, every))
                        .unwrap_or(u32::MAX);
                    (times > 0).then_some(Spawn { times, ..ev })
                })
                .collect();
            let born_from = state.pool.len();
            let held_before = state.held();
            let born = (def.lifetime.eval(&ctx), def.speed.eval(&ctx));
            'events: for ev in &spawns {
                let (position, velocity) = match (from, def.space) {
                    (Space::Local, Space::World) => (
                        frame.transform.transform_point3(ev.position),
                        frame.transform.transform_vector3(ev.velocity),
                    ),
                    (Space::World, Space::Local) => (
                        frame.inverse.transform_point3(ev.position),
                        frame.inverse.transform_vector3(ev.velocity),
                    ),
                    _ => (ev.position, ev.velocity),
                };
                let (scale, rotation) = if local {
                    (Vec3::ONE, Quat::IDENTITY)
                } else {
                    (scale, rotation)
                };
                let m = Motion {
                    s0: scale,
                    r0: rotation,
                    t0: position,
                    s1: scale,
                    r1: rotation,
                    t1: position,
                    velocity,
                };
                for _ in 0..per.saturating_mul(ev.times) {
                    // SFX-009, SFX-164: the capacity and the live cap.
                    if state.room() == 0 || def.live_room(state.held(), &ctx) == 0 {
                        break 'events;
                    }
                    emit(state, def, &m, 1.0, 0.0, born);
                }
            }
            flashed |= state.held() > held_before;
            // SFX-189: a child's births, after it spawned (not a GPU child's, its first update
            // included).
            if def.gathers(crate::emitter::SpawnOn::Birth) && !slotted[c] {
                for i in born_from..state.pool.len() {
                    events.push(particle_event(
                        c,
                        def,
                        &state.pool,
                        i,
                        ParticleEventKind::Birth,
                    ));
                }
            }
            for (g, parent) in parents.iter().enumerate() {
                if g > c
                    && *parent == Some(c)
                    && matches!(
                        self.run.emitters[g].trigger.as_ref().map(|t| t.event),
                        Some(crate::emitter::TriggerEvent::Birth)
                    )
                {
                    for i in born_from..state.pool.len() {
                        pending[g].push(Spawn::of(&state.pool, i, 1));
                    }
                }
            }
        }
        self.flashed = flashed;
        // SFX-191: each rule's requests from the gathered events, in the emitters' and rules'
        // order; then only the events reported are kept (SFX-189).
        let mut spawns = std::mem::take(&mut self.spawns);
        spawns.clear();
        for (e, def) in self.run.emitters.iter().enumerate() {
            if def.spawn_effects.is_empty() {
                continue;
            }
            let state = &mut self.emitters[e];
            // A live edit of the rules counts afresh (no count follows an index to another
            // rule).
            if state.spawn_rules != def.spawn_effects {
                state.spawn_rules.clone_from(&def.spawn_effects);
                state.spawn_seen.clear();
                state.spawn_seen.resize(def.spawn_effects.len(), 0);
            }
            let seen = &mut state.spawn_seen;
            let instance = (self.seed ^ (self.seed >> 32)) as u32;
            for (r, rule) in def.spawn_effects.iter().enumerate() {
                let mut made = 0;
                for ev in events
                    .iter()
                    .filter(|ev| ev.emitter == e && rule.follows(&ev.kind))
                {
                    let n = seen[r];
                    seen[r] += 1;
                    if made >= rule.limit || !n.is_multiple_of(u64::from(rule.every.max(1))) {
                        continue;
                    }
                    made += 1;
                    if rule.effect.is_empty() {
                        continue;
                    }
                    use crate::rng::hash_u32;
                    spawns.push(EffectSpawnRequest {
                        emitter: e,
                        rule: r,
                        effect: rule.effect.clone(),
                        position: ev.position,
                        velocity: ev.velocity,
                        seed: hash_u32(
                            ev.seed
                                ^ hash_u32(
                                    instance
                                        ^ hash_u32(
                                            e as u32 ^ hash_u32(n as u32 ^ hash_u32(r as u32)),
                                        ),
                                ),
                        ),
                    });
                }
            }
        }
        self.spawns = spawns;
        events.retain(|ev| self.run.emitters[ev.emitter].reports(&ev.kind));
        self.events = events;
        self.age = age1;
        self.started = true;
        self.prev = Some(transform);
        // SFX-148: with a backend, an emitter that can run on the GPU hands its particles over
        // (this update stepped them on the CPU once more); SFX-149, SFX-150: each GPU emitter's
        // tables and step.
        for (e, def) in self.run.emitters.iter().enumerate() {
            let state = &mut self.emitters[e];
            if slotted[e] && state.gpu.is_none() {
                state.gpu = Some(GpuState::adopt(&mut state.pool));
            }
            if let Some(g) = &mut state.gpu {
                match phase {
                    // SFX-229: a prewarm's births wait for the update after it.
                    Phase::Prewarm(step) => {
                        g.keep(step);
                        continue;
                    }
                    Phase::After(steps) => g.release(steps, PREWARM_STEP, age0),
                    Phase::Plain => {}
                }
                // SFX-165: the step's fields as the animations drive them now.
                g.finish(
                    animated[e].as_ref().unwrap_or(def),
                    &ctx,
                    &frame,
                    dt,
                    r1,
                    obstacles[e].as_ref(),
                );
            }
        }
        self.pack(
            &ctx,
            &frame,
            &local_frame,
            &animated,
            unseen && self.run.lights.is_empty(),
        );
        // SFX-027, SFX-031: the lights at the current frame.
        let finished = self.is_finished();
        self.sample_lights(transform, &ctx, finished, dt);
    }

    /// Whether this update of the instance is an asleep instance's (SFX-287): started, not just
    /// redefined, without lights, every emitter either switched off (and not kept by a GPU
    /// backend) or holding nothing on the CPU with nothing to emit: no alchemy, no joints, no
    /// burst events, and a count factor of exactly 0 unless the step is 0 or the duration over.
    #[doc(hidden)]
    pub fn sleeps(&self, dt: f32, inputs: &Inputs, transform: Affine3A) -> bool {
        let dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.0 };
        self.quiet(dt, inputs, transform).is_some()
    }

    /// What an asleep instance's update reads, when this update (`dt` not negative and finite)
    /// is one ([`Self::sleeps`]); the cheap tests first.
    fn quiet(&self, dt: f32, inputs: &Inputs, transform: Affine3A) -> Option<Quiet> {
        if !self.started || self.redefined || !self.run.lights.is_empty() {
            return None;
        }
        let quiet = Quiet::of(self, dt, inputs, transform);
        for (e, (def, state)) in self.run.emitters.iter().zip(&self.emitters).enumerate() {
            // SFX-146, SFX-148: slots (or a handover into them) are the full step's.
            if state.gpu.is_some()
                || (self.gpu
                    && state.records.is_none()
                    && self.effective.get(e).copied().unwrap_or(false))
            {
                return None;
            }
            if def.enabled
                && ((state.held() > 0 && !quiet.pauses(def))
                    || joints_only(def)
                    || def.emission == crate::emitter::Emission::Alchemy
                    || def.gathers(crate::emitter::SpawnOn::Burst))
            {
                return None;
            }
        }
        self.run
            .emitters
            .iter()
            .zip(&self.emitters)
            .filter(|(def, _)| def.enabled)
            .all(|(def, state)| {
                // SFX-008: a burst fires only in a step, before the duration's end.
                (quiet.dt == 0.0 || quiet.past || def.count_factor(quiet.lod, &quiet.ctx) == 0.0)
                    && quiet.owed(def, state).is_some()
            })
            .then_some(quiet)
    }

    /// SFX-287: the step of an asleep instance, when [`Self::sleeps`] (else `false`, nothing
    /// changed). What [`Self::advance`] would change, changed as it would: the clock, the last
    /// frame, the owed fractions by the same arithmetic, the switched-off emitters' reset
    /// (SFX-102); empty events, spawns, batches and lights. No random number is drawn. (The
    /// children's trigger counts and the spawn rules' counts, which a full step restarts when the
    /// rules changed, stay: a change of rules is a redefinition, which takes the full step.)
    fn asleep_step(&mut self, dt: f32, inputs: &Inputs, transform: Affine3A) -> bool {
        let Some(quiet) = self.quiet(dt, inputs, transform) else {
            return false;
        };
        let age1 = self.age + dt;
        for (def, state) in self.run.emitters.iter().zip(&mut self.emitters) {
            state.paused = false;
            if !def.enabled {
                // SFX-102, SFX-169: as the full step resets an emitter switched off.
                state.pool.clear();
                state.owed = 0.0;
                state.owed_distance = 0.0;
                state.last_emit = age1 as f64;
                state.last_pos = None;
                state.trail.clear();
            } else {
                state.trail.clear();
                // SFX-347: its particles left as they are.
                state.paused = quiet.pauses(def);
                if let Some((by_time, by_distance)) = quiet.owed(def, state) {
                    state.owed = by_time;
                    state.owed_distance = by_distance;
                }
            }
        }
        // SFX-014, SFX-174: every batch empty, as packing an empty pool leaves it.
        for (batch, def) in self.batches.iter_mut().zip(&self.run.emitters) {
            let ribbon = matches!(def.appearance.facing, crate::emitter::Facing::Ribbon { .. });
            batch.data.clear();
            batch.count = 0;
            batch.axis = def.appearance.facing.is_perp() || ribbon;
            batch.unbounded = def.appearance.screen_size;
            batch.bounds = None;
        }
        self.events.clear();
        self.spawns.clear();
        self.flashed = false;
        self.lights.clear();
        self.age = age1;
        self.started = true;
        self.prev = Some(transform);
        true
    }

    /// SFX-031, SFX-040..SFX-045: every layer's lights.
    fn sample_lights(&mut self, transform: Affine3A, ctx: &Ctx, finished: bool, dt: f32) {
        if self.run.lights.is_empty() {
            self.lights.clear();
            return;
        }
        // SFX-347: no light samples a paused emitter's particles.
        let empty = ParticlePool::default();
        let views: Vec<crate::light::EmitterView<'_>> = self
            .run
            .emitters
            .iter()
            .zip(&self.emitters)
            .zip(&self.batches)
            .map(|((def, st), batch)| crate::light::EmitterView {
                def,
                pool: if st.paused { &empty } else { &st.pool },
                batch,
            })
            .collect();
        let frame = crate::light::Frame {
            transform,
            ctx,
            finished,
            dt,
            budget: self.run.light_budget.min(MAX_LIGHT_BUDGET),
        };
        crate::light::sample(
            &self.run.lights,
            &views,
            &self.run.emitters,
            &frame,
            &mut self.lights,
        );
    }

    /// SFX-014: every live particle into its emitter's batch; SFX-121, SFX-120: its colour
    /// through the blackbody and the palette; SFX-117: times the glow wave at its local position.
    /// SFX-144: a `Local` emitter's particles through `frame`'s transform, its wave at
    /// `local_frame`; SFX-145: a perp emitter's axes after the custom channels.
    /// `joints_alone` (a prewarm's step without lights, SFX-227): only the emitters that draw
    /// their own joints are packed (a trail keeps its records here); the others' batches are
    /// left for the next packing, which writes them whole.
    fn pack(
        &mut self,
        ctx: &Ctx,
        frame: &crate::field::Frame,
        local_frame: &crate::field::Frame,
        animated: &[Option<EmitterDef>],
        joints_alone: bool,
    ) {
        let empty = ParticlePool::default();
        for (e, def) in self.run.emitters.iter().enumerate() {
            // SFX-165: this update's animated numbers (a beam's end among them).
            let def = animated.get(e).and_then(Option::as_ref).unwrap_or(def);
            if joints_alone && !joints_only(def) {
                continue;
            }
            // SFX-354: its particles are the adapter's to make.
            if let Some(r) = &mut self.emitters[e].records {
                let batch = &mut self.batches[e];
                batch.data.clear();
                batch.axis = false;
                batch.bounds = r.settle(def, ctx, frame.transform);
                batch.count = r.live() as u32;
                batch.unbounded = def.appearance.screen_size
                    || batch
                        .bounds
                        .is_some_and(|(lo, hi)| !(lo.is_finite() && hi.is_finite()));
                if batch.unbounded {
                    batch.bounds = None;
                }
                continue;
            }
            let local = def.space == Space::Local;
            let ribbon = matches!(def.appearance.facing, crate::emitter::Facing::Ribbon { .. });
            // SFX-184: a trail's or beam's joints in its particles' space (none: its particles).
            let joints = if ribbon && !def.enabled {
                // Switched off: nothing to draw (SFX-102).
                (def.strip != Strip::Particles).then(Vec::new)
            } else if ribbon {
                let origin = if local {
                    def.offset
                } else {
                    frame.transform.transform_point3(def.offset)
                };
                let now = ctx.node_age;
                let cap = def.capacity.max(1) as usize;
                match def.strip {
                    Strip::Particles => None,
                    Strip::Trail { length, spacing } => {
                        let state = &mut self.emitters[e];
                        let far = state
                            .trail
                            .back()
                            .is_none_or(|(p, _, _)| (*p - origin).length() >= spacing);
                        if far {
                            state.trail.push_back((origin, now, state.trail_seed));
                            state.trail_seed = state.trail_seed.wrapping_add(1);
                        }
                        let trail = &mut state.trail;
                        while trail
                            .front()
                            .is_some_and(|(_, t, _)| now - *t > length || trail.len() > cap - 1)
                        {
                            trail.pop_front();
                        }
                        let life = length.max(1e-6);
                        let mut out: Vec<Joint> = trail
                            .iter()
                            .map(|(p, t, s)| Joint::plain(*p, now - *t, life, *s))
                            .collect();
                        // Attached: the current origin ends the band (unless just recorded), with
                        // the seed its record will take.
                        if !far {
                            out.push(Joint::plain(origin, 0.0, life, state.trail_seed));
                        }
                        Some(out)
                    }
                    // SFX-223, SFX-224: thrown off its line, with branches, in the instance's
                    // local space; a world emitter's joints then through its transform.
                    Strip::Beam { to, segments } if def.beam_jitter.is_some() => {
                        let jitter = def.beam_jitter.unwrap_or_default();
                        let seed = crate::beam::seed(frame.seed, jitter.seed);
                        Some(
                            crate::beam::joints(
                                &jitter,
                                seed,
                                now,
                                def.offset,
                                to,
                                segments,
                                def.capacity,
                            )
                            .iter()
                            .enumerate()
                            .map(|(k, j)| Joint {
                                p: if local {
                                    j.position
                                } else {
                                    frame.transform.transform_point3(j.position)
                                },
                                age: 0.0,
                                life: 1.0,
                                seed: k as u32,
                                cut: j.cut,
                                width: j.width,
                                brightness: j.brightness,
                            })
                            .collect(),
                        )
                    }
                    Strip::Beam { to, segments } => {
                        let to = if local {
                            to
                        } else {
                            frame.transform.transform_point3(to)
                        };
                        // At most capacity − 1 segments; none below a capacity of 2.
                        let n = segments.min((cap as u32).saturating_sub(1));
                        if def.capacity < 2 || n == 0 {
                            Some(Vec::new())
                        } else {
                            Some(
                                (0..=n)
                                    .map(|k| {
                                        Joint::plain(
                                            to.lerp(origin, k as f32 / n as f32),
                                            0.0,
                                            1.0,
                                            k,
                                        )
                                    })
                                    .collect(),
                            )
                        }
                    }
                }
            } else {
                None
            };
            // SFX-347: a paused emitter's particles are not drawn.
            let pool = if self.emitters[e].paused {
                &empty
            } else {
                &self.emitters[e].pool
            };
            let batch = &mut self.batches[e];
            let perp = def.appearance.facing.is_perp();
            let wave_frame = if local { local_frame } else { frame };
            // SFX-358: the band goes on to where its newest particle was born; a full pool's
            // oldest particle then gives its row.
            let lead = match pool.len() {
                n if n > 1 && ribbon && joints.is_none() && def.appearance.ribbon_lead => {
                    crate::ribbon::lead(
                        (pool.position[n - 1], pool.age[n - 1]),
                        (pool.position[n - 2], pool.age[n - 2]),
                    )
                }
                _ => None,
            };
            let first = usize::from(lead.is_some() && pool.len() >= def.capacity as usize);
            let count = joints
                .as_ref()
                .map_or(pool.len() - first + usize::from(lead.is_some()), Vec::len);
            // The particle row `i` draws, and where.
            let of = |i: usize| (i + first).min(pool.len().saturating_sub(1));
            let at = |i: usize| match lead {
                Some(p) if i + 1 == count => p,
                _ => pool.position[of(i)],
            };
            batch.data.clear();
            batch.count = count as u32;
            batch.axis = perp || ribbon;
            // SFX-183: each joint's place along its band, from its packed (world) position.
            let world = |p: Vec3| {
                if local {
                    frame.transform.transform_point3(p)
                } else {
                    p
                }
            };
            let strip = if ribbon {
                let max_link = match def.appearance.facing {
                    crate::emitter::Facing::Ribbon { max_link } => max_link,
                    _ => 0.0,
                };
                let ps: Vec<Vec3> = (0..count)
                    .map(|i| world(joints.as_ref().map_or_else(|| at(i), |j| j[i].p)))
                    .collect();
                // SFX-225: a cut ends a run (only a jittered beam's strips carry one).
                let cuts: Vec<bool> = joints
                    .as_ref()
                    .map_or_else(Vec::new, |j| j.iter().map(|x| x.cut).collect());
                crate::ribbon::strip_cut(&ps, &cuts, max_link)
            } else {
                Vec::new()
            };
            let mut bounds: Option<(Vec3, Vec3)> = None;
            let mut unreached = false;
            let mut c = *ctx;
            // SFX-353: what the emitter's particles share is read once.
            let size_of = def.size.resolve(ctx);
            let color_of = def.color.resolve(ctx);
            let customs: Vec<_> = def.custom.iter().map(|x| x.value.resolve(ctx)).collect();
            let stride = batch.layout().stride_floats();
            batch.data.reserve(count * stride);
            // Most emitters' particles have nothing but their size and colour over their age.
            let plain = joints.is_none()
                && !perp
                && !ribbon
                && customs.is_empty()
                && def.appearance.mesh.is_none()
                && def.blackbody.amount == 0.0
                && def.palette.amount == 0.0
                && def.wave.is_off();
            if plain {
                let place = local.then_some(&frame.transform);
                let facing = def.appearance.facing;
                bounds = pack_plain(
                    pool,
                    place,
                    (facing, def.appearance.velocity_axis.length.map(|l| l.ratio)),
                    &size_of,
                    &color_of,
                    def.speed_range,
                    c,
                    batch,
                );
            }
            for i in 0..if plain { 0 } else { count } {
                let (p0, v0, age, lifetime, seed, rotation) = match &joints {
                    Some(j) => (j[i].p, Vec3::ZERO, j[i].age, j[i].life, j[i].seed, 0.0),
                    None => {
                        let k = of(i);
                        (
                            at(i),
                            pool.velocity[k],
                            pool.age[k],
                            pool.lifetime[k],
                            pool.seed[k],
                            pool.rotation[k] + pool.spin[k] * pool.age[k],
                        )
                    }
                };
                let age_norm = (age / lifetime).clamp(0.0, 1.0);
                c.particle_age_norm = age_norm;
                c.particle_speed = Ctx::speed_fraction(v0.length(), def.speed_range);
                c.strip = strip.get(i).map_or(0.0, |x| x.0);
                let mut size = size_of.eval(&c);
                let mut color = color_of.eval(&c);
                // SFX-224: a branch is thinner and dimmer than its beam.
                let joint = joints.as_ref().map(|j| j[i]);
                if let Some(j) = joint
                    && (j.width != 1.0 || j.brightness != 1.0)
                {
                    size *= j.width;
                    color.w *= j.brightness;
                }
                if def.blackbody.amount != 0.0 || def.palette.amount != 0.0 {
                    let rgb = crate::tint::apply(
                        color.truncate(),
                        &def.blackbody,
                        &def.palette,
                        &c,
                        seed,
                    );
                    color = rgb.extend(color.w);
                }
                let mut p = p0;
                if !def.wave.is_off() {
                    let g = def
                        .wave
                        .gain(wave_frame.inverse.transform_point3(p), wave_frame.time);
                    color = (color.truncate() * g).extend(color.w);
                }
                let mut v = v0;
                if local {
                    p = frame.transform.transform_point3(p);
                    v = frame.transform.transform_vector3(v);
                }
                batch.data.extend_from_slice(&[
                    p.x,
                    p.y,
                    p.z,
                    age_norm,
                    v.x,
                    v.y,
                    v.z,
                    size,
                    color.x,
                    color.y,
                    color.z,
                    color.w,
                    rotation,
                    age,
                    lifetime,
                    f32::from_bits(seed),
                ]);
                for channel in &customs {
                    let x = channel.eval(&c);
                    batch.data.extend_from_slice(&[x.x, x.y, x.z, x.w]);
                }
                if perp {
                    let a = if local {
                        frame.transform.transform_vector3(pool.axis[i])
                    } else {
                        pool.axis[i]
                    };
                    let a = crate::emitter::perp_axis(crate::emitter::perp_normal(v), a);
                    batch.data.extend_from_slice(&[a.x, a.y, a.z, 0.0]);
                } else if ribbon {
                    // SFX-183: the joint's place along its band and its distance from the source.
                    let (s, d) = strip[i];
                    // SFX-225: and whether the band ends after it.
                    let cut = f32::from(u8::from(joint.is_some_and(|j| j.cut)));
                    batch.data.extend_from_slice(&[s, d, cut, 0.0]);
                }
                // SFX-174: the box of the quads.
                // SFX-194: a mesh's reach; an asset mesh is unbounded.
                let long = def.appearance.velocity_axis.length.map(|l| l.ratio);
                let Some(reach) = (match &def.appearance.mesh {
                    None => Some(crate::emitter::quad_reach_long(
                        def.appearance.facing,
                        long,
                        size,
                        v.length(),
                    )),
                    mesh => crate::mesh_particle::particle_reach(
                        def.appearance.facing,
                        mesh.as_ref(),
                        size,
                        v.length(),
                    ),
                }) else {
                    unreached = true;
                    continue;
                };
                let half = Vec3::splat(reach);
                bounds = Some(match bounds {
                    None => (p - half, p + half),
                    Some((lo, hi)) => (lo.min(p - half), hi.max(p + half)),
                });
            }
            // SFX-175: a GPU emitter's box from its slots.
            if let Some(g) = &self.emitters[e].gpu {
                bounds = g.bounds;
                batch.unbounded = g.unbounded;
            } else {
                batch.unbounded = def.appearance.screen_size
                    || unreached
                    || bounds.is_some_and(|(lo, hi)| !(lo.is_finite() && hi.is_finite()));
            }
            if batch.unbounded {
                bounds = None;
            }
            batch.bounds = bounds;
        }
    }
}

/// The particles of an emitter whose rows hold nothing but the fixed columns (no joints, axis,
/// custom channel, tint, wave or mesh), packed as [`EffectInstance::pack`] packs them, bit for
/// bit; `place` a `Local` emitter's frame. Returns the box of their quads (SFX-174).
#[allow(clippy::too_many_arguments)]
fn pack_plain(
    pool: &ParticlePool,
    place: Option<&Affine3A>,
    (facing, long): (crate::emitter::Facing, Option<f32>),
    size_of: &crate::prop::Resolved<'_, f32>,
    color_of: &crate::prop::Resolved<'_, glam::Vec4>,
    speed_range: (f32, f32),
    mut c: Ctx,
    batch: &mut RenderBatch,
) -> Option<(Vec3, Vec3)> {
    let n = pool.len();
    let (position, velocity) = (&pool.position[..n], &pool.velocity[..n]);
    let (ages, lifetimes) = (&pool.age[..n], &pool.lifetime[..n]);
    let (rotation, spin, seeds) = (&pool.rotation[..n], &pool.spin[..n], &pool.seed[..n]);
    let mut bounds: Option<(Vec3, Vec3)> = None;
    batch.data.resize(n * 16, 0.0);
    let (rows, _) = batch.data.as_chunks_mut::<16>();
    for (i, row) in rows.iter_mut().enumerate() {
        let (mut p, mut v, age, lifetime) = (position[i], velocity[i], ages[i], lifetimes[i]);
        let mut speed = v.length();
        c.particle_age_norm = (age / lifetime).clamp(0.0, 1.0);
        c.particle_speed = Ctx::speed_fraction(speed, speed_range);
        let size = size_of.eval(&c);
        let color = color_of.eval(&c);
        if let Some(m) = place {
            p = m.transform_point3(p);
            v = m.transform_vector3(v);
            speed = v.length();
        }
        *row = [
            p.x,
            p.y,
            p.z,
            c.particle_age_norm,
            v.x,
            v.y,
            v.z,
            size,
            color.x,
            color.y,
            color.z,
            color.w,
            rotation[i] + spin[i] * age,
            age,
            lifetime,
            f32::from_bits(seeds[i]),
        ];
        let half = Vec3::splat(crate::emitter::quad_reach_long(facing, long, size, speed));
        bounds = Some(match bounds {
            None => (p - half, p + half),
            Some((lo, hi)) => (lo.min(p - half), hi.max(p + half)),
        });
    }
    bounds
}

/// A trail's or beam's joint as it is packed (SFX-184, SFX-224): drawn as a particle at `p` of
/// that age, lifetime and seed; a jittered beam's also says where its band ends and how much
/// thinner and dimmer a branch is.
#[derive(Debug, Clone, Copy)]
struct Joint {
    p: Vec3,
    age: f32,
    life: f32,
    seed: u32,
    cut: bool,
    width: f32,
    brightness: f32,
}

impl Joint {
    fn plain(p: Vec3, age: f32, life: f32, seed: u32) -> Self {
        Joint {
            p,
            age,
            life,
            seed,
            cut: false,
            width: 1.0,
            brightness: 1.0,
        }
    }
}

/// What an asleep instance's update reads (SFX-287): its level of detail and context as
/// [`EffectInstance::advance`] makes them, whether it still emits continuously, and the distance
/// its frame travelled.
struct Quiet {
    lod: f32,
    ctx: Ctx,
    /// The continuous rate and the distance owe particles (a step, before the duration's end).
    emitting: bool,
    /// The duration is over: nothing emits whatever the level of detail (false for a NaN one,
    /// whose bursts never stop).
    past: bool,
    dt: f32,
    travelled: f32,
}

impl Quiet {
    fn of(fx: &EffectInstance, dt: f32, inputs: &Inputs, transform: Affine3A) -> Self {
        let age0 = fx.age;
        let prev = fx.prev.unwrap_or(transform);
        Quiet {
            lod: if inputs.lod.is_nan() {
                0.0
            } else {
                inputs.lod.clamp(0.0, 1.0)
            },
            ctx: Ctx {
                intensity: inputs.intensity,
                lod: inputs.lod,
                node_age: age0 + dt,
                particle_age_norm: 0.0,
                particle_speed: 0.0,
                params: inputs.params,
                strip: 0.0,
            },
            emitting: dt > 0.0 && fx.run.duration.is_none_or(|d| age0 < d),
            past: fx.run.duration.is_some_and(|d| age0 >= d),
            dt,
            // As `frame_parts` gives the translations.
            travelled: Vec3::from(transform.translation).distance(Vec3::from(prev.translation)),
        }
    }

    /// Whether an enabled emitter on the CPU pauses in this update (SFX-347).
    fn pauses(&self, def: &EmitterDef) -> bool {
        def.lod_mode == crate::emitter::LodMode::Pause
            && def.count_factor(self.lod, &self.ctx) == 0.0
    }

    /// An enabled emitter's owed fractions after the update, by the full step's arithmetic;
    /// `None` when it would emit after all.
    fn owed(&self, def: &EmitterDef, state: &EmitterState) -> Option<(f32, f32)> {
        let (mut by_time, mut by_distance) = (state.owed, state.owed_distance);
        if self.emitting {
            let factor = def.count_factor(self.lod, &self.ctx);
            let n = owe(def.rate.eval(&self.ctx), factor, self.dt, &mut by_time);
            let m = if def.per_distance == crate::prop::Prop::Const(0.0) {
                0
            } else {
                owe(
                    def.per_distance.eval(&self.ctx),
                    factor,
                    self.travelled,
                    &mut by_distance,
                )
            };
            if n + m > 0 {
                return None;
            }
        }
        Some((by_time, by_distance))
    }
}

/// SFX-007, SFX-090: the whole particles `rate · factor · amount` and the fraction owed come to;
/// the new fraction into `owed` (a non-finite sum owes nothing).
fn owe(rate: f32, factor: f32, amount: f32, owed: &mut f32) -> usize {
    let want = rate.max(0.0) * factor * amount + *owed;
    let want = if want.is_finite() { want } else { 0.0 };
    let whole = want.floor();
    *owed = want - whole;
    whole as usize
}

/// Whether `def` draws its own joints (a ribbon's trail or beam, SFX-184) instead of particles.
fn joints_only(def: &EmitterDef) -> bool {
    matches!(def.appearance.facing, crate::emitter::Facing::Ribbon { .. })
        && def.strip != Strip::Particles
}

/// SFX-010, SFX-091..SFX-094, SFX-116: the velocity fields in the emitter's order, then
/// `position += velocity·dt` and `age += dt` (semi-implicit Euler), then the planes and kill
/// regions in order on the move; a removed particle's age becomes its lifetime.
fn step_particles(
    pool: &mut ParticlePool,
    def: &EmitterDef,
    frame: &crate::field::Frame,
    dt: f32,
    ctx: &Ctx,
    obstacles: Option<&(
        Vec<crate::obstacle::Obstacle>,
        crate::obstacle::ObstacleResponse,
    )>,
    held: bool,
) {
    if dt == 0.0 {
        return;
    }
    let fields = &def.fields;
    let moves = fields.iter().any(Field::moves);
    let closed = crate::closed::is_closed(def).then(|| crate::closed::Pull::of(def));
    let perp = def.appearance.facing.is_perp();
    let mut c = *ctx;
    for i in 0..pool.len() {
        let (p0, age, lifetime, seed) = (
            pool.position[i],
            pool.age[i],
            pool.lifetime[i],
            pool.seed[i],
        );
        let mut v = pool.velocity[i];
        c.particle_age_norm = (age / lifetime).clamp(0.0, 1.0);
        c.particle_speed = Ctx::speed_fraction(v.length(), def.speed_range);
        // SFX-116: a pushing field's change times the particle's response; none: as is.
        let k = crate::field::response(seed, def.response_jitter);
        let mut p;
        if let Some(pull) = &closed {
            // SFX-180: the exact flow of its gravity, drag and air.
            (p, v) = crate::closed::flow(p0, v, dt, pull.k, pull.a(k));
        } else {
            for field in fields {
                let after = crate::field::act(field, frame, p0, v, dt, &c, (age, lifetime, seed));
                v = if k != 1.0 && crate::field::responds(field) {
                    v + (after - v) * k
                } else {
                    after
                };
            }
            p = p0 + v * dt;
        }
        // SFX-219: the caller moves it; its place stays.
        if held {
            p = p0;
        }
        let mut alive = true;
        // SFX-171: the dust fields act before the move (alchemy's fields before its integration).
        let dust_age = if moves {
            dust_verdict(fields, frame.inverse.transform_point3(p0))
        } else {
            None
        };
        if dust_age == Some(None) {
            alive = false;
        }
        if moves {
            for field in fields {
                match field {
                    // SFX-219: the physics world collides the caller's particles.
                    Field::Plane { .. } if held => {}
                    Field::Plane {
                        point,
                        normal,
                        restitution,
                        friction,
                        kill,
                    } => {
                        match crate::field::plane_move(
                            crate::field::plane_world(frame.transform, *point, *normal),
                            *restitution,
                            *friction,
                            *kill,
                            p0,
                            p,
                            v,
                            dt,
                        ) {
                            Some((p2, v2)) => (p, v) = (p2, v2),
                            None => alive = false,
                        }
                    }
                    Field::Kill { bounds, inside } => {
                        alive &= bounds.contains(frame.inverse.transform_point3(p)) != *inside;
                    }
                    _ => {}
                }
            }
        }
        // SFX-215: the moving obstacles, after the planes and kill regions.
        if let Some((list, response)) = obstacles {
            (p, v) = crate::obstacle::obstacles_move(list, response, p, v, dt);
        }
        pool.velocity[i] = v;
        pool.position[i] = p;
        // SFX-145: the kept axis turns with the velocity.
        if perp {
            pool.axis[i] = crate::emitter::perp_axis(crate::emitter::perp_normal(v), pool.axis[i]);
        }
        pool.age[i] = match (alive, dust_age) {
            // SFX-171: the dust field's age, then the step's (dying when it reaches the lifetime).
            (true, Some(Some(a))) => a + dt,
            (true, _) => age + dt,
            (false, _) => lifetime.max(age + dt),
        };
    }
}

/// One particle at the emitter frame `frac` of the way from the last update's to this one's,
/// already `age` seconds old (moved along its start velocity for that long; fields are not
/// applied to that part). Draws from the emitter's generator in a fixed order (SFX-012): the
/// shape's samples, lifetime, speed, rotation, spin, seed.
/// SFX-169, SFX-170: an `Alchemy` emitter's update: its count from the time since it last
/// emitted plus its burst keys in `[last_emit, age]` (none past the effect's `duration`), times the
/// factor with the carried fraction, capped by the room; the particles spread back over the time
/// and path since then. Returns whether a key emitted particles (a flash, SFX-101).
#[allow(clippy::too_many_arguments)]
fn alchemy_emit(
    state: &mut EmitterState,
    def: &EmitterDef,
    m: &Motion,
    age: f32,
    factor: f32,
    burst_scale: f32,
    local: bool,
    duration: Option<f32>,
    ctx: &Ctx,
) -> bool {
    let here = if local {
        def.offset
    } else {
        m.t1 + m.r1 * (m.s1 * def.offset)
    };
    // The place of the last emit: the current one on the first update, emitting or not.
    let last = *state.last_pos.get_or_insert(here);
    let last_emit = state.last_emit;
    let elapsed = age as f64 - last_emit;
    let raw_rate = def.rate.eval(ctx);
    let rate = raw_rate.max(0.0);
    let product = elapsed * rate as f64;
    let mut count = if product.is_finite() {
        product as i64
    } else {
        0
    };
    // The keys: every firing of every burst in [last_emit, age], both ends inclusive, none past
    // the duration; the walk starts one repeat before the last emit.
    let mut keyed = false;
    for burst in &def.bursts {
        let mut n = match burst.repeat {
            Some(r) if r > 0.0 && last_emit > burst.time as f64 => {
                (((last_emit - burst.time as f64) / r as f64).floor() as u32).saturating_sub(1)
            }
            _ => 0,
        };
        let first_n = n;
        loop {
            let t = match burst.repeat {
                Some(r) if r > 0.0 => burst.time + r * n as f32,
                _ if n > 0 => break,
                _ => burst.time,
            };
            if t as f64 > age as f64 || duration.is_some_and(|d| t > d) || n - first_n > 100_000 {
                break;
            }
            if t as f64 >= last_emit {
                count = (count as f64 + burst.count as f64 * burst_scale as f64) as i64;
                keyed |= burst.count > 0;
            }
            n += 1;
        }
    }
    let ext = factor as f64 * count as f64 + state.owed as f64;
    let ext = if ext.is_finite() { ext } else { 0.0 };
    let mut now = ext as i64;
    state.owed = ext as f32 - now as f32;
    if now == 0 {
        // A zero frequency settles the last emit at the age (not a negative one).
        if raw_rate == 0.0 {
            state.last_emit = age as f64;
        }
        return false;
    }
    let room = state.room().min(def.live_room(state.held(), ctx));
    now = now.min(room as i64);
    // The emitter's mean velocity since the last emit (a local emitter's too, in its frame).
    let inherit = if elapsed > 0.0 {
        (here - last) / elapsed as f32 * def.inherit_velocity
    } else {
        Vec3::ZERO
    };
    let held = state.held();
    for k in 0..now.max(0) {
        let f = 1.0 - (k + 1) as f32 / now as f32;
        // A local emitter's particles are not spread along the path (alchemy's emitter sharing
        // its appearance's parent).
        let back = if local { Vec3::ZERO } else { (last - here) * f };
        emit_at(state, def, m, back, elapsed as f32 * f, inherit, ctx);
    }
    state.last_emit = age as f64;
    state.last_pos = Some(here);
    keyed && state.held() > held
}

/// An instance transform's inverse, a translation back when it is singular (a scale of zero).
fn guarded_inverse(transform: Affine3A) -> Affine3A {
    if transform.matrix3.determinant().is_normal() {
        transform.inverse()
    } else {
        Affine3A::from_translation(-Vec3::from(transform.translation))
    }
}

/// SFX-171: the dust fields' verdict at a local place, field by field as alchemy (the last dust
/// field decides): `None` without dust fields, `Some(None)` killed, `Some(Some(age))` the age.
fn dust_verdict(fields: &[Field], local: Vec3) -> Option<Option<f32>> {
    let mut out = None;
    for field in fields {
        if let Field::Dust { center, radius } = field {
            out = Some(crate::field::dust_age(local - *center, *radius));
        }
    }
    out
}

/// The shortest life an alchemy emitter spawns (SFX-172), in seconds.
pub const MIN_ALCHEMY_LIFE: f64 = 0.01;

/// SFX-170: one particle of an alchemy emitter, `back` from the emitter's current origin, `age`
/// old, inheriting `inherit`, moved ahead by its shape's velocity alone.
fn emit_at(
    state: &mut EmitterState,
    def: &EmitterDef,
    m: &Motion,
    back: Vec3,
    age: f32,
    inherit: Vec3,
    ctx: &Ctx,
) {
    let rng = &mut state.rng;
    let (p_local, dir_local) = def.shape.sample(rng);
    let (p_local, dir_local) = if def.orientation == Vec3::ZERO {
        (p_local, dir_local)
    } else {
        let q = def.orientation_quat();
        (q * p_local, q * dir_local)
    };
    let lifetime = def.lifetime.eval(ctx) * (1.0 + def.lifetime_jitter * rng.signed());
    let speed = def.speed.eval(ctx) * (1.0 + def.speed_jitter * rng.signed());
    let rotation = rng.range(def.rotation.0, def.rotation.1);
    let spin = rng.range(def.spin.0, def.spin.1);
    let seed = rng.next_u32();
    // SFX-172: nothing that would die at once (a life under MIN_ALCHEMY_LIFE).
    // (Compared in f64 as alchemy: a life of 0.01f32, just under 0.01, is refused.)
    if lifetime.is_nan() || (lifetime as f64) < MIN_ALCHEMY_LIFE || age >= lifetime {
        return;
    }
    let start = m.t1 + m.r1 * (m.s1 * (def.offset + p_local)) + back;
    // SFX-172: nor where a kill region removes it, a dust field kills it or gives it an age past
    // its lifetime (it keeps its own age).
    let inverse = guarded_inverse(Affine3A::from_scale_rotation_translation(m.s1, m.r1, m.t1));
    let local = inverse.transform_point3(start);
    let killed = def.fields.iter().any(|f| match f {
        Field::Kill { bounds, inside } => bounds.contains(local) == *inside,
        _ => false,
    });
    let dusted = match dust_verdict(&def.fields, local) {
        Some(None) => true,
        Some(Some(a)) => a > lifetime,
        None => false,
    };
    if killed || dusted {
        return;
    }
    let own = (m.r1 * dir_local).normalize_or_zero() * speed;
    // SFX-354: where it would have been born to be `own · age` from its start now.
    if let Some(r) = &mut state.records {
        r.push(
            def,
            start - inherit * age,
            own + inherit,
            age,
            lifetime,
            seed,
        );
        return;
    }
    // SFX-180: a closed particle's own part moves by its flow over its age.
    let (position, velocity) = if crate::closed::is_closed(def) {
        let (p, v) = crate::closed::state_at(def, start, own, seed, age);
        (p, v + inherit)
    } else {
        (start + own * age, own + inherit)
    };
    state.push(Particle {
        position,
        velocity,
        age,
        lifetime,
        rotation,
        spin,
        seed,
        axis: crate::emitter::perp_axis(crate::emitter::perp_normal(velocity), Vec3::ZERO),
    });
}

fn emit(
    state: &mut EmitterState,
    def: &EmitterDef,
    m: &Motion,
    frac: f32,
    age: f32,
    (lifetime, speed): (f32, f32),
) {
    let rng = &mut state.rng;
    let (p_local, dir_local) = def.shape.sample(rng);
    // SFX-167: the shape turned about the emitter's origin (none: the samples as they are).
    let (p_local, dir_local) = if def.orientation == Vec3::ZERO {
        (p_local, dir_local)
    } else {
        let q = def.orientation_quat();
        (q * p_local, q * dir_local)
    };
    let lifetime = lifetime * (1.0 + def.lifetime_jitter * rng.signed());
    let speed = speed * (1.0 + def.speed_jitter * rng.signed());
    let rotation = rng.range(def.rotation.0, def.rotation.1);
    let spin = rng.range(def.spin.0, def.spin.1);
    let seed = rng.next_u32();
    if lifetime.is_nan() || lifetime <= 0.0 || age >= lifetime {
        return;
    }
    // A `Local` emitter's frame does not turn.
    let rot = if m.r0 == Quat::IDENTITY && m.r1 == Quat::IDENTITY {
        Quat::IDENTITY
    } else {
        m.r0.slerp(m.r1, frac)
    };
    let translation = m.t0.lerp(m.t1, frac);
    let scale = m.s0.lerp(m.s1, frac);
    let start = translation + rot * (scale * (def.offset + p_local));
    let dir = (rot * dir_local).normalize_or_zero();
    let velocity = dir * speed + m.velocity * def.inherit_velocity;
    if let Some(r) = &mut state.records {
        r.push(def, start, velocity, age, lifetime, seed);
        return;
    }
    // SFX-180: a closed particle born during the update moves by its flow over its age.
    let (position, velocity) = if crate::closed::is_closed(def) {
        crate::closed::state_at(def, start, velocity, seed, age)
    } else {
        (start + velocity * age, velocity)
    };
    state.push(Particle {
        position,
        velocity,
        age,
        lifetime,
        rotation,
        spin,
        seed,
        // SFX-145: from the start velocity and the reference axis.
        axis: crate::emitter::perp_axis(crate::emitter::perp_normal(velocity), Vec3::ZERO),
    });
}

/// A parent particle's event a child spawns at (SFX-141): where it was, how fast it went, and
/// how many times the event happened this update.
#[derive(Debug, Clone, Copy)]
struct Spawn {
    position: Vec3,
    velocity: Vec3,
    times: u32,
}

impl Spawn {
    fn of(pool: &ParticlePool, i: usize, times: u32) -> Self {
        Spawn {
            position: pool.position[i],
            velocity: pool.velocity[i],
            times,
        }
    }
}

/// How many of the counts `from..to` are multiples of `every` (at least 1; SFX-270).
pub fn multiples(from: u64, to: u64, every: u64) -> u64 {
    let every = every.max(1);
    if to <= from {
        return 0;
    }
    // Multiples below `to` minus those below `from`.
    to.div_ceil(every) - from.div_ceil(every)
}

/// The most interval events one particle makes in one update (a huge step over a tiny
/// interval).
pub const MAX_PASSES: u32 = 64;

/// How many whole `interval`s an age passes going from `before` to `after` (SFX-141):
/// `floor(after / interval) − floor(max(before, 0) / interval)`, at most [`MAX_PASSES`]; none for
/// an interval that is not positive.
pub fn passes(before: f32, after: f32, interval: f32) -> u32 {
    if interval.is_nan() || interval <= 0.0 || !after.is_finite() {
        return 0;
    }
    let n = (after / interval).floor() - (before.max(0.0) / interval).floor();
    if n > 0.0 {
        (n as u32).min(MAX_PASSES)
    } else {
        0
    }
}

/// Each emitter's parent's index when it is a child (SFX-141): its trigger names another
/// emitter of the list; none for an ordinary emitter, a parent not in the list, or itself.
pub fn child_parents(emitters: &[EmitterDef]) -> Vec<Option<usize>> {
    emitters
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let t = e.trigger.as_ref()?;
            emitters
                .iter()
                .position(|p| p.name == t.parent)
                .filter(|&p| p != i)
        })
        .collect()
}

/// A frame's scale, rotation and translation; a degenerate frame (a zero scale), whose rotation
/// glam cannot extract, turns by the identity so its particles stay finite (at its translation).
fn frame_parts(t: Affine3A) -> (Vec3, Quat, Vec3) {
    let (s, r, p) = t.to_scale_rotation_translation();
    if r.is_finite() && s.is_finite() {
        (s, r, p)
    } else {
        (
            if s.is_finite() { s } else { Vec3::ZERO },
            Quat::IDENTITY,
            p,
        )
    }
}

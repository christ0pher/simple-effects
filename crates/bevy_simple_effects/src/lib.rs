//! `bevy_simple_effects`: the Bevy 0.20 adapter of [`simple_effects`] (ADR
//! `docs/decisions/0011-simple-effects.md`, spec `docs/spec.md`
//! SFX-017..SFX-022).
//!
//! * [`SimpleEffectsPlugin`] adds the [`EffectRegistry`] with the built-in effects
//!   ([`effects`]), the [`SimpleEffectsSystems`] in `PostUpdate`, and (unless
//!   [`SimpleEffectsPlugin::headless`]) the particle materials and their drawing.
//! * Place an effect by name: `commands.spawn((ParticleEffect::named("thruster_flame"),
//!   EffectInputs::intensity(0.6), Transform::from_xyz(0.0, 0.0, 2.0)))`, or by its file
//!   (`ParticleEffect::from_asset(server.load("effects://laser_beam.effect.ron"))`). Each
//!   emitter gets a draw entity ([`EmitterDraw`], related by [`EmitterDrawOf`]).
//! * Per entity: [`EffectInputs`] (intensity, LOD, parameters, every frame), [`EffectControls`]
//!   (its own values for the effect's named controls: `EffectControls::new().color("color",
//!   red).slider("size", 2.0)`) and [`EffectTargets`] (points or entities in the world that the
//!   effect's beams, fields and emitters follow where its definition says so).
//! * Effects are data: `*.effect.ron` files ([`files`]: the asset loader, an effects
//!   directory with [`EffectFilesPlugin`], hot reload), the built-in ones embedded
//!   ([`effects`]); each emitter picks a named look ([`looks`]: `soft_glow`, `streak`, `star`,
//!   `beam`, `flame`) whose numbers are data in the file.
//! * Mesh-surface emitters emit from a Bevy `Mesh` ([`meshes`]: [`EmitterMeshes`] by emitter,
//!   or the shape's `mesh` path loaded through the asset server).
//! * Custom shaders: a `MaterialExtension` over [`ParticleBase`]
//!   ([`SimpleEffectsApp::register_particle_material`]).
//!
//! Every Bevy render type this crate names is in [`compat`].

/// Particles as Avian bodies (SFX-220), with the `avian` feature.
#[cfg(feature = "avian")]
pub mod bodies;
pub mod compat;
mod culling;
pub mod effects;
pub mod events;
pub mod files;
pub mod gpu;
pub mod looks;
pub mod material;
pub mod merged;
pub mod mesh_particles;
pub mod meshes;
pub mod obstacles;
pub mod pool;
pub mod probe;
pub mod records;
mod render;
pub mod shadow;
pub mod sorting;
pub mod spawns;
pub mod warm;

/// Avian, with the `avian` feature (SFX-216): the copy this crate is built with.
#[cfg(feature = "avian")]
pub use avian3d;
pub use events::ParticleEventMessage;
pub use files::{
    EFFECTS_SOURCE, EffectAsset, EffectFileEvent, EffectFiles, EffectFilesPlugin, EffectLoadError,
    EffectLoader, KnownLooks,
};
pub use gpu::{EffectsGpu, GpuDraw, GpuSimulationReady};
pub use looks::{
    DistortionMaterial, EffectTextures, LookMaterial, LookUniform, ShadeMaterial, ShadeUniform,
};
pub use material::{
    EFFECT_ORDER_STEP, EFFECT_SLOTS, EMITTER_ORDER_STEP, MaterialMaker, PARTICLE_SHADER,
    ParticleBase, ParticleMaterial, ParticleParams, default_maker, extension_maker,
    extension_maker_with,
};
pub use merged::{MergeDraws, MergedEmitter, MergedEmitters, MergedGroup};
pub use meshes::{EmitterMeshes, FilledMeshes};
pub use obstacles::{EffectObstacle, OBSTACLE_REACH, ObstacleShape3d, ObstacleTrack};
pub use pool::{EffectIdle, EffectPool, FireEffect, PoolFull, PoolMembers, PooledIn};
pub use probe::{
    ALL_FACES, EffectProbe, EffectProbeCamera, EffectReflectionProbe, ProbeAnchor, ProbeSystems,
    ReflectionProbeOf, ReflectionProbeParts, face_schedule,
};
pub use records::RecordBirths;
pub use render::{DrawnQuads, ParticleBuffer};
pub use simple_effects;
pub use simple_effects::Style;
pub use sorting::{DrawSorted, ParticleSortCamera, ParticleSortView};
pub use spawns::{DespawnWhenFinished, EffectDepth, MAX_SPAWN_DEPTH, MAX_SPAWNED_EFFECTS};
pub use warm::{DrawWarmUp, EffectWarmUp, EffectWarmed, effects_warm};

use bevy::asset::AssetPath;
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use simple_effects::{
    BakeCache, ControlIssueKind, ControlValue, ControlValues, EffectDef, EffectInstance,
    EmitterDef, Inputs, LightKind, MAX_PARAMS, MAX_TARGETS, Targets, family,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The adapter's systems, in this order in `PostUpdate` after `TransformSystems::Propagate`
/// (SFX-018).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SimpleEffectsSystems {
    /// Every instance advances by the frame's `Time` delta; the draws' live counts follow.
    Update,
    /// The batches go into the draws' storage buffers (rendering apps only), and the draws get
    /// their bounds (SFX-176), before Bevy's visibility checks.
    Upload,
}

/// The particle effects: the registry with the built-in effects, the update, and the drawing
/// unless headless.
#[derive(Debug, Clone, Copy)]
pub struct SimpleEffectsPlugin {
    /// Whether Bevy renders: the materials, shaders, meshes and buffers. A headless app
    /// (`MinimalPlugins`) simulates the effects and keeps the draws' counts only.
    pub render: bool,
    /// Whether emitters that ask for it are simulated on the GPU (SFX-151; a rendering app
    /// whose device runs compute shaders). Off: every emitter on the CPU.
    pub gpu_simulation: bool,
}

impl Default for SimpleEffectsPlugin {
    fn default() -> Self {
        SimpleEffectsPlugin {
            render: true,
            gpu_simulation: true,
        }
    }
}

impl SimpleEffectsPlugin {
    /// Without rendering: no assets, shaders or materials (tests, servers, tools).
    pub fn headless() -> Self {
        SimpleEffectsPlugin {
            render: false,
            gpu_simulation: false,
        }
    }

    /// Rendering, every emitter simulated on the CPU (SFX-151).
    pub fn without_gpu_simulation() -> Self {
        SimpleEffectsPlugin {
            render: true,
            gpu_simulation: false,
        }
    }
}

/// Whether the app draws effects (set by [`SimpleEffectsPlugin`]).
#[derive(Resource, Debug, Clone, Copy, Reflect)]
#[reflect(Resource, Debug)]
pub struct EffectsRender(pub bool);

impl Plugin for SimpleEffectsPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<ParticleEffect>()
            .register_type::<EffectInputs>()
            .register_type::<EffectControls>()
            .register_type::<EffectTargets>()
            .register_type::<EmitterDraw>()
            .register_type::<render::DrawnQuads>()
            .register_type::<EmitterDrawOf>()
            .register_type::<EmitterDraws>()
            .register_type::<EffectsRender>()
            .register_type::<DespawnWhenFinished>()
            .register_type::<EffectDepth>()
            .register_type::<EffectLightOf>()
            .register_type::<EffectLights>()
            .register_type::<EffectLightSettings>()
            .register_type::<EmitterMeshes>()
            .register_type::<EffectAsleep>()
            .insert_resource(EffectsRender(self.render))
            // SFX-089: the mesh shapes follow their meshes (also in apps without mesh assets).
            .add_message::<AssetEvent<compat::Mesh>>()
            // SFX-190: the particle events.
            .add_message::<ParticleEventMessage>()
            .init_resource::<EffectRegistry>()
            .init_resource::<EffectStyle>()
            .init_resource::<EffectBakes>()
            .init_resource::<DrawSlots>()
            .init_resource::<RecordBirths>()
            .register_type::<RecordBirths>()
            .configure_sets(
                PostUpdate,
                (SimpleEffectsSystems::Update, SimpleEffectsSystems::Upload)
                    .chain()
                    .after(TransformSystems::Propagate),
            )
            // The buffers' `AssetEvent::Modified` go out this frame, so the frame's extraction
            // uploads this frame's batches (Bevy's own camera system orders itself the same way).
            .configure_sets(
                PostUpdate,
                SimpleEffectsSystems::Upload.before(bevy::asset::AssetEventSystems),
            )
            // SFX-176: this frame's bounds cull this frame's draws.
            .configure_sets(
                PostUpdate,
                SimpleEffectsSystems::Upload
                    .before(bevy::camera::visibility::VisibilitySystems::CheckVisibility),
            )
            .add_observer(build_effect)
            .add_observer(reset_controls)
            .add_systems(
                PostUpdate,
                (
                    gpu::sync_backend,
                    records::sync_records,
                    refresh_effects,
                    apply_controls,
                    meshes::fill_mesh_shapes,
                    update_effects,
                    events::send_particle_events,
                    spawns::spawn_requested_effects,
                    spawns::despawn_finished,
                    mirror_counts,
                    update_lights,
                )
                    .chain()
                    .in_set(SimpleEffectsSystems::Update),
            )
            // SFX-283, SFX-285: the draws and lights that sleep, hidden before Bevy propagates
            // visibility, so one that wakes is drawn this frame.
            .add_systems(
                PostUpdate,
                sleep_effects
                    .in_set(SimpleEffectsSystems::Upload)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
            );
        if self.render {
            render::build(app);
        }
        culling::build(app);
        sorting::build(app);
        // SFX-151: the GPU backend (off in a headless app).
        gpu::build(app, self.render && self.gpu_simulation);
        // SFX-211: self-shadowing particles.
        shadow::build(app, self.render);
        // SFX-216: moving obstacles.
        obstacles::build(app);
        // SFX-290..SFX-296: warm-ups and pools.
        warm::build(app);
        pool::build(app);
        // SFX-220: particles as Avian bodies.
        #[cfg(feature = "avian")]
        bodies::build(app);
        probe::build(app);
        // SFX-075: the built-in looks, then (with an asset server) the effect files' loader,
        // then the built-in effects from their files (SFX-082).
        looks::register(app);
        if app.world().contains_resource::<AssetServer>() {
            files::build(app);
        }
        effects::register_builtin(app);
    }

    fn finish(&self, app: &mut App) {
        gpu::finish(app);
        records::finish(app);
        shadow::finish(app);
        warm::finish(app);
    }
}

/// An effect at this entity's transform (SFX-017): the [`EffectRegistry`]'s effect `name`, or
/// the definition of an effect file (`asset`, SFX-079). Immutable: insert it again to change
/// the effect or seed, or to restart.
#[derive(Component, Debug, Clone, PartialEq, Eq, Reflect)]
#[component(immutable)]
#[reflect(Component, Debug, PartialEq)]
#[require(EffectInputs, EffectControls, EffectTargets, Transform)]
pub struct ParticleEffect {
    /// The registered effect's name (with `asset`: the file's effect's, once loaded; unused).
    pub name: String,
    pub seed: u64,
    /// An effect file: the effect runs its definition (built once it is loaded, updated when
    /// it is reloaded), whatever the registry holds under its name.
    pub asset: Option<Handle<EffectAsset>>,
    /// The version of `name`'s family to play (SFX-329); `None`: the style of the version it
    /// first played ([`PlayedStyle`]), else the app's [`EffectStyle`]. Not reflected (the core's
    /// `Style` has no `Reflect`): a reflected copy plays the app's style.
    #[reflect(ignore)]
    pub style: Option<Style>,
}

/// The style the app prefers to play its effects in (SFX-329): a [`ParticleEffect`] placed by
/// name plays its family's version in this style when the registry holds one. Changing it
/// does not swap effects already running.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EffectStyle(pub Style);

/// The style of the version an effect first played (SFX-329), so a change of [`EffectStyle`]
/// or a version registered later does not swap it; remove it to pick again at the next build.
/// Effects it spawns (SFX-191) ask for their families' versions in it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayedStyle(pub Style);

impl ParticleEffect {
    /// The registered effect `name` with seed 0.
    pub fn named(name: impl Into<String>) -> Self {
        ParticleEffect {
            name: name.into(),
            seed: 0,
            asset: None,
            style: None,
        }
    }

    /// The effect of a loaded (or loading) effect file with seed 0 (SFX-079).
    pub fn from_asset(handle: Handle<EffectAsset>) -> Self {
        ParticleEffect {
            name: String::new(),
            seed: 0,
            asset: Some(handle),
            style: None,
        }
    }

    /// The effect of the file at `path` (e.g. `effects://laser_beam.effect.ron`), loaded by
    /// `server` (SFX-079).
    pub fn from_path<'a>(server: &AssetServer, path: impl Into<AssetPath<'a>>) -> Self {
        ParticleEffect::from_asset(server.load(path.into()))
    }

    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Plays the version of its family in `style`, whatever the app prefers (SFX-329).
    pub fn with_style(mut self, style: Style) -> Self {
        self.style = Some(style);
        self
    }
}

/// What the game feeds an effect each frame (`simple_effects::Inputs`); change it freely.
#[derive(Component, Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct EffectInputs {
    /// E.g. a throttle, `0..=1`. Default 1.
    pub intensity: f32,
    /// Level of detail, `0..=1`: scales emission. Default 1.
    pub lod: f32,
    pub params: [f32; MAX_PARAMS],
}

impl Default for EffectInputs {
    fn default() -> Self {
        EffectInputs {
            intensity: 1.0,
            lod: 1.0,
            params: [0.0; MAX_PARAMS],
        }
    }
}

impl EffectInputs {
    pub fn intensity(intensity: f32) -> Self {
        EffectInputs {
            intensity,
            ..default()
        }
    }

    pub fn to_core(&self) -> Inputs {
        Inputs {
            intensity: self.intensity,
            lod: self.lod,
            params: self.params,
        }
    }
}

/// One entity's value for a named control of its effect (SFX-237).
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Debug, PartialEq)]
pub enum EffectControlValue {
    /// A slider's number (clamped into the control's range).
    Slider(f32),
    /// A colour control's colour, linear RGB.
    Color(Vec3),
}

/// This entity's own values for its effect's named controls (SFX-237), by control name; a
/// control without one keeps the definition's value. Change it whenever: the running effect
/// takes the values before the frame's update and keeps its particles. A name the effect does
/// not have (or a value of the wrong kind) is logged once and does nothing.
///
/// A change costs a bake of the definition (shared by every entity of that effect with equal
/// values), so set values when something happens, not every frame: what changes every frame
/// belongs in [`EffectInputs`] (intensity, parameters) or [`EffectTargets`].
///
/// A definition whose controls have a spread (`vary`) runs a variant of its own per entity,
/// rolled from the [`ParticleEffect`]'s seed around these values (SFX-276); `exact` turns that
/// off (a replay, a test, a cue that must look the same every time).
#[derive(Component, Debug, Clone, Default, PartialEq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct EffectControls {
    pub values: BTreeMap<String, EffectControlValue>,
    /// Run the values as they are, without the definition's spreads (SFX-276). False when a
    /// scene saved before it leaves it out.
    #[reflect(default)]
    pub exact: bool,
}

impl EffectControls {
    /// No values: the definition's.
    pub fn new() -> Self {
        EffectControls::default()
    }

    /// With the slider `name` at `value`.
    pub fn slider(mut self, name: impl Into<String>, value: f32) -> Self {
        self.set(name, EffectControlValue::Slider(value));
        self
    }

    /// With the colour control `name` at `rgb`, linear RGB (`LinearRgba::from(color).to_vec3()`
    /// of a Bevy colour).
    pub fn color(mut self, name: impl Into<String>, rgb: Vec3) -> Self {
        self.set(name, EffectControlValue::Color(rgb));
        self
    }

    /// Sets (or replaces) the value of `name`.
    pub fn set(&mut self, name: impl Into<String>, value: EffectControlValue) {
        self.values.insert(name.into(), value);
    }

    /// Takes the value of `name` away: the definition's again.
    pub fn remove(&mut self, name: &str) -> Option<EffectControlValue> {
        self.values.remove(name)
    }

    /// The values run exactly: no variant of the definition's spreads (SFX-276).
    pub fn exact(mut self) -> Self {
        self.exact = true;
        self
    }

    pub fn to_core(&self) -> ControlValues {
        let mut values: ControlValues = self
            .values
            .iter()
            .map(|(name, v)| {
                let v = match *v {
                    EffectControlValue::Slider(x) => ControlValue::Slider(x),
                    EffectControlValue::Color(c) => ControlValue::Color(c),
                };
                (name.as_str(), v)
            })
            .collect();
        values.set_exact(self.exact);
        values
    }
}

/// Where one of an effect's targets is (SFX-237).
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Debug, PartialEq)]
pub enum EffectTarget {
    /// A point in the world.
    Point(Vec3),
    /// An entity: its `GlobalTransform`'s translation, each frame; not given once it is gone.
    Entity(Entity),
}

/// This entity's target points (SFX-237): up to [`MAX_TARGETS`] points in the world, or
/// entities to follow, that its effect's vectors follow where the definition says so (a
/// beam's far end, a field's centre, an emitter's offset: `follow` in the effect file). Read
/// every frame; a target not given leaves the vector as the definition has it.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct EffectTargets(pub [Option<EffectTarget>; MAX_TARGETS]);

impl EffectTargets {
    /// Target 0 at a point in the world.
    pub fn point(point: Vec3) -> Self {
        EffectTargets::default().with(0, EffectTarget::Point(point))
    }

    /// Target 0 following an entity.
    pub fn entity(entity: Entity) -> Self {
        EffectTargets::default().with(0, EffectTarget::Entity(entity))
    }

    /// With target `k` (below [`MAX_TARGETS`]; others are left out).
    pub fn with(mut self, k: usize, target: EffectTarget) -> Self {
        self.set(k, Some(target));
        self
    }

    /// Sets target `k`, or (none) takes it away.
    pub fn set(&mut self, k: usize, target: Option<EffectTarget>) {
        if let Some(slot) = self.0.get_mut(k) {
            *slot = target;
        }
    }

    /// The targets as the core takes them: each point, or its entity's place by `place`.
    pub fn to_core(&self, place: impl Fn(Entity) -> Option<Vec3>) -> Targets {
        self.0.map(|t| match t? {
            EffectTarget::Point(p) => Some(p),
            EffectTarget::Entity(e) => place(e),
        })
    }
}

/// The bakes the app's effects share (SFX-237, SFX-234): entities of one definition with
/// equal control values run the same definition; and the control values already reported.
#[derive(Resource, Debug, Default)]
pub struct EffectBakes {
    cache: BakeCache,
    /// Effect name, control name and what was wrong: logged once each.
    reported: BTreeSet<(String, String, ControlIssueKind)>,
}

impl EffectBakes {
    pub fn cache(&self) -> &BakeCache {
        &self.cache
    }

    /// The values reported so far: effect name, control name, what was wrong.
    pub fn reported(&self) -> impl Iterator<Item = (&str, &str, ControlIssueKind)> {
        self.reported
            .iter()
            .map(|(e, c, k)| (e.as_str(), c.as_str(), *k))
    }

    /// Logs each value of `values` that does nothing with `def`, once per effect, control and
    /// kind (SFX-237); `quiet`: nothing (a spawned effect's inherited values).
    fn report(&mut self, def: &EffectDef, values: &ControlValues, quiet: bool) {
        if quiet || values.is_empty() {
            return;
        }
        for issue in simple_effects::quick::value_issues(def, values) {
            if self
                .reported
                .insert((def.name.clone(), issue.name.clone(), issue.kind))
            {
                warn!(
                    "bevy_simple_effects: effect `{}`: {issue}; the value does nothing",
                    def.name
                );
            }
        }
    }
}

/// The running instance of an entity's [`ParticleEffect`] (plain data from the core).
#[derive(Component, Debug, Clone)]
pub struct EffectState(pub EffectInstance);

/// One emitter's draw: a root entity at its effect's place (particles are in world space). Its
/// `Aabb` is its particles' box (SFX-176), never fitted to its mesh (`NoAutoAabb`).
#[derive(Component, Debug, Clone, PartialEq, Reflect)]
#[reflect(Component, Debug, PartialEq)]
#[require(Transform, Visibility, compat::NoAutoAabb, sorting::DrawSorted)]
pub struct EmitterDraw {
    pub effect: String,
    /// The emitter's index in the effect.
    pub emitter: usize,
    pub capacity: u32,
    /// Live particles after the last update.
    pub live: u32,
}

/// An effect whose draws all sleep (SFX-283): each draws nothing (no particle, its emitter
/// switched off) or the effect is not shown (hidden, under a hidden parent, `Disabled`); also
/// one without draws. Set each frame in [`SimpleEffectsSystems::Upload`]; the systems that only
/// concern drawing skip it. Its instance still updates, so it wakes by itself.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct EffectAsleep;

/// An effect's sort slot among the effects at its place (SFX-155): the count of effects made
/// before it, modulo `EFFECT_SLOTS`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DrawSlot(pub u32);

/// How many effects have been made (SFX-155).
#[derive(Resource, Debug, Default)]
pub(crate) struct DrawSlots(u32);

impl DrawSlots {
    /// The next effect's slot.
    fn take(&mut self) -> DrawSlot {
        let slot = DrawSlot(self.0 % material::EFFECT_SLOTS);
        self.0 = self.0.wrapping_add(1);
        slot
    }
}

/// The effect entity an emitter's draw belongs to.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, PartialEq)]
#[relationship(relationship_target = EmitterDraws)]
pub struct EmitterDrawOf(pub Entity);

/// An effect entity's emitter draws, in emitter order; despawned with it.
#[derive(Component, Debug, Default, Reflect)]
#[reflect(Component, Debug, Default)]
#[relationship_target(relationship = EmitterDrawOf, linked_spawn)]
pub struct EmitterDraws(Vec<Entity>);

/// The effect entity a light belongs to (SFX-027).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, PartialEq)]
#[relationship(relationship_target = EffectLights)]
pub struct EffectLightOf(pub Entity);

/// An effect entity's lights (its definition's `light_count`, in sample order: point or spot
/// lights by `light_kinds`); despawned with it.
#[derive(Component, Debug, Default, Reflect)]
#[reflect(Component, Debug, Default)]
#[relationship_target(relationship = EffectLightOf, linked_spawn)]
pub struct EffectLights(Vec<Entity>);

/// How an effect's light is drawn (optional on the effect entity; SFX-027): off, or its
/// intensity scaled.
#[derive(Component, Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct EffectLightSettings {
    pub enabled: bool,
    /// Multiplies the definition's intensity.
    pub scale: f32,
}

impl Default for EffectLightSettings {
    fn default() -> Self {
        EffectLightSettings {
            enabled: true,
            scale: 1.0,
        }
    }
}

/// The effects by name, and the particle materials (the looks) by name (SFX-021, SFX-075).
#[derive(Resource, Default)]
pub struct EffectRegistry {
    effects: BTreeMap<String, Arc<EffectDef>>,
    materials: BTreeMap<String, MaterialMaker>,
    /// The materials' names, shared with the effect files' loader (SFX-076).
    known: KnownLooks,
}

impl EffectRegistry {
    /// Adds or replaces the effect of `def.name`.
    pub fn insert(&mut self, def: EffectDef) {
        self.insert_shared(Arc::new(def));
    }

    /// Adds or replaces the effect of `def.name`, shared with its caller (an effect file's
    /// asset).
    pub fn insert_shared(&mut self, def: Arc<EffectDef>) {
        self.effects.insert(def.name.clone(), def);
    }

    /// Removes the effect `name` (an editor's renamed effect, SFX-104); effects placed under
    /// it wait until one of that name is registered again.
    pub fn remove(&mut self, name: &str) -> Option<Arc<EffectDef>> {
        self.effects.remove(name)
    }

    /// The looks' names the loader checks files against (SFX-076).
    pub fn known_looks(&self) -> KnownLooks {
        self.known.clone()
    }

    /// The materials' (looks') names in name order, older names included.
    pub fn material_names(&self) -> impl Iterator<Item = &str> {
        self.materials.keys().map(String::as_str)
    }

    pub fn get(&self, name: &str) -> Option<&Arc<EffectDef>> {
        self.effects.get(name)
    }

    /// The version in `style` of the family `name` (SFX-329). A registered effect whose
    /// family is not its own name (a shader version asked for by its own name) is itself;
    /// otherwise `name` is a family's name: its registered effect in that style, else `name`
    /// itself, else the family's other version, else none.
    pub fn resolve(&self, name: &str, style: Style) -> Option<&Arc<EffectDef>> {
        let own = self.effects.get(name);
        if own.is_some_and(|d| d.style == style || d.family_name() != name) {
            return own;
        }
        let family = name;
        let in_family = |s: Style| {
            self.effects
                .values()
                .find(|d| d.style == s && d.family_name() == family)
        };
        in_family(style)
            .or(own)
            .or_else(|| family::STYLE_LIST.iter().find_map(|s| in_family(*s)))
    }

    /// The effects' names in name order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.effects.keys().map(String::as_str)
    }

    /// Adds or replaces the material maker of `name`.
    pub fn insert_material(&mut self, name: impl Into<String>, maker: MaterialMaker) {
        let name = name.into();
        self.known.insert(&name);
        self.materials.insert(name, maker);
    }

    /// The maker of `name`; the default material's when there is none.
    pub fn material(&self, name: &str) -> MaterialMaker {
        self.materials
            .get(name)
            .cloned()
            .unwrap_or_else(default_maker)
    }

    pub fn has_material(&self, name: &str) -> bool {
        self.materials.contains_key(name)
    }
}

/// Registering effects and particle materials on an app.
pub trait SimpleEffectsApp {
    /// Adds or replaces an effect (after [`SimpleEffectsPlugin`]).
    fn register_effect(&mut self, def: EffectDef) -> &mut Self;

    /// Adds the material (look) `name` = `ParticleMaterial<E>` with `extension`, for emitters
    /// whose appearance names it, and Bevy's `MaterialPlugin` for it when the app renders.
    fn register_particle_material<E>(&mut self, name: &str, extension: E) -> &mut Self
    where
        E: compat::MaterialExtension,
        <ParticleMaterial<E> as compat::AsBindGroup>::Data:
            PartialEq + Eq + std::hash::Hash + Clone,
    {
        self.register_particle_material_with(name, move |_| extension.clone())
    }

    /// As [`SimpleEffectsApp::register_particle_material`], the extension made per emitter by
    /// `make` (which reads the look's numbers, `emitter.appearance.params`, SFX-075).
    fn register_particle_material_with<E>(
        &mut self,
        name: &str,
        make: impl Fn(&EmitterDef) -> E + Send + Sync + 'static,
    ) -> &mut Self
    where
        E: compat::MaterialExtension,
        <ParticleMaterial<E> as compat::AsBindGroup>::Data:
            PartialEq + Eq + std::hash::Hash + Clone;
}

impl SimpleEffectsApp for App {
    fn register_effect(&mut self, def: EffectDef) -> &mut Self {
        self.world_mut()
            .resource_mut::<EffectRegistry>()
            .insert(def);
        self
    }

    fn register_particle_material_with<E>(
        &mut self,
        name: &str,
        make: impl Fn(&EmitterDef) -> E + Send + Sync + 'static,
    ) -> &mut Self
    where
        E: compat::MaterialExtension,
        <ParticleMaterial<E> as compat::AsBindGroup>::Data:
            PartialEq + Eq + std::hash::Hash + Clone,
    {
        if self.world().resource::<EffectsRender>().0
            && !self.is_plugin_added::<compat::MaterialPlugin<ParticleMaterial<E>>>()
        {
            self.add_plugins(compat::MaterialPlugin::<ParticleMaterial<E>>::default());
        }
        self.world_mut()
            .resource_mut::<EffectRegistry>()
            .insert_material(name, extension_maker_with(make));
        self
    }
}

/// The definition a [`ParticleEffect`] runs: its file's when it names one (none until loaded),
/// else the registry's version of its name's family in its own style, else particles (SFX-017,
/// SFX-079, SFX-329). [`resolve_styled`] with the style an entity plays in.
pub fn resolve(
    effect: &ParticleEffect,
    registry: &EffectRegistry,
    assets: Option<&Assets<EffectAsset>>,
) -> Option<Arc<EffectDef>> {
    resolve_styled(effect, effect.style.unwrap_or_default(), registry, assets)
}

/// The definition a [`ParticleEffect`] runs in `style` (SFX-329): its file's when it names one,
/// else [`EffectRegistry::resolve`] of its name.
pub fn resolve_styled(
    effect: &ParticleEffect,
    style: Style,
    registry: &EffectRegistry,
    assets: Option<&Assets<EffectAsset>>,
) -> Option<Arc<EffectDef>> {
    match &effect.asset {
        Some(handle) => assets?.get(handle).map(|a| a.def.clone()),
        None => registry.resolve(&effect.name, style).cloned(),
    }
}

/// The style `effect` plays in (SFX-329): its own, else the one of the version it first played,
/// else the app's.
pub fn style_of(effect: &ParticleEffect, played: Option<&PlayedStyle>, app: &EffectStyle) -> Style {
    effect.style.or(played.map(|p| p.0)).unwrap_or(app.0)
}

/// What [`build_effect`] reads of an effect: its draws, lights, render layers, control values
/// and whether an effect spawned it.
type EffectParts = (
    &'static ParticleEffect,
    Option<&'static EmitterDraws>,
    Option<&'static EffectLights>,
    Option<&'static compat::RenderLayers>,
    Option<&'static EffectControls>,
    Option<&'static EffectDepth>,
    Option<&'static PlayedStyle>,
);

/// SFX-017: a (re)inserted [`ParticleEffect`] gets a fresh instance and one draw per emitter.
#[allow(clippy::too_many_arguments)]
fn build_effect(
    insert: On<Insert<ParticleEffect>>,
    effects: Query<EffectParts>,
    registry: Res<EffectRegistry>,
    assets: Option<Res<Assets<EffectAsset>>>,
    app_style: Res<EffectStyle>,
    gpu: Res<EffectsGpu>,
    births: Res<RecordBirths>,
    mut bakes: ResMut<EffectBakes>,
    mut slots: ResMut<DrawSlots>,
    mut merge: merged::Merge,
    mut commands: Commands,
) {
    let entity = insert.entity;
    let Ok((effect, draws, lights, layers, controls, depth, played)) = effects.get(entity) else {
        return;
    };
    if let Some(draws) = draws {
        for draw in draws.iter() {
            commands.entity(draw).despawn();
        }
    }
    if let Some(lights) = lights {
        for light in lights.iter() {
            commands.entity(light).despawn();
        }
    }
    // SFX-220: the old instance's particle bodies go (the new one's ids count from 0 again).
    #[cfg(feature = "avian")]
    commands
        .entity(entity)
        .despawn_related::<bodies::EffectBodies>();
    // SFX-329: the style it plays in, kept from its first build.
    let style = style_of(effect, played, &app_style);
    let Some(def) = resolve_styled(effect, style, &registry, assets.as_deref()) else {
        if effect.asset.is_none() {
            warn!(
                "bevy_simple_effects: no effect named `{}` (built once it is registered)",
                effect.name
            );
        }
        commands.entity(entity).remove::<EffectState>();
        return;
    };
    if played.is_none() && effect.asset.is_none() {
        commands.entity(entity).insert(PlayedStyle(def.style));
    }
    let name = def.name.clone();
    // SFX-237: with the entity's own control values, the bake shared with its like.
    let values = controls.map(EffectControls::to_core).unwrap_or_default();
    let bakes = &mut *bakes;
    bakes.report(&def, &values, depth.is_some_and(|d| d.0 > 0));
    // SFX-348: an instance that needed a bake (a definition and values no instance shares
    // yet) is logged with the time it took, bake included, so a stall it makes shows.
    let (made, started) = (bakes.cache.bakes(), bevy::platform::time::Instant::now());
    let mut instance =
        EffectInstance::with_controls_in(def.clone(), effect.seed, values, &mut bakes.cache);
    if bakes.cache.bakes() > made {
        debug!(
            "bevy_simple_effects: `{name}` baked, its instance made in {:.3} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
    // SFX-151: with a backend, the emitters that can run on the GPU do.
    instance.set_gpu(gpu.0);
    // SFX-354: and those drawn from their births are.
    instance.set_recording(births.0);
    // SFX-352: the emitters drawn among others of their look have no draw of their own.
    let merged: Vec<MergedEmitter> = (0..def.emitters.len())
        .filter_map(|e| merge.look(&instance, e))
        .collect();
    let mut built = commands.entity(entity);
    if merged.is_empty() {
        built
            .remove::<MergedEmitters>()
            .insert(EffectState(instance));
    } else {
        built.insert((EffectState(instance), MergedEmitters(merged.clone())));
    }
    // SFX-027, SFX-031, SFX-041: one light entity per sample, a point or a spot by the
    // definition (never by the particles); dark until the first update places and lights it.
    for (k, kind) in def.light_kinds().into_iter().enumerate() {
        let mut light = commands.spawn((
            Name::new(format!("{name}/light{k}")),
            EffectLightOf(entity),
            Transform::default(),
        ));
        match kind {
            LightKind::Point => light.insert(compat::PointLight {
                intensity: 0.0,
                range: 0.0,
                shadow_maps_enabled: false,
                ..default()
            }),
            LightKind::Spot => light.insert(compat::SpotLight {
                intensity: 0.0,
                range: 0.0,
                shadow_maps_enabled: false,
                ..default()
            }),
        };
    }
    // SFX-155: the effect's sort slot, by the order effects are made.
    let slot = slots.take();
    for i in 0..def.emitters.len() {
        if !merged.iter().any(|m| m.emitter == i) {
            spawn_draw((entity, &def, i), slot, layers, &mut commands);
        }
    }
}

/// The draw of emitter `e` of the effect entity's definition `def`.
fn spawn_draw(
    (effect, def, e): (Entity, &EffectDef, usize),
    slot: DrawSlot,
    layers: Option<&compat::RenderLayers>,
    commands: &mut Commands,
) {
    let Some(emitter) = def.emitters.get(e) else {
        return;
    };
    let mut draw = commands.spawn((
        slot,
        Name::new(format!("{}/{}", def.name, emitter.name)),
        EmitterDraw {
            effect: def.name.clone(),
            emitter: e,
            capacity: emitter.capacity,
            live: 0,
        },
        EmitterDrawOf(effect),
    ));
    // SFX-134: the draws are seen by the cameras that see the effect.
    if let Some(layers) = layers {
        draw.insert(layers.clone());
    }
}

/// Whether a running effect's draws and lights fit a new definition (SFX-026, SFX-031,
/// SFX-041, SFX-079): the same layout (`EffectDef::same_layout`), each emitter's look by name
/// (its material's type), and the same lights (as many, each of the same kind). A change of
/// a look's numbers, the facing or the blending remakes the draws' materials, keeping the
/// particles.
pub fn draws_fit(old: &EffectDef, new: &EffectDef) -> bool {
    old.same_layout(new)
        && old.light_kinds() == new.light_kinds()
        && old.emitters.iter().zip(&new.emitters).all(|(a, b)| {
            a.appearance.look == b.appearance.look
                    // SFX-323: a shade stack draws with a material of its own.
                    && a.appearance.shade.is_some() == b.appearance.shade.is_some()
                    // SFX-195: a mesh's source is its draw's mesh.
                    && a.appearance.mesh.as_ref().map(mesh_source)
                        == b.appearance.mesh.as_ref().map(mesh_source)
        })
}

/// What a mesh draw copies (SFX-195, SFX-324): its shape, its path for an asset only, a
/// surface's numbers.
fn mesh_source(m: &simple_effects::ParticleMesh) -> (simple_effects::MeshShape, &str, [u32; 5]) {
    let key = crate::mesh_particles::surface_key(m);
    match m.shape {
        simple_effects::MeshShape::Asset => (m.shape, m.path.as_str(), key),
        shape => (shape, "", key),
    }
}

/// A draw whose emitter's appearance changed: its material is made again from the definition
/// the instance runs (SFX-079).
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct RemakeMaterial;

/// What [`refresh_effects`] reads of a running effect.
type RefreshParts = (
    Entity,
    &'static ParticleEffect,
    &'static mut EffectState,
    Option<&'static EffectDepth>,
    Option<&'static PlayedStyle>,
);

/// SFX-026: an effect whose definition changed (the registry's, or its file's) takes the new
/// one, keeping its particles when its draws fit it ([`draws_fit`]; the draws whose appearance
/// changed get their materials made again), else it is built anew (as a re-insert).
/// SFX-017, SFX-079: an effect placed under a name nobody had registered, or of a file not yet
/// loaded, is built once it is.
#[allow(clippy::too_many_arguments)]
pub(crate) fn refresh_effects(
    registry: Res<EffectRegistry>,
    assets: Option<Res<Assets<EffectAsset>>>,
    mut effects: Query<RefreshParts>,
    waiting: Query<(Entity, &ParticleEffect, Option<&PlayedStyle>), Without<EffectState>>,
    app_style: Res<EffectStyle>,
    mut bakes: ResMut<EffectBakes>,
    remaking: Remaking,
    mut commands: Commands,
) {
    if !registry.is_changed() && !assets.as_ref().is_some_and(|a| a.is_changed()) {
        return;
    }
    let bakes = bakes.bypass_change_detection();
    let assets = assets.as_deref();
    for (entity, effect, played) in &waiting {
        let style = style_of(effect, played, &app_style);
        if resolve_styled(effect, style, &registry, assets).is_some() {
            commands.entity(entity).insert(effect.clone());
        }
    }
    for (entity, effect, mut state, depth, played) in &mut effects {
        let style = style_of(effect, played, &app_style);
        let Some(def) = resolve_styled(effect, style, &registry, assets) else {
            continue;
        };
        if Arc::ptr_eq(state.0.def(), &def) {
            continue;
        }
        if draws_fit(state.0.def(), &def) {
            let before = state.0.running().clone();
            // SFX-237: the new definition with the entity's values (a control it lost is
            // reported).
            bakes.report(&def, state.0.controls(), depth.is_some_and(|d| d.0 > 0));
            // SFX-146: a definition that moves an emitter between the CPU and the GPU through a
            // control starts afresh: its draws are built anew.
            if !state.0.set_def_in(def, &mut bakes.cache) {
                commands.entity(entity).insert(effect.clone());
                continue;
            }
            remaking.changed(entity, &before, state.0.running(), &mut commands);
        } else {
            commands.entity(entity).insert(effect.clone());
        }
    }
}

/// What [`remake_changed`] marks.
#[derive(bevy::ecs::system::SystemParam)]
struct Remaking<'w, 's> {
    lists: Query<
        'w,
        's,
        (
            Option<&'static EmitterDraws>,
            Option<&'static MergedEmitters>,
        ),
    >,
    draws: Query<'w, 's, &'static EmitterDraw>,
}

impl Remaking<'_, '_> {
    /// Marks the draws of `effect` whose emitter's appearance differs between two running
    /// definitions: their materials are made again (SFX-079), and its merged emitters' looks
    /// found again (SFX-352).
    fn changed(
        &self,
        effect: Entity,
        before: &EffectDef,
        after: &EffectDef,
        commands: &mut Commands,
    ) {
        let Ok((draws, merged)) = self.lists.get(effect) else {
            return;
        };
        // SFX-323: the custom channels' names in order too (a shade stack's `erode` is found
        // by its name); their values reach the shader with the particles.
        let same = |i: usize| match (before.emitters.get(i), after.emitters.get(i)) {
            (Some(a), Some(b)) => {
                a.appearance == b.appearance
                    && (a.custom.iter().map(|c| &c.name)).eq(b.custom.iter().map(|c| &c.name))
            }
            (a, b) => a.is_none() && b.is_none(),
        };
        for draw in draws.iter().flat_map(|d| d.iter()) {
            if self.draws.get(draw).is_ok_and(|d| !same(d.emitter)) {
                commands.entity(draw).insert(RemakeMaterial);
            }
        }
        if merged.is_some_and(|m| m.0.iter().any(|m| !same(m.emitter))) {
            commands.entity(effect).insert(merged::Remerge);
        }
    }
}

/// What [`apply_controls`] reads of an effect whose values changed.
type ControlledParts = (
    Entity,
    &'static ParticleEffect,
    &'static EffectControls,
    &'static mut EffectState,
    Option<&'static EffectDepth>,
);

/// SFX-237: an entity's changed [`EffectControls`] reach its running effect before the
/// frame's update, keeping its particles (SFX-233); the draws whose appearance the values
/// changed get their materials made again, and an effect the values started afresh (an
/// emitter moved between the CPU and the GPU) is built anew, as a re-insert.
pub(crate) fn apply_controls(
    mut effects: Query<ControlledParts, Changed<EffectControls>>,
    mut bakes: ResMut<EffectBakes>,
    remaking: Remaking,
    mut commands: Commands,
) {
    if effects.is_empty() {
        return;
    }
    let bakes = bakes.bypass_change_detection();
    for (entity, effect, controls, mut state, depth) in &mut effects {
        // A new entity without values (the required component, just added); SFX-276: `exact`
        // is a value too.
        if controls.values.is_empty()
            && !controls.exact
            && state.0.controls().is_empty()
            && !state.0.controls().is_exact()
        {
            continue;
        }
        let values = controls.to_core();
        // A fresh instance was built with them (and a value set to what it was changes nothing).
        if &values == state.0.controls() {
            continue;
        }
        bakes.report(state.0.def(), &values, depth.is_some_and(|d| d.0 > 0));
        let before = state.0.running().clone();
        if !state.0.set_controls_in(values, &mut bakes.cache)
            || !draws_fit(&before, state.0.running())
        {
            commands.entity(entity).insert(effect.clone());
            continue;
        }
        remaking.changed(entity, &before, state.0.running(), &mut commands);
    }
}

/// SFX-237: an effect whose [`EffectControls`] is removed runs with its definition's values
/// again: the required component comes back empty, which [`apply_controls`] applies before the
/// frame's update. Not for an entity being despawned (the insert finds none) or one that is
/// no effect any more.
fn reset_controls(
    remove: On<Remove<EffectControls>>,
    effects: Query<(), With<ParticleEffect>>,
    mut commands: Commands,
) {
    if effects.contains(remove.entity) {
        commands
            .entity(remove.entity)
            .try_insert(EffectControls::default());
    }
}

/// SFX-027, SFX-031, SFX-041: each effect's lights at their samples (a spot turned along its
/// direction, with its angles), scaled or off by its settings.
fn update_lights(
    effects: Query<(&EffectState, &EffectLights, Option<&EffectLightSettings>)>,
    mut lights: Query<(
        Option<&mut compat::PointLight>,
        Option<&mut compat::SpotLight>,
        &mut Transform,
    )>,
) {
    for (state, list, settings) in &effects {
        let settings = settings.copied().unwrap_or_default();
        let samples = state.0.lights();
        for (k, light) in list.iter().enumerate() {
            let Ok((point, spot, mut transform)) = lights.get_mut(light) else {
                continue;
            };
            let sample = samples.get(k).copied();
            let intensity = match sample {
                Some(s) if settings.enabled => s.intensity * settings.scale.max(0.0),
                _ => 0.0,
            };
            if let Some(s) = sample {
                transform.translation = s.position;
                if let Some(cone) = s.spot {
                    transform.look_to(cone.direction, any_up(cone.direction));
                }
            }
            let color = sample.map(|s| Color::linear_rgb(s.color.x, s.color.y, s.color.z));
            if let Some(mut p) = point {
                p.intensity = intensity;
                if let Some(s) = sample {
                    p.color = color.unwrap_or(p.color);
                    p.range = s.range;
                    p.radius = s.radius;
                }
            }
            if let Some(mut p) = spot {
                p.intensity = intensity;
                if let Some(s) = sample {
                    p.color = color.unwrap_or(p.color);
                    p.range = s.range;
                    p.radius = s.radius;
                    if let Some(cone) = s.spot {
                        p.outer_angle = cone.outer;
                        p.inner_angle = cone.inner.min(cone.outer);
                    }
                }
            }
        }
    }
}

/// An up vector not along `dir`.
fn any_up(dir: Vec3) -> Vec3 {
    if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y }
}

/// SFX-018: every instance by the frame's delta, its inputs and its global transform, on the
/// task pool (no instance reads another); SFX-151: each with the app's backend; SFX-237: each
/// with its targets, a followed entity's place read from its (propagated) transform. SFX-293: not
/// an idle one.
pub(crate) fn update_effects(
    time: Res<Time>,
    gpu: Res<EffectsGpu>,
    mut effects: Query<
        (
            &mut EffectState,
            &EffectInputs,
            Option<&EffectTargets>,
            &GlobalTransform,
        ),
        Without<EffectIdle>,
    >,
    places: Query<&GlobalTransform>,
) {
    let dt = time.delta_secs();
    let backend = gpu.0;
    effects
        .par_iter_mut()
        .for_each(|(mut state, inputs, targets, transform)| {
            if state.0.gpu() != backend {
                state.0.set_gpu(backend);
            }
            let targets = targets.map_or([None; MAX_TARGETS], |t| {
                t.to_core(|e| places.get(e).ok().map(GlobalTransform::translation))
            });
            state.0.set_targets(targets);
            state.0.update(dt, &inputs.to_core(), transform.affine());
        });
}

/// SFX-018: each draw's live count is its emitter's.
fn mirror_counts(
    effects: Query<&EffectState>,
    mut draws: Query<(&mut EmitterDraw, &EmitterDrawOf)>,
) {
    draws.par_iter_mut().for_each(|(mut draw, of)| {
        let Ok(state) = effects.get(of.0) else {
            return;
        };
        // SFX-151: a GPU emitter's held slots.
        let live = state.0.live_of(draw.emitter) as u32;
        if draw.live != live {
            draw.live = live;
        }
    });
}

/// Whether an effect is shown (SFX-283): not `Disabled`, and its own `Visibility` (absent:
/// `Inherited`) `Visible`, or `Inherited` with no parent or a parent `InheritedVisibility` says
/// is visible (`parent`: as Bevy last propagated it).
pub fn effect_shown(disabled: bool, own: Option<&Visibility>, parent: Option<bool>) -> bool {
    !disabled
        && match own {
            Some(Visibility::Hidden) => false,
            Some(Visibility::Visible) => true,
            _ => parent.unwrap_or(true),
        }
}

/// What [`sleep_effects`] reads of an effect, `Disabled` ones included.
type SleepParts = (
    Entity,
    &'static EffectState,
    Option<&'static EmitterDraws>,
    Option<&'static MergedEmitters>,
    Option<&'static Visibility>,
    Option<&'static ChildOf>,
    Has<bevy::ecs::entity_disabling::Disabled>,
    Has<EffectAsleep>,
    Has<EffectIdle>,
    Has<EffectWarmUp>,
);

/// What [`sleep_effects`] reads of a light.
type SleepLight = (
    &'static EffectLightOf,
    &'static mut Visibility,
    Option<&'static compat::PointLight>,
    Option<&'static compat::SpotLight>,
);

/// Whether emitter `e` draws something (SFX-283): a particle or a joint (a GPU emitter's held
/// slots, SFX-151), not switched off (SFX-102) or paused (SFX-347).
fn emitter_awake(state: &EffectInstance, e: usize) -> bool {
    let held = if state.paused(e) { 0 } else { state.live_of(e) };
    let count = state
        .batches()
        .get(e)
        .map_or(0, |b| b.count as usize)
        .max(held);
    count > 0 && state.running().emitters.get(e).is_none_or(|e| e.enabled)
}

/// SFX-283: each draw hidden while it sleeps (nothing to draw: no particle or joint, a GPU
/// emitter's held slots, its emitter switched off, SFX-102; or its effect not shown), shown
/// otherwise; the effect [`EffectAsleep`] while all of them sleep. SFX-285: each light hidden
/// while it is dark or its effect is not shown. Runs after the GPU frames (a seek's zero step)
/// and before Bevy's `VisibilityPropagate`, so a draw that wakes is drawn this frame. The effects,
/// the draws and the lights each on the task pool: no one reads what another is given.
#[allow(clippy::type_complexity)]
pub(crate) fn sleep_effects(
    effects: Query<
        SleepParts,
        (
            bevy::ecs::query::Allow<bevy::ecs::entity_disabling::Disabled>,
            Without<EmitterDraw>,
            Without<EffectLightOf>,
        ),
    >,
    parents: Query<
        &InheritedVisibility,
        bevy::ecs::query::Allow<bevy::ecs::entity_disabling::Disabled>,
    >,
    mut draws: Query<(&EmitterDraw, &EmitterDrawOf, &mut Visibility), Without<EffectLightOf>>,
    mut lights: Query<SleepLight, Without<EmitterDraw>>,
    commands: ParallelCommands,
) {
    let shown = |effect: Entity| {
        let (_, state, _, _, own, child_of, disabled, _, idle, warming) =
            effects.get(effect).ok()?;
        let parent = child_of.and_then(|c| parents.get(c.parent()).ok().map(|v| v.get()));
        // SFX-293: an idle effect is not shown.
        let shown = !idle && effect_shown(disabled, own, parent);
        Some((state, shown, warming))
    };
    draws.par_iter_mut().for_each(|(draw, of, mut visibility)| {
        let Some((state, shown, warming)) = shown(of.0) else {
            return;
        };
        // SFX-290: a warming effect's draws are drawn, empty or not.
        let awake = warming || (shown && emitter_awake(&state.0, draw.emitter));
        visibility.set_if_neq(if awake {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    });
    let draws = draws.as_readonly();
    effects
        .par_iter()
        .for_each(|(entity, _, list, merged, _, _, _, asleep, _, _)| {
            // SFX-352: a merged emitter has no draw to hide; its effect's sleep does it.
            let merged = merged.is_some_and(|m| {
                let Some((state, shown, warming)) = shown(entity) else {
                    return false;
                };
                warming || (shown && m.0.iter().any(|m| emitter_awake(&state.0, m.emitter)))
            });
            let sleeps = !merged
                && !list
                    .iter()
                    .flat_map(|l| l.iter())
                    .filter_map(|d| draws.get(d).ok())
                    .any(|(_, _, v)| *v != Visibility::Hidden);
            if sleeps != asleep {
                commands.command_scope(|mut c| {
                    if sleeps {
                        c.entity(entity).try_insert(EffectAsleep);
                    } else {
                        c.entity(entity).try_remove::<EffectAsleep>();
                    }
                });
            }
        });
    lights
        .par_iter_mut()
        .for_each(|(of, mut visibility, point, spot)| {
            let Some((_, shown, _)) = shown(of.0) else {
                return;
            };
            let intensity = point.map_or(0.0, |p| p.intensity) + spot.map_or(0.0, |p| p.intensity);
            visibility.set_if_neq(if shown && intensity > 0.0 {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        });
}

//! Draws that look the same drawn as one (spec docs/spec.md SFX-352): with [`MergeDraws`] on,
//! the emitters of a hundred ships' flames are a few draws holding every ship's particles,
//! instead of one draw (an entity, a material, a bind group) for each emitter of each ship.
//!
//! An emitter then has no [`crate::EmitterDraw`] entity, only its look, in its effect's
//! [`MergedEmitters`]. Each frame `gather_batches` gathers the ones with particles a camera sees, by look,
//! render layers and distance step ([`simple_effects::merged_step`]), and `write_batches` writes each gathering
//! as one block of the shared buffer (SFX-350) for one [`MergedGroup`] entity, which has the
//! mesh and the material. No particle is left out.

use crate::compat::low_res::DrawResolution;
use crate::compat::{
    Mesh3d, NoAutoAabb, NoFrustumCulling, NotShadowCaster, NotShadowReceiver, RenderLayers,
    ShaderBuffer,
};
use crate::material::{EFFECT_SLOTS, ParticleParams};
use crate::records::{RecordBlock, RecordParticles, Recording};
use crate::render::{ParticleBuffer, QuadMeshes, SharedParticles, base_of, make_material};
use crate::sorting::{ParticleSortView, SortPlace};
use crate::{EffectAsleep, EffectRegistry, EffectState};
use bevy::camera::primitives::{Aabb, Frustum};
use bevy::camera::visibility::NoCpuCulling;
use bevy::ecs::system::SystemParam;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::ComputeTaskPool;
use bevy::utils::Parallel;
use simple_effects::{
    EffectDef, EffectInstance, EmitterDef, Facing, MergedBlock, MergedPart, PartWrite, RenderBatch,
    SharedBatches,
};
use std::sync::{Arc, Weak};

/// Whether emitters that look the same are drawn together (SFX-352); off by default. Read when
/// an effect's draws are made, so set it before the first effect.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Resource, Debug, Default, PartialEq)]
pub struct MergeDraws(pub bool);

/// An effect's emitters whose particles [`MergedGroup`]s draw (SFX-352): each with its look's
/// number, in emitter order. They have no entity of their own, so a big fight's ten thousand
/// emitters cost Bevy nothing to start, to end and in its transform and visibility passes.
#[derive(Component, Debug, Clone, PartialEq, Eq, Reflect)]
#[component(immutable)]
#[reflect(Component, Debug, PartialEq)]
pub struct MergedEmitters(pub Vec<MergedEmitter>);

/// One of [`MergedEmitters`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Reflect)]
pub struct MergedEmitter {
    /// Its index in the effect's definition.
    pub emitter: usize,
    pub look: u32,
}

/// A look of the effect's [`MergedEmitters`] changed (SFX-079): they are found again.
#[derive(Component)]
pub(crate) struct Remerge;

/// Decides which emitters are drawn among others'.
#[derive(SystemParam)]
pub(crate) struct Merge<'w> {
    on: Option<Res<'w, MergeDraws>>,
    looks: Option<ResMut<'w, MergedLooks>>,
    gpu: Res<'w, crate::EffectsGpu>,
}

impl Merge<'_> {
    /// The look of emitter `e` of a running effect; none: it needs a draw of its own.
    pub(crate) fn look(&mut self, state: &EffectInstance, e: usize) -> Option<MergedEmitter> {
        let looks = self.looks.as_mut().filter(|_| {
            // Without rendering there is nothing to merge.
            self.on.as_ref().is_some_and(|m| m.0)
        })?;
        let def = state.running();
        let emitter = def.emitters.get(e)?;
        let recorded = state.records(e).is_some();
        let on_gpu = self.gpu.0 && !recorded && simple_effects::gpu::effective(def, e);
        if on_gpu || !mergeable(emitter) {
            return None;
        }
        Some(MergedEmitter {
            emitter: e,
            look: looks.of(def, e, emitter, recorded),
        })
    }
}

/// SFX-079: the looks of an effect's merged emitters found again; one that cannot lie among
/// others any more gets a draw of its own.
fn remerge(
    on: On<Insert<Remerge>>,
    effects: Query<(&EffectState, &MergedEmitters, Option<&RenderLayers>)>,
    mut merge: Merge,
    mut slots: ResMut<crate::DrawSlots>,
    mut commands: Commands,
) {
    commands.entity(on.entity).remove::<Remerge>();
    let Ok((state, merged, layers)) = effects.get(on.entity) else {
        return;
    };
    let mut kept = Vec::with_capacity(merged.0.len());
    let mut slot = None;
    for m in &merged.0 {
        match merge.look(&state.0, m.emitter) {
            Some(look) => kept.push(look),
            None => {
                let slot = *slot.get_or_insert_with(|| slots.take());
                let of = (on.entity, &**state.0.running(), m.emitter);
                crate::spawn_draw(of, slot, layers, &mut commands);
            }
        }
    }
    let mut effect = commands.entity(on.entity);
    if kept.is_empty() {
        effect.remove::<MergedEmitters>();
    } else {
        effect.insert(MergedEmitters(kept));
    }
}

/// An entity that draws many emitters' particles at once (SFX-352).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[component(immutable)]
#[reflect(Component, Debug, PartialEq)]
pub struct MergedGroup {
    /// Its look's number, as in [`MergedEmitters`].
    pub look: u32,
}

/// The frames a look nobody draws with is kept, with its group entities.
const LOOK_KEPT: u32 = 600;

/// What draws the same: one material for all its emitters.
struct Look {
    effect: String,
    emitter: EmitterDef,
    index: usize,
    /// The running emitters that have it.
    users: u32,
    /// Frames without one.
    unused: u32,
    /// A warming effect has it (SFX-290): it is drawn this frame, empty or not.
    warming: bool,
    /// Its particles are the record pass's to write (SFX-355).
    recorded: bool,
    groups: Vec<Group>,
}

/// One [`MergedGroup`] entity of a look.
struct Group {
    entity: Entity,
    buffer: ParticleBuffer,
    layers: Option<RenderLayers>,
    quads: u32,
    shown: bool,
    used: bool,
}

/// The looks of the merged draws, and their group entities.
#[derive(Resource, Default)]
pub(crate) struct MergedLooks {
    looks: Vec<Option<Look>>,
    /// The look of an emitter of a definition seen before, by the definition's address (its
    /// `Weak` keeps the address from being given to another).
    known: HashMap<(usize, usize, bool), (Weak<EffectDef>, u32)>,
}

impl MergedLooks {
    /// The look of emitter `index` of `def`, drawn from its `recorded` births or not.
    pub(crate) fn of(
        &mut self,
        def: &Arc<EffectDef>,
        index: usize,
        emitter: &EmitterDef,
        recorded: bool,
    ) -> u32 {
        let key = (Arc::as_ptr(def) as usize, index, recorded);
        if let Some((_, look)) = self.known.get(&key) {
            return *look;
        }
        // The same test as a running effect's: what its material is made from (SFX-079).
        let same = |l: &Look| {
            l.recorded == recorded
                && l.emitter.appearance == emitter.appearance
                && l.emitter
                    .custom
                    .iter()
                    .map(|c| &c.name)
                    .eq(emitter.custom.iter().map(|c| &c.name))
        };
        let found = self.looks.iter().position(|l| l.as_ref().is_some_and(same));
        let look = found.unwrap_or_else(|| {
            let free = self.looks.iter().position(Option::is_none);
            let at = free.unwrap_or_else(|| {
                self.looks.push(None);
                self.looks.len() - 1
            });
            self.looks[at] = Some(Look {
                effect: def.name.clone(),
                emitter: emitter.clone(),
                index,
                users: 0,
                unused: 0,
                warming: false,
                recorded,
                groups: Vec::new(),
            });
            at
        }) as u32;
        self.known.insert(key, (Arc::downgrade(def), look));
        look
    }

    /// SFX-290: `look` is drawn this frame even when empty; the entity whose pipelines tell
    /// whether it is warm, once there is one.
    pub(crate) fn warm(&mut self, look: u32) -> Option<Entity> {
        let look = self.looks.get_mut(look as usize)?.as_mut()?;
        look.warming = true;
        look.groups.first().map(|g| g.entity)
    }
}

/// Whether a draw's particles can lie among others' (SFX-352): quads, not shadowing each other.
pub(crate) fn mergeable(emitter: &EmitterDef) -> bool {
    emitter.appearance.mesh.is_none() && emitter.appearance.self_shadow.is_none()
}

fn count_user(
    on: On<Insert<MergedEmitters>>,
    effects: Query<&MergedEmitters>,
    mut m: ResMut<MergedLooks>,
) {
    for e in effects.get(on.entity).iter().flat_map(|e| &e.0) {
        if let Some(Some(look)) = m.looks.get_mut(e.look as usize) {
            look.users += 1;
            look.unused = 0;
        }
    }
}

fn uncount_user(
    on: On<Discard<MergedEmitters>>,
    effects: Query<&MergedEmitters>,
    mut m: ResMut<MergedLooks>,
) {
    for e in effects.get(on.entity).iter().flat_map(|e| &e.0) {
        if let Some(Some(look)) = m.looks.get_mut(e.look as usize) {
            look.users = look.users.saturating_sub(1);
        }
    }
}

/// One emitter's particles, gathered for its look's draws.
pub(crate) struct Member {
    look: u32,
    layers: Option<RenderLayers>,
    step: i32,
    depth: f32,
    pub effect: Entity,
    pub emitter: usize,
    count: u32,
    /// The `vec4`s of one particle.
    pub stride: u32,
    /// The `f32`s its particles take in the block.
    floats: usize,
    /// Its particles back to front, when its emitter sorts (SFX-186); else as its batch has them.
    sorted: Option<Box<RenderBatch>>,
    /// A recorded emitter's particles (SFX-354) back to front, when it sorts.
    pub order: Option<Box<[u32]>>,
    pub plane: Option<[f32; 3]>,
}

/// What a member is sorted by: its look, layers (by their place in `kinds`) and step, then back
/// to front; a tie by the effect's entity and the emitter. Small, so sorting thousands moves
/// little.
pub(crate) type MemberKey = (u128, (Entity, u32), u32);

impl Member {
    fn key(&self, at: usize, kinds: &[Option<RenderLayers>]) -> MemberKey {
        let layers = kinds.binary_search(&self.layers).unwrap_or(kinds.len());
        // A distance is never negative here, so its bits ascend with it.
        let far = !self.depth.max(0.0).to_bits();
        let step = !(self.step.cast_unsigned() ^ (1 << 31));
        let key = u128::from(self.look) << 96
            | (layers as u128) << 64
            | u128::from(step) << 32
            | u128::from(far);
        (key, (self.effect, self.emitter as u32), at as u32)
    }
}

/// Whether two keys' members are drawn together: all but the distance and the entity.
fn together(a: &MemberKey, b: &MemberKey) -> bool {
    a.0 >> 32 == b.0 >> 32
}

type MergedEffect = (
    Entity,
    &'static EffectState,
    &'static MergedEmitters,
    Option<&'static GlobalTransform>,
    Option<&'static RenderLayers>,
);

type GroupParts = (
    &'static mut Mesh3d,
    &'static mut Transform,
    &'static mut GlobalTransform,
    &'static mut Visibility,
    &'static mut InheritedVisibility,
);

type SeeingCamera = (
    &'static Camera,
    &'static Frustum,
    Option<&'static RenderLayers>,
    Has<NoCpuCulling>,
);

/// An effect whose particles may be drawn.
type AwakeEffect = (Without<EffectAsleep>, Without<MergedGroup>);

/// This frame's merged draws, gathered and still to be written (SFX-352).
#[derive(Default)]
pub(crate) struct MergedPlan {
    members: Vec<Member>,
    /// The members in the order their particles are drawn.
    keys: Vec<MemberKey>,
    blocks: Vec<PlannedBlock>,
    /// The recorded emitters' blocks (SFX-355).
    records: Vec<RecordBlock>,
}

/// One group entity's draw: `keys[from..to]`.
struct PlannedBlock {
    slot: u32,
    ribbon: bool,
    from: usize,
    to: usize,
}

impl MergedPlan {
    pub(crate) fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// The `vec4`s its recorded emitters' particles take, with the headers.
    pub(crate) fn record_vec4s(&self) -> usize {
        let keys = self.records.iter().flat_map(|b| &self.keys[b.from..b.to]);
        let particles: usize = keys
            .map(|k| &self.members[k.2 as usize])
            .map(|m| (m.count * m.stride) as usize)
            .sum();
        self.records.len() + particles
    }

    /// Hands the recorded emitters to the pass (SFX-355).
    pub(crate) fn write_records(&self, to: &mut Recording, effects: &Query<&EffectState>) {
        to.write(&self.members, &self.keys, &self.records, effects);
    }

    /// The `vec4`s its blocks take.
    pub(crate) fn vec4s(&self) -> usize {
        let floats: usize = self.members.iter().map(|m| m.floats).sum();
        self.blocks.len() + floats / 4
    }

    /// Writes the plan into `frame`. False when a block did not fit.
    pub(crate) fn write(&self, frame: &mut SharedBatches, effects: &Query<&EffectState>) -> bool {
        let blocks: Vec<MergedBlock> = self
            .blocks
            .iter()
            .map(|b| MergedBlock {
                slot: b.slot,
                parts: self.keys[b.from..b.to]
                    .iter()
                    .filter_map(|k| {
                        let m = &self.members[k.2 as usize];
                        let batch = match &m.sorted {
                            Some(sorted) => sorted,
                            None => effects.get(m.effect).ok()?.0.batches().get(m.emitter)?,
                        };
                        Some(MergedPart {
                            batch,
                            plane: m.plane,
                            ribbon: b.ribbon,
                        })
                    })
                    .collect(),
            })
            .collect();
        let (writes, fits) = frame.lay_out(&blocks);
        write_parts(writes);
        fits
    }

    pub(crate) fn clear(&mut self) {
        self.members.clear();
        self.keys.clear();
        self.blocks.clear();
        self.records.clear();
    }
}

/// What the merged draws read and write besides the shared buffer (SFX-352).
#[derive(SystemParam)]
pub(crate) struct Merging<'w, 's> {
    effects: Query<'w, 's, MergedEffect, AwakeEffect>,
    cameras: Query<'w, 's, SeeingCamera>,
    groups: Groups<'w, 's>,
}

/// The group entities and what makes them.
#[derive(SystemParam)]
struct Groups<'w, 's> {
    parts: Query<'w, 's, GroupParts, With<MergedGroup>>,
    looks: ResMut<'w, MergedLooks>,
    place: Res<'w, SortPlace>,
    registry: Res<'w, EffectRegistry>,
    quads: ResMut<'w, QuadMeshes>,
    meshes: ResMut<'w, Assets<Mesh>>,
    records: ResMut<'w, RecordParticles>,
    commands: Commands<'w, 's>,
}

impl Merging<'_, '_> {
    /// Gathers the merged draws awake and in a camera's view into `plan`, each look's at one
    /// distance step as one draw of a group entity.
    pub(crate) fn gather(
        &mut self,
        plan: &mut MergedPlan,
        shared: &mut SharedParticles,
        buffers: &mut Assets<ShaderBuffer>,
        view: &ParticleSortView,
        most: u64,
    ) {
        if self.groups.looks.looks.is_empty() {
            return;
        }
        let cameras: Vec<_> = self.cameras.iter().filter(|c| c.0.is_active).collect();
        let seen = |batch: &RenderBatch, layers: Option<&RenderLayers>| {
            let layers = layers.cloned().unwrap_or_default();
            let world = batch.bounds.map(|(lo, hi)| {
                Aabb::from_min_max(
                    Vec3::from_array(lo.to_array()),
                    Vec3::from_array(hi.to_array()),
                )
            });
            cameras.iter().any(|(_, frustum, of, unculled)| {
                let sees = match of {
                    Some(of) => of.intersects(&layers),
                    None => RenderLayers::default().intersects(&layers),
                };
                sees && (*unculled
                    || batch.unbounded
                    || world.is_none_or(|w| frustum.intersects_obb_identity(&w)))
            })
        };
        let place = *self.groups.place;
        let mut found = Parallel::<Vec<Member>>::default();
        self.effects.par_iter().for_each_init(
            || found.borrow_local_mut(),
            |found, (entity, state, merged, at, layers)| {
                let def = state.0.running();
                let turn = at.map_or(Quat::IDENTITY, GlobalTransform::rotation);
                let depth = place.depth(at.map_or(Vec3::ZERO, GlobalTransform::translation));
                for m in &merged.0 {
                    let (Some(batch), Some(emitter)) = (
                        state.0.batches().get(m.emitter),
                        def.emitters.get(m.emitter),
                    ) else {
                        continue;
                    };
                    if batch.count == 0 || !emitter.enabled || !seen(batch, layers) {
                        continue;
                    }
                    let records = state.0.records(m.emitter);
                    let sorts = simple_effects::sort::wants(&emitter.appearance);
                    let (mut order, mut sorted) = (None, None);
                    match (view.0.filter(|_| sorts), records) {
                        (Some(v), Some(r)) => {
                            let places = simple_effects::record::places(emitter, r);
                            order = Some(simple_effects::sort::order_of(&places, v).into());
                        }
                        (Some(v), None) => {
                            sorted = Some(Box::new(simple_effects::sort::sorted(batch, v)));
                        }
                        (None, _) => {}
                    }
                    let plane = simple_effects::facing_normal(
                        emitter.appearance.facing,
                        simple_effects::glam::Quat::from_array(turn.to_array()),
                    );
                    found.push(Member {
                        look: m.look,
                        layers: layers.cloned(),
                        step: simple_effects::merged_step(depth),
                        depth,
                        effect: entity,
                        emitter: m.emitter,
                        count: batch.count,
                        stride: batch.layout().stride_vec4s() as u32 + u32::from(plane.is_some()),
                        // None of a recorded one's are the CPU's to write.
                        floats: if records.is_some() {
                            0
                        } else {
                            batch.data.len() + plane.map_or(0, |_| batch.count as usize * 4)
                        },
                        sorted,
                        order,
                        plane: plane.map(|n| n.to_array()),
                    });
                }
            },
        );
        let MergedPlan {
            members,
            keys,
            blocks,
            records,
        } = plan;
        for found in found.iter_mut() {
            members.append(found);
        }
        let mut kinds: Vec<Option<RenderLayers>> = Vec::new();
        for m in members.iter() {
            if !kinds.contains(&m.layers) {
                kinds.push(m.layers.clone());
            }
        }
        kinds.sort();
        keys.extend(members.iter().enumerate().map(|(i, m)| m.key(i, &kinds)));
        keys.sort_unstable();
        // Every group has its slot before the frame's table is made.
        let mut from = 0;
        for run in keys.chunk_by(together) {
            let to = from + run.len();
            let of = |k: &MemberKey| &members[k.2 as usize];
            let count = run.iter().map(|k| of(k).count).sum();
            let m = of(&run[0]);
            match self
                .groups
                .group(m.look, m.layers.as_ref(), m.step, count, shared, buffers)
            {
                Some((slot, Kind::Recorded)) => records.push(RecordBlock { slot, from, to }),
                Some((slot, kind)) => blocks.push(PlannedBlock {
                    slot,
                    ribbon: kind == Kind::Ribbon,
                    from,
                    to,
                }),
                None => {}
            }
            from = to;
        }
        self.groups.tidy(shared, buffers);
        self.groups.fit_records(plan.record_vec4s(), buffers, most);
    }
}

/// The least `f32`s a task writes: 1 MiB, below it one thread is as fast.
const TASK_FLOATS: usize = 1 << 18;

/// The parts written, on the compute threads when there are many particles.
fn write_parts(writes: Vec<PartWrite>) {
    let floats: usize = writes.iter().map(PartWrite::floats).sum();
    let pool = ComputeTaskPool::get();
    let tasks = (floats / TASK_FLOATS + 1).min(pool.thread_num());
    if tasks == 1 {
        writes.into_iter().for_each(PartWrite::write);
        return;
    }
    pool.scope(|scope| {
        let mut writes = writes.into_iter();
        for _ in 0..tasks {
            // At least an equal share each, so the last one takes what is left.
            let (mut left, mut mine) = (floats.div_ceil(tasks), Vec::new());
            while left > 0
                && let Some(w) = writes.next()
            {
                left = left.saturating_sub(w.floats());
                mine.push(w);
            }
            scope.spawn(async move { mine.into_iter().for_each(PartWrite::write) });
        }
    });
}

/// How a look's blocks are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Plain,
    /// Each part's last joint is cut (SFX-225).
    Ribbon,
    /// By the record pass (SFX-355).
    Recorded,
}

impl Groups<'_, '_> {
    /// Makes the recorded particles' buffer large enough (SFX-355).
    fn fit_records(&mut self, vec4s: usize, buffers: &mut Assets<ShaderBuffer>, most: u64) {
        self.records.fit(vec4s, buffers, most);
    }

    /// A group entity of `look` for this frame, at distance step `step` with `count` particles:
    /// one not used yet, else a new one. Its slot, and how its block is written.
    fn group(
        &mut self,
        number: u32,
        layers: Option<&RenderLayers>,
        step: i32,
        count: u32,
        shared: &mut SharedParticles,
        buffers: &mut Assets<ShaderBuffer>,
    ) -> Option<(u32, Kind)> {
        let look = self.looks.looks.get_mut(number as usize)?.as_mut()?;
        let kind = match look.emitter.appearance.facing {
            _ if look.recorded => Kind::Recorded,
            Facing::Ribbon { .. } => Kind::Ribbon,
            _ => Kind::Plain,
        };
        let at = self.place.at(simple_effects::merged_step_depth(step));
        let transform = Transform::from_translation(at);
        if let Some(group) = look
            .groups
            .iter_mut()
            .find(|g| !g.used && g.layers.as_ref() == layers)
        {
            group.used = true;
            let quads = simple_effects::drawn_quads(group.quads, count, u32::MAX >> 1);
            if let Ok((mut mesh, mut t, mut global, mut visible, mut inherited)) =
                self.parts.get_mut(group.entity)
            {
                if quads != group.quads {
                    mesh.0 = self.quads.get(quads, &mut self.meshes);
                }
                t.set_if_neq(transform);
                global.set_if_neq(GlobalTransform::from(transform));
                visible.set_if_neq(Visibility::Inherited);
                inherited.set_if_neq(InheritedVisibility::VISIBLE);
            }
            group.quads = quads;
            group.shown = true;
            return Some((group.buffer.slot, kind));
        }
        let emitter = &look.emitter;
        let quads = simple_effects::drawn_quads(0, count, u32::MAX >> 1);
        let (handle, slot) = if look.recorded {
            self.records.take(buffers)
        } else {
            shared.take(buffers)
        };
        let buffer = ParticleBuffer {
            buffer: handle,
            size: 0,
            slot,
            recorded: look.recorded,
        };
        // An effect's looks sort together (SFX-155), whichever order they were first seen in.
        let sort = look
            .effect
            .bytes()
            .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)))
            % EFFECT_SLOTS;
        let mut base = base_of(emitter, look.index, sort, &buffer, None);
        merge_params(&mut base.params, emitter.appearance.facing);
        let mut e = self.commands.spawn((
            Name::new(format!("{}/{} merged", look.effect, emitter.name)),
            MergedGroup { look: number },
            buffer.clone(),
            Mesh3d(self.quads.get(quads, &mut self.meshes)),
            transform,
            GlobalTransform::from(transform),
            Visibility::Inherited,
            InheritedVisibility::VISIBLE,
            NoAutoAabb,
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
        ));
        if let Some(layers) = layers {
            e.insert(layers.clone());
        }
        let divisor = emitter.appearance.resolution.divisor();
        if divisor > 1 {
            e.insert(DrawResolution(divisor));
        }
        let entity = e.id();
        make_material(
            &mut self.commands,
            &self.registry,
            entity,
            &look.effect,
            emitter,
            base,
        );
        look.groups.push(Group {
            entity,
            buffer,
            layers: layers.cloned(),
            quads,
            shown: true,
            used: true,
        });
        Some((slot, kind))
    }

    /// The groups this frame did not use hidden, a warming look drawn empty (SFX-290), a look
    /// without a draw for [`LOOK_KEPT`] frames dropped.
    fn tidy(&mut self, shared: &mut SharedParticles, buffers: &mut Assets<ShaderBuffer>) {
        for number in 0..self.looks.looks.len() {
            let Some(look) = &self.looks.looks[number] else {
                continue;
            };
            if look.warming && !look.groups.iter().any(|g| g.used) {
                self.group(number as u32, None, 0, 0, shared, buffers);
            }
            let Some(look) = &mut self.looks.looks[number] else {
                continue;
            };
            look.warming = false;
            for group in &mut look.groups {
                if group.shown
                    && !group.used
                    && let Ok((_, _, _, mut visible, mut inherited)) =
                        self.parts.get_mut(group.entity)
                {
                    visible.set_if_neq(Visibility::Hidden);
                    inherited.set_if_neq(InheritedVisibility::HIDDEN);
                    group.shown = false;
                }
                group.used = false;
            }
            if look.users > 0 {
                continue;
            }
            look.unused += 1;
            if look.unused > LOOK_KEPT {
                for group in &look.groups {
                    self.commands.entity(group.entity).despawn();
                }
                self.looks.looks[number] = None;
                self.looks.known.retain(|_, (_, l)| *l as usize != number);
            }
        }
        if self.looks.known.len() > 4096 {
            self.looks
                .known
                .retain(|_, (def, _)| def.strong_count() > 0);
        }
    }
}

/// SFX-352: the parameters of a merged draw: an axis facing's normal is each particle's last
/// `vec4`.
fn merge_params(params: &mut ParticleParams, facing: Facing) {
    params.merged = 1;
    if matches!(facing, Facing::Axis { .. }) {
        params.stride += 1;
    }
}

pub(crate) fn build(app: &mut App) {
    app.init_resource::<MergeDraws>()
        .init_resource::<MergedLooks>()
        .register_type::<MergeDraws>()
        .register_type::<MergedEmitters>()
        .register_type::<MergedGroup>()
        .add_observer(count_user)
        .add_observer(uncount_user)
        .add_observer(remerge);
}

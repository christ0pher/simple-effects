//! Drawing the effects (spec `simple_effects.md` SFX-019): each draw entity gets its quad
//! mesh, storage buffer and material when it is spawned, and its buffer the batch every frame.

use crate::compat::{
    self, MaterialPlugin, Mesh3d, NoFrustumCulling, NotShadowCaster, NotShadowReceiver,
    ShaderBuffer, shared::SharedUpload,
};
use crate::gpu::{EffectsGpu, GpuDraw};
use crate::material::{ParticleBase, ParticleParams};
use crate::merged::{MergedGroup, MergedPlan, Merging};
use crate::mesh_particles::{MeshParams, MeshParticleMaterial, MeshSource, ParticleMeshes};
use crate::{
    DrawSlot, EffectAsleep, EffectRegistry, EffectState, EmitterDraw, EmitterDrawOf,
    RemakeMaterial, SimpleEffectsSystems,
};
use bevy::prelude::*;
use simple_effects::{EmitterDef, RenderBatch, SharedBatches, SharedSlots};
use std::collections::BTreeMap;

pub(crate) fn build(app: &mut App) {
    bevy::shader::load_shader_library!(app, "particle.wesl");
    // The 2D distance helpers custom fragment shaders import (`bevy_simple_effects::sdf`).
    bevy::shader::load_shader_library!(app, "sdf.wesl");
    // SFX-179: the low-resolution particle pass.
    bevy::asset::embedded_asset!(app, "low_res.wesl");
    let low_res: Handle<bevy::shader::Shader> =
        bevy::asset::load_embedded_asset!(app, "low_res.wesl");
    crate::compat::low_res::build(app, low_res);
    // SFX-243: the distortion pass.
    bevy::asset::embedded_asset!(app, "distortion.wesl");
    let distortion: Handle<bevy::shader::Shader> =
        bevy::asset::load_embedded_asset!(app, "distortion.wesl");
    crate::compat::distortion::build(app, distortion);
    // SFX-195: mesh particles.
    bevy::shader::load_shader_library!(app, "mesh_particle.wesl");
    // SFX-326: shaded mesh particles.
    bevy::shader::load_shader_library!(app, "shade_mesh.wesl");
    crate::merged::build(app);
    crate::records::build(app);
    compat::shared::build(app);
    app.add_plugins(MaterialPlugin::<ParticleBase>::default())
        .add_plugins(MaterialPlugin::<MeshParticleMaterial>::default())
        .add_plugins(MaterialPlugin::<crate::mesh_particles::ShadeMeshMaterial>::default())
        .register_type::<MeshSource>()
        .init_resource::<QuadMeshes>()
        .init_resource::<ParticleMeshes>()
        .init_resource::<SharedParticles>()
        .init_resource::<UploadPlan>()
        .add_observer(attach_draw)
        .add_observer(free_slot)
        .add_systems(
            PostUpdate,
            (
                remake_materials,
                gather_batches,
                fit_meshes,
                place_draws,
                resolve_resolutions,
            )
                .chain()
                .after(crate::sorting::pick_sort_view)
                .after(crate::sleep_effects)
                // SFX-352: the merged draws out of every camera's view are left out.
                .after(bevy::camera::visibility::VisibilitySystems::UpdateFrusta)
                .before(crate::culling::bound_draws)
                .in_set(SimpleEffectsSystems::Upload),
        )
        // Copying the particles takes long in a big fight and nobody but the extraction reads
        // the copy: it runs beside Bevy's visibility checks (which wait for the asset events,
        // so it changes no asset), not before them. After the bounds, as what is left before
        // them has commands to apply, and those wait for every system that runs.
        .add_systems(
            PostUpdate,
            write_batches
                .after(gather_batches)
                .after(bevy::camera::visibility::VisibilitySystems::CalculateBounds),
        );
}

/// The quads a draw's mesh has now (SFX-154): its live particles' power of two, kept while it
/// still fits with a margin ([`simple_effects::drawn_quads`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, PartialEq)]
pub struct DrawnQuads(pub u32);

/// Where a draw's particles lie on the GPU (SFX-351): in the buffer all draws simulated on the
/// CPU share, or, with `slot` 0, in a buffer of its own (one simulated on the GPU or shadowing
/// itself: a compute pass reads or writes it).
#[derive(Component, Debug, Clone)]
pub struct ParticleBuffer {
    /// The shared buffer, or the draw's own.
    pub buffer: Handle<ShaderBuffer>,
    /// The most bytes the draw's header and particles take (an own buffer's fixed size).
    pub size: u64,
    /// The draw's slot in the shared buffer; 0 for an own buffer.
    pub slot: u32,
    /// The shared buffer is the one the record pass writes (SFX-355).
    pub recorded: bool,
}

/// The buffer the draws simulated on the CPU share (SFX-351), written whole once a frame.
#[derive(Resource, Default)]
pub(crate) struct SharedParticles {
    buffer: Option<Handle<ShaderBuffer>>,
    slots: SharedSlots,
    /// The buffer's size in `vec4`s.
    size: u64,
    /// A slot got a new draw since the last write: its table entry may be the last owner's.
    stale: bool,
    /// Said once: a draw did not fit what the device binds.
    warned: bool,
}

impl SharedParticles {
    /// The buffer and a new draw's slot in it.
    pub(crate) fn take(
        &mut self,
        buffers: &mut Assets<ShaderBuffer>,
    ) -> (Handle<ShaderBuffer>, u32) {
        let buffer = self.buffer.get_or_insert_with(|| {
            self.size = simple_effects::MIN_SHARED_VEC4S;
            buffers.add(compat::shared_buffer(self.size))
        });
        self.stale = true;
        (buffer.clone(), self.slots.take())
    }
}

/// SFX-351: a draw that goes, or gets a buffer of its own, gives its slot back.
fn free_slot(
    gone: On<Discard<ParticleBuffer>>,
    draws: Query<&ParticleBuffer>,
    mut shared: ResMut<SharedParticles>,
    mut records: ResMut<crate::records::RecordParticles>,
) {
    match draws.get(gone.entity) {
        Ok(buffer) if buffer.recorded => records.give_back(buffer.slot),
        Ok(buffer) => shared.slots.give_back(buffer.slot),
        Err(_) => {}
    }
}

/// One quad mesh per quad count (a power of two), shared by the draws of that many quads.
#[derive(Resource, Default)]
pub(crate) struct QuadMeshes(BTreeMap<u32, Handle<Mesh>>);

impl QuadMeshes {
    pub(crate) fn get(&mut self, quads: u32, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        self.0
            .entry(quads)
            .or_insert_with(|| meshes.add(compat::quad_mesh(quads)))
            .clone()
    }
}

/// The base material of `emitter`'s draw (emitter `index` of its effect, the effect in sort
/// `slot`) over its particles' buffer: the layout's stride, the facing, the blending, the draw
/// order (SFX-127, SFX-155) and its place in the shared buffer (SFX-351).
pub(crate) fn base_of(
    emitter: &EmitterDef,
    index: usize,
    slot: u32,
    buffer: &ParticleBuffer,
    shadow: Option<&crate::shadow::ShadowBuffer>,
) -> ParticleBase {
    let mut params = ParticleParams::new(emitter.custom.len(), emitter.appearance.facing);
    params.soft = emitter.appearance.soft;
    params.lit = emitter.appearance.lit;
    params.rounded = emitter.appearance.rounded;
    params.screen_size = u32::from(emitter.appearance.screen_size);
    params.near_start = emitter.appearance.near_fade.start;
    params.near_length = emitter.appearance.near_fade.length;
    params.slot = buffer.slot;
    let params = params
        .with_velocity_axis(emitter.appearance.velocity_axis)
        .with_ribbon_uv(emitter.appearance.ribbon_uv);
    let mut base = ParticleBase::new(buffer.buffer.clone(), params)
        .with_alpha_mode(compat::alpha_mode(emitter.appearance.blend));
    // SFX-211: a self-shadowing draw reads its shadow buffer (ones while the pass does not run
    // for it: unlit, sizes in pixels).
    if let Some(shadow) = shadow {
        base = base.with_shadow(shadow.buffer.clone());
    }
    // SFX-155: a later effect's slot sorts it nearer, so it draws over the earlier ones.
    base.order = (slot as f32) * crate::material::EFFECT_ORDER_STEP
        - (index as f32) * crate::material::EMITTER_ORDER_STEP;
    base
}

/// Puts `emitter`'s look on the draw `entity` (SFX-075): the registered material of its name,
/// the default one (with a warning) for a name nobody registered.
pub(crate) fn make_material(
    commands: &mut Commands,
    registry: &EffectRegistry,
    entity: Entity,
    effect: &str,
    emitter: &EmitterDef,
    base: ParticleBase,
) {
    // SFX-326: a mesh emitter with a shade stack draws its meshes with the stack, unlit.
    if let (Some(mesh), Some(stack)) = (&emitter.appearance.mesh, &emitter.appearance.shade) {
        let material = crate::mesh_particles::ShadeMeshMaterial {
            shade: crate::looks::ShadeUniform::new(stack, emitter),
            particles: base.particles,
            params: base.params,
            mesh: MeshParams::of(mesh),
            alpha_mode: base.alpha_mode,
            order: base.order,
        };
        commands.entity(entity).queue(move |mut e: EntityWorldMut| {
            let handle = e.world_scope(|world| {
                world
                    .resource_mut::<Assets<crate::mesh_particles::ShadeMeshMaterial>>()
                    .add(material)
            });
            e.insert(compat::MeshMaterial3d(handle));
        });
        return;
    }
    // SFX-195: a mesh emitter draws with the mesh particles' material, not its look.
    if let Some(mesh) = &emitter.appearance.mesh {
        let material = MeshParticleMaterial {
            particles: base.particles,
            params: base.params,
            mesh: MeshParams::of(mesh),
            alpha_mode: if mesh.opaque {
                compat::AlphaMode::Opaque
            } else {
                base.alpha_mode
            },
            order: base.order,
        };
        commands.entity(entity).queue(move |mut e: EntityWorldMut| {
            let handle = e.world_scope(|world| {
                world
                    .resource_mut::<Assets<MeshParticleMaterial>>()
                    .add(material)
            });
            e.insert(compat::MeshMaterial3d(handle));
        });
        return;
    }
    // SFX-323: a shade stack replaces the look.
    if let Some(stack) = emitter.appearance.shade.clone() {
        let emitter = emitter.clone();
        commands.entity(entity).queue(move |mut e: EntityWorldMut| {
            crate::looks::make_shade(base, &stack, &emitter, &mut e)
        });
        return;
    }
    let look = &emitter.appearance.look;
    if !registry.has_material(look) {
        warn!(
            "bevy_simple_effects: no particle look `{look}` (effect `{effect}`), drawing the \
             default"
        );
    }
    let maker = registry.material(look);
    let emitter = emitter.clone();
    commands
        .entity(entity)
        .queue(move |mut e: EntityWorldMut| maker(base, &emitter, &mut e));
}

/// SFX-211: whether an emitter's particles shadow each other (a quad emitter's only).
fn shadowed(emitter: &EmitterDef) -> bool {
    emitter.appearance.self_shadow.is_some() && emitter.appearance.mesh.is_none()
}

/// What makes a draw's mesh, buffer and material.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Attach<'w> {
    registry: Res<'w, EffectRegistry>,
    quads: ResMut<'w, QuadMeshes>,
    particle_meshes: ResMut<'w, ParticleMeshes>,
    meshes: ResMut<'w, Assets<Mesh>>,
    buffers: ResMut<'w, Assets<ShaderBuffer>>,
    shared: ResMut<'w, SharedParticles>,
    server: Option<Res<'w, AssetServer>>,
    gpu: Res<'w, EffectsGpu>,
}

fn attach_draw(
    add: On<Add<EmitterDraw>>,
    draws: Query<(&EmitterDraw, &EmitterDrawOf, Option<&DrawSlot>)>,
    states: Query<&EffectState>,
    mut attach: Attach,
    mut commands: Commands,
) {
    let entity = add.entity;
    let Ok((draw, of, slot)) = draws.get(entity) else {
        return;
    };
    // The definition the instance runs (its controls and modifiers baked in, SFX-067).
    let Ok(state) = states.get(of.0) else {
        return;
    };
    attach.draw(entity, draw, state, slot, &mut commands);
}

impl Attach<'_> {
    /// Gives the draw `entity` what it is drawn with: its mesh, buffer and material.
    fn draw(
        &mut self,
        entity: Entity,
        draw: &EmitterDraw,
        state: &EffectState,
        slot: Option<&DrawSlot>,
        commands: &mut Commands,
    ) {
        let def = state.0.running().clone();
        let Some(emitter) = def.emitters.get(draw.emitter) else {
            return;
        };
        let count = draw.capacity.max(1).next_power_of_two();
        // SFX-154: the buffer holds the capacity, the mesh only the quads drawn.
        let drawn = simple_effects::drawn_quads(0, 0, draw.capacity);
        let stride = ParticleParams::new(emitter.custom.len(), emitter.appearance.facing).stride;
        let size = compat::particle_buffer_size(count, stride as usize);
        // SFX-151: a GPU emitter's buffer is the compute pass's to write.
        let recorded = state.0.records(draw.emitter).is_some();
        let on_gpu = self.gpu.0 && !recorded && simple_effects::gpu::effective(&def, draw.emitter);
        // SFX-211: a self-shadowing quad emitter's shadow buffer, one slot per particle slot.
        let shadow =
            shadowed(emitter).then(|| crate::shadow::ShadowBuffer::make(count, &mut self.buffers));
        // SFX-351: a compute pass works on a buffer of the draw's own; the others share one.
        let (buffer, shared_slot) = if on_gpu {
            let own = compat::gpu_particle_buffer(count, stride as usize);
            (self.buffers.add(own), 0)
        } else if shadow.is_some() {
            let own = compat::particle_buffer(count, stride as usize);
            (self.buffers.add(own), 0)
        } else {
            self.shared.take(&mut self.buffers)
        };
        let buffer = ParticleBuffer {
            buffer,
            size,
            slot: shared_slot,
            recorded: false,
        };
        // SFX-195: a mesh emitter's copies of its source mesh (once loaded, `fit_meshes`).
        match &emitter.appearance.mesh {
            Some(m) => {
                if let Some(source) =
                    self.particle_meshes
                        .source(m, &mut self.meshes, self.server.as_deref())
                {
                    if let Some(copies) =
                        self.particle_meshes
                            .copies(&source, drawn, &mut self.meshes)
                    {
                        commands.entity(entity).insert(Mesh3d(copies));
                    }
                    commands.entity(entity).insert(MeshSource(source));
                }
            }
            None => {
                commands
                    .entity(entity)
                    .insert(Mesh3d(self.quads.get(drawn, &mut self.meshes)));
            }
        }
        commands.entity(entity).insert((
            DrawnQuads(drawn),
            buffer.clone(),
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
        ));
        if on_gpu {
            commands.entity(entity).insert(GpuDraw);
        }
        if let Some(shadow) = &shadow {
            commands.entity(entity).insert(shadow.clone());
        }
        let base = base_of(
            emitter,
            draw.emitter,
            slot.map_or(0, |s| s.0),
            &buffer,
            shadow.as_ref(),
        );
        make_material(
            commands,
            &self.registry,
            entity,
            &draw.effect,
            emitter,
            base,
        );
    }
}

/// What [`remake_materials`] reads of a draw.
type RemadeDraw = (
    Entity,
    &'static EmitterDraw,
    &'static EmitterDrawOf,
    &'static ParticleBuffer,
    Option<&'static DrawSlot>,
    Option<&'static crate::shadow::ShadowBuffer>,
);

/// SFX-079: a draw whose emitter's appearance changed gets its material made again (same
/// buffer, so its particles stay); SFX-211: with a shadow buffer made or dropped as its emitter's
/// `self_shadow` now wants; SFX-351: one that starts shadowing itself leaves the shared buffer
/// for one of its own, which it keeps.
fn remake_materials(
    draws: Query<RemadeDraw, With<RemakeMaterial>>,
    states: Query<&EffectState>,
    mut attach: Attach,
    mut commands: Commands,
) {
    let Attach {
        registry, buffers, ..
    } = &mut attach;
    for (entity, draw, of, buffer, slot, shadow) in &draws {
        commands.entity(entity).remove::<RemakeMaterial>();
        let Ok(state) = states.get(of.0) else {
            continue;
        };
        let def = state.0.running().clone();
        let Some(emitter) = def.emitters.get(draw.emitter) else {
            continue;
        };
        let mut buffer = buffer.clone();
        if shadowed(emitter) && buffer.slot != 0 {
            let count = draw.capacity.max(1).next_power_of_two();
            let layout = ParticleParams::new(emitter.custom.len(), emitter.appearance.facing);
            buffer.buffer = buffers.add(compat::particle_buffer(count, layout.stride as usize));
            buffer.slot = 0;
            commands.entity(entity).insert(buffer.clone());
        }
        let shadow = match (shadowed(emitter), shadow) {
            (true, Some(s)) => Some(s.clone()),
            (true, None) => {
                let count = draw.capacity.max(1).next_power_of_two();
                let s = crate::shadow::ShadowBuffer::make(count, buffers);
                commands.entity(entity).insert(s.clone());
                Some(s)
            }
            (false, Some(_)) => {
                commands
                    .entity(entity)
                    .remove::<crate::shadow::ShadowBuffer>();
                None
            }
            (false, None) => None,
        };
        let base = base_of(
            emitter,
            draw.emitter,
            slot.map_or(0, |s| s.0),
            &buffer,
            shadow.as_ref(),
        );
        make_material(&mut commands, registry, entity, &draw.effect, emitter, base);
    }
}

/// What goes into the shared buffer this frame (SFX-351): gathered by [`gather_batches`],
/// written by [`write_batches`].
#[derive(Resource, Default)]
pub(crate) struct UploadPlan {
    merged: MergedPlan,
    alone: Vec<AloneBlock>,
}

/// One draw's own block.
struct AloneBlock {
    slot: u32,
    effect: Entity,
    emitter: usize,
    /// Back to front, when its emitter sorts; else as its batch has them.
    sorted: Option<Box<RenderBatch>>,
    plane: [f32; 3],
}

/// Slots the buffer has room for beyond those taken: a draw made while the frame is written.
const SPARE_SLOTS: u32 = 1024;

/// SFX-019, SFX-351: which batches of the draws simulated on the CPU go into the shared buffer
/// this frame, back to front for the sort camera when the emitter sorts (SFX-186, SFX-187), the
/// draws of one look together (SFX-352), and the buffer made large enough for them; an own
/// buffer gets its draw's batch (SFX-151: not a GPU draw's). SFX-284: not a sleeping draw's
/// (hidden, SFX-283; nor any of an asleep effect's).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn gather_batches(
    effects: Query<
        (&EffectState, Option<&GlobalTransform>),
        (Without<EffectAsleep>, Without<MergedGroup>),
    >,
    mut draws: Query<
        (
            &EmitterDraw,
            &EmitterDrawOf,
            &ParticleBuffer,
            &mut crate::sorting::DrawSorted,
            &Visibility,
        ),
        (Without<GpuDraw>, Without<MergedGroup>),
    >,
    mut merging: Merging,
    mut plan: ResMut<UploadPlan>,
    view: Res<crate::sorting::ParticleSortView>,
    device: Option<Res<compat::RenderDevice>>,
    mut shared: ResMut<SharedParticles>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let UploadPlan { merged, alone } = &mut *plan;
    merged.clear();
    alone.clear();
    let most = compat::most_bound_vec4s(device.as_deref());
    merging.gather(merged, &mut shared, &mut buffers, &view, most);
    let mut vec4s = merged.vec4s();
    for (draw, of, buffer, mut drawn_sorted, visibility) in &mut draws {
        if *visibility == Visibility::Hidden {
            continue;
        }
        let Ok((state, transform)) = effects.get(of.0) else {
            continue;
        };
        let rotation = transform.map_or(Quat::IDENTITY, |t| t.rotation());
        let Some(batch) = state.0.batches().get(draw.emitter) else {
            continue;
        };
        let emitter = state.0.running().emitters.get(draw.emitter);
        // SFX-186, SFX-187: the particles back to front for the sort camera.
        let sorted = match (view.0, emitter) {
            (Some(v), Some(e)) if simple_effects::sort::wants(&e.appearance) => {
                Some(Box::new(simple_effects::sort::sorted(batch, v)))
            }
            _ => None,
        };
        drawn_sorted.set_if_neq(crate::sorting::DrawSorted(sorted.is_some()));
        // SFX-142: an axis facing's plane normal in the world, in the header.
        let plane = emitter
            .and_then(|e| {
                simple_effects::facing_normal(
                    e.appearance.facing,
                    simple_effects::glam::Quat::from_array(rotation.to_array()),
                )
            })
            .map_or([0.0; 3], |n| n.to_array());
        if buffer.slot == 0 {
            if let Some(mut target) = buffers.get_mut(&buffer.buffer) {
                let batch = sorted.as_deref().unwrap_or(batch);
                compat::write_particles(&mut target, batch, buffer.size, plane);
            }
            continue;
        }
        vec4s += 1 + batch.data.len() / 4;
        alone.push(AloneBlock {
            slot: buffer.slot,
            effect: of.0,
            emitter: draw.emitter,
            sorted,
            plane,
        });
    }
    let Some(id) = shared.buffer.as_ref().map(Handle::id) else {
        return;
    };
    let table = simple_effects::table_vec4s(shared.slots.highest() + SPARE_SLOTS);
    let size = simple_effects::shared_vec4s(shared.size, (table + vec4s) as u64, most);
    if size != shared.size
        && let Some(mut target) = buffers.get_mut(id)
    {
        shared.size = size;
        *target = compat::shared_buffer(size);
    }
}

/// SFX-351: the frame's plan written into the memory the render world takes. A frame without a
/// draw awake leaves the shared buffer alone.
pub(crate) fn write_batches(
    effects: Query<&EffectState>,
    plan: Res<UploadPlan>,
    mut shared: ResMut<SharedParticles>,
    mut upload: ResMut<SharedUpload>,
    mut recording: crate::records::Recording,
) {
    plan.merged.write_records(&mut recording, &effects);
    let Some(id) = shared.buffer.as_ref().map(Handle::id) else {
        return;
    };
    // A slot's new draw never reads what its last owner left (a warming one, drawn while empty).
    if plan.merged.is_empty() && plan.alone.is_empty() && !shared.stale {
        return;
    }
    shared.stale = false;
    let mut frame = SharedBatches::reuse(shared.slots.highest(), shared.size, upload.take());
    let mut all = plan.merged.write(&mut frame, &effects);
    for block in &plan.alone {
        let Some(batch) = block.sorted.as_deref().or_else(|| {
            let state = effects.get(block.effect).ok()?;
            state.0.batches().get(block.emitter)
        }) else {
            continue;
        };
        all &= frame.push(block.slot, batch, block.plane);
    }
    if !all && !shared.warned {
        shared.warned = true;
        warn!(
            "bevy_simple_effects: more particles than one storage buffer of this device holds \
             ({} vec4s): some effects are not drawn",
            shared.size
        );
    }
    let (memory, floats) = frame.into_memory();
    upload.fill(memory, floats, id);
}

/// SFX-154: each draw's mesh has the quads its particles need this frame: a CPU draw's batch
/// count, a GPU draw's highest slot (SFX-151; a GPU draw without a frame keeps its mesh).
#[allow(clippy::type_complexity)]
pub(crate) fn fit_meshes(
    effects: Query<&EffectState, Without<EffectAsleep>>,
    mut draws: Query<(
        Entity,
        &EmitterDraw,
        &EmitterDrawOf,
        &mut DrawnQuads,
        Option<&mut Mesh3d>,
        Option<&MeshSource>,
        Has<GpuDraw>,
    )>,
    mut quads: ResMut<QuadMeshes>,
    mut particle_meshes: ResMut<ParticleMeshes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut changed: MessageReader<AssetEvent<Mesh>>,
    mut commands: Commands,
) {
    // SFX-195: a source mesh that changed is copied anew; one removed or unused is forgotten.
    for event in changed.read() {
        if let AssetEvent::Modified { id }
        | AssetEvent::Removed { id }
        | AssetEvent::Unused { id } = event
        {
            particle_meshes.forget(*id);
        }
    }
    for (entity, draw, of, mut drawn, mesh, source, on_gpu) in &mut draws {
        let Ok(state) = effects.get(of.0) else {
            continue;
        };
        let want = if on_gpu {
            state.0.gpu_frame(draw.emitter).map(|f| f.step.count)
        } else {
            state.0.batches().get(draw.emitter).map(|b| b.count)
        };
        let Some(want) = want else {
            continue;
        };
        let q = simple_effects::drawn_quads(drawn.0, want, draw.capacity);
        // SFX-195: a mesh draw's copies, once its source is loaded (and anew when it
        // changed).
        if let Some(source) = source {
            drawn.0 = q;
            let Some(copies) = particle_meshes.copies(&source.0, q, &mut meshes) else {
                continue;
            };
            match mesh {
                Some(mut m) => {
                    if m.0 != copies {
                        m.0 = copies;
                    }
                }
                None => {
                    commands.entity(entity).insert(Mesh3d(copies));
                }
            }
            continue;
        }
        if q != drawn.0 {
            drawn.0 = q;
            if let Some(mut mesh) = mesh {
                mesh.0 = quads.get(q, &mut meshes);
            }
        }
    }
}

/// SFX-155: each draw sits at its effect's place (the particles are in world space and the
/// shader ignores the draw's transform; only the transparent sort reads it), so effects sort by
/// their distance, not all at the world's origin. Runs after transform propagation and sets the
/// draw's global transform too, so this frame's extraction sorts it there.
#[allow(clippy::type_complexity)]
pub(crate) fn place_draws(
    effects: Query<Option<&GlobalTransform>, (Without<EmitterDraw>, Without<EffectAsleep>)>,
    mut draws: Query<(&EmitterDrawOf, &mut Transform, &mut GlobalTransform), With<EmitterDraw>>,
) {
    draws
        .par_iter_mut()
        .for_each(|(of, mut transform, mut global)| {
            let Ok(at) = effects.get(of.0) else {
                return;
            };
            let place = at.map_or(Vec3::ZERO, GlobalTransform::translation);
            transform.set_if_neq(Transform::from_translation(place));
            global.set_if_neq(GlobalTransform::from(Transform::from_translation(place)));
        });
}

/// SFX-179: each draw carries its emitter's resolution divisor (SFX-177) into the render world;
/// SFX-284: only one above 1 (none reads as 1); kept current while the draw sleeps (an editor
/// shows it, and the pass reads it only for draws a view sees).
#[allow(clippy::type_complexity)]
pub(crate) fn resolve_resolutions(
    effects: Query<&EffectState>,
    draws: Query<(
        Entity,
        &EmitterDraw,
        &EmitterDrawOf,
        Option<&crate::compat::low_res::DrawResolution>,
    )>,
    commands: ParallelCommands,
) {
    draws.par_iter().for_each(|(entity, draw, of, now)| {
        let Ok(state) = effects.get(of.0) else {
            return;
        };
        // SFX-195: mesh particles at full size. (SFX-243: a distortion draw carries its
        // divisor too, but the distortion pass takes it before the low-resolution pass
        // looks at the phase, and draws it at full size.)
        let want = state
            .0
            .running()
            .emitters
            .get(draw.emitter)
            .filter(|e| e.appearance.mesh.is_none())
            .map_or(1, |e| e.appearance.resolution.divisor());
        match now.map(|r| r.0) {
            Some(n) if n == want => {}
            None if want <= 1 => {}
            Some(_) if want <= 1 => commands.command_scope(|mut c| {
                c.entity(entity)
                    .remove::<crate::compat::low_res::DrawResolution>();
            }),
            _ => commands.command_scope(|mut c| {
                c.entity(entity)
                    .insert(crate::compat::low_res::DrawResolution(want));
            }),
        }
    });
}

//! Drawing the effects (spec `simple_effects.md` SFX-019): each draw entity gets its quad
//! mesh, storage buffer and material when it is spawned, and its buffer the batch every frame.

use crate::compat::{
    self, MaterialPlugin, Mesh3d, NoFrustumCulling, NotShadowCaster, NotShadowReceiver,
    ShaderBuffer,
};
use crate::gpu::{EffectsGpu, GpuDraw};
use crate::material::{ParticleBase, ParticleParams};
use crate::mesh_particles::{MeshParams, MeshParticleMaterial, MeshSource, ParticleMeshes};
use crate::{
    DrawSlot, EffectAsleep, EffectRegistry, EffectState, EmitterDraw, EmitterDrawOf, EmitterDraws,
    RemakeMaterial, SimpleEffectsSystems,
};
use bevy::prelude::*;
use simple_effects::EmitterDef;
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
    app.add_plugins(MaterialPlugin::<ParticleBase>::default())
        .add_plugins(MaterialPlugin::<MeshParticleMaterial>::default())
        .add_plugins(MaterialPlugin::<crate::mesh_particles::ShadeMeshMaterial>::default())
        .register_type::<MeshSource>()
        .init_resource::<QuadMeshes>()
        .init_resource::<ParticleMeshes>()
        .add_observer(attach_draw)
        .add_systems(
            PostUpdate,
            (
                remake_materials,
                upload_batches,
                fit_meshes,
                place_draws,
                resolve_resolutions,
            )
                .chain()
                .after(crate::sorting::pick_sort_view)
                .after(crate::sleep_effects)
                .before(crate::culling::bound_draws)
                .in_set(SimpleEffectsSystems::Upload),
        );
}

/// The quads a draw's mesh has now (SFX-154): its live particles' power of two, kept while it
/// still fits with a margin ([`simple_effects::drawn_quads`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, PartialEq)]
pub struct DrawnQuads(pub u32);

/// A draw's storage buffer and its fixed size in bytes.
#[derive(Component, Debug, Clone)]
pub struct ParticleBuffer {
    pub buffer: Handle<ShaderBuffer>,
    pub size: u64,
}

/// One quad mesh per quad count (a power of two), shared by the draws of that many quads.
#[derive(Resource, Default)]
pub(crate) struct QuadMeshes(BTreeMap<u32, Handle<Mesh>>);

impl QuadMeshes {
    fn get(&mut self, quads: u32, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        self.0
            .entry(quads)
            .or_insert_with(|| meshes.add(compat::quad_mesh(quads)))
            .clone()
    }
}

/// The base material of `emitter`'s draw (emitter `index` of its effect, the effect in sort
/// `slot`) over its storage buffer: the layout's stride, the facing, the blending and the draw
/// order (SFX-127, SFX-155).
fn base_of(
    emitter: &EmitterDef,
    index: usize,
    slot: u32,
    buffer: Handle<ShaderBuffer>,
    shadow: Option<&crate::shadow::ShadowBuffer>,
) -> ParticleBase {
    let mut params = ParticleParams::new(emitter.custom.len(), emitter.appearance.facing);
    params.soft = emitter.appearance.soft;
    params.lit = emitter.appearance.lit;
    params.rounded = emitter.appearance.rounded;
    params.screen_size = u32::from(emitter.appearance.screen_size);
    params.near_start = emitter.appearance.near_fade.start;
    params.near_length = emitter.appearance.near_fade.length;
    let params = params
        .with_velocity_axis(emitter.appearance.velocity_axis)
        .with_ribbon_uv(emitter.appearance.ribbon_uv);
    let mut base = ParticleBase::new(buffer, params)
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
fn make_material(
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

#[allow(clippy::too_many_arguments)]
fn attach_draw(
    add: On<Add<EmitterDraw>>,
    draws: Query<(&EmitterDraw, &EmitterDrawOf, Option<&DrawSlot>)>,
    states: Query<&EffectState>,
    registry: Res<EffectRegistry>,
    mut quads: ResMut<QuadMeshes>,
    mut particle_meshes: ResMut<ParticleMeshes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    server: Option<Res<AssetServer>>,
    gpu: Res<EffectsGpu>,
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
    let on_gpu = gpu.0 && simple_effects::gpu::effective(&def, draw.emitter);
    let buffer = buffers.add(if on_gpu {
        compat::gpu_particle_buffer(count, stride as usize)
    } else {
        compat::particle_buffer(count, stride as usize)
    });
    // SFX-195: a mesh emitter's copies of its source mesh (once loaded, `fit_meshes`).
    match &emitter.appearance.mesh {
        Some(m) => {
            if let Some(source) = particle_meshes.source(m, &mut meshes, server.as_deref()) {
                if let Some(copies) = particle_meshes.copies(&source, drawn, &mut meshes) {
                    commands.entity(entity).insert(Mesh3d(copies));
                }
                commands.entity(entity).insert(MeshSource(source));
            }
        }
        None => {
            commands
                .entity(entity)
                .insert(Mesh3d(quads.get(drawn, &mut meshes)));
        }
    }
    commands.entity(entity).insert((
        DrawnQuads(drawn),
        ParticleBuffer {
            buffer: buffer.clone(),
            size,
        },
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    if on_gpu {
        commands.entity(entity).insert(GpuDraw);
    }
    // SFX-211: a self-shadowing quad emitter's shadow buffer, one slot per particle slot.
    let shadow = (emitter.appearance.self_shadow.is_some() && emitter.appearance.mesh.is_none())
        .then(|| crate::shadow::ShadowBuffer::make(count, &mut buffers));
    if let Some(shadow) = &shadow {
        commands.entity(entity).insert(shadow.clone());
    }
    let base = base_of(
        emitter,
        draw.emitter,
        slot.map_or(0, |s| s.0),
        buffer.clone(),
        shadow.as_ref(),
    );
    make_material(
        &mut commands,
        &registry,
        entity,
        &draw.effect,
        emitter,
        base,
    );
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
/// `self_shadow` now wants.
fn remake_materials(
    draws: Query<RemadeDraw, With<RemakeMaterial>>,
    states: Query<&EffectState>,
    registry: Res<EffectRegistry>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut commands: Commands,
) {
    for (entity, draw, of, buffer, slot, shadow) in &draws {
        commands.entity(entity).remove::<RemakeMaterial>();
        let Ok(state) = states.get(of.0) else {
            continue;
        };
        let def = state.0.running().clone();
        let Some(emitter) = def.emitters.get(draw.emitter) else {
            continue;
        };
        let wants = emitter.appearance.self_shadow.is_some() && emitter.appearance.mesh.is_none();
        let shadow = match (wants, shadow) {
            (true, Some(s)) => Some(s.clone()),
            (true, None) => {
                let count = draw.capacity.max(1).next_power_of_two();
                let s = crate::shadow::ShadowBuffer::make(count, &mut buffers);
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
            buffer.buffer.clone(),
            shadow.as_ref(),
        );
        make_material(
            &mut commands,
            &registry,
            entity,
            &draw.effect,
            emitter,
            base,
        );
    }
}

/// SFX-019: each draw's buffer gets its emitter's batch (SFX-151: not a GPU draw's), back to
/// front for the sort camera when its emitter sorts (SFX-186, SFX-187). SFX-284: not a sleeping
/// draw's (hidden, SFX-283; nor any of an asleep effect's): its buffer is left alone, so Bevy
/// neither re-extracts nor rewrites it, until the frame it wakes.
pub(crate) fn upload_batches(
    effects: Query<(&EffectState, &EmitterDraws, Option<&GlobalTransform>), Without<EffectAsleep>>,
    mut draws: Query<
        (
            &EmitterDraw,
            &ParticleBuffer,
            &mut crate::sorting::DrawSorted,
            &Visibility,
        ),
        Without<GpuDraw>,
    >,
    view: Res<crate::sorting::ParticleSortView>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    for (state, list, transform) in &effects {
        let rotation = transform.map_or(Quat::IDENTITY, |t| t.rotation());
        for draw in list.iter() {
            let Ok((draw, buffer, mut drawn_sorted, visibility)) = draws.get_mut(draw) else {
                continue;
            };
            if *visibility == Visibility::Hidden {
                continue;
            }
            let Some(batch) = state.0.batches().get(draw.emitter) else {
                continue;
            };
            let emitter = state.0.running().emitters.get(draw.emitter);
            // SFX-186, SFX-187: the particles back to front for the sort camera.
            let sorted = match (view.0, emitter) {
                (Some(v), Some(e)) if simple_effects::sort::wants(&e.appearance) => {
                    Some(simple_effects::sort::sorted(batch, v))
                }
                _ => None,
            };
            let batch = sorted.as_ref().unwrap_or(batch);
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
            if let Some(mut target) = buffers.get_mut(&buffer.buffer) {
                compat::write_particles(&mut target, batch, buffer.size, plane);
            }
        }
    }
}

/// SFX-154: each draw's mesh has the quads its particles need this frame: a CPU draw's batch
/// count, a GPU draw's highest slot (SFX-151; a GPU draw without a frame keeps its mesh).
#[allow(clippy::type_complexity)]
pub(crate) fn fit_meshes(
    effects: Query<(&EffectState, &EmitterDraws), Without<EffectAsleep>>,
    mut draws: Query<(
        &EmitterDraw,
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
    for (state, list) in &effects {
        for entity in list.iter() {
            let Ok((draw, mut drawn, mesh, source, on_gpu)) = draws.get_mut(entity) else {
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
}

/// SFX-155: each draw sits at its effect's place (the particles are in world space and the
/// shader ignores the draw's transform; only the transparent sort reads it), so effects sort by
/// their distance, not all at the world's origin. Runs after transform propagation and sets the
/// draw's global transform too, so this frame's extraction sorts it there.
#[allow(clippy::type_complexity)]
pub(crate) fn place_draws(
    effects: Query<
        (&EmitterDraws, Option<&GlobalTransform>),
        (Without<EmitterDraw>, Without<EffectAsleep>),
    >,
    mut draws: Query<(&mut Transform, &mut GlobalTransform), With<EmitterDraw>>,
) {
    for (list, at) in &effects {
        let place = at.map_or(Vec3::ZERO, GlobalTransform::translation);
        for entity in list.iter() {
            let Ok((mut transform, mut global)) = draws.get_mut(entity) else {
                continue;
            };
            let want = Transform::from_translation(place);
            if *transform != want {
                *transform = want;
            }
            let want = GlobalTransform::from(want);
            if *global != want {
                *global = want;
            }
        }
    }
}

/// SFX-179: each draw carries its emitter's resolution divisor (SFX-177) into the render world;
/// SFX-284: only one above 1 (none reads as 1); kept current while the draw sleeps (an editor
/// shows it, and the pass reads it only for draws a view sees).
pub(crate) fn resolve_resolutions(
    effects: Query<(&EffectState, &EmitterDraws)>,
    draws: Query<(
        &EmitterDraw,
        Option<&crate::compat::low_res::DrawResolution>,
    )>,
    mut commands: Commands,
) {
    for (state, list) in &effects {
        let def = state.0.running();
        for entity in list.iter() {
            let Ok((draw, now)) = draws.get(entity) else {
                continue;
            };
            // SFX-195: mesh particles at full size. (SFX-243: a distortion draw carries its
            // divisor too, but the distortion pass takes it before the low-resolution pass
            // looks at the phase, and draws it at full size.)
            let want = def
                .emitters
                .get(draw.emitter)
                .filter(|e| e.appearance.mesh.is_none())
                .map_or(1, |e| e.appearance.resolution.divisor());
            match now.map(|r| r.0) {
                Some(n) if n == want => {}
                Some(_) if want <= 1 => {
                    commands
                        .entity(entity)
                        .remove::<crate::compat::low_res::DrawResolution>();
                }
                None if want <= 1 => {}
                _ => {
                    commands
                        .entity(entity)
                        .insert(crate::compat::low_res::DrawResolution(want));
                }
            }
        }
    }
}

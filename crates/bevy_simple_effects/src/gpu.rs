//! Simulation on the GPU, the main world's side (spec `docs/spec.md` SFX-151): which instances
//! get a backend, which draws the compute pass fills, and the frames it runs each frame. The
//! core decides what is born and keeps count (`simple_effects::gpu`); the pass itself is
//! [`crate::compat::simulate`] and `simulate.wesl`.

pub use crate::compat::simulate::SimReady as GpuSimulationReady;
use crate::compat::simulate::{SimFrame, SimFrames, StepUniform};
use crate::render::ParticleBuffer;
use crate::{
    EffectInputs, EffectState, EmitterDraw, EmitterDraws, ParticleEffect, SimpleEffectsSystems,
};
use bevy::prelude::*;

/// Whether instances get a GPU backend (SFX-151): the app renders, its device runs compute
/// shaders and [`crate::SimpleEffectsPlugin::gpu_simulation`] is on. Off: every emitter is
/// simulated on the CPU, whatever its `simulation`.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Resource, Debug, PartialEq)]
pub struct EffectsGpu(pub bool);

/// A draw whose particles the compute pass simulates (SFX-151): its buffer is never written by
/// the CPU.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct GpuDraw;

/// The backend as the plugin is built: on when wanted in a rendering app (checked against the
/// device in [`finish`]).
pub(crate) fn build(app: &mut App, wanted: bool) {
    app.register_type::<EffectsGpu>().register_type::<GpuDraw>();
    let on = wanted && app.get_sub_app(bevy::render::RenderApp).is_some();
    app.insert_resource(EffectsGpu(on));
    if !on {
        return;
    }
    bevy::asset::embedded_asset!(app, "simulate.wesl");
    let shader: Handle<Shader> = bevy::asset::load_embedded_asset!(app, "simulate.wesl");
    // SFX-188: the sort of GPU emitters.
    bevy::asset::embedded_asset!(app, "sort.wesl");
    let sort: Handle<Shader> = bevy::asset::load_embedded_asset!(app, "sort.wesl");
    crate::compat::simulate::build(app, shader, sort);
    app.add_systems(
        PostUpdate,
        gather_frames
            .in_set(SimpleEffectsSystems::Upload)
            .after(crate::sorting::pick_sort_view)
            // SFX-283: a seek's zero step hands its particles over before the draws sleep.
            .before(crate::sleep_effects)
            .before(crate::render::upload_batches)
            .before(crate::render::fit_meshes),
    );
}

/// Once the renderer is there: no backend on a device without compute shaders.
pub(crate) fn finish(app: &mut App) {
    if app.world().resource::<EffectsGpu>().0 && !crate::compat::simulate::supported(app) {
        warn!(
            "bevy_simple_effects: no compute shaders on this device, GPU emitters are simulated \
             on the CPU"
        );
        app.insert_resource(EffectsGpu(false));
    }
}

/// An effect built with another backend than the app has now (the device turned out to have no
/// compute shaders after effects were placed) is built anew: whenever [`EffectsGpu`] is not
/// what this system last saw.
pub(crate) fn sync_backend(
    gpu: Res<EffectsGpu>,
    mut last: Local<Option<bool>>,
    effects: Query<(Entity, &ParticleEffect, &EffectState)>,
    mut commands: Commands,
) {
    if *last == Some(gpu.0) {
        return;
    }
    *last = Some(gpu.0);
    for (entity, effect, state) in &effects {
        if state.0.gpu() != gpu.0 {
            commands.entity(entity).insert(effect.clone());
        }
    }
}

/// SFX-151: the frame's frames of every GPU draw, for the render world; SFX-188: with the sort
/// view when the draw's emitter sorts; SFX-286: an idle one (it visits no slot, spawns nothing,
/// resets nothing) handed over as idle, so its buffers stay and nothing runs.
fn gather_frames(
    mut effects: Query<
        (
            &mut EffectState,
            &EmitterDraws,
            &EffectInputs,
            &GlobalTransform,
        ),
        Without<crate::EffectIdle>,
    >,
    mut draws: Query<
        (
            &EmitterDraw,
            &ParticleBuffer,
            &mut crate::sorting::DrawSorted,
        ),
        With<GpuDraw>,
    >,
    view: Res<crate::sorting::ParticleSortView>,
    gpu: Res<EffectsGpu>,
    mut frames: ResMut<SimFrames>,
) {
    frames.0.clear();
    if !gpu.0 {
        return;
    }
    for (mut state, list, inputs, transform) in &mut effects {
        // SFX-148: an instance put here since the update (a seek) hands its particles over now,
        // in a zero step.
        if list
            .iter()
            .filter_map(|d| draws.get(d).ok())
            .any(|(draw, _, _)| {
                state.0.gpu_frame(draw.emitter).is_none()
                    && (!state.0.gpu() || state.0.on_gpu(draw.emitter))
            })
        {
            state.0.set_gpu(true);
            state.0.update(0.0, &inputs.to_core(), transform.affine());
        }
        for entity in list.iter() {
            let Ok((draw, buffer, mut sorted)) = draws.get_mut(entity) else {
                continue;
            };
            let Some(frame) = state.0.gpu_frame(draw.emitter) else {
                continue;
            };
            if frame.step.slots == 0 && frame.spawns.is_empty() && !frame.reset {
                frames.0.push(SimFrame::idle(
                    buffer.buffer.id(),
                    draw.capacity,
                    frame.tables.clone(),
                ));
                continue;
            }
            let sort = view.0.filter(|_| {
                state
                    .0
                    .running()
                    .emitters
                    .get(draw.emitter)
                    .is_some_and(|e| simple_effects::sort::wants(&e.appearance))
            });
            sorted.set_if_neq(crate::sorting::DrawSorted(sort.is_some()));
            frames.0.push(SimFrame {
                buffer: buffer.buffer.id(),
                capacity: draw.capacity,
                step: StepUniform::new(frame.step),
                spawns: frame.spawns.iter().flat_map(|s| s.floats()).collect(),
                tables: frame.tables.clone(),
                sort,
                idle: false,
            });
        }
    }
}

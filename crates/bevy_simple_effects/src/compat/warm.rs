//! A warming draw's pipelines, read in the render world (spec docs/spec.md SFX-291): during
//! Bevy's extraction, so what the last rendered frame left, the way Bevy's loading screen example
//! reads its `PipelineCache`.

use crate::compat::self_shadow::ShadowPipeline;
use crate::compat::simulate::SimPipeline;
use crate::gpu::GpuDraw;
use crate::shadow::ShadowBuffer;
use crate::warm::DrawWarmUp;
use bevy::ecs::query::QueryState;
use bevy::pbr::{SpecializedMaterialPipelineCache, SpecializedPrepassMaterialPipelineCache};
use bevy::prelude::*;
use bevy::render::render_resource::{CachedPipelineState, CachedRenderPipelineId, PipelineCache};
use bevy::render::sync_world::MainEntity;
use bevy::render::{ExtractSchedule, MainWorld, RenderApp};

/// What the report reads and writes of a main-world draw.
type WarmingDraw = (
    Entity,
    &'static mut DrawWarmUp,
    Has<GpuDraw>,
    Has<ShadowBuffer>,
);

/// Adds the report to the render app (none without one).
pub(crate) fn build(app: &mut App) {
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(ExtractSchedule, report_warm_draws);
    }
}

/// Whether the pipeline `id` is compiled.
fn compiled(cache: &PipelineCache, id: CachedRenderPipelineId) -> bool {
    matches!(
        cache.get_render_pipeline_state(id),
        CachedPipelineState::Ok(_)
    )
}

/// SFX-291: each warming draw that is not yet ready is marked ready when at least one view has a
/// material pipeline for it, every view's material and prepass pipeline for it is compiled, and
/// (simulated on the GPU, self-shadowing) the compute passes it needs are. A settling draw (its
/// material made again in the frame being extracted) is skipped once: the caches still hold what
/// its old material specialized, which Bevy drops while rendering this frame.
#[allow(clippy::too_many_arguments)]
fn report_warm_draws(
    mut main: ResMut<MainWorld>,
    cache: Res<PipelineCache>,
    materials: Option<Res<SpecializedMaterialPipelineCache>>,
    prepass: Option<Res<SpecializedPrepassMaterialPipelineCache>>,
    sim: Option<Res<SimPipeline>>,
    shadow: Option<Res<ShadowPipeline>>,
    mut query: Local<Option<QueryState<WarmingDraw>>>,
) {
    let query = query.get_or_insert_with(|| QueryState::new(&mut main));
    let sim_ok = sim.is_some_and(|p| p.compiled(&cache));
    // A self-shadowing draw waits for the pass only where it runs (SFX-211: not without compute
    // shaders, nor switched off).
    let shadows_on = main
        .get_resource::<crate::shadow::EffectShadows>()
        .is_some_and(|s| s.0);
    let shadow_ok = !shadows_on || shadow.is_some_and(|p| p.compiled(&cache));
    for (entity, mut warm, on_gpu, shadowed) in query.iter_mut(&mut main) {
        if warm.ready {
            continue;
        }
        if warm.settling {
            warm.settling = false;
            continue;
        }
        let key = MainEntity::from(entity);
        let mut seen = false;
        let mut ok = true;
        for view in materials.iter().flat_map(|m| m.values()) {
            if let Some(id) = view.get(&key) {
                seen = true;
                ok &= compiled(&cache, *id);
            }
        }
        for view in prepass.iter().flat_map(|p| p.values()) {
            if let Some((_, id, _)) = view.get(&key) {
                ok &= compiled(&cache, *id);
            }
        }
        if seen && ok && (!on_gpu || sim_ok) && (!shadowed || shadow_ok) {
            warm.ready = true;
        }
    }
}

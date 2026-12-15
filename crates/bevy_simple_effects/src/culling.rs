//! Culling by bounds (spec docs/spec.md SFX-176): each draw gets its emitter's box (SFX-174,
//! SFX-175) as its `Aabb`, so Bevy's frustum culling skips the draws out of view.

use crate::compat::{Aabb, NoFrustumCulling};
use crate::{
    EffectAsleep, EffectState, EffectWarmUp, EmitterDraw, EmitterDraws, SimpleEffectsSystems,
};
use bevy::prelude::*;

pub(crate) fn build(app: &mut App) {
    app.add_systems(
        PostUpdate,
        bound_draws
            .in_set(SimpleEffectsSystems::Upload)
            .after(crate::sleep_effects),
    );
}

/// What [`bound_draws`] reads and writes of a draw.
type BoundDraw = (
    &'static EmitterDraw,
    Option<&'static GlobalTransform>,
    Option<&'static mut Aabb>,
    Has<NoFrustumCulling>,
);

/// SFX-176: a draw's `Aabb` is its batch's box relative to its place; an empty batch an empty
/// box at its place (the draw sleeps, SFX-283); an unbounded batch `NoFrustumCulling` instead.
/// An asleep effect's draws keep their boxes. SFX-290: a warming effect's draws are not culled
/// (every camera that sees their layers compiles their pipelines, wherever they stand).
pub(crate) fn bound_draws(
    effects: Query<(&EffectState, &EmitterDraws, Has<EffectWarmUp>), Without<EffectAsleep>>,
    mut draws: Query<BoundDraw>,
    mut commands: Commands,
) {
    for (state, list, warming) in &effects {
        for entity in list.iter() {
            let Ok((draw, at, aabb, unculled)) = draws.get_mut(entity) else {
                continue;
            };
            if warming {
                if !unculled {
                    commands.entity(entity).insert(NoFrustumCulling);
                }
                continue;
            }
            let Some(batch) = state.0.batches().get(draw.emitter) else {
                continue;
            };
            if batch.unbounded {
                if !unculled {
                    commands.entity(entity).insert(NoFrustumCulling);
                }
                continue;
            }
            let place = at.map_or(Vec3::ZERO, GlobalTransform::translation);
            let want = match batch.bounds {
                Some((lo, hi)) => Aabb::from_min_max(
                    Vec3::from_array(lo.to_array()) - place,
                    Vec3::from_array(hi.to_array()) - place,
                ),
                None => Aabb::from_min_max(Vec3::ZERO, Vec3::ZERO),
            };
            match aabb {
                Some(mut aabb) => {
                    if *aabb != want {
                        *aabb = want;
                    }
                }
                None => {
                    commands.entity(entity).insert(want);
                }
            }
            if unculled {
                commands.entity(entity).remove::<NoFrustumCulling>();
            }
        }
    }
}

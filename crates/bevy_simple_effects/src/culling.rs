//! Culling by bounds (spec docs/spec.md SFX-176): each draw gets its emitter's box (SFX-174,
//! SFX-175) as its `Aabb`, so Bevy's frustum culling skips the draws out of view.

use crate::compat::{Aabb, NoFrustumCulling};
use crate::{
    EffectAsleep, EffectState, EffectWarmUp, EmitterDraw, EmitterDrawOf, SimpleEffectsSystems,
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
    Entity,
    &'static EmitterDrawOf,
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
    effects: Query<(&EffectState, Has<EffectWarmUp>), Without<EffectAsleep>>,
    mut draws: Query<BoundDraw>,
    commands: ParallelCommands,
) {
    draws
        .par_iter_mut()
        .for_each(|(entity, of, draw, at, aabb, unculled)| {
            let Ok((state, warming)) = effects.get(of.0) else {
                return;
            };
            let batch = state.0.batches().get(draw.emitter);
            if warming || batch.is_some_and(|b| b.unbounded) {
                if !unculled {
                    commands.command_scope(|mut c| {
                        c.entity(entity).insert(NoFrustumCulling);
                    });
                }
                return;
            }
            let Some(batch) = batch else {
                return;
            };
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
                None => commands.command_scope(|mut c| {
                    c.entity(entity).insert(want);
                }),
            }
            if unculled {
                commands.command_scope(|mut c| {
                    c.entity(entity).remove::<NoFrustumCulling>();
                });
            }
        });
}

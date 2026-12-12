//! Effects spawned at particle events (spec docs/spec.md SFX-192): each request of an effect's
//! update (SFX-191) becomes an effect entity that removes itself once finished.

use crate::pool::{EffectIdle, EffectPool, FireEffect, PoolMembers};
use crate::{
    EffectControls, EffectInputs, EffectRegistry, EffectState, EffectStyle, EffectTargets,
    ParticleEffect, PlayedStyle,
};
use bevy::prelude::*;

/// The deepest chain of effects spawned by effects (SFX-192): an effect spawned at depth
/// `MAX_SPAWN_DEPTH` spawns no more.
pub const MAX_SPAWN_DEPTH: u8 = 4;

/// The most spawned effects alive at once (SFX-192): further requests are dropped.
pub const MAX_SPAWNED_EFFECTS: usize = 256;

/// Despawns the effect entity (with its draws and lights) once its instance is finished: past
/// its duration with no particle left (SFX-192). An effect without a duration never finishes.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct DespawnWhenFinished;

/// How many effects spawned this one, one from another (SFX-192); none: 0.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct EffectDepth(pub u8);

/// What a spawning effect hands on: its requests, its depth, its control values and targets,
/// its style (SFX-329).
type Spawner = (
    &'static ParticleEffect,
    &'static EffectState,
    Option<&'static EffectDepth>,
    Option<&'static EffectControls>,
    Option<&'static EffectTargets>,
    Option<&'static PlayedStyle>,
);

/// SFX-192: each effect's requests of this update as effect entities; SFX-237: each with its
/// spawner's control values (by name, for the controls its own definition has) and targets;
/// SFX-296: fired from a pool that plays the version asked for when there is one; SFX-293: not
/// an idle effect's.
pub(crate) fn spawn_requested_effects(
    effects: Query<Spawner, Without<EffectIdle>>,
    spawned: Query<&EffectDepth>,
    pools: Query<(Entity, &EffectPool, Option<&PoolMembers>)>,
    played_by: Query<&PlayedStyle>,
    registry: Res<EffectRegistry>,
    app_style: Res<EffectStyle>,
    mut commands: Commands,
) {
    let mut alive = spawned.iter().filter(|d| d.0 > 0).count();
    for (effect, state, depth, controls, targets, played) in &effects {
        // SFX-329: the spawned effects ask for their families' versions in the spawner's style.
        let style = crate::style_of(effect, played, &app_style);
        let requests = state.0.effect_spawns();
        if requests.is_empty() {
            continue;
        }
        let depth = depth.map_or(0, |d| d.0).saturating_add(1);
        if depth > MAX_SPAWN_DEPTH {
            continue;
        }
        for r in requests {
            // Only effects that finish (and so are removed), and no more than the cap.
            if alive >= MAX_SPAWNED_EFFECTS
                || registry
                    .resolve(&r.effect, style)
                    .is_none_or(|def| def.duration.is_none())
            {
                continue;
            }
            alive += 1;
            let p = r.position;
            // SFX-296: a pool that plays the version the request asks for (SFX-329).
            let wanted = registry.resolve(&r.effect, style).map(|d| d.name.as_str());
            let pool = pools.iter().find(|(_, pool, members)| {
                if pool.effect.asset.is_some() {
                    return false;
                }
                let member = members.and_then(|m| m.iter().find_map(|m| played_by.get(m).ok()));
                let plays = crate::style_of(&pool.effect, member, &app_style);
                registry
                    .resolve(&pool.effect.name, plays)
                    .map(|d| d.name.as_str())
                    == wanted
            });
            if let Some((pool, _, _)) = pool {
                commands.trigger(FireEffect {
                    entity: pool,
                    transform: Transform::from_xyz(p.x, p.y, p.z),
                    seed: u64::from(r.seed),
                    inputs: EffectInputs::default(),
                    controls: controls.cloned().unwrap_or_default(),
                    targets: targets.copied().unwrap_or_default(),
                    depth,
                });
                continue;
            }
            let at = Transform::from_xyz(p.x, p.y, p.z);
            commands.spawn((
                ParticleEffect::named(r.effect.clone())
                    .with_seed(u64::from(r.seed))
                    .with_style(style),
                at,
                // Spawned after this frame's propagation: its place now, so the GPU hand-over
                // (SFX-148) starts it there, not at the origin.
                GlobalTransform::from(at),
                DespawnWhenFinished,
                EffectDepth(depth),
                controls.cloned().unwrap_or_default(),
                targets.copied().unwrap_or_default(),
            ));
        }
    }
}

/// SFX-192: effects marked [`DespawnWhenFinished`] whose instance has finished.
pub(crate) fn despawn_finished(
    effects: Query<(Entity, &EffectState), With<DespawnWhenFinished>>,
    mut commands: Commands,
) {
    for (entity, state) in &effects {
        if state.0.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

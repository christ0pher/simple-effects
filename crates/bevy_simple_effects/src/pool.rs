//! Pools of effects fired in rapid succession (spec docs/spec.md SFX-292..SFX-296): idle members
//! made (and warmed up) ahead, each fired by restarting it in place, keeping its draws, buffers
//! and materials, and back in the pool when it finishes.

use crate::spawns::EffectDepth;
use crate::warm::EffectWarmUp;
use crate::{
    EffectBakes, EffectControls, EffectInputs, EffectState, EffectTargets, EmitterDraws,
    ParticleEffect, SimpleEffectsSystems, compat, draws_fit,
};
use bevy::prelude::*;

/// What a pool does when it is fired with no idle member (SFX-294).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Debug, Default, PartialEq)]
pub enum PoolFull {
    /// A new member, fired at once (it stays in the pool after).
    #[default]
    Grow,
    /// The running member whose instance is oldest starts again.
    Oldest,
    /// Nothing.
    Skip,
}

/// A pool of `size` idle effects (SFX-292), made when it is inserted (immutable: insert it again
/// to make the members anew), warmed up (SFX-290) and fired with [`FireEffect`].
#[derive(Component, Debug, Clone, PartialEq, Reflect)]
#[component(immutable)]
#[reflect(Component, Debug, PartialEq)]
pub struct EffectPool {
    /// The members' effect (its seed unused: each fire gives one).
    pub effect: ParticleEffect,
    pub size: u32,
    pub when_full: PoolFull,
}

impl EffectPool {
    /// A pool of `size` of the effect `effect`, growing when full.
    pub fn new(effect: ParticleEffect, size: u32) -> Self {
        EffectPool {
            effect,
            size,
            when_full: PoolFull::Grow,
        }
    }

    /// A pool of `size` of the registered effect `name`, growing when full.
    pub fn named(name: impl Into<String>, size: u32) -> Self {
        EffectPool::new(ParticleEffect::named(name), size)
    }

    pub fn when_full(mut self, when_full: PoolFull) -> Self {
        self.when_full = when_full;
        self
    }
}

/// A pool's member (SFX-292): the pool entity it belongs to.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[relationship(relationship_target = PoolMembers)]
#[reflect(Component, Debug, PartialEq)]
pub struct PooledIn(pub Entity);

/// Whether a member was fired since it last became idle (SFX-294): two fires before the
/// commands that wake the first are applied take two members.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Fired(bool);

/// A pool's members, in the order they were made (SFX-292); despawned with the pool.
#[derive(Component, Debug, Default, PartialEq, Eq, Reflect)]
#[relationship_target(relationship = PooledIn, linked_spawn)]
#[reflect(Component, Debug, PartialEq)]
pub struct PoolMembers(Vec<Entity>);

/// An idle effect (SFX-293): not updated, its events and spawns not read again, not shown (its
/// draws and lights sleep; a warming one's draws are still drawn). A pool's member is idle until
/// it is fired and again once it finishes; inserted on a running member it returns it to its
/// pool at once.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct EffectIdle;

/// Fires an effect from the pool `entity` (SFX-294): an idle member restarted in place with the
/// seed and these components, or as the pool's [`PoolFull`] says when none is idle. The member
/// gives the particles of an entity spawned in the same frame as `(the pool's effect with the
/// seed, transform, inputs, controls, targets)`.
#[derive(EntityEvent, Debug, Clone, PartialEq)]
pub struct FireEffect {
    /// The pool.
    pub entity: Entity,
    pub transform: Transform,
    pub seed: u64,
    pub inputs: EffectInputs,
    pub controls: EffectControls,
    pub targets: EffectTargets,
    /// How many effects spawned this one (SFX-192, SFX-296): 0 for a game's.
    pub depth: u8,
}

impl FireEffect {
    /// Fires the pool `pool` at `transform` with seed 0 and the components' defaults.
    pub fn new(pool: Entity, transform: Transform) -> Self {
        FireEffect {
            entity: pool,
            transform,
            seed: 0,
            inputs: EffectInputs::default(),
            controls: EffectControls::default(),
            targets: EffectTargets::default(),
            depth: 0,
        }
    }

    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    pub fn with_inputs(mut self, inputs: EffectInputs) -> Self {
        self.inputs = inputs;
        self
    }

    pub fn with_controls(mut self, controls: EffectControls) -> Self {
        self.controls = controls;
        self
    }

    pub fn with_targets(mut self, targets: EffectTargets) -> Self {
        self.targets = targets;
        self
    }
}

pub(crate) fn build(app: &mut App) {
    app.register_type::<EffectPool>()
        .register_type::<PoolFull>()
        .register_type::<PooledIn>()
        .register_type::<PoolMembers>()
        .register_type::<EffectIdle>()
        .add_observer(make_members)
        .add_observer(fire)
        .add_observer(on_idle)
        .add_systems(
            PostUpdate,
            return_finished
                .after(crate::spawns::despawn_finished)
                .in_set(SimpleEffectsSystems::Update),
        );
    #[cfg(feature = "avian")]
    app.add_observer(idle_bodies);
}

/// SFX-292: an inserted pool's members, the old ones despawned.
fn make_members(
    insert: On<Insert<EffectPool>>,
    pools: Query<(&EffectPool, Option<&compat::RenderLayers>)>,
    mut commands: Commands,
) {
    let pool = insert.entity;
    let Ok((settings, layers)) = pools.get(pool) else {
        return;
    };
    commands.entity(pool).despawn_related::<PoolMembers>();
    for _ in 0..settings.size {
        let mut member = commands.spawn((
            settings.effect.clone().with_seed(0),
            PooledIn(pool),
            EffectIdle,
            Fired::default(),
            EffectWarmUp,
            Transform::default(),
        ));
        if let Some(layers) = layers {
            member.insert(layers.clone());
        }
    }
}

/// What [`fire`] reads of a member.
type Member = (
    &'static mut EffectState,
    Has<EffectIdle>,
    &'static mut Fired,
    Option<&'static EmitterDraws>,
);

/// SFX-294: a member restarted in place (or one grown, or the oldest restarted, or nothing).
fn fire(
    fire: On<FireEffect>,
    pools: Query<(
        &EffectPool,
        Option<&PoolMembers>,
        Option<&compat::RenderLayers>,
    )>,
    mut members: Query<Member, With<PooledIn>>,
    mut bakes: ResMut<EffectBakes>,
    mut commands: Commands,
) {
    let event = fire.event();
    let Ok((pool, list, layers)) = pools.get(event.entity) else {
        return;
    };
    let list: Vec<Entity> = list.iter().flat_map(|l| l.iter()).collect();
    // The first idle member with its instance; else the oldest running one, when asked.
    let idle = list.iter().copied().find(|&m| {
        members
            .get(m)
            .is_ok_and(|(_, idle, fired, _)| idle && !fired.0)
    });
    let chosen = idle.or_else(|| match pool.when_full {
        PoolFull::Oldest => {
            let mut oldest: Option<(Entity, f32)> = None;
            for &m in &list {
                if let Ok((state, idle, fired, _)) = members.get(m)
                    && (!idle || fired.0)
                {
                    let age = state.0.age();
                    if oldest.is_none_or(|(_, a)| age > a) {
                        oldest = Some((m, age));
                    }
                }
            }
            oldest.map(|(m, _)| m)
        }
        PoolFull::Grow | PoolFull::Skip => None,
    });
    let Some(member) = chosen else {
        if pool.when_full == PoolFull::Grow {
            let mut grown = commands.spawn((
                pool.effect.clone().with_seed(event.seed),
                PooledIn(event.entity),
                Fired(true),
                event.transform,
                GlobalTransform::from(event.transform),
                event.inputs,
                event.controls.clone(),
                event.targets,
            ));
            if event.depth > 0 {
                grown.insert(EffectDepth(event.depth));
            }
            if let Some(layers) = layers {
                grown.insert(layers.clone());
            }
        }
        return;
    };
    let Ok((mut state, _, mut fired, draws)) = members.get_mut(member) else {
        return;
    };
    fired.0 = true;
    let mut entity = commands.entity(member);
    // A root: its global transform now, so this frame's GPU hand-over (SFX-148) already
    // starts it where it is fired.
    entity
        .insert((
            event.transform,
            GlobalTransform::from(event.transform),
            event.inputs,
            event.controls.clone(),
            event.targets,
        ))
        .remove::<(EffectIdle, EffectDepth)>();
    if event.depth > 0 {
        entity.insert(EffectDepth(event.depth));
    }
    // SFX-220: the old run's particle bodies go (the new one's ids count from 0 again).
    #[cfg(feature = "avian")]
    entity.despawn_related::<crate::bodies::EffectBodies>();
    let values = event.controls.to_core();
    let bakes = &mut *bakes;
    bakes.report(state.0.def(), &values, event.depth > 0);
    let before = state.0.running().clone();
    let gpu_before = on_gpu(&state);
    state.0.restart_with(event.seed, values, &mut bakes.cache);
    // A run its draws do not fit (or an emitter moved between the CPU and the GPU): built anew.
    if !draws_fit(&before, state.0.running()) || on_gpu(&state) != gpu_before {
        commands
            .entity(member)
            .insert(pool.effect.clone().with_seed(event.seed));
        return;
    }
    crate::remake_changed(&before, state.0.running(), draws, &mut commands);
}

/// Which of an instance's emitters run on the GPU.
fn on_gpu(state: &EffectState) -> Vec<bool> {
    (0..state.0.def().emitters.len())
        .map(|e| state.0.on_gpu(e))
        .collect()
}

/// SFX-293, SFX-295: a member made idle (finished, or by the game) is free to fire again and
/// carries no depth.
fn on_idle(insert: On<Insert<EffectIdle>>, mut members: Query<&mut Fired>, mut commands: Commands) {
    if let Ok(mut fired) = members.get_mut(insert.entity) {
        fired.0 = false;
        commands.entity(insert.entity).try_remove::<EffectDepth>();
    }
}

/// SFX-293: an effect made idle loses its particle bodies (its particles vanish).
#[cfg(feature = "avian")]
fn idle_bodies(insert: On<Insert<EffectIdle>>, mut commands: Commands) {
    commands
        .entity(insert.entity)
        .despawn_related::<crate::bodies::EffectBodies>();
}

/// A running pool member.
type Running = (With<PooledIn>, Without<EffectIdle>);

/// SFX-295: a running member whose instance has finished goes back to its pool.
pub(crate) fn return_finished(
    members: Query<(Entity, &EffectState), Running>,
    mut commands: Commands,
) {
    for (entity, state) in &members {
        if state.0.is_finished() {
            commands.entity(entity).insert(EffectIdle);
        }
    }
}

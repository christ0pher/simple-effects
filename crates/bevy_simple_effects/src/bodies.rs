//! Particles as Avian bodies (spec `docs/spec.md` SFX-220), with the `avian` feature: each live
//! particle of an emitter with `bodies` (SFX-218) is a dynamic Avian sphere of its own. Before the
//! effects update, what the physics world did to the bodies goes back to their particles
//! (`EffectInstance::move_bodies`, SFX-219); after it, bodies are made for the particles born,
//! despawned for those that died, and given their particles' velocities (the fields' forces).

use crate::{EffectState, SimpleEffectsSystems};
use avian3d::prelude::{
    AngularVelocity, Collider, CollisionLayers, Friction, GravityScale, LayerMask, LinearVelocity,
    LockedAxes, Physics, Position, Restitution, RigidBody,
};
use bevy::prelude::*;
use simple_effects::{BodyParticle, ParticleBodies};
use std::collections::BTreeMap;

/// The collision layer particle bodies are in (SFX-220): those that do not collide with each
/// other filter it out. The highest of Avian's 32 layers, so a game's own layers stay free.
pub const PARTICLE_LAYER: LayerMask = LayerMask(1 << 31);

/// One particle's body (SFX-220): the particle `id` of emitter `emitter` of `effect`'s instance
/// in its `epoch` (SFX-219), made with `bodies`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ParticleBody {
    pub effect: Entity,
    pub emitter: usize,
    pub id: u64,
    pub epoch: u64,
    pub bodies: ParticleBodies,
}

/// The effect a particle body belongs to (SFX-220); it is despawned with the effect.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, PartialEq)]
#[relationship(relationship_target = EffectBodies)]
pub struct ParticleBodyOf(pub Entity);

/// An effect's particle bodies (SFX-220).
#[derive(Component, Debug, Default, Reflect)]
#[reflect(Component, Debug, Default)]
#[relationship_target(relationship = ParticleBodyOf, linked_spawn)]
pub struct EffectBodies(Vec<Entity>);

pub(crate) fn build(app: &mut App) {
    app.register_type::<ParticleBodyOf>()
        .register_type::<EffectBodies>()
        .add_systems(
            PostUpdate,
            bodies_in
                .after(crate::refresh_effects)
                .before(crate::update_effects)
                .in_set(SimpleEffectsSystems::Update),
        )
        .add_systems(
            PostUpdate,
            bodies_out
                .after(crate::update_effects)
                .in_set(SimpleEffectsSystems::Update),
        );
}

/// The components that make a particle a body of `b`'s numbers (SFX-220).
fn body_parts(b: &ParticleBodies) -> (Collider, Restitution, Friction, CollisionLayers) {
    let filters = if b.each_other {
        LayerMask::ALL
    } else {
        LayerMask(LayerMask::ALL.0 & !PARTICLE_LAYER.0)
    };
    (
        Collider::sphere(b.radius),
        Restitution::new(b.restitution),
        Friction::new(b.friction),
        CollisionLayers::new(PARTICLE_LAYER, filters),
    )
}

/// SFX-220: every instance's bodies on while Avian's physics runs; each body's place and
/// velocity back to its particle.
fn bodies_in(
    physics: Option<Res<Time<Physics>>>,
    mut effects: Query<(&mut EffectState, Option<&EffectBodies>), Without<crate::EffectIdle>>,
    bodies: Query<(&ParticleBody, &Position, &LinearVelocity)>,
) {
    let on = physics.is_some();
    for (mut state, list) in &mut effects {
        if state.0.bodies_on() != on {
            state.0.set_bodies(on);
        }
        let Some(list) = list else {
            continue;
        };
        let epoch = state.0.epoch();
        let mut moved: BTreeMap<usize, Vec<BodyParticle>> = BTreeMap::new();
        for b in list.iter() {
            let Ok((body, at, v)) = bodies.get(b) else {
                continue;
            };
            if body.epoch == epoch {
                moved.entry(body.emitter).or_default().push(BodyParticle {
                    id: body.id,
                    position: at.0,
                    velocity: v.0,
                });
            }
        }
        for (e, list) in moved {
            state.0.move_bodies(e, &list);
        }
    }
}

/// SFX-220: one body per live particle of each emitter with bodies: made for the newborn, gone
/// for the dead (and for another epoch, emitter or option), its velocity its particle's.
fn bodies_out(
    effects: Query<(Entity, &EffectState, Option<&EffectBodies>), Without<crate::EffectIdle>>,
    mut bodies: Query<(&ParticleBody, &mut LinearVelocity)>,
    mut commands: Commands,
) {
    for (effect, state, list) in &effects {
        let instance = &state.0;
        let epoch = instance.epoch();
        let emitters = &instance.running().emitters;
        // Per emitter, the particles that are bodies: id → (place, velocity).
        let want: Vec<BTreeMap<u64, BodyParticle>> = (0..emitters.len())
            .map(|e| instance.bodies(e).into_iter().map(|b| (b.id, b)).collect())
            .collect();
        let mut have: Vec<std::collections::BTreeSet<u64>> = vec![Default::default(); want.len()];
        for b in list.iter().flat_map(|l| l.iter()) {
            let Ok((body, mut v)) = bodies.get_mut(b) else {
                continue;
            };
            let particle = (body.epoch == epoch)
                .then(|| want.get(body.emitter))
                .flatten()
                .and_then(|w| w.get(&body.id))
                .filter(|_| emitters[body.emitter].bodies == Some(body.bodies));
            match particle {
                Some(p) => {
                    if v.0 != p.velocity {
                        v.0 = p.velocity;
                    }
                    have[body.emitter].insert(body.id);
                }
                None => commands.entity(b).despawn(),
            }
        }
        for (e, list) in want.iter().enumerate() {
            let Some(config) = emitters[e].bodies else {
                continue;
            };
            for (id, p) in list {
                if have[e].contains(id) {
                    continue;
                }
                commands.spawn((
                    ParticleBody {
                        effect,
                        emitter: e,
                        id: *id,
                        epoch,
                        bodies: config,
                    },
                    ParticleBodyOf(effect),
                    RigidBody::Dynamic,
                    body_parts(&config),
                    GravityScale(0.0),
                    LockedAxes::ROTATION_LOCKED,
                    Position(p.position),
                    LinearVelocity(p.velocity),
                    AngularVelocity::ZERO,
                    Transform::from_translation(p.position),
                ));
            }
        }
    }
}

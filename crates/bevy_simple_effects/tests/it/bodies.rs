//! Particles as Avian bodies (spec docs/spec.md SFX-220), headless, with the `avian` feature.
#![cfg(feature = "avian")]

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::avian3d::prelude::{
    Collider, CollisionLayers, Friction, GravityScale, LayerMask, PhysicsPlugins, Restitution,
    RigidBody,
};
use bevy_simple_effects::bodies::{EffectBodies, PARTICLE_LAYER, ParticleBody};
use bevy_simple_effects::simple_effects::{
    EffectDef, EmitterDef, Field, ParticleBodies, Prop, Shape,
};
use bevy_simple_effects::{EffectRegistry, EffectState, ParticleEffect, SimpleEffectsPlugin};
use std::time::Duration;

/// A headless app stepping 1/60 s a frame, physics at the same rate, with Avian or without.
fn app(physics: bool) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )))
    .insert_resource(Time::<Fixed>::from_hz(60.0));
    if physics {
        app.add_plugins(PhysicsPlugins::default());
    }
    // As `App::run` would: Avian makes some of its resources when its plugins finish.
    app.finish();
    app.cleanup();
    app
}

/// Motes falling (gravity 4 units/s² from the emitter's field) from a ball 1 unit up.
fn motes(bodies: Option<ParticleBodies>) -> EmitterDef {
    let mut e = EmitterDef::new("motes")
        .shape(Shape::sphere(0.3, false))
        .rate(Prop::Const(40.0))
        .capacity(100)
        .lifetime(Prop::Const(1.5), 0.0)
        .speed(Prop::Const(0.2), 0.0)
        .field(Field::Gravity(Vec3::new(0.0, -4.0, 0.0)));
    e.bodies = bodies;
    e
}

fn place(app: &mut App, e: EmitterDef) -> Entity {
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(EffectDef::new("motes").emitter(e));
    app.world_mut()
        .spawn((
            ParticleEffect::named("motes"),
            Transform::from_xyz(0.0, 1.0, 0.0),
        ))
        .id()
}

fn bodies(app: &mut App) -> Vec<(Entity, ParticleBody)> {
    let mut q = app.world_mut().query::<(Entity, &ParticleBody)>();
    let mut v: Vec<_> = q.iter(app.world()).map(|(e, b)| (e, *b)).collect();
    v.sort_by_key(|(_, b)| b.id);
    v
}

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

// spec: SFX-220
#[test]
fn each_live_particle_is_one_body_made_and_gone_with_it() {
    let mut app = app(true);
    let config = ParticleBodies {
        radius: 0.05,
        restitution: 0.7,
        friction: 0.2,
        each_other: false,
    };
    let fx = place(&mut app, motes(Some(config)));
    for frame in 0..150 {
        app.update();
        let instance = &app.world().get::<EffectState>(fx).unwrap().0;
        assert!(instance.bodies_on());
        let ids: Vec<u64> = instance.bodies(0).iter().map(|b| b.id).collect();
        let epoch = instance.epoch();
        let made = bodies(&mut app);
        let made_ids: Vec<u64> = made.iter().map(|(_, b)| b.id).collect();
        // Exactly one body per live particle after every frame (past the first ones).
        assert_eq!(made_ids, ids, "frame {frame}");
        for (_, b) in &made {
            assert_eq!(
                (b.effect, b.emitter, b.epoch, b.bodies),
                (fx, 0, epoch, config)
            );
        }
    }
    // After 2.5 s the first particles (lifetime 1.5 s) are gone and so are their bodies.
    assert!(bodies(&mut app)[0].1.id > 0);
    // Each body's parts.
    let (b, _) = bodies(&mut app)[0];
    let w = app.world();
    assert_eq!(w.get::<RigidBody>(b), Some(&RigidBody::Dynamic));
    assert_eq!(w.get::<GravityScale>(b).unwrap().0, 0.0);
    assert_eq!(w.get::<Restitution>(b).unwrap().coefficient, 0.7);
    assert_eq!(w.get::<Friction>(b).unwrap().dynamic_coefficient, 0.2);
    let radius = w
        .get::<Collider>(b)
        .unwrap()
        .shape()
        .as_ball()
        .unwrap()
        .radius;
    assert_eq!(radius, 0.05);
    // Not colliding with each other: their own layer filtered out.
    let layers = w.get::<CollisionLayers>(b).unwrap();
    assert_eq!(layers.memberships, PARTICLE_LAYER);
    assert_eq!(layers.filters.0 & PARTICLE_LAYER.0, 0);
    assert_eq!(layers.filters.0 | PARTICLE_LAYER.0, LayerMask::ALL.0);
    // The emitter's bodies switched off: its bodies go; the effect despawned: all go.
    let n = w.get::<EffectBodies>(fx).unwrap().len();
    assert!(n > 10, "{n}");
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(EffectDef::new("motes").emitter(motes(None)));
    run(&mut app, 3);
    assert!(bodies(&mut app).is_empty());
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(EffectDef::new("motes").emitter(motes(Some(ParticleBodies::default()))));
    run(&mut app, 10);
    let made = bodies(&mut app);
    assert!(!made.is_empty());
    let layers = app.world().get::<CollisionLayers>(made[0].0).unwrap();
    assert_eq!(layers.filters, LayerMask::ALL, "each other: all filters");
    app.world_mut().despawn(fx);
    run(&mut app, 1);
    assert!(bodies(&mut app).is_empty());
}

// spec: SFX-220
#[test]
fn particles_fall_onto_a_floor_and_bounce_off_it_one_by_one() {
    let mut app = app(true);
    app.world_mut().spawn((
        RigidBody::Static,
        Collider::half_space(Vec3::Y),
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));
    let fx = place(
        &mut app,
        motes(Some(ParticleBodies {
            radius: 0.05,
            restitution: 0.8,
            friction: 0.0,
            each_other: false,
        })),
    );
    let mut lowest = f32::MAX;
    let mut bounced = false;
    for _ in 0..90 {
        app.update();
        for b in app.world().get::<EffectState>(fx).unwrap().0.bodies(0) {
            lowest = lowest.min(b.position.y);
            // Near the floor and rising: it bounced.
            bounced |= b.position.y < 0.3 && b.velocity.y > 0.5;
        }
    }
    // They fell from about 1 unit up to the floor (their centres a radius above it), no lower.
    assert!(lowest < 0.2, "they fell: {lowest}");
    assert!(lowest > 0.0, "the floor held them: {lowest}");
    assert!(bounced, "some bounced back up");
}

// spec: SFX-220
#[test]
fn without_avian_s_physics_the_particles_move_as_without_bodies() {
    let mut app = app(false);
    let fx = place(&mut app, motes(Some(ParticleBodies::default())));
    run(&mut app, 60);
    assert!(bodies(&mut app).is_empty());
    let instance = &app.world().get::<EffectState>(fx).unwrap().0;
    assert!(!instance.bodies_on());
    // The core moves them: they fall below where they were born (the ball 0.3 around y = 1).
    assert!(instance.pool(0).position.iter().any(|p| p.y < 0.5));
}

// spec: SFX-220
#[test]
fn a_rebuilt_instance_starts_with_new_bodies() {
    let mut app = app(true);
    // 600 a second: the rebuilt instance has particles (ids 0, 1, …) in its first frame.
    let fast = motes(Some(ParticleBodies::default())).rate(Prop::Const(600.0));
    let fx = place(&mut app, fast);
    run(&mut app, 5);
    let old: Vec<Entity> = bodies(&mut app).into_iter().map(|(e, _)| e).collect();
    assert!(old.len() > 20);
    // Inserted again: a fresh instance whose ids count from 0 again, at epoch 0 again. The old
    // bodies must not carry their places to the new particles of the same ids.
    app.world_mut()
        .entity_mut(fx)
        .insert(ParticleEffect::named("motes"));
    run(&mut app, 1);
    let now = bodies(&mut app);
    assert!(!now.is_empty());
    for (e, _) in &now {
        assert!(!old.contains(e), "an old body survived the rebuild");
    }
    let ids: Vec<u64> = app
        .world()
        .get::<EffectState>(fx)
        .unwrap()
        .0
        .bodies(0)
        .iter()
        .map(|b| b.id)
        .collect();
    assert_eq!(now.iter().map(|(_, b)| b.id).collect::<Vec<_>>(), ids);
}

// spec: SFX-293
#[test]
fn an_idle_effect_s_bodies_go_and_none_come_back() {
    let mut app = app(true);
    let fx = place(&mut app, motes(Some(ParticleBodies::default())));
    for _ in 0..20 {
        app.update();
    }
    assert!(!bodies(&mut app).is_empty(), "bodies while it runs");
    let pool = app
        .world()
        .get::<EffectState>(fx)
        .unwrap()
        .0
        .pool(0)
        .clone();
    app.world_mut()
        .entity_mut(fx)
        .insert(bevy_simple_effects::EffectIdle);
    for _ in 0..10 {
        app.update();
        assert!(bodies(&mut app).is_empty(), "none made again for it");
    }
    assert!(
        app.world()
            .get::<EffectBodies>(fx)
            .is_none_or(|b| b.is_empty())
    );
    // Its particles stay as they were: nothing moves them.
    assert_eq!(app.world().get::<EffectState>(fx).unwrap().0.pool(0), &pool);
}

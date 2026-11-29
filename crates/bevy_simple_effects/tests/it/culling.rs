//! Draws culled by their bounds (spec docs/spec.md SFX-176), headless: the components; the
//! culling itself is in the GPU tests (gpu.rs).

use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Prop};
use bevy_simple_effects::{
    EffectRegistry, EffectState, EmitterDraws, ParticleEffect, SimpleEffectsPlugin,
};
use std::time::Duration;

fn app(def: EffectDef) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));
    app.world_mut().resource_mut::<EffectRegistry>().insert(def);
    app.update();
    app
}

fn spray(rate: f32) -> EmitterDef {
    EmitterDef::new("e")
        .rate(Prop::Const(rate))
        .speed(Prop::Const(2.0), 0.0)
        .lifetime(Prop::Const(10.0), 0.0)
        .capacity(256)
}

// spec: SFX-176
#[test]
fn a_draw_s_aabb_is_its_batch_s_box_at_its_place() {
    let def = EffectDef::new("boxed")
        .emitter(spray(60.0))
        .emitter(spray(0.0));
    let mut app = app(def);
    let place = Vec3::new(4.0, 1.0, -2.0);
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("boxed"),
            Transform::from_translation(place),
        ))
        .id();
    for _ in 0..10 {
        app.update();
    }
    let draws: Vec<Entity> = app
        .world()
        .get::<EmitterDraws>(fx)
        .unwrap()
        .iter()
        .collect();
    let state = app.world().get::<EffectState>(fx).unwrap();
    let (lo, hi) = state.0.batches()[0].bounds.expect("particles");
    let (lo, hi) = (
        Vec3::from_array(lo.to_array()),
        Vec3::from_array(hi.to_array()),
    );
    let at = app
        .world()
        .get::<GlobalTransform>(draws[0])
        .unwrap()
        .translation();
    let aabb = app.world().get::<Aabb>(draws[0]).expect("an Aabb");
    assert_eq!(*aabb, Aabb::from_min_max(lo - at, hi - at));
    // Never fitted to the quad mesh, culled.
    assert!(app.world().get::<NoAutoAabb>(draws[0]).is_some());
    assert!(app.world().get::<NoFrustumCulling>(draws[0]).is_none());
    // An emitter without particles: an empty box at its place.
    let empty = app.world().get::<Aabb>(draws[1]).expect("an Aabb");
    assert_eq!(*empty, Aabb::from_min_max(Vec3::ZERO, Vec3::ZERO));
}

// spec: SFX-176
#[test]
fn an_unbounded_draw_is_never_culled_and_a_bounded_one_again_is() {
    let mut e = spray(60.0);
    e.appearance.screen_size = true;
    let mut def = EffectDef::new("pixels").emitter(e);
    let mut app = app(def.clone());
    let fx = app.world_mut().spawn(ParticleEffect::named("pixels")).id();
    app.update();
    app.update();
    let draw = app
        .world()
        .get::<EmitterDraws>(fx)
        .unwrap()
        .iter()
        .next()
        .unwrap();
    assert!(app.world().get::<NoFrustumCulling>(draw).is_some());
    // Sizes in world units again (a live edit): bounded, culled.
    def.emitters[0].appearance.screen_size = false;
    app.world_mut().resource_mut::<EffectRegistry>().insert(def);
    app.update();
    app.update();
    let draw = app
        .world()
        .get::<EmitterDraws>(fx)
        .unwrap()
        .iter()
        .next()
        .unwrap();
    assert!(app.world().get::<NoFrustumCulling>(draw).is_none());
    assert!(app.world().get::<Aabb>(draw).is_some());
}

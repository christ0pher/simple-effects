//! Moving obstacles in Bevy (spec docs/spec.md SFX-216), headless.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Obstacle, ObstacleResponse};
use bevy_simple_effects::{
    EffectObstacle, EffectRegistry, EffectState, OBSTACLE_REACH, ParticleEffect,
    SimpleEffectsPlugin,
};
use std::time::Duration;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        0.1,
    )));
    app
}

/// Places an effect named `name` at `at` whose one emitter reacts to obstacles (reach 0.3) or
/// not.
fn effect(app: &mut App, name: &str, reacts: bool, at: Vec3) -> Entity {
    let mut e = EmitterDef::new("flames");
    if reacts {
        e.obstacles = Some(ObstacleResponse::default());
    }
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(EffectDef::new(name).emitter(e));
    app.world_mut()
        .spawn((ParticleEffect::named(name), Transform::from_translation(at)))
        .id()
}

fn given(app: &App, effect: Entity) -> Vec<Obstacle> {
    app.world()
        .get::<EffectState>(effect)
        .unwrap()
        .0
        .obstacles()
        .to_vec()
}

// spec: SFX-216
#[test]
fn a_moving_obstacle_reaches_a_reacting_effect_with_its_velocity() {
    let mut app = app();
    let fire = effect(&mut app, "fire", true, Vec3::ZERO);
    let plain = effect(&mut app, "plain", false, Vec3::ZERO);
    let ball = app
        .world_mut()
        .spawn((
            EffectObstacle::sphere(0.5),
            Transform::from_xyz(-1.0, 0.5, 0.0).with_scale(Vec3::splat(2.0)),
        ))
        .id();
    app.update();
    // The first frame: still.
    let list = given(&app, fire);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].velocity, Vec3::ZERO);
    let (a, _, r) = list[0].segment();
    assert_eq!(a, Vec3::new(-1.0, 0.5, 0.0));
    // Its radius times its scale.
    assert!((r - 1.0).abs() < 1e-6);
    // Moved 0.3 along x in a 0.1 s frame: 3 units/s.
    app.world_mut()
        .get_mut::<Transform>(ball)
        .unwrap()
        .translation
        .x += 0.3;
    app.update();
    let list = given(&app, fire);
    assert!(
        list[0].velocity.abs_diff_eq(Vec3::new(3.0, 0.0, 0.0), 1e-4),
        "{:?}",
        list[0]
    );
    // An effect that does not react is given none.
    assert!(given(&app, plain).is_empty());
    // Gone: none.
    app.world_mut().despawn(ball);
    app.update();
    assert!(given(&app, fire).is_empty());
}

// spec: SFX-216
#[test]
fn a_capsule_lies_along_its_entitys_y() {
    let mut app = app();
    let fire = effect(&mut app, "fire", true, Vec3::ZERO);
    app.world_mut().spawn((
        EffectObstacle::capsule(1.0, 0.2),
        Transform::from_xyz(0.0, 1.0, 0.0)
            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
    ));
    app.update();
    let (a, b, r) = given(&app, fire)[0].segment();
    assert!(a.abs_diff_eq(Vec3::new(1.0, 1.0, 0.0), 1e-5), "{a}");
    assert!(b.abs_diff_eq(Vec3::new(-1.0, 1.0, 0.0), 1e-5), "{b}");
    assert!((r - 0.2).abs() < 1e-6);
}

// spec: SFX-216
#[test]
fn only_the_eight_nearest_within_reach_nearest_first() {
    let mut app = app();
    let fire = effect(&mut app, "fire", true, Vec3::new(10.0, 0.0, 0.0));
    // Twelve small balls along x from the effect; the reach is 4 + 0.3 to their surfaces.
    for k in 0..12 {
        app.world_mut().spawn((
            EffectObstacle::sphere(0.1),
            Transform::from_xyz(10.0 + 0.5 * k as f32, 0.0, 0.0),
        ));
    }
    // One beyond the reach.
    app.world_mut().spawn((
        EffectObstacle::sphere(0.1),
        Transform::from_xyz(10.0, OBSTACLE_REACH + 0.3 + 0.2, 0.0),
    ));
    app.update();
    let list = given(&app, fire);
    assert_eq!(list.len(), 8);
    let xs: Vec<f32> = list.iter().map(|o| o.segment().0.x).collect();
    let want: Vec<f32> = (0..8).map(|k| 10.0 + 0.5 * k as f32).collect();
    assert_eq!(xs, want);
}

// spec: SFX-216
#[cfg(feature = "avian")]
#[test]
fn an_avian_body_s_velocity_is_its_own() {
    use bevy_simple_effects::avian3d::prelude::LinearVelocity;
    let mut app = app();
    let fire = effect(&mut app, "fire", true, Vec3::ZERO);
    app.world_mut().spawn((
        EffectObstacle::sphere(0.5),
        LinearVelocity(Vec3::new(0.0, -7.0, 0.0)),
        Transform::from_xyz(0.0, 1.0, 0.0),
    ));
    app.update();
    // Avian's velocity even on the first frame, though the body did not move.
    assert_eq!(given(&app, fire)[0].velocity, Vec3::new(0.0, -7.0, 0.0));
}

// spec: SFX-216
#[test]
fn the_reach_alone_leaves_far_obstacles_out_and_ties_go_by_entity() {
    let mut app = app();
    let fire = effect(&mut app, "fire", true, Vec3::ZERO);
    // Two balls at the same distance on either side (ties), one just inside the reach of
    // 4 + 0.3 to its surface, one just beyond it: fewer than eight, so only the reach decides.
    let r = 0.1;
    let edge = OBSTACLE_REACH + 0.3 + r;
    let first = app
        .world_mut()
        .spawn((
            EffectObstacle::sphere(r),
            Transform::from_xyz(1.0, 0.0, 0.0),
        ))
        .id();
    let second = app
        .world_mut()
        .spawn((
            EffectObstacle::sphere(r),
            Transform::from_xyz(-1.0, 0.0, 0.0),
        ))
        .id();
    app.world_mut().spawn((
        EffectObstacle::sphere(r),
        Transform::from_xyz(0.0, edge - 0.01, 0.0),
    ));
    app.world_mut().spawn((
        EffectObstacle::sphere(r),
        Transform::from_xyz(0.0, 0.0, edge + 0.01),
    ));
    app.update();
    let places: Vec<Vec3> = given(&app, fire).iter().map(|o| o.segment().0).collect();
    // The tie in the entities' order (whichever Bevy gave them).
    let (a, b) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0));
    let tie = if first < second { [a, b] } else { [b, a] };
    assert_eq!(places, [tie[0], tie[1], Vec3::new(0.0, edge - 0.01, 0.0)]);
}

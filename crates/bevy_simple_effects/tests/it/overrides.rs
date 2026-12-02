//! Control values and targets on effect entities (spec docs/spec.md SFX-237, SFX-239),
//! headless: entities of one definition with their own values against registered copies that
//! hold them, change detection, shared bakes, reported names, target points and entities, hot
//! reload, spawned effects, and the `lightning_arc` preset; each entity's variant of a
//! definition with spreads (SFX-276).

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::simple_effects::glam::Vec4;
use bevy_simple_effects::simple_effects::{
    Burst, Control, ControlIssueKind, ControlTarget, ControlValue, ControlValues, EffectDef,
    EffectInstance, EffectSpawn, EmitterDef, Facing, FollowPoint, MAX_IDLE_BAKES, MAX_TARGETS,
    Prop, Shape, SpawnOn, Strip, Vary, io, param, quick,
};
use bevy_simple_effects::{
    DespawnWhenFinished, EffectBakes, EffectControlValue, EffectControls, EffectDepth,
    EffectFilesPlugin, EffectRegistry, EffectState, EffectTarget, EffectTargets, EmitterDraws,
    ParticleEffect, SimpleEffectsApp, SimpleEffectsPlugin,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));
    app.update();
    app
}

const RED: Vec3 = Vec3::new(1.0, 0.1, 0.1);
const BLUE: Vec3 = Vec3::new(0.1, 0.2, 1.0);

/// Sparks with a colour and a size control, as the presets have them.
fn sparks(name: &str) -> EffectDef {
    EffectDef::new(name)
        .emitter(
            EmitterDef::new("sparks")
                .shape(Shape::cone(0.4, 0.1))
                .rate(90.0)
                .capacity(400)
                .lifetime(1.2, 0.2)
                .speed(2.0, 0.3)
                .size(0.1)
                .color(Vec4::new(2.0, 1.0, 0.25, 1.0))
                .burst(Burst {
                    time: 0.0,
                    count: 6,
                    ..Burst::default()
                }),
        )
        .control(
            Control::color("color", "Colour", Vec3::ONE)
                .target(ControlTarget::set("effect.quick.color")),
        )
        .control(
            Control::slider("size", "Size", (0.25, 4.0), 1.0)
                .target(ControlTarget::multiply("effect.quick.size")),
        )
        .control(
            Control::slider("amount", "Amount", (0.0, 4.0), 1.0)
                .target(ControlTarget::multiply("effect.quick.density")),
        )
}

/// `sparks` under `name` with these values written into its controls: the copy a game
/// registered per variant before SE22.
fn copy_holding(name: &str, color: Vec3, size: f32) -> EffectDef {
    let mut def = sparks(name);
    for (c, x) in ["r", "g", "b"].iter().zip(color.to_array()) {
        param::set(&mut def, &format!("control.color.{c}"), x).unwrap();
    }
    param::set(&mut def, "control.size", size).unwrap();
    def
}

fn state(app: &App, e: Entity) -> &EffectInstance {
    &app.world().get::<EffectState>(e).unwrap().0
}

/// Each batch's count and floats, as bits.
fn batch_bits(fx: &EffectInstance) -> Vec<Vec<u32>> {
    fx.batches()
        .iter()
        .map(|b| {
            let mut row = vec![b.count];
            row.extend(b.data.iter().map(|x| x.to_bits()));
            row
        })
        .collect()
}

/// The packed colour of emitter 0's first particle.
fn colour(fx: &EffectInstance) -> Vec3 {
    let p = fx.batches()[0].particle(0);
    Vec3::new(p[8], p[9], p[10])
}

/// The packed place of particle `i` of emitter `e`.
fn place(fx: &EffectInstance, e: usize, i: usize) -> Vec3 {
    let p = fx.batches()[e].particle(i);
    Vec3::new(p[0], p[1], p[2])
}

fn bakes(app: &App) -> u64 {
    app.world().resource::<EffectBakes>().cache().bakes()
}

// spec: SFX-237
#[test]
fn an_effect_entity_has_no_values_and_no_targets_by_default() {
    let mut app = app();
    app.register_effect(sparks("sparks"));
    let fx = app.world_mut().spawn(ParticleEffect::named("sparks")).id();
    app.update();
    // Required components, both empty.
    assert_eq!(
        app.world().get::<EffectControls>(fx),
        Some(&EffectControls::default())
    );
    assert_eq!(
        app.world().get::<EffectTargets>(fx),
        Some(&EffectTargets::default())
    );
    assert!(EffectControls::new().values.is_empty());
    assert_eq!(EffectTargets::default().0, [None; MAX_TARGETS]);
    // It runs the registered definition itself, with nothing baked.
    let def = app
        .world()
        .resource::<EffectRegistry>()
        .get("sparks")
        .unwrap()
        .clone();
    assert!(Arc::ptr_eq(state(&app, fx).running(), &def));
    assert!(state(&app, fx).controls().is_empty());
    assert_eq!(state(&app, fx).targets(), &[None; MAX_TARGETS]);
    assert_eq!(bakes(&app), 0);
    // The builders.
    let c = EffectControls::new()
        .slider("size", 2.0)
        .color("color", RED);
    assert_eq!(c.values["size"], EffectControlValue::Slider(2.0));
    assert_eq!(c.values["color"], EffectControlValue::Color(RED));
    assert_eq!(c.to_core().get("size"), Some(ControlValue::Slider(2.0)));
    assert_eq!(c.to_core().get("color"), Some(ControlValue::Color(RED)));
    let mut c = c;
    assert_eq!(c.remove("size"), Some(EffectControlValue::Slider(2.0)));
    assert_eq!(c.to_core().len(), 1);
    let t = EffectTargets::point(Vec3::X).with(2, EffectTarget::Point(Vec3::Y));
    assert_eq!(
        t.to_core(|_| None),
        [Some(Vec3::X), None, Some(Vec3::Y), None]
    );
    // Out of range: left out.
    assert_eq!(t.with(9, EffectTarget::Point(Vec3::Z)), t);
}

// spec: SFX-237, SFX-232
#[test]
fn two_entities_of_one_definition_run_with_their_own_values_as_registered_copies_would() {
    let mut app = app();
    app.register_effect(sparks("sparks"));
    // The way before SE22: a registered copy per variant.
    app.register_effect(copy_holding("sparks_red", RED, 2.0));
    app.register_effect(copy_holding("sparks_blue", BLUE, 0.5));
    let at_a = Transform::from_xyz(-2.0, 0.0, 0.0).with_rotation(Quat::from_rotation_z(0.3));
    let at_b = Transform::from_xyz(2.0, 1.0, 0.0);
    let world = app.world_mut();
    let red = world
        .spawn((
            ParticleEffect::named("sparks").with_seed(5),
            EffectControls::new()
                .color("color", RED)
                .slider("size", 2.0),
            at_a,
        ))
        .id();
    let blue = world
        .spawn((
            ParticleEffect::named("sparks").with_seed(5),
            EffectControls::new()
                .color("color", BLUE)
                .slider("size", 0.5),
            at_b,
        ))
        .id();
    let red_copy = world
        .spawn((ParticleEffect::named("sparks_red").with_seed(5), at_a))
        .id();
    let blue_copy = world
        .spawn((ParticleEffect::named("sparks_blue").with_seed(5), at_b))
        .id();
    let plain = world
        .spawn((ParticleEffect::named("sparks").with_seed(5), at_a))
        .id();
    for frame in 0..60 {
        app.update();
        assert_eq!(
            batch_bits(state(&app, red)),
            batch_bits(state(&app, red_copy)),
            "frame {frame}"
        );
        assert_eq!(
            batch_bits(state(&app, blue)),
            batch_bits(state(&app, blue_copy)),
            "frame {frame}"
        );
    }
    assert!(state(&app, red).live() > 50);
    // Each in its colour (the tint's hue at the authored colour's peak, 2.0) and size.
    assert_eq!(colour(state(&app, red)), RED * 2.0);
    assert_eq!(colour(state(&app, blue)), BLUE * 2.0);
    assert_eq!(colour(state(&app, plain)), Vec3::new(2.0, 1.0, 0.25));
    assert_eq!(state(&app, red).batches()[0].particle(0)[7], 0.2);
    assert_eq!(state(&app, blue).batches()[0].particle(0)[7], 0.05);
    // One shared definition as given; the plain entity runs it as it is.
    let def = app
        .world()
        .resource::<EffectRegistry>()
        .get("sparks")
        .unwrap()
        .clone();
    for e in [red, blue, plain] {
        assert!(Arc::ptr_eq(state(&app, e).def(), &def));
    }
    assert!(Arc::ptr_eq(state(&app, plain).running(), &def));
    assert_ne!(batch_bits(state(&app, plain)), batch_bits(state(&app, red)));
}

// spec: SFX-237, SFX-234
#[test]
fn entities_with_equal_values_share_one_bake() {
    let mut app = app();
    app.register_effect(sparks("sparks"));
    let hot = EffectControls::new().color("color", RED);
    let same: Vec<Entity> = (0..20)
        .map(|k| {
            app.world_mut()
                .spawn((ParticleEffect::named("sparks").with_seed(k), hot.clone()))
                .id()
        })
        .collect();
    let other = app
        .world_mut()
        .spawn((
            ParticleEffect::named("sparks"),
            EffectControls::new().color("color", BLUE),
        ))
        .id();
    app.update();
    let first = state(&app, same[0]).running().clone();
    for e in &same {
        assert!(Arc::ptr_eq(state(&app, *e).running(), &first));
    }
    assert!(!Arc::ptr_eq(state(&app, other).running(), &first));
    assert_eq!(bakes(&app), 2, "one per set of values");
    // Running costs no bake; nor does an entity whose values did not change.
    for _ in 0..30 {
        app.update();
    }
    assert_eq!(bakes(&app), 2);
    assert!(Arc::ptr_eq(state(&app, same[7]).running(), &first));
    // A later entity with those values finds the bake.
    let late = app
        .world_mut()
        .spawn((ParticleEffect::named("sparks"), hot.clone()))
        .id();
    app.update();
    assert!(Arc::ptr_eq(state(&app, late).running(), &first));
    assert_eq!(bakes(&app), 2);
}

// spec: SFX-237, SFX-233
#[test]
fn changed_values_reach_the_running_effect_and_keep_its_particles() {
    let mut app = app();
    app.register_effect(sparks("sparks"));
    app.register_effect(copy_holding("sparks_blue", BLUE, 1.0));
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("sparks").with_seed(3),
            EffectControls::new().color("color", RED),
        ))
        .id();
    let still = app
        .world_mut()
        .spawn((
            ParticleEffect::named("sparks").with_seed(4),
            EffectControls::new().color("color", RED),
        ))
        .id();
    for _ in 0..40 {
        app.update();
    }
    let live = state(&app, fx).live();
    let age = state(&app, fx).age();
    assert!(live > 30);
    assert_eq!(colour(state(&app, fx)), RED * 2.0);
    let draws: Vec<Entity> = app
        .world()
        .get::<EmitterDraws>(fx)
        .unwrap()
        .iter()
        .collect();
    let run = state(&app, still).running().clone();
    let made = bakes(&app);
    // Change the component: the next frame's update runs with the new values.
    app.world_mut()
        .get_mut::<EffectControls>(fx)
        .unwrap()
        .set("color", EffectControlValue::Color(BLUE));
    app.update();
    let now = state(&app, fx);
    assert_eq!(now.controls().get("color"), Some(ControlValue::Color(BLUE)));
    // Kept: the same instance going on (its age, its epoch, about as many particles), the
    // same draws; an old particle is drawn blue at once.
    assert_eq!(now.epoch(), 0);
    assert!(now.age() > age);
    assert!(now.live() + 4 > live, "{} of {live}", now.live());
    assert!(now.flashed());
    assert_eq!(colour(now), BLUE * 2.0);
    assert_eq!(
        app.world()
            .get::<EmitterDraws>(fx)
            .unwrap()
            .iter()
            .collect::<Vec<_>>(),
        draws
    );
    assert_eq!(bakes(&app), made + 1);
    // The entity left alone was not touched: the same bake, no flash.
    assert!(Arc::ptr_eq(state(&app, still).running(), &run));
    assert!(!state(&app, still).flashed());
    // Touching the component without another value changes nothing: no bake, no flash.
    app.update();
    app.world_mut()
        .get_mut::<EffectControls>(fx)
        .unwrap()
        .set("color", EffectControlValue::Color(BLUE));
    app.update();
    assert_eq!(bakes(&app), made + 1);
    assert!(!state(&app, fx).flashed());
    // A value taken away: the definition's again (nothing to bake: the definition itself).
    app.world_mut()
        .get_mut::<EffectControls>(fx)
        .unwrap()
        .remove("color");
    app.update();
    let def = app
        .world()
        .resource::<EffectRegistry>()
        .get("sparks")
        .unwrap()
        .clone();
    assert!(Arc::ptr_eq(state(&app, fx).running(), &def));
    assert_eq!(colour(state(&app, fx)), Vec3::new(2.0, 1.0, 0.25));
    assert_eq!(state(&app, fx).epoch(), 0);
    // A re-insert of the effect (a restart) is built with the entity's values.
    app.world_mut().entity_mut(fx).insert((
        EffectControls::new().color("color", BLUE),
        ParticleEffect::named("sparks").with_seed(3),
    ));
    let copy = app
        .world_mut()
        .spawn(ParticleEffect::named("sparks_blue").with_seed(3))
        .id();
    for _ in 0..20 {
        app.update();
        assert_eq!(batch_bits(state(&app, fx)), batch_bits(state(&app, copy)));
    }
    assert!(state(&app, fx).live() > 20);
}

// spec: SFX-237
#[test]
fn a_value_that_does_nothing_is_reported_once_and_the_others_apply() {
    let mut app = app();
    app.register_effect(sparks("sparks"));
    let odd = EffectControls::new()
        .color("color", RED)
        .slider("surface", 1.0)
        .color("size", Vec3::ONE)
        .slider("amount", f32::NAN);
    let all: Vec<Entity> = (0..10)
        .map(|k| {
            app.world_mut()
                .spawn((ParticleEffect::named("sparks").with_seed(k), odd.clone()))
                .id()
        })
        .collect();
    for _ in 0..20 {
        app.update();
    }
    let reported = |app: &App| -> Vec<(String, String, ControlIssueKind)> {
        app.world()
            .resource::<EffectBakes>()
            .reported()
            .map(|(e, c, k)| (e.to_string(), c.to_string(), k))
            .collect()
    };
    let expect = vec![
        (
            "sparks".to_string(),
            "amount".to_string(),
            ControlIssueKind::NotFinite,
        ),
        (
            "sparks".to_string(),
            "size".to_string(),
            ControlIssueKind::WrongKind,
        ),
        (
            "sparks".to_string(),
            "surface".to_string(),
            ControlIssueKind::Unknown,
        ),
    ];
    assert_eq!(reported(&app), expect, "once for ten entities");
    // Nothing panicked, and the good value applies.
    for e in &all {
        assert_eq!(colour(state(&app, *e)), RED * 2.0);
        assert_eq!(
            state(&app, *e).batches()[0].particle(0)[7],
            0.1,
            "size as authored"
        );
    }
    // Changing the values again reports nothing new for the same names.
    app.world_mut()
        .get_mut::<EffectControls>(all[0])
        .unwrap()
        .set("surface", EffectControlValue::Slider(0.5));
    app.update();
    assert_eq!(reported(&app), expect);
    // Another name is reported.
    app.world_mut()
        .get_mut::<EffectControls>(all[0])
        .unwrap()
        .set("lenght", EffectControlValue::Slider(0.5));
    app.update();
    assert_eq!(reported(&app).len(), 4);
}

/// A straight ribbon beam from the origin to 4 units along +Z whose end follows target 0.
fn arc(name: &str) -> EffectDef {
    let mut e = EmitterDef::new("arc")
        .capacity(32)
        .strip(Strip::Beam {
            to: Vec3::new(0.0, 0.0, 4.0),
            segments: 8,
        })
        .follow(FollowPoint::BeamEnd, 0);
    e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    EffectDef::new(name).emitter(e)
}

/// The beam's far end (joint 0) and its origin (the last joint).
fn ends(fx: &EffectInstance) -> (Vec3, Vec3) {
    let n = fx.batches()[0].count as usize;
    (place(fx, 0, 0), place(fx, 0, n - 1))
}

// spec: SFX-237, SFX-235
#[test]
fn a_target_point_and_a_moving_target_entity_are_followed_in_the_frame() {
    let mut app = app();
    app.register_effect(arc("arc"));
    let at = Transform::from_xyz(1.0, 2.0, 3.0)
        .with_rotation(Quat::from_rotation_y(1.1))
        .with_scale(Vec3::splat(2.0));
    let fx = app
        .world_mut()
        .spawn((ParticleEffect::named("arc"), at))
        .id();
    app.update();
    // No target: the authored end, through the entity's transform.
    let (end, origin) = ends(state(&app, fx));
    assert_eq!(origin, Vec3::new(1.0, 2.0, 3.0));
    assert!(end.distance(at.transform_point(Vec3::new(0.0, 0.0, 4.0))) < 1e-5);
    // A point in the world.
    let p = Vec3::new(-3.0, 0.5, 6.0);
    app.world_mut()
        .entity_mut(fx)
        .insert(EffectTargets::point(p));
    app.update();
    let (end, origin) = ends(state(&app, fx));
    assert!(end.distance(p) < 1e-5, "{end:?}");
    assert_eq!(origin, Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(state(&app, fx).targets()[0], Some(p));
    // An entity: where it is this frame, also when it rides on a moving parent.
    let parent = app
        .world_mut()
        .spawn(Transform::from_xyz(10.0, 0.0, 0.0))
        .id();
    let target = app
        .world_mut()
        .spawn((Transform::from_xyz(0.0, 1.0, 0.0), ChildOf(parent)))
        .id();
    app.world_mut()
        .entity_mut(fx)
        .insert(EffectTargets::entity(target));
    app.update();
    assert!(ends(state(&app, fx)).0.distance(Vec3::new(10.0, 1.0, 0.0)) < 1e-5);
    for k in 1..20 {
        app.world_mut()
            .get_mut::<Transform>(parent)
            .unwrap()
            .translation
            .x = 10.0 - k as f32;
        app.world_mut()
            .get_mut::<Transform>(target)
            .unwrap()
            .translation
            .z = 0.5 * k as f32;
        // The effect moves too: its origin goes with it, its end stays on the target.
        app.world_mut()
            .get_mut::<Transform>(fx)
            .unwrap()
            .translation
            .y = 2.0 + 0.1 * k as f32;
        app.update();
        let (end, origin) = ends(state(&app, fx));
        let want = Vec3::new(10.0 - k as f32, 1.0, 0.5 * k as f32);
        assert!(end.distance(want) < 1e-4, "frame {k}: {end:?} for {want:?}");
        assert_eq!(origin, Vec3::new(1.0, 2.0 + 0.1 * k as f32, 3.0));
    }
    // The target entity is gone: not given, the authored end again.
    app.world_mut().entity_mut(target).despawn();
    app.update();
    assert_eq!(state(&app, fx).targets()[0], None);
    let at = *app.world().get::<Transform>(fx).unwrap();
    assert!(
        ends(state(&app, fx))
            .0
            .distance(at.transform_point(Vec3::new(0.0, 0.0, 4.0)))
            < 1e-4
    );
    // The targets alone never bake anything.
    assert_eq!(bakes(&app), 0);
}

/// A fresh directory for one test.
fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("effect_overrides_{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Frames until `done` holds (at most 10 s of wall time: loads run on Bevy's IO threads).
fn until(app: &mut App, what: &str, mut done: impl FnMut(&mut App) -> bool) {
    let start = Instant::now();
    while !done(app) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timed out waiting for {what}"
        );
        app.update();
        std::thread::sleep(Duration::from_millis(2));
    }
}

// spec: SFX-237
#[test]
fn a_reloaded_effect_file_is_taken_with_the_entity_s_values() {
    let dir = dir("reload");
    // (Not `sparks`: a built-in effect has that name.)
    let file = dir.join("embers.effect.ron");
    std::fs::write(&file, io::to_ron(&sparks("embers")).unwrap()).unwrap();
    let mut app = App::new();
    let mut files = EffectFilesPlugin::new(&dir).hot_reload(true);
    files.poll = Duration::from_millis(10);
    app.add_plugins(files)
        .add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TransformPlugin,
            SimpleEffectsPlugin::headless(),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )));
    let handle = app
        .world()
        .resource::<AssetServer>()
        .load("effects://embers.effect.ron");
    let values = EffectControls::new()
        .color("color", RED)
        .slider("size", 2.0);
    // By its file, and by the name the file registers.
    let by_file = app
        .world_mut()
        .spawn((ParticleEffect::from_asset(handle), values.clone()))
        .id();
    let by_name = app
        .world_mut()
        .spawn((ParticleEffect::named("embers"), values.clone()))
        .id();
    until(&mut app, "the effects to run", |app| {
        [by_file, by_name].iter().all(|e| {
            app.world()
                .get::<EffectState>(*e)
                .is_some_and(|s| s.0.live() > 20)
        })
    });
    for e in [by_file, by_name] {
        assert_eq!(colour(state(&app, e)), RED * 2.0);
        assert_eq!(state(&app, e).batches()[0].particle(0)[7], 0.2);
    }
    // The file changes (a bigger authored size): the running effects take it, keep their
    // particles and their values.
    let mut bigger = sparks("embers");
    bigger.emitters[0].size = Prop::Const(0.3);
    std::fs::write(&file, io::to_ron(&bigger).unwrap()).unwrap();
    until(&mut app, "the reload", |app| {
        [by_file, by_name]
            .iter()
            .all(|e| state(app, *e).def().emitters[0].size == Prop::Const(0.3))
    });
    app.update();
    for e in [by_file, by_name] {
        let fx = state(&app, e);
        assert_eq!(fx.epoch(), 0, "kept");
        assert!(fx.live() > 20);
        assert_eq!(colour(fx), RED * 2.0);
        assert_eq!(fx.batches()[0].particle(0)[7], 0.6, "the new size, times 2");
        assert_eq!(fx.controls().get("size"), Some(ControlValue::Slider(2.0)));
    }
    // A reload without the `size` control: that value does nothing now and is reported; the
    // colour still applies.
    let mut fewer = bigger.clone();
    fewer.controls.retain(|c| c.name != "size");
    std::fs::write(&file, io::to_ron(&fewer).unwrap()).unwrap();
    until(&mut app, "the second reload", |app| {
        [by_file, by_name]
            .iter()
            .all(|e| state(app, *e).def().controls.len() == 2)
    });
    app.update();
    for e in [by_file, by_name] {
        let fx = state(&app, e);
        assert_eq!(colour(fx), RED * 2.0);
        assert_eq!(fx.batches()[0].particle(0)[7], 0.3);
    }
    let reported: Vec<_> = app
        .world()
        .resource::<EffectBakes>()
        .reported()
        .map(|(e, c, k)| (e.to_string(), c.to_string(), k))
        .collect();
    assert_eq!(
        reported,
        vec![(
            "embers".to_string(),
            "size".to_string(),
            ControlIssueKind::Unknown
        )]
    );
}

// spec: SFX-237
#[test]
fn a_spawned_effect_takes_its_spawner_s_values_and_targets() {
    let mut app = app();
    // The spawner: a burst whose particles die after 0.15 s, each death spawning `puff`.
    let mut e = EmitterDef::new("e")
        .rate(0.0)
        .lifetime(0.15, 0.0)
        .burst(Burst {
            time: 0.0,
            count: 2,
            ..Burst::default()
        });
    e.spawn_effects = vec![EffectSpawn {
        on: SpawnOn::Death,
        effect: "puff".into(),
        ..EffectSpawn::default()
    }];
    let rocket = EffectDef::new("rocket")
        .emitter(e)
        .control(
            Control::color("color", "Colour", Vec3::ONE)
                .target(ControlTarget::set("effect.quick.color")),
        )
        .control(
            Control::slider("height", "Height", (0.0, 4.0), 1.0)
                .target(ControlTarget::multiply("e.speed")),
        );
    app.register_effect(rocket);
    // The spawned effect: sparks with a colour control of the same name, one shot.
    let mut puff = sparks("puff");
    puff.duration = Some(1.0);
    app.register_effect(puff);
    let values = EffectControls::new()
        .color("color", RED)
        .slider("height", 2.0);
    let targets = EffectTargets::point(Vec3::new(1.0, 2.0, 3.0));
    app.world_mut()
        .spawn((ParticleEffect::named("rocket"), values.clone(), targets));
    for _ in 0..20 {
        app.update();
    }
    let mut q = app
        .world_mut()
        .query_filtered::<(Entity, &EffectControls, &EffectTargets, &EffectDepth), With<DespawnWhenFinished>>();
    let spawned: Vec<(Entity, EffectControls, EffectTargets, u8)> = q
        .iter(app.world())
        .map(|(e, c, t, d)| (e, c.clone(), *t, d.0))
        .collect();
    assert_eq!(spawned.len(), 2);
    for (e, c, t, depth) in &spawned {
        // The spawner's values and targets, as they are.
        assert_eq!((c, t, *depth), (&values, &targets, 1));
        // By name, for the controls its own definition has: red sparks.
        let fx = state(&app, *e);
        assert!(fx.live() > 0);
        assert_eq!(colour(fx), RED * 2.0);
        assert_eq!(fx.targets()[0], Some(Vec3::new(1.0, 2.0, 3.0)));
    }
    // `height` is the rocket's alone: nothing is reported for the spawned effect.
    assert_eq!(app.world().resource::<EffectBakes>().reported().count(), 0);
}

// spec: SFX-237, SFX-234
#[test]
fn despawned_entities_let_their_bakes_go() {
    let mut app = app();
    app.register_effect(sparks("sparks"));
    let all: Vec<Entity> = (0..80)
        .map(|k| {
            app.world_mut()
                .spawn((
                    ParticleEffect::named("sparks"),
                    EffectControls::new().slider("size", 1.5 + 0.01 * k as f32),
                ))
                .id()
        })
        .collect();
    app.update();
    assert_eq!(app.world().resource::<EffectBakes>().cache().len(), 80);
    for e in all {
        app.world_mut().entity_mut(e).despawn();
    }
    app.update();
    // The next bake drops those nobody runs, but for the few used last.
    app.world_mut().spawn((
        ParticleEffect::named("sparks"),
        EffectControls::new().slider("size", 3.5),
    ));
    app.update();
    assert_eq!(
        app.world().resource::<EffectBakes>().cache().len(),
        MAX_IDLE_BAKES + 1
    );
}

// spec: SFX-239
#[test]
fn lightning_arc_reaches_for_target_0_and_is_itself_without_one() {
    let mut app = app();
    // The shipped file (not a built-in: an app loads it with `EffectFilesPlugin`).
    let path = Path::new(bevy_simple_effects::effects::DIR).join("lightning_arc.effect.ron");
    let def = io::from_ron(&std::fs::read_to_string(path).unwrap()).unwrap();
    app.register_effect(def.clone());
    let index = |name: &str| def.emitters.iter().position(|e| e.name == name).unwrap();
    // The far end's four vectors follow target 0; nothing else does.
    for (name, point) in [
        ("glow", FollowPoint::BeamEnd),
        ("core", FollowPoint::BeamEnd),
        ("flare_b", FollowPoint::Offset),
        ("sparks_b", FollowPoint::Offset),
    ] {
        let follow = &def.emitters[index(name)].follow;
        assert_eq!(follow.len(), 1, "{name}");
        assert_eq!((follow[0].point, follow[0].target), (point, 0), "{name}");
    }
    for name in ["flare_a", "sparks_a"] {
        assert!(def.emitters[index(name)].follow.is_empty(), "{name}");
    }
    // Without a target it is the effect it was: the same definition without the follows.
    let mut before = def.clone();
    before.name = "lightning_arc_before".into();
    for e in before.emitters.iter_mut() {
        e.follow.clear();
    }
    app.register_effect(before);
    let at = Transform::from_xyz(0.5, 1.0, -2.0).with_rotation(Quat::from_rotation_x(0.4));
    let plain = app
        .world_mut()
        .spawn((ParticleEffect::named("lightning_arc").with_seed(9), at))
        .id();
    let was = app
        .world_mut()
        .spawn((
            ParticleEffect::named("lightning_arc_before").with_seed(9),
            at,
        ))
        .id();
    // With one: the arc runs from the entity's origin to the target.
    let target = app
        .world_mut()
        .spawn(Transform::from_xyz(3.0, 2.0, 5.0))
        .id();
    let aimed = app
        .world_mut()
        .spawn((
            ParticleEffect::named("lightning_arc").with_seed(9),
            EffectTargets::entity(target),
            at,
        ))
        .id();
    // And one with its `length` control at another value besides: the target decides.
    let short = app
        .world_mut()
        .spawn((
            ParticleEffect::named("lightning_arc").with_seed(9),
            EffectTargets::entity(target),
            EffectControls::new().slider("length", 2.0),
            at,
        ))
        .id();
    let mut sparks_seen = 0;
    for frame in 0..90 {
        // The target wanders, then stands for the last half second.
        let t = frame.min(60) as f32;
        let p = Vec3::new(3.0 + (t * 0.1).sin(), 2.0, 5.0 - 0.02 * t);
        app.world_mut()
            .get_mut::<Transform>(target)
            .unwrap()
            .translation = p;
        app.update();
        assert_eq!(
            batch_bits(state(&app, plain)),
            batch_bits(state(&app, was)),
            "frame {frame}"
        );
        for band in ["glow", "core"] {
            let e = index(band);
            assert!(
                place(state(&app, short), e, 0).distance(p) < 1e-4,
                "{band} frame {frame}: `length` does nothing with a target"
            );
        }
        let fx = state(&app, aimed);
        // The far sparks are thrown from the target: one born this frame is within its
        // shape's radius of it.
        let sparks = fx.pool(index("sparks_b"));
        if let Some(newest) = sparks.position.last()
            && sparks.age[sparks.len() - 1] < 0.016
        {
            sparks_seen += 1;
            assert!(newest.distance(p) < 0.2, "frame {frame}: {newest:?}");
        }
        for band in ["glow", "core"] {
            // SFX-223: the band's main line is its first 29 joints, from the far end (joint
            // 0) to the origin; the taper holds both ends.
            let e = index(band);
            assert!(place(fx, e, 0).distance(p) < 1e-4, "{band} frame {frame}");
            assert!(
                place(fx, e, 28).distance(Vec3::new(0.5, 1.0, -2.0)) < 1e-4,
                "{band} frame {frame}"
            );
        }
        // The far flare is born at the target (its newest particle, when it is this frame's:
        // younger than the frame).
        let flare = fx.pool(index("flare_b"));
        if let Some(newest) = flare.position.last()
            && flare.age[flare.len() - 1] < 0.016
        {
            assert!(newest.distance(p) < 0.05, "frame {frame}: {newest:?}");
        }
    }
    assert!(sparks_seen > 3, "{sparks_seen}");
    let fx = state(&app, aimed);
    assert!(!fx.pool(index("flare_b")).is_empty());
    assert!(!fx.pool(index("sparks_b")).is_empty());
    // The near end stays at the origin.
    for p in &fx.pool(index("flare_a")).position {
        assert!(p.distance(Vec3::new(0.5, 1.0, -2.0)) < 0.05);
    }
    // Its light on the far flare is at the target's end, not 4 units along the entity's +Z.
    let lights = fx.lights();
    assert_eq!(lights.len(), 2);
    let far = lights[1].position;
    let p = app.world().get::<Transform>(target).unwrap().translation;
    assert!(far.distance(p) < 0.3, "{far:?} for {p:?}");
    // The description says how to aim it.
    assert!(
        def.description.contains("EffectTargets"),
        "{}",
        def.description
    );
    assert!(def.description.contains("target 0"));
}

// spec: SFX-237
#[test]
fn removing_the_values_gives_the_definitions_back_and_keeps_the_particles() {
    let mut app = app();
    app.register_effect(sparks("sparks"));
    let world = app.world_mut();
    let red = world
        .spawn((
            ParticleEffect::named("sparks").with_seed(5),
            EffectControls::new().color("color", RED),
        ))
        .id();
    let plain = world
        .spawn(ParticleEffect::named("sparks").with_seed(5))
        .id();
    for _ in 0..20 {
        app.update();
    }
    assert_ne!(colour(state(&app, red)), colour(state(&app, plain)));
    let live = state(&app, red).live();
    assert!(live > 10);
    // A buff ends: the game removes the component.
    app.world_mut().entity_mut(red).remove::<EffectControls>();
    app.update();
    // The definition's colour again, the particles kept (one more frame's births), and the
    // required component is back, empty.
    assert_eq!(colour(state(&app, red)), colour(state(&app, plain)));
    assert!(state(&app, red).live() >= live);
    assert!(state(&app, red).controls().is_empty());
    assert_eq!(
        app.world().get::<EffectControls>(red),
        Some(&EffectControls::default())
    );
    // A despawn removes it for good.
    app.world_mut().despawn(red);
    app.update();
    assert!(app.world().get_entity(red).is_err());
}

/// `sparks` with a spread on its size and colour (SFX-273).
fn varied_sparks(name: &str) -> EffectDef {
    let mut def = sparks(name);
    def.controls[0].vary = Vary::color(30.0, 0.2);
    def.controls[1].vary = Vary::amount(0.5);
    def
}

// spec: SFX-276, SFX-275
#[test]
fn entities_run_the_variant_of_their_seed_and_exact_ones_the_centre() {
    let mut app = app();
    app.register_effect(varied_sparks("sparks"));
    let def = app
        .world()
        .resource::<EffectRegistry>()
        .get("sparks")
        .unwrap()
        .clone();
    let world = app.world_mut();
    let seeded: Vec<(u64, Entity)> = (0..16u64)
        .map(|s| {
            (
                s,
                world
                    .spawn(ParticleEffect::named("sparks").with_seed(s))
                    .id(),
            )
        })
        .collect();
    let twin = world
        .spawn(ParticleEffect::named("sparks").with_seed(3))
        .id();
    let exact = world
        .spawn((
            ParticleEffect::named("sparks").with_seed(3),
            EffectControls::new().exact(),
        ))
        .id();
    for _ in 0..10 {
        app.update();
    }
    // Each entity is the core's instance of its seed: its variant and what it runs.
    let mut variants = std::collections::BTreeSet::new();
    for (s, e) in &seeded {
        let fx = state(&app, *e);
        let alone = EffectInstance::new(def.clone(), *s);
        assert_eq!(fx.variant(), alone.variant(), "{s}");
        assert_eq!(fx.running(), alone.running(), "{s}");
        variants.insert(fx.variant().unwrap());
    }
    assert_eq!(variants.len(), 4, "four variants among sixteen seeds");
    // The same seed: the same bake. At most one bake per variant.
    assert!(Arc::ptr_eq(
        state(&app, twin).running(),
        state(&app, seeded[3].1).running()
    ));
    assert_eq!(bakes(&app), 4);
    // Exact: the definition itself, drawn as the centre.
    assert_eq!(state(&app, exact).variant(), None);
    assert!(Arc::ptr_eq(state(&app, exact).running(), &def));
    assert_ne!(state(&app, exact).running(), state(&app, twin).running());
    // A game turns the variance off on a running entity: the centre, the particles kept.
    let live = state(&app, twin).live();
    app.world_mut()
        .entity_mut(twin)
        .insert(EffectControls::new().exact());
    app.update();
    assert_eq!(state(&app, twin).variant(), None);
    assert!(Arc::ptr_eq(state(&app, twin).running(), &def));
    assert!(state(&app, twin).live() >= live);
    assert!(state(&app, twin).controls().is_exact());
    // And on again: its variant back, from the cache.
    app.world_mut()
        .entity_mut(twin)
        .insert(EffectControls::new());
    app.update();
    assert!(Arc::ptr_eq(
        state(&app, twin).running(),
        state(&app, seeded[3].1).running()
    ));
    assert_eq!(bakes(&app), 4);
}

// spec: SFX-276
#[test]
fn spawned_effects_roll_their_own_variants_and_take_exact_from_their_spawner() {
    for exact in [false, true] {
        let mut app = app();
        let mut e = EmitterDef::new("e")
            .rate(0.0)
            .lifetime(0.15, 0.0)
            .burst(Burst {
                time: 0.0,
                count: 6,
                ..Burst::default()
            });
        e.spawn_effects = vec![EffectSpawn {
            on: SpawnOn::Death,
            effect: "puff".into(),
            limit: 6,
            ..EffectSpawn::default()
        }];
        app.register_effect(EffectDef::new("rocket").emitter(e));
        let mut puff = varied_sparks("puff");
        puff.duration = Some(1.0);
        app.register_effect(puff);
        let puff = app
            .world()
            .resource::<EffectRegistry>()
            .get("puff")
            .unwrap()
            .clone();
        let controls = if exact {
            EffectControls::new().exact()
        } else {
            EffectControls::new()
        };
        app.world_mut()
            .spawn((ParticleEffect::named("rocket"), controls.clone()));
        for _ in 0..20 {
            app.update();
        }
        let mut q = app
            .world_mut()
            .query_filtered::<(Entity, &ParticleEffect, &EffectControls), With<DespawnWhenFinished>>();
        let spawned: Vec<(Entity, u64, EffectControls)> = q
            .iter(app.world())
            .map(|(e, p, c)| (e, p.seed, c.clone()))
            .collect();
        assert_eq!(spawned.len(), 6);
        let mut variants = std::collections::BTreeSet::new();
        for (e, seed, c) in &spawned {
            assert_eq!(c, &controls);
            let fx = state(&app, *e);
            if exact {
                assert_eq!(fx.variant(), None);
            } else {
                let want = quick::variant(&puff, *seed, &ControlValues::new());
                assert_eq!(fx.variant(), want, "{seed}");
                variants.insert(fx.variant().unwrap());
            }
        }
        if !exact {
            assert!(
                variants.len() > 1,
                "six spawned puffs, one look: {variants:?}"
            );
        }
    }
}

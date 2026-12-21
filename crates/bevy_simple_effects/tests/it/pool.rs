//! Warm-ups and pools of effects, headless (spec docs/spec.md SFX-290, SFX-292..SFX-296): the
//! pipelines' side of a warm-up is in the GPU tests (gpu.rs).

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::simple_effects::{
    Burst, Control, ControlTarget, EffectDef, EffectSpawn, EmitterDef, Prop, Simulation, SpawnOn,
};
use bevy_simple_effects::{
    DespawnWhenFinished, EffectControls, EffectDepth, EffectIdle, EffectInputs, EffectPool,
    EffectRegistry, EffectState, EffectWarmUp, EffectWarmed, EmitterDraws, FireEffect,
    ParticleEffect, PoolFull, PoolMembers, PooledIn, SimpleEffectsPlugin, effects_warm,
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
        1.0 / 30.0,
    )));
    app.update();
    app
}

/// A burst of `count` at 0 that lives `life` s, finished after `duration`.
fn pop(name: &str, count: u32, life: f32, duration: Option<f32>) -> EffectDef {
    let mut def = EffectDef::new(name).emitter(
        EmitterDef::new("e")
            .rate(Prop::Const(0.0))
            .speed(Prop::Const(1.0), 0.5)
            .lifetime(Prop::Const(life), 0.0)
            .burst(Burst {
                time: 0.0,
                count,
                ..Burst::default()
            })
            .capacity(64),
    );
    def.duration = duration;
    def
}

/// The preset `name` from its file, registered.
fn preset(app: &mut App, name: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("assets/effects/{name}.effect.ron"));
    let text = std::fs::read_to_string(&path).unwrap();
    let def = bevy_simple_effects::simple_effects::io::from_ron(&text).unwrap();
    register(app, def);
}

fn register(app: &mut App, def: EffectDef) {
    app.world_mut().resource_mut::<EffectRegistry>().insert(def);
}

fn members(app: &App, pool: Entity) -> Vec<Entity> {
    app.world()
        .get::<PoolMembers>(pool)
        .map(|m| m.iter().collect())
        .unwrap_or_default()
}

fn idle(app: &App, e: Entity) -> bool {
    app.world().get::<EffectIdle>(e).is_some()
}

/// An effect's batches and live counts, bit for bit.
fn bits(app: &App, e: Entity) -> Vec<(u32, Vec<u32>)> {
    let state = app.world().get::<EffectState>(e).unwrap();
    state
        .0
        .batches()
        .iter()
        .map(|b| (b.count, b.data.iter().map(|x| x.to_bits()).collect()))
        .collect()
}

fn draws(app: &App, e: Entity) -> Vec<Entity> {
    app.world()
        .get::<EmitterDraws>(e)
        .map(|d| d.iter().collect())
        .unwrap_or_default()
}

// spec: SFX-292
#[test]
fn a_pool_makes_its_idle_warming_members_and_takes_them_with_it() {
    let mut app = app();
    register(&mut app, pop("pop", 8, 0.3, Some(0.5)));
    let layers = RenderLayers::layer(3);
    let pool = app
        .world_mut()
        .spawn((
            EffectPool::named("pop", 4),
            layers.clone(),
            Transform::from_xyz(5.0, 0.0, 0.0),
        ))
        .id();
    app.world_mut().flush();
    let list = members(&app, pool);
    assert_eq!(list.len(), 4);
    for &m in &list {
        let w = app.world();
        assert_eq!(w.get::<PooledIn>(m), Some(&PooledIn(pool)));
        assert!(idle(&app, m));
        assert!(w.get::<EffectWarmUp>(m).is_some());
        assert_eq!(w.get::<ParticleEffect>(m).unwrap().name, "pop");
        assert_eq!(w.get::<RenderLayers>(m), Some(&layers));
        // A root at the origin, not under the pool.
        assert_eq!(w.get::<Transform>(m), Some(&Transform::default()));
        assert!(w.get::<ChildOf>(m).is_none());
    }
    // Inserted again: new members, the old ones gone.
    app.world_mut()
        .entity_mut(pool)
        .insert(EffectPool::named("pop", 2));
    app.world_mut().flush();
    let again = members(&app, pool);
    assert_eq!(again.len(), 2);
    for m in list {
        assert!(app.world().get_entity(m).is_err(), "old member despawned");
    }
    app.world_mut().entity_mut(pool).despawn();
    for m in again {
        assert!(
            app.world().get_entity(m).is_err(),
            "despawned with its pool"
        );
    }
}

#[derive(Resource, Default)]
struct Warmed(Vec<Entity>);

// spec: SFX-290
#[test]
fn without_rendering_an_effect_is_warm_once_it_is_built() {
    let mut app = app();
    app.init_resource::<Warmed>()
        .add_observer(|w: On<EffectWarmed>, mut seen: ResMut<Warmed>| seen.0.push(w.entity));
    register(&mut app, pop("pop", 8, 0.3, Some(0.5)));
    let ready = app.world_mut().register_system(effects_warm);
    let fx = app
        .world_mut()
        .spawn((ParticleEffect::named("pop"), EffectWarmUp))
        .id();
    // Not registered: it waits for its definition.
    let waiting = app
        .world_mut()
        .spawn((ParticleEffect::named("later"), EffectWarmUp))
        .id();
    assert!(!app.world_mut().run_system(ready).unwrap());
    app.update();
    assert!(app.world().get::<EffectWarmUp>(fx).is_none());
    assert_eq!(app.world().resource::<Warmed>().0, vec![fx]);
    assert!(app.world().get::<EffectWarmUp>(waiting).is_some());
    assert!(!app.world_mut().run_system(ready).unwrap());
    register(&mut app, pop("later", 8, 0.3, Some(0.5)));
    for _ in 0..2 {
        app.update();
    }
    assert!(app.world().get::<EffectWarmUp>(waiting).is_none());
    assert_eq!(app.world().resource::<Warmed>().0, vec![fx, waiting]);
    assert!(app.world_mut().run_system(ready).unwrap());
}

// spec: SFX-290, SFX-293
#[test]
fn a_warm_idle_effect_s_draws_sleep() {
    let mut app = app();
    register(&mut app, pop("pop", 8, 0.3, Some(0.5)));
    let fx = app
        .world_mut()
        .spawn((ParticleEffect::named("pop"), EffectWarmUp, EffectIdle))
        .id();
    app.update();
    // Headless it is warm after its first frame; idle, its draws sleep that same frame.
    assert!(app.world().get::<EffectWarmUp>(fx).is_none());
    let list = draws(&app, fx);
    assert_eq!(list.len(), 1);
    for d in list {
        assert_eq!(app.world().get::<Visibility>(d), Some(&Visibility::Hidden));
    }
}

// spec: SFX-293
#[test]
fn an_idle_effect_is_neither_updated_nor_shown_nor_read() {
    let mut app = app();
    register(&mut app, pop("pop", 8, 2.0, Some(3.0)));
    let fx = app.world_mut().spawn(ParticleEffect::named("pop")).id();
    for _ in 0..5 {
        app.update();
    }
    let age = app.world().get::<EffectState>(fx).unwrap().0.age();
    let before = bits(&app, fx);
    assert!(before[0].0 > 0, "particles alive");
    app.world_mut().entity_mut(fx).insert(EffectIdle);
    for _ in 0..10 {
        app.update();
    }
    let state = app.world().get::<EffectState>(fx).unwrap();
    assert_eq!(state.0.age(), age, "not updated");
    assert_eq!(bits(&app, fx), before, "its particles as they were");
    for d in draws(&app, fx) {
        assert_eq!(app.world().get::<Visibility>(d), Some(&Visibility::Hidden));
    }
    // Removed: it runs on from where it was.
    app.world_mut().entity_mut(fx).remove::<EffectIdle>();
    app.update();
    let state = app.world().get::<EffectState>(fx).unwrap();
    assert!(state.0.age() > age);
    for d in draws(&app, fx) {
        assert_eq!(
            app.world().get::<Visibility>(d),
            Some(&Visibility::Inherited)
        );
    }
}

// spec: SFX-293
#[test]
fn an_idle_effect_s_last_spawns_are_not_spawned_again() {
    let mut app = app();
    let mut parent = pop("parent", 3, 0.05, Some(0.2));
    parent.emitters[0].spawn_effects = vec![EffectSpawn {
        on: SpawnOn::Death,
        effect: "puff".into(),
        ..EffectSpawn::default()
    }];
    register(&mut app, parent);
    register(&mut app, pop("puff", 1, 0.1, Some(0.1)));
    let fx = app.world_mut().spawn(ParticleEffect::named("parent")).id();
    let spawned = |app: &mut App| {
        app.world_mut()
            .query_filtered::<(), With<DespawnWhenFinished>>()
            .iter(app.world())
            .count()
    };
    // Up to the frame its particles die: then idle at once.
    let mut frames = 0;
    while app
        .world()
        .get::<EffectState>(fx)
        .is_none_or(|s| s.0.effect_spawns().is_empty())
    {
        app.update();
        frames += 1;
        assert!(frames < 30);
    }
    let once = spawned(&mut app);
    assert_eq!(once, 3);
    app.world_mut().entity_mut(fx).insert(EffectIdle);
    app.update();
    // The puffs of that frame were spawned once; none more.
    assert!(spawned(&mut app) <= once);
}

/// Fires `pool` at `at` with `seed`, `controls` and spawns the like of it as a new entity in the
/// same frame; returns the member fired and the new entity.
fn fire_and_spawn(
    app: &mut App,
    pool: Entity,
    name: &str,
    at: Vec3,
    seed: u64,
    controls: EffectControls,
) -> (Entity, Entity) {
    let transform = Transform::from_translation(at);
    let inputs = EffectInputs::intensity(0.8);
    let idle_before: Vec<Entity> = members(app, pool)
        .into_iter()
        .filter(|&m| idle(app, m))
        .collect();
    app.world_mut().trigger(
        FireEffect::new(pool, transform)
            .with_seed(seed)
            .with_inputs(inputs)
            .with_controls(controls.clone()),
    );
    let fresh = app
        .world_mut()
        .spawn((
            ParticleEffect::named(name).with_seed(seed),
            transform,
            inputs,
            controls,
        ))
        .id();
    app.world_mut().flush();
    let member = idle_before
        .into_iter()
        .find(|&m| !idle(app, m))
        .expect("an idle member fired");
    (member, fresh)
}

// spec: SFX-294
#[test]
fn a_fired_member_gives_the_particles_of_a_new_effect_bit_for_bit() {
    for name in ["crit_hit", "fire_impact", "death_poof"] {
        let mut app = app();
        preset(&mut app, name);
        let pool = app.world_mut().spawn(EffectPool::named(name, 2)).id();
        app.update();
        let controls = EffectControls::new();
        // Twice from the same member: fired, finished, back, fired again with other seeds.
        for (round, seed) in [(0, 17_u64), (1, 4242)] {
            let at = Vec3::new(round as f32 * 3.0, 1.0, -2.0);
            let (member, fresh) = fire_and_spawn(&mut app, pool, name, at, seed, controls.clone());
            let kept = draws(&app, member);
            let mut frames = 0;
            loop {
                app.update();
                assert_eq!(
                    bits(&app, member),
                    bits(&app, fresh),
                    "{name} round {round} frame {frames}"
                );
                frames += 1;
                if idle(&app, member) {
                    break;
                }
                assert!(frames < 600, "{name}: finishes");
            }
            assert_eq!(draws(&app, member), kept, "{name}: the draws are kept");
            app.world_mut().entity_mut(fresh).despawn();
        }
    }
}

// spec: SFX-294
#[test]
fn firing_rolls_the_variant_of_the_seed_and_takes_the_controls() {
    let mut app = app();
    preset(&mut app, "crit_hit");
    let pool = app.world_mut().spawn(EffectPool::named("crit_hit", 1)).id();
    app.update();
    let control = app
        .world()
        .resource::<EffectRegistry>()
        .get("crit_hit")
        .unwrap()
        .controls
        .iter()
        .find(|c| !c.vary.is_none())
        .map(|c| c.name.clone())
        .expect("crit_hit varies");
    let controls = EffectControls::new().slider(control, 0.5);
    let (member, fresh) = fire_and_spawn(&mut app, pool, "crit_hit", Vec3::ZERO, 99, controls);
    app.update();
    let a = app.world().get::<EffectState>(member).unwrap();
    let b = app.world().get::<EffectState>(fresh).unwrap();
    assert_eq!(a.0.variant(), b.0.variant());
    assert_eq!(a.0.controls(), b.0.controls());
    assert_eq!(a.0.seed(), 99);
    assert_eq!(bits(&app, member), bits(&app, fresh));
}

// spec: SFX-294
#[test]
fn a_full_pool_grows_takes_its_oldest_or_skips() {
    for when_full in [PoolFull::Grow, PoolFull::Oldest, PoolFull::Skip] {
        let mut app = app();
        register(&mut app, pop("pop", 8, 5.0, Some(6.0)));
        let pool = app
            .world_mut()
            .spawn(EffectPool::named("pop", 2).when_full(when_full))
            .id();
        app.update();
        let first = members(&app, pool);
        for k in 0..2 {
            app.world_mut().trigger(
                FireEffect::new(pool, Transform::from_xyz(k as f32, 0.0, 0.0)).with_seed(k),
            );
            app.update();
            app.update();
        }
        assert!(first.iter().all(|&m| !idle(&app, m)), "both running");
        app.world_mut()
            .trigger(FireEffect::new(pool, Transform::from_xyz(9.0, 0.0, 0.0)).with_seed(9));
        app.update();
        let now = members(&app, pool);
        let state = |app: &App, m: Entity| app.world().get::<EffectState>(m).unwrap().0.seed();
        match when_full {
            PoolFull::Grow => {
                assert_eq!(now.len(), 3);
                assert_eq!(state(&app, now[2]), 9);
                assert_eq!(
                    app.world().get::<Transform>(now[2]).unwrap().translation.x,
                    9.0
                );
                assert!(app.world().get::<EffectWarmUp>(now[2]).is_none());
            }
            PoolFull::Oldest => {
                assert_eq!(now, first);
                // The first fired is the oldest: it starts again.
                assert_eq!(state(&app, first[0]), 9);
                assert_eq!(state(&app, first[1]), 1);
            }
            PoolFull::Skip => {
                assert_eq!(now, first);
                assert_eq!(state(&app, first[0]), 0);
                assert_eq!(state(&app, first[1]), 1);
            }
        }
    }
}

// spec: SFX-295
#[test]
fn a_finished_member_goes_back_to_its_pool() {
    let mut app = app();
    register(&mut app, pop("pop", 8, 0.2, Some(0.3)));
    let pool = app.world_mut().spawn(EffectPool::named("pop", 1)).id();
    app.update();
    let member = members(&app, pool)[0];
    app.world_mut()
        .trigger(FireEffect::new(pool, Transform::default()));
    app.update();
    assert!(!idle(&app, member));
    assert!(bits(&app, member)[0].0 > 0);
    for _ in 0..20 {
        app.update();
    }
    assert!(idle(&app, member), "back in the pool");
    assert!(app.world().get_entity(member).is_ok(), "not despawned");
    assert!(app.world().get::<EffectDepth>(member).is_none());
    // Fired again, it is the one taken (no growth).
    app.world_mut()
        .trigger(FireEffect::new(pool, Transform::default()));
    app.update();
    assert!(!idle(&app, member));
    assert_eq!(members(&app, pool), vec![member]);
}

// spec: SFX-296
#[test]
fn spawned_effects_are_fired_from_a_pool_of_their_name() {
    let mut app = app();
    let mut parent = pop("parent", 3, 0.05, Some(0.2));
    parent.emitters[0].spawn_effects = vec![EffectSpawn {
        on: SpawnOn::Death,
        effect: "puff".into(),
        ..EffectSpawn::default()
    }];
    register(&mut app, parent);
    register(&mut app, pop("puff", 1, 0.1, Some(0.1)));
    let pool = app.world_mut().spawn(EffectPool::named("puff", 2)).id();
    app.update();
    app.world_mut().spawn((
        ParticleEffect::named("parent"),
        Transform::from_xyz(0.0, 2.0, 0.0),
    ));
    let mut fired_max = 0;
    for _ in 0..20 {
        app.update();
        let running: Vec<Entity> = members(&app, pool)
            .into_iter()
            .filter(|&m| !idle(&app, m))
            .collect();
        fired_max = fired_max.max(running.len());
        for m in running {
            assert_eq!(app.world().get::<EffectDepth>(m), Some(&EffectDepth(1)));
            assert!(app.world().get::<Transform>(m).unwrap().translation.y != 0.0);
        }
        let loose = app
            .world_mut()
            .query_filtered::<(), With<DespawnWhenFinished>>()
            .iter(app.world())
            .count();
        assert_eq!(loose, 0, "nothing spawned outside the pool");
    }
    // Three deaths at once, two members: the pool grew to three.
    assert_eq!(fired_max, 3);
    assert_eq!(members(&app, pool).len(), 3);
    // All back, without a depth.
    for m in members(&app, pool) {
        assert!(idle(&app, m));
        assert!(app.world().get::<EffectDepth>(m).is_none());
    }
}

// spec: SFX-294
#[test]
fn firing_an_entity_without_a_pool_does_nothing() {
    let mut app = app();
    let e = app.world_mut().spawn_empty().id();
    let before = app.world().entities().len();
    app.world_mut()
        .trigger(FireEffect::new(e, Transform::default()));
    app.update();
    assert_eq!(app.world().entities().len(), before);
}

// spec: SFX-294
#[test]
fn two_fires_before_their_commands_are_applied_take_two_members() {
    let mut app = app();
    register(&mut app, pop("pop", 8, 1.0, Some(1.5)));
    let pool = app.world_mut().spawn(EffectPool::named("pop", 2)).id();
    app.update();
    // `World::trigger` does not apply the observer's commands in between.
    app.world_mut()
        .trigger(FireEffect::new(pool, Transform::from_xyz(1.0, 0.0, 0.0)).with_seed(1));
    app.world_mut()
        .trigger(FireEffect::new(pool, Transform::from_xyz(2.0, 0.0, 0.0)).with_seed(2));
    app.world_mut().flush();
    let list = members(&app, pool);
    assert_eq!(list.len(), 2, "no growth");
    let seeds: Vec<u64> = list
        .iter()
        .map(|&m| app.world().get::<EffectState>(m).unwrap().0.seed())
        .collect();
    assert_eq!(seeds, vec![1, 2]);
    assert!(list.iter().all(|&m| !idle(&app, m)));
}

// spec: SFX-294
#[test]
fn a_fired_member_whose_draws_do_not_fit_is_built_anew() {
    let mut app = app();
    // A GPU emitter a control moves onto the CPU (a palette keeps it there, SFX-146): a run
    // its draws do not fit (`same_layout`).
    let mut def = pop("tinted", 8, 0.2, Some(0.3));
    def.emitters[0].simulation = Simulation::Gpu;
    def.controls.push(
        Control::slider("tint", "Tint", (0.0, 1.0), 0.0)
            .target(ControlTarget::set("e.palette.amount")),
    );
    register(&mut app, def);
    let pool = app.world_mut().spawn(EffectPool::named("tinted", 1)).id();
    app.update();
    let [member] = members(&app, pool)[..] else {
        panic!("one member");
    };
    let mut kept = draws(&app, member);
    assert_eq!(kept.len(), 1);
    // Off its default and back: built anew each time, then frame for frame a new effect's.
    for (round, tint) in [(0, 0.5_f32), (1, 0.0)] {
        let controls = EffectControls::new().slider("tint", tint);
        let at = Vec3::new(round as f32, 0.0, 0.0);
        let (fired, fresh) = fire_and_spawn(&mut app, pool, "tinted", at, 7 + round, controls);
        assert_eq!(fired, member);
        let mut frames = 0;
        loop {
            app.update();
            assert_eq!(
                bits(&app, member),
                bits(&app, fresh),
                "round {round} frame {frames}"
            );
            if frames == 0 {
                let now = draws(&app, member);
                assert_eq!(now.len(), 1);
                assert_ne!(now, kept, "round {round}: the draws are made again");
                kept = now;
            }
            frames += 1;
            if idle(&app, member) {
                break;
            }
            assert!(frames < 600, "finishes");
        }
        assert_eq!(members(&app, pool), vec![member], "back in its pool");
        app.world_mut().entity_mut(fresh).despawn();
    }
}

// spec: SFX-294
#[test]
fn a_full_pool_with_two_members_as_old_restarts_the_first() {
    let mut app = app();
    register(&mut app, pop("pop", 8, 5.0, Some(6.0)));
    let pool = app
        .world_mut()
        .spawn(EffectPool::named("pop", 2).when_full(PoolFull::Oldest))
        .id();
    app.update();
    // Both fired in one frame: their instances are as old.
    app.world_mut()
        .trigger(FireEffect::new(pool, Transform::IDENTITY).with_seed(1));
    app.world_mut()
        .trigger(FireEffect::new(pool, Transform::IDENTITY).with_seed(2));
    app.update();
    app.update();
    let list = members(&app, pool);
    let age = |app: &App, m: Entity| app.world().get::<EffectState>(m).unwrap().0.age();
    assert_eq!(age(&app, list[0]).to_bits(), age(&app, list[1]).to_bits());
    app.world_mut()
        .trigger(FireEffect::new(pool, Transform::IDENTITY).with_seed(9));
    app.update();
    let seeds: Vec<u64> = list
        .iter()
        .map(|&m| app.world().get::<EffectState>(m).unwrap().0.seed())
        .collect();
    assert_eq!(seeds, vec![9, 2]);
}

/// The `GlobalTransform` effects have right after the update's spawns and fires.
#[derive(Resource, Default)]
struct Placed(Vec<(String, Vec3)>);

fn note_placed(
    mut placed: ResMut<Placed>,
    fresh: Query<(&ParticleEffect, &GlobalTransform), Changed<Transform>>,
) {
    placed
        .0
        .extend(fresh.iter().map(|(e, g)| (e.name.clone(), g.translation())));
}

// spec: SFX-294, SFX-296
#[test]
fn fired_and_spawned_effects_stand_at_their_place_in_the_frame_they_start() {
    use bevy_simple_effects::SimpleEffectsSystems;
    for pooled in [true, false] {
        let mut app = app();
        app.init_resource::<Placed>().add_systems(
            PostUpdate,
            note_placed
                .after(SimpleEffectsSystems::Update)
                .before(SimpleEffectsSystems::Upload),
        );
        let mut parent = pop("parent", 1, 0.05, Some(0.2));
        parent.emitters[0].spawn_effects = vec![EffectSpawn {
            on: SpawnOn::Death,
            effect: "puff".into(),
            ..EffectSpawn::default()
        }];
        register(&mut app, parent);
        register(&mut app, pop("puff", 1, 0.1, Some(0.1)));
        if pooled {
            app.world_mut().spawn(EffectPool::named("puff", 1));
        }
        app.update();
        // Not the members made at the origin, idle: only what starts from here on.
        app.world_mut().resource_mut::<Placed>().0.clear();
        app.world_mut().spawn((
            ParticleEffect::named("parent"),
            Transform::from_xyz(0.0, 4.0, 0.0),
        ));
        for _ in 0..10 {
            app.update();
        }
        // The puff, in the frame it started (before Upload, where the GPU hand-over runs),
        // had its global place where its particle died, not the origin.
        let placed = &app.world().resource::<Placed>().0;
        let puffs: Vec<Vec3> = placed
            .iter()
            .filter(|(name, _)| name == "puff")
            .map(|(_, at)| *at)
            .collect();
        assert!(!puffs.is_empty(), "pooled {pooled}: a puff started");
        assert!(
            puffs.iter().all(|at| at.y > 3.0),
            "pooled {pooled}: {puffs:?}"
        );
    }
}

// spec: SFX-293, SFX-296
#[test]
fn a_member_the_game_makes_idle_loses_its_depth() {
    let mut app = app();
    let mut parent = pop("parent", 1, 0.05, Some(0.2));
    parent.emitters[0].spawn_effects = vec![EffectSpawn {
        on: SpawnOn::Death,
        effect: "puff".into(),
        ..EffectSpawn::default()
    }];
    register(&mut app, parent);
    register(&mut app, pop("puff", 1, 5.0, Some(6.0)));
    let pool = app.world_mut().spawn(EffectPool::named("puff", 1)).id();
    app.update();
    app.world_mut().spawn(ParticleEffect::named("parent"));
    let member = members(&app, pool)[0];
    let mut frames = 0;
    while idle(&app, member) {
        app.update();
        frames += 1;
        assert!(frames < 30);
    }
    assert_eq!(
        app.world().get::<EffectDepth>(member),
        Some(&EffectDepth(1))
    );
    app.world_mut().entity_mut(member).insert(EffectIdle);
    app.world_mut().flush();
    assert!(app.world().get::<EffectDepth>(member).is_none());
    // Fired by the game: no depth either.
    app.world_mut()
        .trigger(FireEffect::new(pool, Transform::default()));
    app.update();
    assert!(!idle(&app, member));
    assert!(app.world().get::<EffectDepth>(member).is_none());
}

#[derive(Resource, Default)]
struct Events(usize);

fn count_events(
    mut seen: ResMut<Events>,
    mut messages: MessageReader<bevy_simple_effects::ParticleEventMessage>,
) {
    seen.0 += messages.read().count();
}

// spec: SFX-293
#[test]
fn an_idle_effect_sends_no_events_and_its_lights_are_hidden() {
    use bevy_simple_effects::EffectLights;
    use bevy_simple_effects::simple_effects::{EmitterEvents, LightDef};
    let mut app = app();
    app.init_resource::<Events>()
        .add_systems(Last, count_events);
    let mut def = pop("lit", 4, 3.0, Some(4.0));
    def.emitters[0].events = EmitterEvents {
        birth: true,
        death: true,
        burst: true,
    };
    let def = def.light(LightDef::default());
    register(&mut app, def);
    let fx = app.world_mut().spawn(ParticleEffect::named("lit")).id();
    app.update();
    app.update();
    let sent = app.world().resource::<Events>().0;
    assert!(sent > 0, "births and the burst");
    let light = app
        .world()
        .get::<EffectLights>(fx)
        .unwrap()
        .iter()
        .next()
        .unwrap();
    assert_eq!(
        app.world().get::<Visibility>(light),
        Some(&Visibility::Inherited)
    );
    // The frame that emitted had events; idle, none are sent again.
    app.world_mut().entity_mut(fx).insert(EffectIdle);
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(app.world().resource::<Events>().0, sent);
    assert_eq!(
        app.world().get::<Visibility>(light),
        Some(&Visibility::Hidden)
    );
}

// spec: SFX-296
#[test]
fn spawned_effects_hand_on_controls_and_targets_and_a_skipping_pool_drops_them() {
    use bevy_simple_effects::EffectTargets;
    let mut app = app();
    let mut parent = pop("parent", 3, 0.05, Some(0.2));
    parent.emitters[0].spawn_effects = vec![EffectSpawn {
        on: SpawnOn::Death,
        effect: "puff".into(),
        ..EffectSpawn::default()
    }];
    register(&mut app, parent);
    register(&mut app, pop("puff", 1, 0.5, Some(0.5)));
    let pool = app
        .world_mut()
        .spawn(EffectPool::named("puff", 1).when_full(PoolFull::Skip))
        .id();
    app.update();
    let controls = EffectControls::new().slider("size", 2.0);
    let targets = EffectTargets::point(Vec3::new(1.0, 2.0, 3.0));
    app.world_mut()
        .spawn((ParticleEffect::named("parent"), controls.clone(), targets));
    let member = members(&app, pool)[0];
    let mut frames = 0;
    while idle(&app, member) {
        app.update();
        frames += 1;
        assert!(frames < 30);
    }
    // Three deaths at once, one member: one fired, two dropped, nothing spawned loose.
    assert_eq!(members(&app, pool), vec![member]);
    assert_eq!(app.world().get::<EffectControls>(member), Some(&controls));
    assert_eq!(app.world().get::<EffectTargets>(member), Some(&targets));
    let loose = app
        .world_mut()
        .query_filtered::<(), With<DespawnWhenFinished>>()
        .iter(app.world())
        .count();
    assert_eq!(loose, 0);
}

// spec: SFX-296, SFX-329
#[test]
fn a_pool_serves_the_requests_for_the_version_it_plays() {
    use bevy_simple_effects::Style;
    // A pop that asks for a puff in the shader style, the puff's two versions, and three pools:
    // one playing particles, one of the shader version's own name, one asking for the style.
    let fired = |pool: EffectPool| {
        let mut app = app();
        let mut parent = pop("parent", 1, 0.05, Some(0.2));
        parent.emitters[0].spawn_effects = vec![EffectSpawn {
            on: SpawnOn::Death,
            effect: "puff".into(),
            ..EffectSpawn::default()
        }];
        register(&mut app, parent);
        register(&mut app, pop("puff", 1, 0.1, Some(0.1)));
        register(
            &mut app,
            pop("puff_shader", 1, 0.1, Some(0.1))
                .style(Style::Shader)
                .family("puff"),
        );
        let pool = app.world_mut().spawn(pool).id();
        app.update();
        // The app now prefers the shader style; the members built before play particles.
        app.world_mut()
            .insert_resource(bevy_simple_effects::EffectStyle(Style::Shader));
        app.world_mut()
            .spawn(ParticleEffect::named("parent").with_style(Style::Shader));
        let (mut from_pool, mut loose) = (Vec::new(), Vec::new());
        for _ in 0..20 {
            app.update();
            for m in members(&app, pool).into_iter().filter(|&m| !idle(&app, m)) {
                let name = app
                    .world()
                    .get::<EffectState>(m)
                    .unwrap()
                    .0
                    .def()
                    .name
                    .clone();
                from_pool.push(name);
            }
            let mut q = app
                .world_mut()
                .query_filtered::<&EffectState, With<DespawnWhenFinished>>();
            loose.extend(q.iter(app.world()).map(|s| s.0.def().name.clone()));
        }
        (from_pool, loose)
    };
    // Particles (its members built before the app's style changed, which they keep, as the
    // pool's check reads): not the version asked for, so the request is spawned in the shader
    // style (SFX-329: spawned effects ask for their families' versions in the spawner's style).
    let (from_pool, loose) = fired(EffectPool::named("puff", 1));
    assert!(from_pool.is_empty(), "{from_pool:?}");
    assert!(
        !loose.is_empty() && loose.iter().all(|n| n == "puff_shader"),
        "{loose:?}"
    );
    // The shader version by its own name, or the family's name in the shader style: fired.
    for pool in [
        EffectPool::named("puff_shader", 1),
        EffectPool::new(ParticleEffect::named("puff").with_style(Style::Shader), 1),
    ] {
        let (from_pool, loose) = fired(pool);
        assert!(loose.is_empty(), "{loose:?}");
        assert!(
            !from_pool.is_empty() && from_pool.iter().all(|n| n == "puff_shader"),
            "{from_pool:?}"
        );
    }
}

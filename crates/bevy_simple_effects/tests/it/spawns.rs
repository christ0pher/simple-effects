//! Effects spawned at particle events in Bevy (spec docs/spec.md SFX-192), headless.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::simple_effects::{
    Burst, EffectDef, EffectSpawn, EmitterDef, Prop, SpawnOn,
};
use bevy_simple_effects::{
    DespawnWhenFinished, EffectDepth, EffectRegistry, MAX_SPAWN_DEPTH, ParticleEffect,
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

/// A burst of `count` at `time` living 0.15 s, spawning `rule`; finished after `duration`.
fn effect(
    name: &str,
    count: u32,
    time: f32,
    duration: Option<f32>,
    rules: Vec<EffectSpawn>,
) -> EffectDef {
    let mut e = EmitterDef::new("e")
        .rate(Prop::Const(0.0))
        .lifetime(Prop::Const(0.15), 0.0)
        .burst(Burst {
            time,
            count,
            ..Burst::default()
        });
    e.spawn_effects = rules;
    let mut def = EffectDef::new(name).emitter(e);
    def.duration = duration;
    def
}

fn spawn_rule(on: SpawnOn, name: &str) -> EffectSpawn {
    EffectSpawn {
        on,
        effect: name.into(),
        ..EffectSpawn::default()
    }
}

/// The spawned effects: (name, depth, place).
fn spawned(app: &mut App) -> Vec<(String, u8, Vec3)> {
    let mut q = app
        .world_mut()
        .query_filtered::<(&ParticleEffect, &EffectDepth, &Transform), With<DespawnWhenFinished>>();
    q.iter(app.world())
        .map(|(e, d, t)| (e.name.clone(), d.0, t.translation))
        .collect()
}

// spec: SFX-192
#[test]
fn a_particle_s_death_spawns_an_effect_there_that_removes_itself_when_finished() {
    let mut app = app();
    {
        let mut reg = app.world_mut().resource_mut::<EffectRegistry>();
        reg.insert(effect(
            "pop",
            2,
            0.05,
            None,
            vec![spawn_rule(SpawnOn::Death, "puff")],
        ));
        reg.insert(effect("puff", 1, 0.0, Some(0.1), vec![]));
    }
    app.world_mut().spawn((
        ParticleEffect::named("pop"),
        Transform::from_xyz(0.0, 3.0, 0.0),
    ));
    let mut seen = Vec::new();
    for _ in 0..8 {
        app.update();
        seen.push(spawned(&mut app));
    }
    // Two puffs appear where the pop's particles died (near its place), at depth 1 …
    let at = seen
        .iter()
        .position(|s| !s.is_empty())
        .expect("puffs spawned");
    assert_eq!(seen[at].len(), 2, "{:?}", seen[at]);
    for (name, depth, place) in &seen[at] {
        assert_eq!((name.as_str(), *depth), ("puff", 1));
        assert!((place.y - 3.0).abs() < 0.5, "{place}");
    }
    // … and are gone once finished (its duration passed, its particle dead).
    assert!(seen.last().unwrap().is_empty(), "{seen:?}");
    // The pop itself has no DespawnWhenFinished and stays.
    let mut q = app.world_mut().query::<&ParticleEffect>();
    assert_eq!(q.iter(app.world()).filter(|e| e.name == "pop").count(), 1);
}

// spec: SFX-192
#[test]
fn a_chain_of_spawned_effects_stops_at_the_deepest_depth_and_unknown_names_spawn_nothing() {
    let mut app = app();
    {
        let mut reg = app.world_mut().resource_mut::<EffectRegistry>();
        // Each "echo" spawns another at its burst, then finishes.
        reg.insert(effect(
            "echo",
            1,
            0.0,
            Some(0.05),
            vec![spawn_rule(SpawnOn::Burst, "echo")],
        ));
        reg.insert(effect(
            "lost",
            1,
            0.0,
            None,
            vec![spawn_rule(SpawnOn::Burst, "nowhere")],
        ));
    }
    app.world_mut().spawn(ParticleEffect::named("echo"));
    app.world_mut().spawn(ParticleEffect::named("lost"));
    let mut deepest = 0;
    for _ in 0..15 {
        app.update();
        for (name, depth, _) in spawned(&mut app) {
            assert_eq!(name, "echo");
            deepest = deepest.max(depth);
        }
    }
    assert_eq!(deepest, MAX_SPAWN_DEPTH);
    // The chain ended and every spawned echo removed itself.
    assert!(spawned(&mut app).is_empty());
}

// spec: SFX-192
#[test]
fn only_effects_that_finish_are_spawned_and_never_more_than_the_cap() {
    use bevy_simple_effects::MAX_SPAWNED_EFFECTS;
    let mut app = app();
    {
        let mut reg = app.world_mut().resource_mut::<EffectRegistry>();
        // A fountain of births asking for an effect without a duration: nothing.
        let mut forever = effect(
            "fountain",
            0,
            0.0,
            None,
            vec![spawn_rule(SpawnOn::Birth, "endless")],
        );
        forever.emitters[0].rate = Prop::Const(100.0);
        reg.insert(forever);
        reg.insert(effect("endless", 1, 0.0, None, vec![]));
        // A long-lived effect that spawns itself at every birth, 64 a frame.
        let mut swarm = effect(
            "swarm",
            0,
            0.0,
            Some(100.0),
            vec![EffectSpawn {
                on: SpawnOn::Birth,
                effect: "swarm".into(),
                every: 1,
                limit: 64,
            }],
        );
        swarm.emitters[0].rate = Prop::Const(1000.0);
        swarm.emitters[0].capacity = 512;
        reg.insert(swarm);
    }
    app.world_mut().spawn(ParticleEffect::named("fountain"));
    for _ in 0..3 {
        app.update();
    }
    assert!(spawned(&mut app).is_empty(), "no effect without a duration");
    app.world_mut().spawn(ParticleEffect::named("swarm"));
    for _ in 0..6 {
        app.update();
        assert!(spawned(&mut app).len() <= MAX_SPAWNED_EFFECTS);
    }
    assert_eq!(spawned(&mut app).len(), MAX_SPAWNED_EFFECTS);
}

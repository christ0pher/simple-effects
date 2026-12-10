//! Playing a style (spec docs/spec.md SFX-328, SFX-329): the registry finds a family's
//! version, a placed effect plays the app's preferred style or its own and keeps the one it was
//! built with, and the shipped families keep their contract.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, family, io};
use bevy_simple_effects::{
    EffectRegistry, EffectState, EffectStyle, ParticleEffect, PlayedStyle, SimpleEffectsApp,
    SimpleEffectsPlugin, Style,
};
use std::time::Duration;

fn effect(name: &str) -> EffectDef {
    EffectDef::new(name).emitter(EmitterDef::new("e").rate(10.0))
}

fn shader(name: &str, family: &str) -> EffectDef {
    effect(name).style(Style::Shader).family(family)
}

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

/// The name of the definition `fx` runs, if it runs one.
fn playing(app: &App, fx: Entity) -> Option<String> {
    app.world()
        .get::<EffectState>(fx)
        .map(|s| s.0.def().name.clone())
}

// spec: SFX-329
#[test]
fn the_registry_finds_a_familys_version() {
    let mut r = EffectRegistry::default();
    r.insert(effect("shield"));
    r.insert(shader("shield_shader", "shield"));
    r.insert(effect("lone"));
    r.insert(shader("glow_shader", "glow"));
    let found = |name: &str, s: Style| r.resolve(name, s).map(|d| d.name.clone());
    // By the particles version's name, in either style.
    assert_eq!(found("shield", Style::Particles).unwrap(), "shield");
    assert_eq!(found("shield", Style::Shader).unwrap(), "shield_shader");
    // By the shader version's own name: itself, whatever the style (the editor shows it so).
    assert_eq!(
        found("shield_shader", Style::Particles).unwrap(),
        "shield_shader"
    );
    assert_eq!(
        found("shield_shader", Style::Shader).unwrap(),
        "shield_shader"
    );
    // A lone effect plays in any style.
    assert_eq!(found("lone", Style::Shader).unwrap(), "lone");
    // A family whose particles version is not registered: its other version.
    assert_eq!(found("glow", Style::Particles).unwrap(), "glow_shader");
    assert_eq!(found("glow", Style::Shader).unwrap(), "glow_shader");
    assert!(found("nothing", Style::Shader).is_none());
}

// spec: SFX-329
#[test]
fn an_effect_plays_the_apps_style_and_keeps_it() {
    let mut app = app();
    app.register_effect(effect("shield"));
    app.register_effect(shader("shield_shader", "shield"));
    // The app's default: particles.
    let plain = app.world_mut().spawn(ParticleEffect::named("shield")).id();
    app.update();
    assert_eq!(playing(&app, plain).unwrap(), "shield");
    assert_eq!(
        app.world().get::<PlayedStyle>(plain),
        Some(&PlayedStyle(Style::Particles))
    );
    // The app prefers shaders: new effects play the shader version.
    app.insert_resource(EffectStyle(Style::Shader));
    let shaded = app.world_mut().spawn(ParticleEffect::named("shield")).id();
    // Its own style wins over the app's.
    let own = app
        .world_mut()
        .spawn(ParticleEffect::named("shield").with_style(Style::Particles))
        .id();
    app.update();
    assert_eq!(playing(&app, shaded).unwrap(), "shield_shader");
    assert_eq!(playing(&app, own).unwrap(), "shield");
    // Running effects are not swapped, even when the registry changes or the effect is built
    // again.
    app.insert_resource(EffectStyle(Style::Particles));
    app.register_effect(shader("shield_shader", "shield").prewarm(0.5));
    app.update();
    assert_eq!(playing(&app, shaded).unwrap(), "shield_shader");
    assert_eq!(playing(&app, plain).unwrap(), "shield");
    let again = app.world().get::<ParticleEffect>(shaded).unwrap().clone();
    app.world_mut().entity_mut(shaded).insert(again.clone());
    app.update();
    assert_eq!(playing(&app, shaded).unwrap(), "shield_shader");
    // Without its played style, it picks again.
    app.world_mut().entity_mut(shaded).remove::<PlayedStyle>();
    app.world_mut().entity_mut(shaded).insert(again);
    app.update();
    assert_eq!(playing(&app, shaded).unwrap(), "shield");
}

// spec: SFX-329
#[test]
fn an_effect_placed_before_its_versions_plays_one_once_registered() {
    let mut app = app();
    app.insert_resource(EffectStyle(Style::Shader));
    let fx = app.world_mut().spawn(ParticleEffect::named("orb")).id();
    app.update();
    assert!(playing(&app, fx).is_none());
    assert!(app.world().get::<PlayedStyle>(fx).is_none());
    app.register_effect(effect("orb"));
    app.register_effect(shader("orb_shader", "orb"));
    app.update();
    app.update();
    assert_eq!(playing(&app, fx).unwrap(), "orb_shader");
    assert_eq!(
        app.world().get::<PlayedStyle>(fx),
        Some(&PlayedStyle(Style::Shader))
    );
}

// spec: SFX-327, SFX-328
#[test]
fn the_shipped_families_keep_their_contract() {
    let mut defs = Vec::new();
    for entry in std::fs::read_dir(effects::DIR).unwrap() {
        let p = entry.unwrap().path();
        if p.to_string_lossy().ends_with(".effect.ron") {
            let text = std::fs::read_to_string(&p).unwrap();
            defs.push(io::from_ron(&text).unwrap_or_else(|e| panic!("{p:?}: {e}")));
        }
    }
    assert!(defs.len() > 80);
    assert_eq!(family::problems(defs.iter()), Vec::new());
    for (name, styles) in family::versions(defs.iter()) {
        let all: Vec<&EffectDef> = styles.values().flatten().copied().collect();
        for pair in all.windows(2) {
            assert_eq!(
                family::contract(pair[0], pair[1]),
                Vec::<String>::new(),
                "family {name}"
            );
        }
        // A shader version that names a family names its particles version (one with no
        // family, a shader-first effect of EP23, is its family's one version).
        for d in styles
            .get(&Style::Shader)
            .into_iter()
            .flatten()
            .filter(|d| !d.family.is_empty())
        {
            assert!(
                defs.iter()
                    .any(|p| p.name == d.family_name() && p.style == Style::Particles),
                "{}: no particles version `{}`",
                d.name,
                d.family_name()
            );
        }
    }
}

// spec: SFX-329
#[test]
fn the_played_style_is_the_versions_so_a_later_version_does_not_swap_it() {
    let mut app = app();
    app.insert_resource(EffectStyle(Style::Shader));
    app.register_effect(effect("orb"));
    let fx = app.world_mut().spawn(ParticleEffect::named("orb")).id();
    app.update();
    // Only the particles version exists: it plays, and that is its style.
    assert_eq!(playing(&app, fx).unwrap(), "orb");
    assert_eq!(
        app.world().get::<PlayedStyle>(fx),
        Some(&PlayedStyle(Style::Particles))
    );
    app.register_effect(shader("orb_shader", "orb"));
    app.update();
    assert_eq!(playing(&app, fx).unwrap(), "orb");
    // A shader version placed by its own name plays itself in a particles app.
    app.insert_resource(EffectStyle(Style::Particles));
    let own = app
        .world_mut()
        .spawn(ParticleEffect::named("orb_shader"))
        .id();
    app.update();
    assert_eq!(playing(&app, own).unwrap(), "orb_shader");
}

// spec: SFX-329
#[test]
fn spawned_effects_ask_for_the_spawners_style() {
    use bevy_simple_effects::DespawnWhenFinished;
    use bevy_simple_effects::simple_effects::{Burst, EffectSpawn, Prop, SpawnOn};
    let mut app = app();
    let mut e = EmitterDef::new("e")
        .rate(Prop::Const(0.0))
        .lifetime(Prop::Const(0.05), 0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            ..Burst::default()
        });
    e.spawn_effects = vec![EffectSpawn {
        on: SpawnOn::Death,
        effect: "puff".into(),
        ..EffectSpawn::default()
    }];
    app.register_effect(EffectDef::new("pop").emitter(e));
    for d in [effect("puff"), shader("puff_shader", "puff")] {
        app.register_effect(EffectDef {
            duration: Some(0.5),
            ..d
        });
    }
    app.world_mut()
        .spawn(ParticleEffect::named("pop").with_style(Style::Shader));
    let mut played = Vec::new();
    for _ in 0..20 {
        app.update();
        let mut q = app
            .world_mut()
            .query_filtered::<&EffectState, With<DespawnWhenFinished>>();
        played.extend(q.iter(app.world()).map(|s| s.0.def().name.clone()));
    }
    assert!(!played.is_empty(), "the pop spawned its puff");
    assert!(played.iter().all(|n| n == "puff_shader"), "{played:?}");
}

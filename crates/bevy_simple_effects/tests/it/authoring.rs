//! Live definition swaps, the effects' lights, blending and the built-in effects as data and
//! as Rust (spec simple_effects.md SFX-020, SFX-026..SFX-028).

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::compat::{PointLight, SpotLight};
use bevy_simple_effects::effects::thruster_flame;
use bevy_simple_effects::simple_effects::{
    Blend, Curve, EffectDef, Input, LightDef, LightKind, LightSpread, Prop, codegen, io, look,
    param,
};
use bevy_simple_effects::{
    EffectInputs, EffectLightOf, EffectLightSettings, EffectLights, EffectRegistry, EffectState,
    EmitterDraws, ParticleEffect, RemakeMaterial, SimpleEffectsPlugin, compat, draws_fit,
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
        1.0 / 60.0,
    )));
    app.update();
    app
}

fn live(app: &App, fx: Entity) -> usize {
    app.world().get::<EffectState>(fx).unwrap().0.live()
}

fn draws(app: &App, fx: Entity) -> Vec<Entity> {
    app.world()
        .get::<EmitterDraws>(fx)
        .unwrap()
        .iter()
        .collect()
}

fn edit(app: &mut App, path: &str, value: f32) {
    let mut def = (**app
        .world()
        .resource::<EffectRegistry>()
        .get(thruster_flame::NAME)
        .unwrap())
    .clone();
    param::set(&mut def, path, value).unwrap();
    app.world_mut().resource_mut::<EffectRegistry>().insert(def);
}

// spec: SFX-026, SFX-079
#[test]
fn a_changed_definition_reaches_running_effects() {
    let mut app = app();
    let fx = app
        .world_mut()
        .spawn(ParticleEffect::named(thruster_flame::NAME))
        .id();
    for _ in 0..30 {
        app.update();
    }
    let before = live(&app, fx);
    let old_draws = draws(&app, fx);
    // A value: the particles and draws stay, the next update uses it.
    edit(&mut app, "core.speed_jitter", 0.5);
    app.update();
    let state = &app.world().get::<EffectState>(fx).unwrap().0;
    assert_eq!(state.def().emitters[0].speed_jitter, 0.5);
    assert!(live(&app, fx) >= before / 2, "particles kept");
    assert_eq!(draws(&app, fx), old_draws);
    // The capacity: built anew, with new draws.
    edit(&mut app, "core.capacity", 64.0);
    app.update();
    app.update();
    let state = &app.world().get::<EffectState>(fx).unwrap().0;
    assert_eq!(state.def().emitters[0].capacity, 64);
    let new_draws = draws(&app, fx);
    assert_eq!(new_draws.len(), 3);
    assert!(new_draws.iter().all(|d| !old_draws.contains(d)));
    for d in old_draws {
        assert!(app.world().get_entity(d).is_err(), "old draw despawned");
    }
    // The blend (an appearance): the draws stay, the glow's material is made again
    // (SFX-079; headless, the mark stays).
    edit(&mut app, "glow.blend", 2.0);
    app.update();
    let kept = draws(&app, fx);
    assert_eq!(kept, new_draws);
    assert!(app.world().get::<RemakeMaterial>(kept[1]).is_some());
    assert!(app.world().get::<RemakeMaterial>(kept[0]).is_none());
    let mut def = thruster_flame::def();
    let same = def.clone();
    param::set(&mut def, "glow.blend", 2.0).unwrap();
    assert_eq!(def.emitters[1].appearance.blend, Blend::Alpha);
    assert!(draws_fit(&same, &def));
    assert!(draws_fit(&same, &same));
    // Another look (another material type): built anew.
    let glow = look::index("soft_glow").unwrap() as f32;
    param::set(&mut def, "glow.look", glow).unwrap();
    assert!(!draws_fit(&same, &def));
    // SFX-323: a renamed custom channel (a shade stack finds its `erode` by name) remakes the
    // emitter's material.
    let mut def = (**app
        .world()
        .resource::<EffectRegistry>()
        .get(thruster_flame::NAME)
        .unwrap())
    .clone();
    def.emitters[0]
        .custom
        .push(bevy_simple_effects::simple_effects::CustomChannel {
            name: "heat".into(),
            value: Prop::Const(bevy_simple_effects::simple_effects::glam::Vec4::ONE),
            description: String::new(),
        });
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(def.clone());
    app.update();
    app.update();
    let built = draws(&app, fx);
    app.world_mut()
        .entity_mut(built[0])
        .remove::<RemakeMaterial>();
    // Its value alone reaches the shader with the particles: the material stays.
    def.emitters[0].custom[0].value =
        Prop::Const(bevy_simple_effects::simple_effects::glam::Vec4::splat(0.5));
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(def.clone());
    app.update();
    assert_eq!(draws(&app, fx), built);
    assert!(app.world().get::<RemakeMaterial>(built[0]).is_none());
    def.emitters[0].custom[0].name = "erode".into();
    app.world_mut().resource_mut::<EffectRegistry>().insert(def);
    app.update();
    assert_eq!(draws(&app, fx), built);
    assert!(app.world().get::<RemakeMaterial>(built[0]).is_some());
}

/// The SE0c flame's light: four lights along the plume, `0.4 + 3.6·intensity` long, 240 000 lm
/// at the nozzle and 80 000 at the tail at full throttle.
fn axis_lit() -> EffectDef {
    let by = |a: f32, b: f32| Prop::curve(Input::Intensity, Curve::linear(&[(0.0, a), (1.0, b)]));
    let mut def = thruster_flame::def();
    def.name = "axis_lit".into();
    def.lights = vec![LightDef {
        offset: Vec3::new(0.0, 0.0, -0.7),
        color: Prop::Const(Vec3::ONE),
        intensity: Prop::curve2(
            Input::Intensity,
            Input::ParticleAgeNorm,
            vec![
                (0.0, Curve::linear(&[(0.0, 12_000.0), (1.0, 4_000.0)])),
                (1.0, Curve::linear(&[(0.0, 240_000.0), (1.0, 80_000.0)])),
            ],
        ),
        range: by(4.0, 12.0),
        count: 4,
        spread: LightSpread::Axis {
            length: by(0.4, 4.0),
        },
        ..LightDef::default()
    }];
    def
}

fn edit_named(app: &mut App, name: &str, path: &str, value: f32) {
    let mut def = (**app.world().resource::<EffectRegistry>().get(name).unwrap()).clone();
    param::set(&mut def, path, value).unwrap();
    app.world_mut().resource_mut::<EffectRegistry>().insert(def);
}

// spec: SFX-027, SFX-031
#[test]
fn an_effect_with_a_light_drives_a_point_light() {
    let mut app = app();
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(axis_lit());
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("axis_lit"),
            EffectInputs::intensity(1.0),
            Transform::from_xyz(2.0, 0.0, 0.0),
        ))
        .id();
    app.update();
    app.update();
    let lights: Vec<Entity> = app
        .world()
        .get::<EffectLights>(fx)
        .unwrap()
        .iter()
        .collect();
    // SFX-031: four lights along the plume, 0.4 + 3.6·intensity long.
    assert_eq!(lights.len(), 4);
    for (k, light) in lights.iter().enumerate() {
        assert_eq!(app.world().get::<EffectLightOf>(*light).unwrap().0, fx);
        let at = app.world().get::<Transform>(*light).unwrap().translation;
        let z = -0.7 - 4.0 * k as f32 / 3.0;
        assert!((at - Vec3::new(2.0, 0.0, z)).length() < 1e-5, "{k}: {at}");
        assert_eq!(app.world().get::<PointLight>(*light).unwrap().range, 12.0);
    }
    let light = lights[0];
    let point = app.world().get::<PointLight>(light).unwrap();
    // The nozzle's light: 240 000 lm over four.
    assert_eq!(point.intensity, 60_000.0);
    let tail = app.world().get::<PointLight>(lights[3]).unwrap().intensity;
    assert_eq!(tail, 20_000.0);
    // Scaled, then off.
    app.world_mut().entity_mut(fx).insert(EffectLightSettings {
        enabled: true,
        scale: 0.5,
    });
    app.update();
    assert_eq!(
        app.world().get::<PointLight>(light).unwrap().intensity,
        30_000.0
    );
    app.world_mut().entity_mut(fx).insert(EffectLightSettings {
        enabled: false,
        scale: 1.0,
    });
    app.update();
    assert_eq!(app.world().get::<PointLight>(light).unwrap().intensity, 0.0);
    // Another count: rebuilt with that many.
    edit_named(&mut app, "axis_lit", "lights[0].count", 2.0);
    app.update();
    app.update();
    assert_eq!(
        app.world().get::<EffectLights>(fx).unwrap().iter().count(),
        2
    );
    // A definition without a light: rebuilt without one.
    edit_named(&mut app, "axis_lit", "effect.lights", 0.0);
    app.update();
    app.update();
    assert!(app.world().get_entity(light).is_err());
    assert!(
        app.world()
            .get::<EffectLights>(fx)
            .is_none_or(|l| l.iter().next().is_none())
    );
    // Despawning the effect despawns its light.
    edit_named(&mut app, "axis_lit", "effect.lights", 1.0);
    app.update();
    app.update();
    let light: Entity = app
        .world()
        .get::<EffectLights>(fx)
        .unwrap()
        .iter()
        .next()
        .unwrap();
    app.world_mut().entity_mut(fx).despawn();
    assert!(app.world().get_entity(light).is_err());
}

/// Every light entity of `fx` against its instance's samples: its kind, place, colour,
/// intensity, range, radius and a spot's direction and angles (SFX-041, SFX-047).
fn assert_lights_match_the_plan(app: &mut App, fx: Entity) {
    let world = app.world_mut();
    let state = world.get::<EffectState>(fx).unwrap().0.clone();
    let kinds = state.def().light_kinds();
    let samples = state.lights().to_vec();
    let lights: Vec<Entity> = world.get::<EffectLights>(fx).unwrap().iter().collect();
    assert_eq!(lights.len(), kinds.len());
    assert_eq!(samples.len(), kinds.len());
    for ((light, kind), s) in lights.iter().zip(&kinds).zip(&samples) {
        let e = world.entity(*light);
        let t = e.get::<Transform>().unwrap();
        assert_eq!(t.translation, s.position);
        let color = Color::linear_rgb(s.color.x, s.color.y, s.color.z);
        match kind {
            LightKind::Point => {
                let p = e.get::<PointLight>().expect("a point light");
                assert!(e.get::<SpotLight>().is_none());
                assert_eq!(
                    (p.intensity, p.range, p.radius, p.color),
                    (s.intensity, s.range, s.radius, color)
                );
            }
            LightKind::Spot => {
                let p = e.get::<SpotLight>().expect("a spot light");
                assert!(e.get::<PointLight>().is_none());
                let cone = s.spot.unwrap();
                assert_eq!(
                    (p.intensity, p.range, p.radius, p.color),
                    (s.intensity, s.range, s.radius, color)
                );
                assert_eq!((p.inner_angle, p.outer_angle), (cone.inner, cone.outer));
                assert!((t.forward().as_vec3() - cone.direction).length() < 1e-5);
            }
        }
    }
}

// spec: SFX-041, SFX-047
#[test]
fn the_flames_lights_are_a_spot_and_four_followers() {
    let mut app = app();
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named(thruster_flame::NAME),
            EffectInputs::intensity(1.0),
            Transform::from_xyz(1.0, 0.5, 0.0).looking_to(Vec3::X, Vec3::Y),
        ))
        .id();
    for _ in 0..20 {
        app.update();
    }
    let lights: Vec<Entity> = app
        .world()
        .get::<EffectLights>(fx)
        .unwrap()
        .iter()
        .collect();
    assert_eq!(lights.len(), 5);
    assert!(app.world().get::<SpotLight>(lights[0]).is_some());
    assert!(
        lights[1..]
            .iter()
            .all(|l| app.world().get::<PointLight>(*l).is_some())
    );
    assert_lights_match_the_plan(&mut app, fx);
    // The spot looks down the plume (the effect's forward, -Z, here +X).
    let spot = app.world().get::<Transform>(lights[0]).unwrap();
    assert!((spot.forward().as_vec3() - Vec3::X).length() < 1e-5);
    // The followers stand down the plume, lit.
    for l in &lights[1..] {
        let at = app.world().get::<Transform>(*l).unwrap().translation;
        assert!(at.x > 1.0, "{at}");
        assert!(app.world().get::<PointLight>(*l).unwrap().intensity > 0.0);
    }
}

// spec: SFX-047
#[test]
fn every_spread_s_light_entities_match_the_plan() {
    let mut def = thruster_flame::def();
    def.name = "every".into();
    def.light_budget = 40;
    let mut lights = Vec::new();
    for (k, spread) in [0.0, 1.0, 2.0, 3.0, 4.0, 5.0].into_iter().enumerate() {
        let mut d = EffectDef::new("tmp").emitter(def.emitters[0].clone());
        d.lights.push(LightDef::default());
        param::set(&mut d, "lights[0].spread", spread).unwrap();
        param::set(&mut d, "lights[0].count", 1.0 + k as f32).unwrap();
        lights.push(d.lights.remove(0));
    }
    def.lights = lights;
    // A spread that changes the kind: the spot of shape cone, a tube of points.
    let mut app = app();
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(def.clone());
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("every"),
            Transform::from_xyz(0.0, 1.0, 0.0),
        ))
        .id();
    for _ in 0..15 {
        app.update();
        assert_lights_match_the_plan(&mut app, fx);
    }
    // The emitter light's shape a tube: rebuilt with its points.
    let before: Vec<Entity> = app
        .world()
        .get::<EffectLights>(fx)
        .unwrap()
        .iter()
        .collect();
    edit_named(&mut app, "every", "lights[3].spread.shape", 4.0);
    app.update();
    app.update();
    let after: Vec<Entity> = app
        .world()
        .get::<EffectLights>(fx)
        .unwrap()
        .iter()
        .collect();
    assert!(after.iter().all(|e| !before.contains(e)));
    assert_eq!(after.len(), def.light_count() + 3);
    assert_lights_match_the_plan(&mut app, fx);
}

// spec: SFX-020
#[test]
fn blends_map_to_bevy_alpha_modes() {
    use compat::AlphaMode;
    assert_eq!(compat::alpha_mode(Blend::Add), AlphaMode::Add);
    assert_eq!(
        compat::alpha_mode(Blend::Premultiplied),
        AlphaMode::Premultiplied
    );
    assert_eq!(compat::alpha_mode(Blend::Alpha), AlphaMode::Blend);
}

/// The checked-in snippet of `thruster_flame`, written by `codegen::to_rust` (a `.txt` so
/// rustfmt leaves it as written). Regenerate it with `SIMPLE_EFFECTS_BLESS=1`.
const SNIPPET: &str = include_str!("snippets/thruster_flame.rs.txt");
const SNIPPET_PATH: &str = "tests/it/snippets/thruster_flame.rs.txt";

mod snippet {
    use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
    use bevy_simple_effects::simple_effects::*;
    include!("snippets/thruster_flame.rs.txt");
}

// spec: SFX-028
#[test]
fn the_flames_rust_snippet_builds_the_same_definition() {
    let def = thruster_flame::def();
    let text = codegen::to_rust(&def);
    if std::env::var_os("SIMPLE_EFFECTS_BLESS").is_some() {
        std::fs::write(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(SNIPPET_PATH),
            &text,
        )
        .unwrap();
        return;
    }
    assert_eq!(
        text, SNIPPET,
        "the snippet is stale: run with SIMPLE_EFFECTS_BLESS=1"
    );
    let built: EffectDef = snippet::def();
    assert_eq!(built, def);
}

// spec: SFX-024, SFX-028
#[test]
fn the_flame_round_trips_through_ron_and_validates() {
    let def = thruster_flame::def();
    assert_eq!(param::validate(&def), Ok(()));
    let text = io::to_ron(&def).unwrap();
    assert_eq!(io::from_ron(&text).unwrap(), def);
}

/// Every light entity in the world, sorted.
fn all_lights(app: &mut App) -> Vec<Entity> {
    let mut q = app
        .world_mut()
        .query_filtered::<Entity, Or<(With<PointLight>, With<SpotLight>)>>();
    let mut v: Vec<Entity> = q.iter(app.world()).collect();
    v.sort();
    v
}

// spec: SFX-047
#[test]
fn light_entities_stay_while_the_particles_change_and_none_leak_on_a_rebuild() {
    let mut app = app();
    app.world_mut().spawn((
        ParticleEffect::named(thruster_flame::NAME),
        EffectInputs::intensity(1.0),
        Transform::default(),
    ));
    app.update();
    let first = all_lights(&mut app);
    assert_eq!(first.len(), thruster_flame::def().light_count());
    // The particles come and go; the light entities stay the same ones.
    for k in 0..60 {
        if k == 30 {
            app.world_mut()
                .query::<&mut EffectInputs>()
                .single_mut(app.world_mut())
                .unwrap()
                .intensity = 0.0;
        }
        app.update();
        assert_eq!(all_lights(&mut app), first);
    }
    // An edit that keeps the lights' kinds keeps the entities.
    edit(&mut app, "lights[1].smoothing", 0.2);
    app.update();
    app.update();
    assert_eq!(all_lights(&mut app), first);
    // A spot that becomes a sphere rebuilds them: as many, all new, none left over.
    edit(&mut app, "lights[0].spread.shape", 2.0);
    app.update();
    app.update();
    let rebuilt = all_lights(&mut app);
    assert_eq!(rebuilt.len(), first.len());
    assert!(rebuilt.iter().all(|e| !first.contains(e)));
    let mut spots = app.world_mut().query::<&SpotLight>();
    assert_eq!(spots.iter(app.world()).count(), 0);
}

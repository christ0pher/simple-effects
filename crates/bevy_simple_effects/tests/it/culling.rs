//! Draws culled by their bounds (spec docs/spec.md SFX-176), headless: the components; the
//! culling itself is in the GPU tests (gpu.rs). Draws and lights that sleep (SFX-283, SFX-285).

use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling};
use bevy::ecs::entity_disabling::Disabled;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::compat::PointLight;
use bevy_simple_effects::simple_effects::{Burst, EffectDef, EmitterDef, LightDef, LodMode, Prop};
use bevy_simple_effects::{
    EffectAsleep, EffectInputs, EffectLightSettings, EffectLights, EffectRegistry, EffectState,
    EmitterDraws, ParticleEffect, SimpleEffectsPlugin,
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
    // An emitter without particles: an empty box at its place, and it sleeps (SFX-283): hidden,
    // never drawn, while the effect's other draw keeps it awake.
    let empty = app.world().get::<Aabb>(draws[1]).expect("an Aabb");
    assert_eq!(*empty, Aabb::from_min_max(Vec3::ZERO, Vec3::ZERO));
    assert_eq!(
        app.world().get::<Visibility>(draws[1]),
        Some(&Visibility::Hidden)
    );
    assert_eq!(
        app.world().get::<Visibility>(draws[0]),
        Some(&Visibility::Inherited)
    );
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

/// [`app`] with Bevy's visibility propagation (and the mesh assets its bounds read), so a
/// draw's `InheritedVisibility` says whether Bevy would draw it this frame.
fn visible_app(def: EffectDef) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        bevy::asset::AssetPlugin::default(),
        bevy::camera::visibility::VisibilityPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .init_asset::<Mesh>()
    .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));
    app.world_mut().resource_mut::<EffectRegistry>().insert(def);
    app.update();
    app
}

/// A spray whose particles live 0.1 s.
fn brief(rate: f32) -> EmitterDef {
    spray(rate).lifetime(Prop::Const(0.1), 0.0)
}

/// The draws of `fx`.
fn draws_of(app: &App, fx: Entity) -> Vec<Entity> {
    app.world()
        .get::<EmitterDraws>(fx)
        .unwrap()
        .iter()
        .collect()
}

/// Whether `draw` is hidden (its `Visibility`) and whether Bevy draws it this frame (its
/// propagated `InheritedVisibility`).
fn shown(app: &App, draw: Entity) -> (bool, bool) {
    let hidden = app.world().get::<Visibility>(draw) == Some(&Visibility::Hidden);
    let inherited = app.world().get::<InheritedVisibility>(draw).unwrap().get();
    (!hidden, inherited)
}

fn asleep(app: &App, fx: Entity) -> bool {
    app.world().get::<EffectAsleep>(fx).is_some()
}

fn set_lod(app: &mut App, fx: Entity, lod: f32) {
    app.world_mut().get_mut::<EffectInputs>(fx).unwrap().lod = lod;
}

// spec: SFX-283
#[test]
fn an_empty_draw_sleeps_and_wakes_in_the_update_its_particles_come_back() {
    let mut app = visible_app(EffectDef::new("leaves").emitter(brief(60.0)));
    let fx = app.world_mut().spawn(ParticleEffect::named("leaves")).id();
    for _ in 0..5 {
        app.update();
    }
    let draw = draws_of(&app, fx)[0];
    assert_eq!(shown(&app, draw), (true, true));
    assert!(!asleep(&app, fx));
    // Turned down to 0: the particles die out and the draw sleeps.
    set_lod(&mut app, fx, 0.0);
    for _ in 0..10 {
        app.update();
    }
    let state = &app.world().get::<EffectState>(fx).unwrap().0;
    assert_eq!(state.batches()[0].count, 0);
    assert_eq!(
        shown(&app, draw),
        (false, false),
        "an empty draw is no draw call"
    );
    assert!(asleep(&app, fx));
    // Back to 1: drawn in the very update its particles come back.
    set_lod(&mut app, fx, 1.0);
    app.update();
    let state = &app.world().get::<EffectState>(fx).unwrap().0;
    assert!(state.batches()[0].count > 0);
    assert_eq!(shown(&app, draw), (true, true));
    assert!(!asleep(&app, fx));
}

// spec: SFX-283
#[test]
fn a_burst_wakes_its_draw_in_the_update_it_fires() {
    let e = brief(0.0).burst(Burst {
        time: 0.0,
        count: 10,
        repeat: Some(0.5),
        ..Default::default()
    });
    let mut app = visible_app(EffectDef::new("pulse").emitter(e).emitter(brief(0.0)));
    let fx = app.world_mut().spawn(ParticleEffect::named("pulse")).id();
    let draws = {
        app.update();
        draws_of(&app, fx)
    };
    let (mut slept, mut woke) = (0, 0);
    for _ in 0..70 {
        app.update();
        let count = app.world().get::<EffectState>(fx).unwrap().0.batches()[0].count;
        let (on, drawn) = shown(&app, draws[0]);
        assert_eq!(on, count > 0);
        assert_eq!(drawn, count > 0, "drawn exactly while it has particles");
        // The second emitter never emits: it never draws, but the effect is awake.
        assert_eq!(shown(&app, draws[1]), (false, false));
        assert_eq!(asleep(&app, fx), count == 0);
        slept += usize::from(count == 0);
        woke += usize::from(count > 0);
    }
    assert!(slept > 30 && woke > 10, "{slept} asleep, {woke} awake");
}

// spec: SFX-283
#[test]
fn a_hidden_or_disabled_effect_hides_its_draws() {
    let mut app = visible_app(EffectDef::new("spray").emitter(spray(60.0)));
    let fx = app
        .world_mut()
        .spawn((ParticleEffect::named("spray"), Visibility::Inherited))
        .id();
    for _ in 0..5 {
        app.update();
    }
    let draw = draws_of(&app, fx)[0];
    assert_eq!(shown(&app, draw), (true, true));
    // Its own visibility: the same update.
    *app.world_mut().get_mut::<Visibility>(fx).unwrap() = Visibility::Hidden;
    app.update();
    assert_eq!(shown(&app, draw), (false, false));
    assert!(asleep(&app, fx));
    // It keeps simulating while hidden.
    let live = app.world().get::<EffectState>(fx).unwrap().0.live();
    app.update();
    assert!(app.world().get::<EffectState>(fx).unwrap().0.live() > live);
    *app.world_mut().get_mut::<Visibility>(fx).unwrap() = Visibility::Inherited;
    app.update();
    assert_eq!(shown(&app, draw), (true, true));
    assert!(!asleep(&app, fx));
    // Disabled: hidden, and still hidden while it stays disabled.
    app.world_mut().entity_mut(fx).insert(Disabled);
    for _ in 0..3 {
        app.update();
        assert_eq!(shown(&app, draw), (false, false));
    }
    app.world_mut().entity_mut(fx).remove::<Disabled>();
    app.update();
    assert_eq!(shown(&app, draw), (true, true));
    // Under a hidden parent: a frame later (the parent's propagated visibility); `Visible` on
    // the effect shows it whatever its parent.
    let parent = app
        .world_mut()
        .spawn((Transform::default(), Visibility::Hidden))
        .id();
    app.world_mut().entity_mut(fx).insert(ChildOf(parent));
    app.update();
    app.update();
    assert_eq!(shown(&app, draw), (false, false));
    *app.world_mut().get_mut::<Visibility>(fx).unwrap() = Visibility::Visible;
    app.update();
    assert_eq!(shown(&app, draw), (true, true));
    *app.world_mut().get_mut::<Visibility>(fx).unwrap() = Visibility::Inherited;
    *app.world_mut().get_mut::<Visibility>(parent).unwrap() = Visibility::Inherited;
    app.update();
    app.update();
    assert_eq!(shown(&app, draw), (true, true));
}

// spec: SFX-283
#[test]
fn effect_shown_reads_its_own_visibility_then_its_parent_s() {
    use bevy_simple_effects::effect_shown;
    for parent in [None, Some(true), Some(false)] {
        assert!(!effect_shown(true, None, parent), "disabled");
        assert!(!effect_shown(false, Some(&Visibility::Hidden), parent));
        assert!(effect_shown(false, Some(&Visibility::Visible), parent));
        let inherits = parent.unwrap_or(true);
        assert_eq!(
            effect_shown(false, Some(&Visibility::Inherited), parent),
            inherits
        );
        assert_eq!(effect_shown(false, None, parent), inherits);
    }
}

// spec: SFX-285, SFX-027
#[test]
fn a_dark_light_is_hidden_and_lit_again_shown() {
    let def = EffectDef::new("torch")
        .emitter(spray(30.0))
        .light(LightDef::default());
    let mut app = visible_app(def);
    let fx = app.world_mut().spawn(ParticleEffect::named("torch")).id();
    for _ in 0..3 {
        app.update();
    }
    let light = app
        .world()
        .get::<EffectLights>(fx)
        .unwrap()
        .iter()
        .next()
        .unwrap();
    let visible = |app: &App| {
        (
            app.world().get::<Visibility>(light) != Some(&Visibility::Hidden),
            app.world().get::<PointLight>(light).unwrap().intensity,
        )
    };
    let (on, intensity) = visible(&app);
    assert!(on && intensity > 0.0);
    // Off by its settings: dark and hidden in the same update.
    app.world_mut().entity_mut(fx).insert(EffectLightSettings {
        enabled: false,
        scale: 1.0,
    });
    app.update();
    assert_eq!(visible(&app), (false, 0.0));
    assert!(!app.world().get::<InheritedVisibility>(light).unwrap().get());
    app.world_mut()
        .entity_mut(fx)
        .insert(EffectLightSettings::default());
    app.update();
    let (on, intensity) = visible(&app);
    assert!(on && intensity > 0.0);
    assert!(app.world().get::<InheritedVisibility>(light).unwrap().get());
    // Its effect hidden: the light too (lit or not).
    app.world_mut().entity_mut(fx).insert(Visibility::Hidden);
    app.update();
    assert!(!visible(&app).0);
}

// spec: SFX-285, SFX-027
#[test]
fn a_finished_effect_s_light_is_hidden() {
    let def = EffectDef::new("flash")
        .emitter(brief(0.0).burst(Burst {
            time: 0.0,
            count: 5,
            ..Default::default()
        }))
        .light(LightDef::default())
        .duration(0.05);
    let mut app = visible_app(def);
    let fx = app.world_mut().spawn(ParticleEffect::named("flash")).id();
    app.update();
    let light = app
        .world()
        .get::<EffectLights>(fx)
        .unwrap()
        .iter()
        .next()
        .unwrap();
    assert_ne!(
        app.world().get::<Visibility>(light),
        Some(&Visibility::Hidden)
    );
    for _ in 0..20 {
        app.update();
    }
    assert!(app.world().get::<EffectState>(fx).unwrap().0.is_finished());
    assert_eq!(app.world().get::<PointLight>(light).unwrap().intensity, 0.0);
    assert_eq!(
        app.world().get::<Visibility>(light),
        Some(&Visibility::Hidden)
    );
}

// spec: SFX-347, SFX-283
#[test]
fn a_paused_surface_s_draw_sleeps_and_wakes_where_it_was() {
    let surface = EmitterDef::new("surface")
        .rate(Prop::Const(0.0))
        .lifetime(Prop::Const(1.0e6), 0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            ..Burst::default()
        })
        .capacity(1)
        .lod_mode(LodMode::Pause);
    let mut app = visible_app(EffectDef::new("wall").emitter(surface));
    let fx = app.world_mut().spawn(ParticleEffect::named("wall")).id();
    for _ in 0..3 {
        app.update();
    }
    let draw = draws_of(&app, fx)[0];
    assert_eq!(shown(&app, draw), (true, true));
    // At 0 the surface is held, not drawn: the draw and the effect sleep.
    set_lod(&mut app, fx, 0.0);
    for _ in 0..5 {
        app.update();
    }
    let state = &app.world().get::<EffectState>(fx).unwrap().0;
    assert_eq!((state.live_of(0), state.batches()[0].count), (1, 0));
    assert_eq!(shown(&app, draw), (false, false));
    assert!(asleep(&app, fx));
    // Back up: drawn in the very update.
    set_lod(&mut app, fx, 1.0);
    app.update();
    assert_eq!(shown(&app, draw), (true, true));
    assert!(!asleep(&app, fx));
}

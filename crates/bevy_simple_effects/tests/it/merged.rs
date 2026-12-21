//! Emitters that look the same drawn together (spec docs/spec.md SFX-352). Needs a GPU: runs
//! with `FL_GPU_TESTS=1` (`just test-gpu`), skips otherwise.

use crate::gpu::{bright, capture, gpu, offscreen_app};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy_simple_effects::compat::offscreen;
use bevy_simple_effects::simple_effects::{
    Blend, Burst, EffectDef, EmitterDef, Facing, ParticleSort, Shape,
};
use bevy_simple_effects::{
    EffectAsleep, EffectRegistry, EffectWarmUp, EmitterDraws, MergeDraws, MergedEmitters,
    MergedGroup, ParticleBuffer, ParticleEffect, SimpleEffectsApp, effects_warm,
};

pub(crate) fn puff(name: &str, facing: Facing, color: [f32; 4]) -> EmitterDef {
    EmitterDef::new(name)
        .shape(Shape::Sphere {
            radius: 0.4,
            surface: true,
            inner_radius: 0.0,
            sampling: Default::default(),
        })
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 12,
            ..Default::default()
        })
        .lifetime(100.0, 0.0)
        .speed(0.1, 0.0)
        .size(0.3)
        .color(Vec4::from_array(color))
        .capacity(12)
        .appearance("soft_glow", facing)
}

/// One effect per facing, and one whose particles cover what is behind them.
pub(crate) fn effects() -> Vec<EffectDef> {
    let axis = Facing::Axis {
        normal: bevy_simple_effects::simple_effects::glam::Vec3::Y,
        local: true,
    };
    let mut smoke = puff("smoke", Facing::Camera, [0.0, 0.6, 0.1, 0.8]).blend(Blend::Alpha);
    smoke.appearance.sort = ParticleSort::BackToFront;
    vec![
        EffectDef::new("round")
            .emitter(puff("a", Facing::Camera, [0.5, 0.1, 0.1, 1.0]))
            .emitter(puff(
                "b",
                Facing::Velocity { stretch: 8.0 },
                [0.1, 0.1, 0.5, 1.0],
            )),
        EffectDef::new("flat").emitter(puff("disc", axis, [0.4, 0.4, 0.1, 1.0])),
        EffectDef::new("band").emitter(puff(
            "band",
            Facing::Ribbon { max_link: 0.0 },
            [0.1, 0.4, 0.4, 1.0],
        )),
        EffectDef::new("smoke").emitter(smoke),
    ]
}

fn app(merge: bool) -> (App, Handle<Image>) {
    let camera = Transform::from_xyz(0.0, 0.0, 9.0).looking_at(Vec3::ZERO, Vec3::Y);
    let (mut app, target) = offscreen_app(camera);
    app.insert_resource(MergeDraws(merge));
    for def in effects() {
        app.register_effect(def);
    }
    offscreen::finish(&mut app);
    (app, target)
}

pub(crate) fn pump(app: &mut App, frames: usize) {
    for _ in 0..frames {
        offscreen::pump(app).unwrap();
    }
}

pub(crate) fn place(app: &mut App, name: &str, at: Vec3, seed: u64) -> Entity {
    app.world_mut()
        .spawn((
            ParticleEffect::named(name).with_seed(seed),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_x(0.4 + seed as f32)),
        ))
        .id()
}

/// Four of each effect across the view at different distances, and one behind the camera.
pub(crate) fn fill(app: &mut App) -> Vec<Entity> {
    let mut all = Vec::new();
    for (row, name) in ["round", "flat", "band", "smoke"].into_iter().enumerate() {
        for k in 0..4 {
            let at = Vec3::new(k as f32 * 1.6 - 2.4, row as f32 * 1.3 - 2.0, -(k as f32));
            all.push(place(app, name, at, (row * 4 + k) as u64 + 1));
        }
        all.push(place(app, name, Vec3::new(0.0, 0.0, 30.0), 99));
    }
    all
}

fn groups(app: &mut App, shown: bool) -> usize {
    let world = app.world_mut();
    let mut q = world.query_filtered::<&Visibility, With<MergedGroup>>();
    q.iter(world)
        .filter(|v| !shown || **v != Visibility::Hidden)
        .count()
}

/// The largest difference of a channel, and how many channels differ by more than 2.
pub(crate) fn differ(a: &[u8], b: &[u8]) -> (u8, usize) {
    let d = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b));
    (d.clone().max().unwrap_or(0), d.filter(|d| *d > 2).count())
}

// spec: SFX-352
#[test]
fn merged_draws_show_every_particle_as_their_own_draws_do() {
    if !gpu() {
        return;
    }
    let (mut own, own_target) = app(false);
    let (mut merged, target) = app(true);
    fill(&mut own);
    let all = fill(&mut merged);
    for frames in [3, 40] {
        pump(&mut own, frames);
        pump(&mut merged, frames);
        let a = capture(&mut own, own_target.clone(), Some("merged_own"));
        let b = capture(&mut merged, target.clone(), Some("merged_together"));
        assert!(bright(&a.0, 40) > 4000, "the effects are in view");
        let (most, many) = differ(&a.0, &b.0);
        // Additive sums of the same colours in another order, rounded.
        assert!(
            most <= 2 && many == 0,
            "{many} channels differ, by at most {most}"
        );
    }
    assert_eq!(groups(&mut own, false), 0);
    // No member has an entity of its own; the places behind the camera draw nothing.
    for effect in &all {
        assert!(merged.world().get::<EmitterDraws>(*effect).is_none());
        let emitters = merged.world().get::<MergedEmitters>(*effect).unwrap();
        assert!(!emitters.0.is_empty());
    }
    let members = all.len() + 5;
    let shown = groups(&mut merged, true);
    assert!(shown < members && shown >= 5, "{shown} draws for {members}");
}

// spec: SFX-352
#[test]
fn a_draw_that_leaves_the_merged_ones_is_drawn_itself() {
    if !gpu() {
        return;
    }
    let (mut app, target) = app(true);
    let one = place(&mut app, "round", Vec3::ZERO, 3);
    pump(&mut app, 20);
    let mut def = effects().remove(0);
    assert_eq!(def.name, "round");
    for e in &mut def.emitters {
        e.appearance.self_shadow = Some(Default::default());
    }
    app.world_mut().resource_mut::<EffectRegistry>().insert(def);
    pump(&mut app, 20);
    let draws: Vec<_> = app
        .world()
        .get::<EmitterDraws>(one)
        .unwrap()
        .iter()
        .collect();
    assert_eq!(draws.len(), 2);
    assert!(app.world().get::<MergedEmitters>(one).is_none());
    for draw in draws {
        assert!(app.world().get::<ParticleBuffer>(draw).is_some());
        assert!(app.world().get::<ViewVisibility>(draw).unwrap().get());
    }
    assert!(bright(&capture(&mut app, target, None).0, 40) > 100);
}

// spec: SFX-352
#[test]
fn a_member_hidden_by_its_layers_asleep_or_gone_is_not_drawn_and_its_look_is_dropped_later() {
    if !gpu() {
        return;
    }
    let (mut app, target) = app(true);
    let one = place(&mut app, "round", Vec3::ZERO, 3);
    pump(&mut app, 4);
    let lit = |app: &mut App| bright(&capture(app, target.clone(), None).0, 40);
    assert!(lit(&mut app) > 100);
    // An effect taken off every camera (its own render layers).
    app.world_mut().entity_mut(one).insert(RenderLayers::none());
    pump(&mut app, 2);
    assert_eq!(lit(&mut app), 0);
    app.world_mut().entity_mut(one).remove::<RenderLayers>();
    pump(&mut app, 2);
    assert!(lit(&mut app) > 100);
    app.world_mut().entity_mut(one).insert(Visibility::Hidden);
    pump(&mut app, 2);
    assert!(app.world().get::<EffectAsleep>(one).is_some());
    assert_eq!(lit(&mut app), 0);
    assert_eq!(groups(&mut app, true), 0);
    app.world_mut().entity_mut(one).despawn();
    pump(&mut app, 590);
    assert_eq!(groups(&mut app, false), 2);
    pump(&mut app, 20);
    assert_eq!(groups(&mut app, false), 0);
    // And the look works again after that.
    place(&mut app, "round", Vec3::ZERO, 3);
    pump(&mut app, 4);
    assert!(lit(&mut app) > 100);
}

// spec: SFX-352, SFX-290
#[test]
fn a_merged_effect_warms_up() {
    if !gpu() {
        return;
    }
    let (mut app, _) = app(true);
    let one = place(&mut app, "round", Vec3::new(0.0, 0.0, 30.0), 3);
    app.world_mut()
        .entity_mut(one)
        .insert((EffectWarmUp, Visibility::Hidden));
    pump(&mut app, 1);
    assert!(!app.world_mut().run_system_cached(effects_warm).unwrap());
    pump(&mut app, 10);
    assert!(app.world_mut().run_system_cached(effects_warm).unwrap());
    assert_eq!(groups(&mut app, true), 0);
}

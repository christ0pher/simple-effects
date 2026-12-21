//! The particles of every draw simulated on the CPU in one buffer, uploaded once a frame (spec
//! docs/spec.md SFX-351). Needs a GPU: runs with `FL_GPU_TESTS=1` (`just test-gpu`), skips
//! otherwise.

use crate::gpu::{Modified, capture, gpu, note_modified, offscreen_app};
use bevy::prelude::*;
use bevy_simple_effects::compat::offscreen;
use bevy_simple_effects::simple_effects::{
    Burst, EffectDef, EmitterDef, Facing, MIN_SHARED_VEC4S, SelfShadow, Shape,
};
use bevy_simple_effects::{
    EmitterDraws, ParticleBuffer, ParticleEffect, SimpleEffectsApp,
    compat::{ShaderBuffer, offscreen::pump, shared::SharedUpload},
};

/// `count` particles at once that stay, on a sphere of 1.
fn puff(name: &str, count: u32, facing: Facing) -> EffectDef {
    EffectDef::new(name).emitter(
        EmitterDef::new("puff")
            .shape(Shape::Sphere {
                radius: 1.0,
                surface: true,
                inner_radius: 0.0,
                sampling: Default::default(),
            })
            .rate(0.0)
            .burst(Burst {
                time: 0.0,
                count,
                ..Default::default()
            })
            .lifetime(100.0, 0.0)
            .speed(0.1, 0.0)
            .size(0.15)
            .capacity(count)
            .appearance("soft_glow", facing),
    )
}

/// The camera in front of the origin, and a place behind it.
fn camera() -> Transform {
    Transform::from_xyz(0.0, 0.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y)
}
const BEHIND: Vec3 = Vec3::new(0.0, 0.0, 40.0);

fn app() -> (App, Handle<Image>) {
    let (mut app, target) = offscreen_app(camera());
    app.init_resource::<Modified>()
        .add_systems(Last, note_modified)
        .register_effect(puff("seen", 200, Facing::Camera))
        .register_effect(puff("small", 5, Facing::Camera))
        // A perp facing's particles are a vec4 longer (SFX-145).
        .register_effect(puff(
            "longer",
            9,
            Facing::Perp {
                viewing_angle_fade: 0.0,
            },
        ))
        .register_effect(puff("huge", 20_000, Facing::Camera));
    offscreen::finish(&mut app);
    (app, target)
}

fn place(app: &mut App, name: &str, at: Vec3) -> Entity {
    app.world_mut()
        .spawn((
            ParticleEffect::named(name).with_seed(7),
            Transform::from_translation(at),
        ))
        .id()
}

fn buffer(app: &App, effect: Entity) -> ParticleBuffer {
    let draw = app.world().get::<EmitterDraws>(effect).unwrap();
    let draw = draw.iter().next().unwrap();
    app.world().get::<ParticleBuffer>(draw).unwrap().clone()
}

/// The shared buffer's size in `vec4`s.
fn size(app: &App, effect: Entity) -> u64 {
    let id = buffer(app, effect).buffer.id();
    let buffers = app.world().resource::<Assets<ShaderBuffer>>();
    buffers.get(id).unwrap().buffer_size() / 16
}

/// `n` frames; in each, the writes of the shared buffer and the buffer assets changed.
fn frames(app: &mut App, n: usize) -> Vec<(u64, usize)> {
    (0..n)
        .map(|_| {
            app.world_mut().resource_mut::<Modified>().0.clear();
            let before = app.world().resource::<SharedUpload>().frames();
            pump(app).unwrap();
            let world = app.world();
            let writes = world.resource::<SharedUpload>().frames() - before;
            (writes, world.resource::<Modified>().0.len())
        })
        .collect()
}

// spec: SFX-351
#[test]
fn many_draws_are_one_write_a_frame_and_each_draws_as_if_it_were_alone() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Alone: the effect's picture after 30 frames.
    let (mut app_, target) = app();
    frames(&mut app_, 30);
    place(&mut app_, "seen", Vec3::ZERO);
    frames(&mut app_, 30);
    let alone = capture(&mut app_, target, None);
    assert!(crate::gpu::bright(&alone.0, 40) > 100, "it is drawn");

    // Among others out of sight, some of them gone and replaced, one growing the buffer.
    let (mut app_, target) = app();
    let others: Vec<_> = (0..40)
        .map(|i| place(&mut app_, ["small", "longer"][i % 2], BEHIND))
        .collect();
    frames(&mut app_, 10);
    assert_eq!(size(&app_, others[0]), MIN_SHARED_VEC4S);
    for e in others.iter().step_by(3) {
        app_.world_mut().despawn(*e);
    }
    frames(&mut app_, 20);
    let seen = place(&mut app_, "seen", Vec3::ZERO);
    let writes = frames(&mut app_, 10);
    assert_eq!(
        writes,
        [(1, 0); 10],
        "one write a frame, whatever the draws, and no asset changed"
    );
    for i in 0..5 {
        place(&mut app_, ["longer", "small"][i % 2], BEHIND);
    }
    place(&mut app_, "huge", BEHIND);
    frames(&mut app_, 20);
    assert_eq!(size(&app_, seen), MIN_SHARED_VEC4S * 2, "20000 · 4 vec4s");
    let among = capture(&mut app_, target, None);
    assert!(among.0 == alone.0, "the same picture");
}

// spec: SFX-351
#[test]
fn a_draw_has_a_slot_of_its_own_and_gives_it_back() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let (mut app, _) = app();
    let [a, b, c] = [(); 3].map(|()| place(&mut app, "small", Vec3::ZERO));
    frames(&mut app, 2);
    let slot = |app: &App, e| buffer(app, e).slot;
    assert_eq!([a, b, c].map(|e| slot(&app, e)), [1, 2, 3]);
    assert_eq!(buffer(&app, a).buffer, buffer(&app, c).buffer, "one buffer");
    app.world_mut().despawn(b);
    let d = place(&mut app, "longer", Vec3::ZERO);
    frames(&mut app, 1);
    assert_eq!(slot(&app, d), 2, "the one given back");

    // A draw that starts shadowing itself goes to a buffer of its own, for the compute pass.
    let mut shadowing = puff("longer", 9, Facing::Camera);
    shadowing.emitters[0].appearance.facing = Facing::Perp {
        viewing_angle_fade: 0.0,
    };
    shadowing.emitters[0].appearance.self_shadow = Some(SelfShadow::default());
    app.register_effect(shadowing);
    frames(&mut app, 2);
    let own = buffer(&app, d);
    assert_eq!(own.slot, 0);
    assert_ne!(own.buffer, buffer(&app, a).buffer);
    let e = place(&mut app, "small", Vec3::ZERO);
    frames(&mut app, 1);
    assert_eq!(slot(&app, e), 2, "its slot is free again");
}

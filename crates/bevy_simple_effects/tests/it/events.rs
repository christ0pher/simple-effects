//! Particle events as Bevy messages (spec docs/spec.md SFX-190), headless.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::simple_effects::{
    Burst, EffectDef, EmitterDef, EmitterEvents, ParticleEventKind, Prop,
};
use bevy_simple_effects::{
    EffectRegistry, ParticleEffect, ParticleEventMessage, SimpleEffectsPlugin, SimpleEffectsSystems,
};
use std::time::Duration;

/// What a reader after the effects' update saw, frame by frame.
#[derive(Resource, Default)]
struct Seen(Vec<Vec<ParticleEventMessage>>);

fn read(mut seen: ResMut<Seen>, mut messages: MessageReader<ParticleEventMessage>) {
    let frame: Vec<ParticleEventMessage> = messages.read().cloned().collect();
    seen.0.push(frame);
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        0.1,
    )))
    .init_resource::<Seen>()
    .add_systems(PostUpdate, read.after(SimpleEffectsSystems::Update));
    app
}

fn popper(name: &str) -> EmitterDef {
    let mut e = EmitterDef::new(name)
        .rate(Prop::Const(0.0))
        .lifetime(Prop::Const(0.15), 0.0)
        .burst(Burst {
            time: 0.0,
            count: 2,
            ..Burst::default()
        });
    e.events = EmitterEvents {
        birth: true,
        death: true,
        burst: true,
    };
    e
}

// spec: SFX-190
#[test]
fn an_effect_s_events_arrive_as_messages_the_same_frame_in_order() {
    let mut app = app();
    app.world_mut().resource_mut::<EffectRegistry>().insert(
        EffectDef::new("pop")
            .emitter(EmitterDef::new("quiet"))
            .emitter(popper("pop")),
    );
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("pop"),
            Transform::from_xyz(0.0, 4.0, 0.0),
        ))
        .id();
    for _ in 0..6 {
        app.update();
    }
    let seen = &app.world().resource::<Seen>().0;
    let all: Vec<&ParticleEventMessage> = seen.iter().flatten().collect();
    assert!(
        all.iter()
            .all(|m| m.effect == fx && m.emitter == 1 && m.name == "pop")
    );
    let kinds: Vec<ParticleEventKind> = all.iter().map(|m| m.event.kind).collect();
    assert_eq!(
        kinds,
        [
            ParticleEventKind::Burst { burst: 0, count: 2 },
            ParticleEventKind::Birth,
            ParticleEventKind::Birth,
            ParticleEventKind::Death,
            ParticleEventKind::Death,
        ]
    );
    // The firing at the effect's place, in the world.
    assert_eq!(all[0].event.position.y, 4.0);
    // The births and the firing in one frame, the deaths in a later one, each frame's own.
    let frame_of = |k: usize| seen.iter().position(|f| f.contains(all[k])).unwrap();
    assert_eq!(frame_of(0), frame_of(1));
    assert!(frame_of(3) > frame_of(1));
}

// spec: SFX-190
#[test]
fn effects_without_events_send_none() {
    let mut app = app();
    let mut e = popper("pop");
    e.events = EmitterEvents::default();
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(EffectDef::new("pop").emitter(e));
    app.world_mut().spawn(ParticleEffect::named("pop"));
    for _ in 0..5 {
        app.update();
    }
    assert!(app.world().resource::<Seen>().0.iter().all(Vec::is_empty));
}

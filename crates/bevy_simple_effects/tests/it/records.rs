//! Emitters drawn from their birth records (spec docs/spec.md SFX-354, SFX-355): the particles
//! the pass makes are the ones the core defines, and the picture is the simulated emitters'.
//! Needs a GPU: runs with `FL_GPU_TESTS=1` (`just test-gpu`), skips otherwise.

use crate::gpu::{bright, capture, gpu, offscreen_app};
use crate::merged::{differ, effects, fill, place, pump};
use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::compat::offscreen;
use bevy_simple_effects::simple_effects::record::{self, Table};
use bevy_simple_effects::simple_effects::{
    Burst, Curve, Curve2, EffectDef, Facing, Field, Input, Prop, Space,
};
use bevy_simple_effects::{
    EffectInputs, EffectRegistry, EffectState, EffectWarmUp, MergeDraws, MergedEmitters,
    MergedGroup, ParticleBuffer, RecordBirths, SimpleEffectsApp, effects_warm,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// An offscreen app with merged draws and `defs`, its emitters recorded or not; with them the
/// pass is compiled after some frames.
fn app(record: bool, defs: Vec<EffectDef>) -> (App, Handle<Image>) {
    let camera = Transform::from_xyz(0.0, 0.0, 9.0).looking_at(Vec3::ZERO, Vec3::Y);
    let (mut app, target) = offscreen_app(camera);
    app.insert_resource(MergeDraws(true));
    app.insert_resource(RecordBirths(record));
    for def in defs {
        app.register_effect(def);
    }
    offscreen::finish(&mut app);
    for _ in 0..60 {
        offscreen::pump(&mut app).unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(app.world().resource::<RecordBirths>().0, record);
    (app, target)
}

/// Every particle the recorded draws hold on the GPU, by its seed, and how many there are.
fn held(app: &mut App) -> (BTreeMap<u32, Vec<f32>>, usize) {
    let world = app.world_mut();
    let mut groups =
        world.query_filtered::<(&ParticleBuffer, &MergedGroup, &Visibility), With<MergedGroup>>();
    let blocks: Vec<_> = groups
        .iter(world)
        .filter(|(b, _, v)| b.recorded && **v != Visibility::Hidden)
        .map(|(b, g, _)| (b.buffer.clone(), b.slot, g.look))
        .collect();
    let mut all = BTreeMap::new();
    let mut count = 0;
    let Some((handle, ..)) = blocks.first().cloned() else {
        return (all, 0);
    };
    let got: Arc<Mutex<Option<Vec<u8>>>> = Arc::default();
    let out = got.clone();
    let reader = world
        .spawn(Readback::buffer(handle))
        .observe(move |done: On<ReadbackComplete>| {
            *out.lock().unwrap() = Some(done.data.clone());
        })
        .id();
    for _ in 0..30 {
        offscreen::pump(app).unwrap();
        if got.lock().unwrap().is_some() {
            break;
        }
    }
    app.world_mut().despawn(reader);
    let bytes = got.lock().unwrap().take().expect("no readback");
    let data: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let strides = strides(app);
    for (_, slot, look) in blocks {
        let base = data[slot as usize].to_bits() as usize * 4;
        let n = data[base].to_bits() as usize;
        let floats = strides[&look] * 4;
        count += n;
        for p in data[base + 4..base + 4 + n * floats].chunks_exact(floats) {
            all.insert(p[15].to_bits(), p.to_vec());
        }
    }
    (all, count)
}

/// The `vec4`s of one particle of each look's draws, by the look's number.
fn strides(app: &mut App) -> BTreeMap<u32, usize> {
    let world = app.world_mut();
    let mut effects = world.query::<(&MergedEmitters, &EffectState)>();
    let mut all = BTreeMap::new();
    for (merged, state) in effects.iter(world) {
        for m in &merged.0 {
            let def = &state.0.running().emitters[m.emitter];
            let axis = matches!(def.appearance.facing, Facing::Axis { .. });
            all.insert(m.look, 4 + def.custom.len() + usize::from(axis));
        }
    }
    all
}

/// A stream and a burst pulled, blown and slowed, with a custom channel, turning particles and
/// colours of the intensity and the age.
fn stirred(name: &str, space: Space) -> EffectDef {
    let of = |burst: bool| {
        let mut e = crate::merged::puff(
            if burst { "burst" } else { "stream" },
            Facing::Velocity { stretch: 0.5 },
            [0.4, 0.2, 0.1, 1.0],
        );
        e.space = space;
        e.lifetime = Prop::Const(0.8);
        e.speed = Prop::Const(3.0);
        e.bursts.clear();
        if burst {
            e.capacity = 70;
            e = e.burst(Burst {
                time: 0.1,
                count: 70,
                repeat: Some(1.0),
                ..Default::default()
            });
        } else {
            e = e.rate(200.0);
            e.capacity = 200;
        }
        e.response_jitter = 0.4;
        e.rotation = (-1.0, 2.0);
        e.spin = (-3.0, 3.0);
        e.fields = vec![
            Field::Gravity(Vec3::new(0.0, -5.0, 0.0)),
            Field::LinearDrag(1.5),
            Field::Air {
                wind: Vec3::new(2.0, 0.0, 0.0),
                rate: Prop::Const(0.5),
            },
        ];
        let fall = |from: f32| {
            Curve::new(vec![
                bevy_simple_effects::simple_effects::Key::new(0.0, from),
                bevy_simple_effects::simple_effects::Key::new(1.0, 0.1),
            ])
        };
        e.size = Prop::Curve2 {
            outer: Input::Intensity,
            inner: Input::ParticleAgeNorm,
            curves: Curve2::new(vec![(0.0, fall(0.2)), (1.0, fall(0.6))]),
        };
        e
    };
    EffectDef::new(name).emitter(of(false)).emitter(of(true))
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 2e-3 * (1.0 + a.abs().max(b.abs()))
}

// spec: SFX-355
#[test]
fn the_pass_makes_the_particles_the_core_defines() {
    if !gpu() {
        return;
    }
    let mut defs = effects();
    defs.push(stirred("local", Space::Local));
    defs.push(stirred("world", Space::World));
    let (mut app, _) = app(true, defs);
    let mut all = fill(&mut app);
    for k in 0..12 {
        let name = ["local", "world"][k % 2];
        let at = Vec3::new(k as f32 * 0.5 - 3.0, 0.0, 0.0);
        let one = place(&mut app, name, at, 100 + k as u64);
        app.world_mut().entity_mut(one).insert(EffectInputs {
            intensity: k as f32 / 11.0,
            ..default()
        });
        all.push(one);
    }
    let step = |app: &mut App, s: f64| {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            s,
        )));
    };
    for frames in [7, 45, 30] {
        step(&mut app, 1.0 / 60.0);
        pump(&mut app, frames);
        step(&mut app, 0.0);
        pump(&mut app, 2);
        let (held, count) = held(&mut app);
        let mut expected = 0;
        let mut compared = 0;
        for effect in &all {
            let state = app.world().get::<EffectState>(*effect).unwrap();
            for (e, def) in state.0.running().emitters.iter().enumerate() {
                let Some(records) = state.0.records(e) else {
                    assert_eq!(def.name, "band", "only the ribbon is simulated");
                    continue;
                };
                let table = Table::of(def);
                for i in 0..records.live() {
                    let want = record::particle(def, &table, records, i);
                    expected += 1;
                    // Out of view nothing is made.
                    let Some(got) = held.get(&want[15].to_bits()) else {
                        continue;
                    };
                    compared += 1;
                    for (k, (g, w)) in got.iter().zip(&want).take(15).enumerate() {
                        assert!(near(*g, *w), "{} {i} float {k}: {g} {w}", def.name);
                    }
                }
            }
        }
        assert_eq!(held.len(), count, "each particle once");
        assert_eq!(compared, count, "and none that no effect has");
        assert!(count > 200 && count < expected, "{count} of {expected}");
    }
}

// spec: SFX-354, SFX-355
#[test]
fn recorded_emitters_draw_what_simulated_ones_do() {
    if !gpu() {
        return;
    }
    let (mut cpu, cpu_target) = app(false, effects());
    let (mut rec, target) = app(true, effects());
    fill(&mut cpu);
    fill(&mut rec);
    for frames in [3, 40] {
        pump(&mut cpu, frames);
        pump(&mut rec, frames);
        let a = capture(&mut cpu, cpu_target.clone(), Some("records_cpu"));
        let b = capture(&mut rec, target.clone(), Some("records_gpu"));
        assert!(bright(&a.0, 40) > 4000, "the effects are in view");
        let (most, many) = differ(&a.0, &b.0);
        assert!(
            most <= 4 && many < a.0.len() / 1000,
            "{many} channels differ, by at most {most}"
        );
    }
}

// spec: SFX-354
#[test]
fn recorded_effects_warm_up_hide_go_and_follow_the_switch() {
    if !gpu() {
        return;
    }
    let (mut app, target) = app(true, effects());
    let lit = |app: &mut App| bright(&capture(app, target.clone(), None).0, 40);
    let one = place(&mut app, "round", Vec3::ZERO, 3);
    app.world_mut()
        .entity_mut(one)
        .insert((EffectWarmUp, Visibility::Hidden));
    pump(&mut app, 12);
    assert!(app.world_mut().run_system_cached(effects_warm).unwrap());
    assert_eq!(lit(&mut app), 0);
    app.world_mut().entity_mut(one).insert(Visibility::Visible);
    pump(&mut app, 2);
    assert!(lit(&mut app) > 100);
    assert!(held(&mut app).1 > 0);
    // A definition whose emitters must be simulated takes its place: drawn by the CPU.
    let mut def = effects().remove(0);
    for e in &mut def.emitters {
        e.events.death = true;
    }
    app.world_mut().resource_mut::<EffectRegistry>().insert(def);
    pump(&mut app, 10);
    assert!(lit(&mut app) > 100);
    assert_eq!(held(&mut app).1, 0);
    // Switched off, every effect is built anew and simulated; and back.
    let two = place(&mut app, "flat", Vec3::ZERO, 4);
    for on in [false, true] {
        app.insert_resource(RecordBirths(on));
        pump(&mut app, 4);
        let state = app.world().get::<EffectState>(two).unwrap();
        assert_eq!(state.0.records(0).is_some(), on);
        assert!(lit(&mut app) > 100);
    }
    app.world_mut().entity_mut(one).despawn();
    app.world_mut().entity_mut(two).despawn();
    pump(&mut app, 3);
    assert_eq!(lit(&mut app), 0);
}

// spec: SFX-354
#[test]
fn without_merged_draws_nothing_is_recorded() {
    if !gpu() {
        return;
    }
    let (mut app, _) = offscreen_app(Transform::from_xyz(0.0, 0.0, 9.0));
    app.insert_resource(RecordBirths(true));
    offscreen::finish(&mut app);
    assert!(!app.world().resource::<RecordBirths>().0);
}
